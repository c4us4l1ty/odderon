//! The ionisation ladder: every first ionisation energy positive, the period closures where the solved
//! energies put them, and unbound anions typed as such instead of coerced into numbers.

use helicity_laws::atom::kohn_sham::{self, AtomError, Method, Relativity};
use helicity_laws::atom::ladder::{self, Rung};
use helicity_laws::xc::Functional;

/// The field the ladder runs on: LSDA with exchange splitting, the same one the occupation search uses.
fn open_method() -> Method {
    Method {
        functional: Functional::Lsda,
        relativity: Relativity::None,
        spin_polarised: true,
    }
}

/// One element's three rungs, all on the element's own mesh so the mesh error cancels in differences.
fn rungs(z: u32) -> ladder::Ladder {
    let grid = kohn_sham::mesh(z);
    ladder::ladder(z, open_method(), &grid).unwrap_or_else(|error| panic!("Z={z}: {error:?}"))
}

/// The first ionisation energy of `z` on its own mesh.
fn ionisation(z: u32) -> f64 {
    let grid = kohn_sham::mesh(z);
    ladder::first_ionisation(z, open_method(), &grid)
        .unwrap_or_else(|error| panic!("Z={z}: {error:?}"))
}

/// Ionisation costs energy: the cation's total is above the neutral's for every element tried here.
#[test]
fn the_subset_ionisation_energies_are_positive() {
    for z in [1, 10, 11, 17, 18] {
        let ie = ionisation(z);
        assert!(ie > 0.0, "Z={z}: first ionisation {ie} hartree");
    }
}

/// Closed shells and alkaline-earth shells refuse an extra electron, bromine's anion binds, and every
/// answer is typed. These are the signs spin-polarised LDA itself produces -- pyscf's independent LDA
/// agrees on all four (He -3.2, Ne -6.3, Be -0.3, Br +2.5 eV) -- and for the noble gases and beryllium
/// experiment agrees too. Borderline anions where the two implementations or the iteration disagree are
/// deliberately not asserted; see the module note in `atom::ladder`.
#[test]
fn the_anion_is_typed_rather_than_coerced() {
    for z in [2u32, 4, 10] {
        let element = rungs(z);
        match element.electron_affinity() {
            Err(AtomError::Unbound { .. }) => {}
            other => panic!("Z={z}: expected an unbound anion, got {other:?}"),
        }
    }
    let bromine = rungs(35);
    match &bromine.anion {
        Rung::Solved(anion) => assert!(
            anion.energy < bromine.neutral.energy,
            "Br- must bind below the neutral"
        ),
        Rung::Missing(error) => panic!("Br- should bind, got {error:?}"),
    }
}

/// All 118 first ionisation energies: positive, from hydrogen to oganesson.
#[test]
#[ignore = "all 118 ionisation energies"]
fn every_first_ionisation_energy_is_positive() {
    let mut failures = Vec::new();
    for z in 1..=118 {
        let ie = ionisation(z);
        if ie <= 0.0 {
            failures.push(format!("Z={z}: {ie} hartree"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Period closures are consequences of the solved energies: each noble gas ionises above both neighbours,
/// each alkali metal below both. The gaps are electronvolts wide, far outside LSDA's residual error.
#[test]
#[ignore = "all 118 ionisation energies"]
fn the_period_closures_are_where_the_solved_energies_put_them() {
    let mut failures = Vec::new();
    for z in [2u32, 10, 18, 36, 54, 86] {
        let (left, here, right) = (ionisation(z - 1), ionisation(z), ionisation(z + 1));
        if !(here > left && here > right) {
            failures.push(format!(
                "noble gas Z={z}: {here} not above {left} and {right}"
            ));
        }
    }
    for z in [3u32, 11, 19, 37, 55, 87] {
        let (left, here, right) = (ionisation(z - 1), ionisation(z), ionisation(z + 1));
        if !(here < left && here < right) {
            failures.push(format!("alkali Z={z}: {here} not below {left} and {right}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
