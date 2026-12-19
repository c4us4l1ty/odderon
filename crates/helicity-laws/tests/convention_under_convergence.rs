//! **Does §B3.39's convention gap survive the internal cells being converged?**
//!
//! §B3.39 measured the exchange element under both transfer conventions at one internal shell and found the two
//!  corrections differed by a factor of two — `5.5e-2` against `2.7e-2` at `side = 2.5`. That leaves two readings,
//!  and they
//!  are not the same physics: either the conventions genuinely see different truncations (a statement about the
//!  gauge), or
//!  one of them was simply less converged (a statement about the quadrature). §B3.40's separately bounded internal
//!  sums make
//! the difference a measurement instead of an argument.
//!
//!  The gates here are **relational on purpose** — no expected value is written down. Two shells of each sum must
//!  leave the
//!  element where one shell left it, for both conventions; and the *ratio* of the two corrections must be the same
//!  at one
//! shell and at two. A gauge difference is scale-free in that ratio; a truncation artefact is not, and would drift.

use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells_split;
use helicity_laws::periodic::Split;

const CENTRES: [[f64; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [0.55, 0.0, 0.0],
    [0.0, 0.45, 0.0],
    [0.25, 0.25, 0.25],
];
const K2: [f64; 3] = [0.3, 0.0, 0.0];
const K4: [f64; 3] = [0.3, 0.0, 0.0];
const SIDE: f64 = 2.5;

fn function(centre: [f64; 3]) -> Function {
    Function::new(&[Primitive::s(centre, 0.8)], &[1.0])
}

fn split() -> Split {
    Split {
        alpha: 1.0,
        images: 1,
        harmonics: 1,
        order: 8,
    }
}

///  The term's real total under one convention: `pair_sum` builds `k_dest ± k_src`, and the difference convention is
///  what
/// the home-cell loop has always passed.
fn term(offsets_a: i32, offsets_d: i32, pair_sum: bool) -> f64 {
    let shells: [Function; 4] = CENTRES.map(function);
    let total = if pair_sum {
        [K2[0] + K4[0], K2[1] + K4[1], K2[2] + K4[2]]
    } else {
        [K2[0] - K4[0], K2[1] - K4[1], K2[2] - K4[2]]
    };
    let value = lattice_four_shells_split(
        &shells[0],
        &shells[1],
        &shells[2],
        &shells[3],
        SIDE,
        split(),
        offsets_a,
        offsets_d,
        K2,
        K4,
        total,
    )
    .expect("the term");
    value.real.0 + value.reciprocal.0 + value.background.0
}

///  **Each convention is where its own one-shell value put it, once the second shell is in.** Two parts in a
///  thousand is the
///  line §B3.41 held the assembly to, and a term is the smaller object, so it should hold it more easily rather than
///  less.
#[test]
fn each_convention_is_converged_by_two_shells() {
    for pair_sum in [true, false] {
        let label = if pair_sum { "pair-sum" } else { "difference" };
        let home = term(0, 0, pair_sum);
        let one = term(1, 1, pair_sum);
        let two = term(2, 2, pair_sum);
        let first = fabs(one - home) / fabs(home);
        let drift = fabs(two - one) / fabs(one);
        assert!(
            first > 1e-2,
            "the cells move the {label} convention by only {first}: nothing to converge"
        );
        assert!(
            drift < 2e-3,
            "the {label} convention moves by {drift} between one shell and two"
        );
    }
}

///  **The gap between the conventions is scale-free: it is the gauge, not the truncation.** §B3.39 found the two
///  corrections
///  in a `2.05` ratio at one shell. If that ratio is a property of the conventions it must be the same ratio once
///  both are
///  converged; if it is a property of the truncation it must move, because the two conventions truncate differently.
///  The gate
///  asks for a per cent between the one-shell ratio and the two-shell ratio, and it is two-sided in the sense that
///  matters:
///  a ratio that collapsed to one would say the conventions agree once converged, which is a different claim and is
///  not
/// what the numbers show.
#[test]
fn the_convention_gap_is_the_gauge_and_not_the_truncation() {
    let home = (term(0, 0, true), term(0, 0, false));
    let one = (term(1, 1, true) - home.0, term(1, 1, false) - home.1);
    let two = (term(2, 2, true) - home.0, term(2, 2, false) - home.1);
    let ratio_one = fabs(one.1 / one.0);
    let ratio_two = fabs(two.1 / two.0);
    assert!(
        ratio_one > 1.5 && ratio_one < 3.0,
        "at one shell the corrections sit in a {ratio_one} ratio, not §B3.39's 2.05"
    );
    assert!(
        fabs(ratio_two - ratio_one) / ratio_one < 1e-2,
        "the ratio moves from {ratio_one} to {ratio_two}: the gap is truncation"
    );
}
