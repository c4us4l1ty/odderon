//! **Do the two transfer conventions converge for this four-centre term?**
//!
//! §B3.39 measured an *assembly* correction ratio near `2.05` (`5.5e-2` against `2.7e-2`) at `side = 2.5`. This
//! test is a different probe: one `lattice_four_shells_split` term, fixed equal wavevectors, and the same four-centre
//! geometry. Its correction ratio is about `0.00602`, not the assembly ratio. Those numbers must not be conflated:
//! a convention comparison belongs to the exact object and geometry being measured.
//!
//! The gates below ask two narrower questions. Each convention's term must settle when the bounds grow from one shell
//! to two, and this term's ratio of corrections must remain stable across that increase. That is evidence about this
//! probe's truncation only; it does not establish a universal, scale-free gauge gap for an assembled calculation.

use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells_split;
use helicity_laws::periodic::{Lattice, Split};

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
        &Lattice::cubic(SIDE),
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

/// **This term's correction ratio is stable under one more shell.** This is a term-level convergence check, not a
/// reproduction of §B3.39's assembly-level ratio. It guards only against the ratio changing as these two bounds grow.
#[test]
fn the_term_convention_ratio_is_stable_under_convergence() {
    let home = (term(0, 0, true), term(0, 0, false));
    let one = (term(1, 1, true) - home.0, term(1, 1, false) - home.1);
    let two = (term(2, 2, true) - home.0, term(2, 2, false) - home.1);
    let ratio_one = fabs(one.1 / one.0);
    let ratio_two = fabs(two.1 / two.0);
    assert!(
        ratio_one > 0.0 && ratio_two > 0.0,
        "both conventions must produce a nonzero correction: {ratio_one}, {ratio_two}"
    );
    assert!(
        fabs(ratio_two - ratio_one) / ratio_one < 1e-2,
        "this term's ratio moves from {ratio_one} to {ratio_two} between one and two shells"
    );
}
