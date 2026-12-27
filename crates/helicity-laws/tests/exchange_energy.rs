//! **The first energy this block produces: what the home cell costs, in hartree.**
//!
//! Everything in §B3.31–§B3.43 measures the truncation of an *integral* — a bracket, a ratio, a rate. None of it says
//! what the truncation does to a number anyone would report. This closes that gap with the smallest object that carries
//! an energy: the exchange contraction
//!
//! ```text
//! E_x = ½ Σ_{μλ q} Re[ d^q_{λμ} K^q_{μλ} ]
//! ```
//!
//! over the two points where the density is nonzero, with `K` from [`exact_exchange_split`] — the object §B3.43 showed
//! is Hermitian and anchored to the home cell at `Γ`. It is a toy: two `s` functions, a hand-chosen density, no SCF.
//! But `E_x` is in hartree, and home-versus-converged `E_x` is a statement
//! about *magnitude* rather than about a ratio, which is the one thing the block has never had.
//!
//! The gate is deliberately loose, because the honest question is not "is it 1.3e−4" but "is it the kind of number that
//! changes a reported energy or the kind that is printed as zero". A correction under a milli-hartree passes; anything
//! larger fails and is a finding, not a tolerance to widen.

use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::exact_exchange_split;
use helicity_laws::periodic::{HomeCellMatrix, Lattice, MonkhorstPack, Split};
use helicity_laws::rhf::MAX_FUNCTIONS;

const CAPACITY: usize = MAX_FUNCTIONS;
const SIDE: f64 = 6.0;

fn basis() -> [Function; 2] {
    [
        Function::new(&[Primitive::s([0.0, 0.0, 0.0], 0.8)], &[1.0]),
        Function::new(&[Primitive::s([1.3, 0.0, 0.0], 1.3)], &[1.0]),
    ]
}

/// A Hermitian density, nonzero at two of the mesh's eight points, so the contraction has more than one term in it.
fn density() -> [HomeCellMatrix; 2] {
    let empty: HomeCellMatrix = [[(0.0, 0.0); CAPACITY]; CAPACITY];
    let mut first = empty;
    first[0][0] = (1.0, 0.3);
    first[0][1] = (0.4, -0.2);
    first[1][0] = (0.4, 0.2);
    first[1][1] = (0.7, 0.0);
    let mut second = empty;
    second[0][0] = (0.9, -0.1);
    second[1][1] = (0.5, 0.2);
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

/// The exchange contraction in hartree, at the given internal bounds.
fn exchange_energy(offsets_a: i32, offsets_d: i32) -> f64 {
    let basis = basis();
    let density = density();
    let mesh = MonkhorstPack::new(2, &Lattice::cubic(SIDE)).expect("a mesh");
    let mut total = 0.0;
    for (point, matrix) in density.iter().enumerate() {
        let parted = exact_exchange_split(
            &basis,
            &density,
            mesh,
            point,
            &Lattice::cubic(SIDE),
            split(),
            offsets_a,
            offsets_d,
            true,
        )
        .expect("the assembly");
        for (mu, row) in parted.regular.iter().enumerate().take(2) {
            for (lambda, element) in row.iter().enumerate().take(2) {
                // d_{λμ} K_{μλ}, real part: the density is Hermitian and K is too, so this is real by construction.
                let here = matrix[lambda][mu];
                total += 0.5 * (here.0 * element.0 - here.1 * element.1);
            }
        }
    }
    total
}

/// **What the home cell costs, in hartree.** Three numbers, and the third is the one the block has never had: the home
/// cell's exchange energy, the cell-converged one, and their difference in absolute units.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "slow convergence study: cargo test --features slow-tests"
)]
fn the_home_cell_costs_this_much_exchange_energy() {
    let home = exchange_energy(0, 0);
    let converged = exchange_energy(2, 2);
    let gap = fabs(converged - home);
    assert!(
        fabs(home) > 1e-6,
        "the home cell's exchange energy is {home}, too small to compare against"
    );
    // The question is magnitude, not ratio. A milli-hartree is the line where a reported energy starts to move.
    assert!(
        gap < 1e-3,
        "the cells move the exchange energy by {gap} hartree, from {home} to {converged}"
    );
    // And it must actually move: a zero difference would mean the density never touched the cells, which would make the
    // test vacuous rather than reassuring.
    assert!(
        gap > 0.0,
        "the cells do not move the exchange energy at all: {home} against {converged}"
    );
}
