//! **The first complete assembly: a whole exchange matrix, converged.**
//!
//! Every measurement in §B3.31–§B3.42 is one four-index term — one density entry, one mesh point, one element. A real
//! assembly is `n⁴ × mesh` of them, and until one is computed the block cannot say whether the element-level
//! conclusions
//! survive the contraction. This file builds the smallest honest one: two `s` functions, a two-point mesh with a
//! density
//! that is **nonzero at both points**, both destinations, both density entries — 32 terms at converged internal
//! bounds,
//! about five minutes — and asks two questions a single element cannot ask.
//!
//! The first is the anchor: at `Γ`, with one mesh point and no cells, every element must equal
//! [`helicity_laws::periodic::home_cell_exchange`]'s to the last bit. The second is the one that matters here — an
//! exchange matrix built from a Hermitian density through integrals obeying `I_k(ab, cd) = I_{-k}(cd, ab)` must
//! come out
//! **Hermitian**. A sign error in the transfer convention, a transposed index, or a phase applied to the wrong pair
//! all
//! survive an element check and die here.

use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::exact_exchange_split;
use helicity_laws::periodic::{home_cell_exchange, HomeCellMatrix, Lattice, MonkhorstPack, Split};
use helicity_laws::rhf::MAX_FUNCTIONS;

const CAPACITY: usize = MAX_FUNCTIONS;
const SIDE: f64 = 6.0;

fn basis() -> [Function; 2] {
    [
        Function::new(&[Primitive::s([0.0, 0.0, 0.0], 0.8)], &[1.0]),
        Function::new(&[Primitive::s([1.3, 0.0, 0.0], 1.3)], &[1.0]),
    ]
}

fn empty() -> HomeCellMatrix {
    [[(0.0, 0.0); CAPACITY]; CAPACITY]
}

/// A density that is Hermitian and **nonzero at every mesh point** — the property every earlier probe switched off
/// to keep
/// the cost to one term.
fn full_density() -> [HomeCellMatrix; 2] {
    let mut first = empty();
    first[0][0] = (1.0, 0.0);
    first[0][1] = (0.4, -0.2);
    first[1][0] = (0.4, 0.2);
    first[1][1] = (0.7, 0.0);
    let mut second = empty();
    second[0][0] = (0.9, 0.0);
    second[0][1] = (0.15, 0.05);
    second[1][0] = (0.15, -0.05);
    second[1][1] = (0.5, 0.0);
    [first, second]
}

fn split() -> Split {
    Split {
        alpha: 1.0,
        images: 1,
        harmonics: 1,
        order: 8,
    }
}

/// The exchange matrix at one destination point, `[mu][lambda]`.
fn exchange(
    destination: usize,
    points: usize,
    offsets: (i32, i32),
    dense: bool,
) -> Vec<[(f64, f64); 2]> {
    let basis = basis();
    let density = if dense {
        full_density().to_vec()
    } else {
        let mut sparse = empty();
        sparse[0][0] = (1.0, 0.0);
        vec![sparse]
    };
    let mesh = MonkhorstPack::new(points, &Lattice::cubic(SIDE)).expect("a mesh");
    let parted = exact_exchange_split(
        &basis,
        &density,
        mesh,
        destination,
        &Lattice::cubic(SIDE),
        split(),
        offsets.0,
        offsets.1,
        true,
    )
    .expect("the assembly");
    let mut rows = vec![[(0.0, 0.0); 2]; 2];
    for (mu, row) in rows.iter_mut().enumerate() {
        for (lambda, cell) in row.iter_mut().enumerate() {
            *cell = parted.regular[mu][lambda];
        }
    }
    rows
}

/// **The anchor: one mesh point, no cells, and every element is the home cell's.** At `Γ` the phases are one, the
/// interaction vector is zero, and `exact_exchange` has nothing left to do that `home_cell_exchange` does not do —
/// so this
/// is the whole matrix against the loop the ladder started from, not one element of it.
#[test]
fn the_whole_matrix_reduces_to_the_home_cell_at_gamma() {
    let mesh = MonkhorstPack::new(1, &Lattice::cubic(SIDE)).expect("a mesh");
    let basis = basis();
    let mut sparse = empty();
    sparse[0][0] = (1.0, 0.0);
    let home = home_cell_exchange(&basis, &[sparse], mesh, 0, &Lattice::cubic(SIDE), split())
        .expect("the home cell");
    let assembled = exchange(0, 1, (0, 0), false);
    for (mu, row) in assembled.iter().enumerate() {
        for (lambda, cell) in row.iter().enumerate() {
            let (a, b) = (*cell, home.regular[mu][lambda]);
            assert!(
                fabs(a.0 - b.0) == 0.0 && fabs(a.1 - b.1) == 0.0,
                "at Gamma the [{mu}][{lambda}] element is {a:?} against the home cell's {b:?}"
            );
        }
    }
}

/// **The matrix is Hermitian, and that is the check a single element cannot make.** `I_k(ab, cd) = I_{-k}(cd, ab)`
/// with a
/// Hermitian density forces `K[mu][lambda] = conj(K[lambda][mu])` at every destination and every mesh point. A
/// convention
/// sign that survived §B3.39–§B3.42 — where the element was compared only against itself — cannot survive this:
/// swapping
/// the two destinations reverses the transfer vector, and if the interaction were built with the wrong sign the
/// off-diagonal
/// pair would come back conjugated but not equal.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "slow convergence study: cargo test --features slow-tests"
)]
fn the_assembled_matrix_is_hermitian() {
    for destination in 0..2 {
        let matrix = exchange(destination, 2, (2, 2), true);
        let scale = fabs(matrix[0][0].0) + fabs(matrix[1][1].0);
        for (mu, lambda) in [(0usize, 1usize), (1, 0)] {
            let here = matrix[mu][lambda];
            let there = matrix[lambda][mu];
            let gap = fabs(here.0 - there.0) + fabs(here.1 + there.1);
            assert!(
                gap / scale < 1e-8,
                "destination {destination}: [{mu}][{lambda}], [{lambda}][{mu}] differ by {gap}"
            );
        }
    }
}
