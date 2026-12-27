//! **A naive oracle for the fused exchange term — the net a cost refactor has to fall into.**
//!
//! `lattice_four_shells_split` sums `(2a+1)³ × (2d+1)³` cell pairs, and every pair expands the same pair products
//! from
//! scratch: the `a`-shift is rebuilt inside the `d`-loop, so with `offsets = (2, 2)` a single term recomputes the
//! same
//! monomial tables hundreds of times. Hoisting them out is arithmetic that must not change a digit, and the way to
//! prove
//! that is not to read the diff but to have a second implementation that is deliberately stupid.
//!
//! This is that implementation: the four loops written out, one `ewald_eri_at` per cell pair, phases rebuilt from the
//! integers, the three components accumulated separately and added at the end — no caching, no reuse, nothing
//! clever. It
//! is the definition, transcribed. Any optimisation of the fast path must agree with it to the last part in
//! `1e−12`, and
//! any disagreement is a bug in the optimisation rather than a discovery about the physics.

use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells_split;
use helicity_laws::periodic::{ewald_eri_at, Lattice, Split};

const CENTRES: [[f64; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [0.55, 0.0, 0.0],
    [0.0, 0.45, 0.0],
    [0.25, 0.25, 0.25],
];
const K2: [f64; 3] = [0.3, 0.0, 0.0];
const K4: [f64; 3] = [0.3, 0.0, 0.0];
const TOTAL: [f64; 3] = [0.3, 0.3, 0.0];
const ALPHA: f64 = 0.8;

fn function(centre: [f64; 3]) -> Function {
    Function::new(&[Primitive::s(centre, ALPHA)], &[1.0])
}

fn shifted(primitive: &Primitive, n: [i32; 3], side: f64) -> Primitive {
    let mut moved = *primitive;
    for (axis, shift) in n.iter().enumerate() {
        moved.centre[axis] = primitive.centre[axis] + *shift as f64 * side;
    }
    moved
}

fn split(order: usize) -> Split {
    Split {
        alpha: 1.0,
        images: 1,
        harmonics: 1,
        order,
    }
}

/// The complex product, written out because the fast path's `times` is private and a shared helper would let a bug
/// in it
/// hide behind itself.
fn rotate(value: (f64, f64), turn: (f64, f64)) -> (f64, f64) {
    (
        value.0 * turn.0 - value.1 * turn.1,
        value.0 * turn.1 + value.1 * turn.0,
    )
}

/// **The definition, transcribed.** Four loops, one integral each, components kept apart.
fn naive(side: f64, offsets: (i32, i32), order: usize) -> f64 {
    let shells: [Function; 4] = CENTRES.map(function);
    let a = shells[0].primitive(0);
    let b = shells[1].primitive(0);
    let c = shells[2].primitive(0);
    let d = shells[3].primitive(0);
    let mut real = (0.0, 0.0);
    let mut reciprocal = (0.0, 0.0);
    let mut background = (0.0, 0.0);
    for ax in -offsets.0..=offsets.0 {
        for ay in -offsets.0..=offsets.0 {
            for az in -offsets.0..=offsets.0 {
                let first = shifted(b, [ax, ay, az], side);
                for dx in -offsets.1..=offsets.1 {
                    for dy in -offsets.1..=offsets.1 {
                        for dz in -offsets.1..=offsets.1 {
                            let second = shifted(d, [dx, dy, dz], side);
                            let phase = side
                                * (-(ax as f64 * K2[0] + ay as f64 * K2[1] + az as f64 * K2[2])
                                    + dx as f64 * K4[0]
                                    + dy as f64 * K4[1]
                                    + dz as f64 * K4[2]);
                            let turn = (phase.cos(), phase.sin());
                            let value = ewald_eri_at(
                                a,
                                &first,
                                c,
                                &second,
                                &Lattice::cubic(side),
                                split(order),
                                TOTAL,
                            )
                            .expect("the cell's integral");
                            let spin = rotate(value.real, turn);
                            let back = rotate((value.background, 0.0), turn);
                            let other = rotate(value.reciprocal, turn);
                            real = (real.0 + spin.0, real.1 + spin.1);
                            reciprocal = (reciprocal.0 + other.0, reciprocal.1 + other.1);
                            background = (background.0 + back.0, background.1 + back.1);
                        }
                    }
                }
            }
        }
    }
    real.0 + reciprocal.0 + background.0
}

fn fused(side: f64, offsets: (i32, i32), order: usize) -> f64 {
    let shells: [Function; 4] = CENTRES.map(function);
    let value = lattice_four_shells_split(
        &shells[0],
        &shells[1],
        &shells[2],
        &shells[3],
        &Lattice::cubic(side),
        split(order),
        offsets.0,
        offsets.1,
        K2,
        K4,
        TOTAL,
    )
    .expect("the fused term");
    value.real.0 + value.reciprocal.0 + value.background.0
}

/// **The fast path is the definition, to the last part in `1e−12`, at every shape the ladder uses.** Four shapes:
/// the home
/// cell, one shell of each sum, the two one-sided bounds (§B3.41 showed they agree, so they are the transpose
/// symmetry's
/// own check), and a second cell — at a different quadrature order, so a cached node cannot go stale behind it.
#[test]
fn the_fused_term_is_the_definition() {
    let cases = [
        (2.5, (0, 0), 8),
        (2.5, (1, 0), 8),
        (2.5, (0, 1), 8),
        (4.0, (1, 1), 4),
    ];
    for (side, offsets, order) in cases {
        let straight = naive(side, offsets, order);
        let fast = fused(side, offsets, order);
        let scale = fabs(straight) + 1e-30;
        assert!(
            fabs(straight - fast) / scale < 1e-12,
            "side {side}, offsets {offsets:?}, order {order}: definition {straight}, fused {fast}"
        );
    }
}
