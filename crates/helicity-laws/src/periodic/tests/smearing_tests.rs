//! B3.27: the occupation is no longer fixed.
//!
//! B3.24 filled the lowest `N_e/2` levels at every point, and every section since repeated the consequence: no band
//! could be partly filled, so no cell could be described as a metal. [`mesh_scf_smeared`] fills the same spectrum with
//! a Fermi–Dirac occupation and solves one chemical potential for the whole mesh.
//!
//! The gates are written to catch the two ways that can go wrong quietly. A smearing that does nothing would leave the
//! fixed occupation's answer and a zero `fractional`; a smearing with no limit would give an energy that never reduces
//! to the closed shell as the width goes to zero. The first is a width large enough that the occupations must be
//! fractional, the second is a width far below the gap.
//!
//! B3.28 adds the occupations' entropy and the Mermin functional `energy − σ·entropy`, and gates them as a
//! thermodynamic potential and not as a subtraction: the entropy is positive and bounded, the free energy is below the
//! energy, it rises as the width falls, and its slope in the width is minus the entropy at that width.

use super::mesh_scf_tests::{cheap, pair};
use super::*;
use helicity_dmath::LN_2;

/// One zero density for a single-point mesh, which is all these gates need: the question is the occupation rule
/// and not the mesh, which B3.23–B3.26 gated.
fn fresh() -> [[[(f64, f64); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1] {
    [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1]
}

/// **A width that matters fills more than the lowest level.** With `σ = 2` hartree and a two-level cell holding
/// two electrons, the occupations cannot be 0 and 1 whatever the cell's splitting is: the gate asserts that at
/// least one of them is more than 0.05 away from a closed shell, that the mesh still holds exactly two electrons,
/// and that the answer differs from the fixed occupation's — a smearing that changes nothing would satisfy the
/// electron count alone.
#[test]
fn a_width_that_matters_fills_more_than_one_level() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let basis = pair();
    let sites = sites();
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    // The fixed occupation runs first. Every claim in this gate is a comparison against it, so a reference that
    // did not settle would make the comparison meaningless -- and it is the cheap half of the pair, so running it
    // first costs nothing.
    let mut closed_density = fresh();
    let closed = mesh_scf(
        &basis,
        &mut closed_density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        80,
    )
    .unwrap();
    assert!(
        closed.converged,
        "the fixed-occupation loop used {} passes on this cell and stopped",
        closed.iterations
    );
    let mut density = fresh();
    let scf = mesh_scf_smeared(
        &basis,
        &mut density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        200,
        2.0,
    )
    .unwrap();
    // The count and the finiteness are checked before convergence, so that a failure says which of the three
    // broke rather than only that the loop stopped.
    assert!(scf.energy.is_finite(), "the energy is {}", scf.energy);
    assert!(
        fabs(scf.electrons - 2.0) < 1e-6,
        "the density holds {:.15} electrons against two protons",
        scf.electrons
    );
    assert!(
        scf.converged,
        "the smeared loop used {} passes and stopped",
        scf.iterations
    );
    assert!(
        fabs(scf.electrons - 2.0) < 1e-8,
        "the density holds {:.15} electrons against two protons",
        scf.electrons
    );
    assert!(
        scf.stationarity < 1e-8,
        "the returned density is {:.3e} from stationary",
        scf.stationarity
    );
    assert!(
        scf.fractional > 0.05,
        "the occupations are {:.3e} from a closed shell: the width did nothing",
        scf.fractional
    );
    assert!(
        scf.chemical_potential.is_finite(),
        "the chemical potential is {}",
        scf.chemical_potential
    );
    let gap = fabs(scf.energy - closed.energy);
    assert!(
        gap > 1e-6,
        "smeared {:.15} against closed {:.15} (gap {gap:.3e}): the width is not doing anything",
        scf.energy,
        closed.energy
    );
}

/// **A width far below the gap returns the closed shell.** `σ = 1e-6` hartree against a level spacing of order a
/// tenth: every occupation saturates to 0 or 1, the density is B3.24's, and the energy must agree with the fixed
/// occupation's to a band this ladder supports. This is the gate that says the smearing has the right limit rather
/// than merely a plausible one.
#[test]
fn a_width_below_the_gap_returns_the_closed_shell() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let basis = pair();
    let sites = sites();
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let mut closed_density = fresh();
    let closed = mesh_scf(
        &basis,
        &mut closed_density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        80,
    )
    .unwrap();
    assert!(
        closed.converged,
        "the fixed-occupation loop used {} passes at a width of zero and stopped",
        closed.iterations
    );
    let mut density = fresh();
    let scf = mesh_scf_smeared(
        &basis,
        &mut density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        200,
        1e-6,
    )
    .unwrap();
    assert!(scf.energy.is_finite(), "the energy is {}", scf.energy);
    assert!(
        fabs(scf.electrons - 2.0) < 1e-6,
        "the density holds {:.15} electrons at a width of 1e-6",
        scf.electrons
    );
    assert!(
        scf.converged,
        "the loop used {} passes and stopped",
        scf.iterations
    );
    assert!(
        scf.fractional < 1e-9,
        "the occupations are {:.3e} from a closed shell at a width of 1e-6",
        scf.fractional
    );
    assert!(
        fabs(scf.electrons - 2.0) < 1e-10,
        "the density holds {:.15} electrons",
        scf.electrons
    );
    assert!(
        scf.stationarity < 1e-8,
        "the returned density is {:.3e} from stationary",
        scf.stationarity
    );
    let band = fabs(scf.energy - closed.energy);
    assert!(
        band < 1e-8,
        "the smeared energy {:.15} and the closed-shell energy {:.15} differ by {band:.3e}",
        scf.energy,
        closed.energy
    );
}

/// **A width that is not a width is refused.** Zero is the fixed occupation, which has its own entry point, and a
/// negative width is a different rule that no gate here describes: both are named rather than silently treated as
/// a smearing.
#[test]
fn a_width_that_is_not_a_width_is_refused() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let basis = pair();
    let sites = sites();
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    for width in [0.0f64, -0.1, f64::INFINITY] {
        let mut density = fresh();
        match mesh_scf_smeared(
            &basis,
            &mut density,
            &sites,
            mesh,
            &lattice,
            split,
            2,
            10,
            width,
        ) {
            Err(EwaldError::Width { width: refused }) => {
                assert!(
                    refused == width,
                    "the refusal reports {refused} for a width of {width}"
                );
            }
            other => panic!("a width of {width} should be refused: {other:?}"),
        }
    }
}

/// **The entropy is the slope of the free energy.** A number that was `energy − σ·entropy` would satisfy every
/// arithmetic check by construction, so the gates here are thermodynamic rather than arithmetic. At three widths
/// around two hartree, where the occupations are as far from a closed shell as this cell allows: every solve
/// settles, the entropy is positive and below `2 N ln 2` (four levels' worth of `ln 2` at one point), the free
/// energy sits below the energy, it *rises* as the width falls, and the secant of the free energy across the two
/// outer widths is minus the entropy at the middle one — the Gibbs–Helmholtz relation `dF/dσ = −S`, which is what
/// separates a potential from a bookkeeping entry.
///
/// The fixed occupation is checked in the same place, because the two fields have to be *exactly* degenerate there
/// and not merely close: at `σ = 0` every filling is 0 or 1, the bracket is empty by definition, and a free energy
/// that differed from the energy would be a term that does not vanish at zero temperature.
///
/// What this does not prove is that the loop found the *global* minimum of the functional — only that the
/// functional it reports is the one its stationarity conditions belong to.
#[test]
fn the_entropy_is_the_slope_of_the_free_energy() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = cheap();
    let basis = pair();
    let sites = sites();
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let mut closed_density = fresh();
    let closed = mesh_scf(
        &basis,
        &mut closed_density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        80,
    )
    .unwrap();
    assert!(
        closed.converged,
        "the fixed-occupation loop used {} passes and stopped",
        closed.iterations
    );
    assert!(
        closed.entropy == 0.0,
        "the fixed occupation reports an entropy of {:.3e}",
        closed.entropy
    );
    assert!(
        closed.free_energy == closed.energy,
        "the fixed occupation reports a free energy of {:.15} against an energy of {:.15}",
        closed.free_energy,
        closed.energy
    );
    let mut narrow_density = fresh();
    let narrow = mesh_scf_smeared(
        &basis,
        &mut narrow_density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        200,
        1.9,
    )
    .unwrap();
    let mut middle_density = fresh();
    let middle = mesh_scf_smeared(
        &basis,
        &mut middle_density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        200,
        2.0,
    )
    .unwrap();
    let mut wide_density = fresh();
    let wide = mesh_scf_smeared(
        &basis,
        &mut wide_density,
        &sites,
        mesh,
        &lattice,
        split,
        2,
        200,
        2.1,
    )
    .unwrap();
    assert!(
        narrow.converged && middle.converged && wide.converged,
        "the three widths used {} {} {} passes and stopped",
        narrow.iterations,
        middle.iterations,
        wide.iterations
    );
    assert!(
        middle.entropy > 1e-3,
        "the entropy is {:.3e} at a width of two: a smeared occupation with no entropy",
        middle.entropy
    );
    // Two levels, two spins each, one point: the ceiling is `4 ln 2`, reached only if every level is half filled.
    assert!(
        middle.entropy < 4.0 * LN_2,
        "the entropy is {:.15}, above the {:.15} a one-point two-level cell can hold",
        middle.entropy,
        4.0 * LN_2
    );
    assert!(
        middle.free_energy < middle.energy,
        "the free energy {:.15} is above the energy {:.15}: the sign is wrong",
        middle.free_energy,
        middle.energy
    );
    // `dF/dσ = −S ≤ 0`, so the free energy rises as the width falls. The two outer widths are compared rather
    // than either against the closed shell, so the assertion does not rest on how large the smeared energy's
    // difference from the closed shell happens to be.
    assert!(
        narrow.free_energy > wide.free_energy,
        "the free energy falls from {:.15} at 1.9 to {:.15} at 2.1",
        narrow.free_energy,
        wide.free_energy
    );
    let slope = (wide.free_energy - narrow.free_energy) / (2.1 - 1.9);
    assert!(
        fabs(slope + middle.entropy) < 1e-2,
        "the secant is {slope:.9} and minus the entropy at the middle width is {:.9}",
        -middle.entropy
    );
}

/// **An odd count enters smeared, and only smeared.** Three electrons have no closed shell, so the fixed
/// occupation refuses them; the Fermi fill holds the same three fractionally at one chemical potential —
/// the admission primitive Au's nineteen valence electrons need. The count is measured from the returned
/// density, and the filling must be genuinely fractional, not a closed shell in disguise.
#[test]
fn an_odd_electron_count_enters_smeared() {
    let lattice = Lattice::cubic(5.0);
    let split = cheap();
    let basis = pair();
    let sites = sites();
    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let mut refused = fresh();
    match mesh_scf(&basis, &mut refused, &sites, mesh, &lattice, split, 3, 80) {
        Err(EwaldError::Occupation { electrons }) => assert_eq!(electrons, 3),
        other => {
            panic!("three electrons under the fixed occupation should be refused, got {other:?}")
        }
    }
    let mut density = fresh();
    let scf = mesh_scf_smeared(
        &basis,
        &mut density,
        &sites,
        mesh,
        &lattice,
        split,
        3,
        80,
        0.5,
    )
    .expect("three electrons enter the smeared solve");
    assert!(
        scf.converged,
        "the smeared loop used {} passes and stopped",
        scf.iterations
    );
    assert!(
        fabs(scf.electrons - 3.0) < 1e-9,
        "the density holds {:.12} electrons against three",
        scf.electrons
    );
    assert!(
        scf.fractional > 0.05,
        "largest fractional occupation {}",
        scf.fractional
    );
    assert!(
        scf.stationarity < 1e-8,
        "the returned density is {:.3e} from stationary",
        scf.stationarity
    );
}
