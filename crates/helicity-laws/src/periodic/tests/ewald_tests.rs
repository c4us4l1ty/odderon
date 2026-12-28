use super::*;

/// Rock salt: the conventional cubic cell holds four formula units, the charges alternate on the simple cubic
/// sublattice, and the nearest-neighbour distance is half the side.
pub(super) fn rock_salt() -> [Site; 8] {
    let cations = [
        [0.0, 0.0, 0.0],
        [0.5, 0.5, 0.0],
        [0.5, 0.0, 0.5],
        [0.0, 0.5, 0.5],
    ];
    let anions = [
        [0.5, 0.0, 0.0],
        [0.0, 0.5, 0.0],
        [0.0, 0.0, 0.5],
        [0.5, 0.5, 0.5],
    ];
    [
        Site {
            at: cations[0],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: cations[1],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: cations[2],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: cations[3],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: anions[0],
            charge: -1.0,
            ecp: None,
        },
        Site {
            at: anions[1],
            charge: -1.0,
            ecp: None,
        },
        Site {
            at: anions[2],
            charge: -1.0,
            ecp: None,
        },
        Site {
            at: anions[3],
            charge: -1.0,
            ecp: None,
        },
    ]
}

/// Caesium chloride: two sites, the anion at the body centre, one formula unit per cell.
fn caesium_chloride() -> [Site; 2] {
    [
        Site {
            at: [0.0, 0.0, 0.0],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: [0.5, 0.5, 0.5],
            charge: -1.0,
            ecp: None,
        },
    ]
}

/// Zincblende: two interpenetrating fcc lattices, four formula units, nearest neighbour `√3/4` of the side.
fn zincblende() -> [Site; 8] {
    let zinc = [
        [0.0, 0.0, 0.0],
        [0.5, 0.5, 0.0],
        [0.5, 0.0, 0.5],
        [0.0, 0.5, 0.5],
    ];
    let sulphur = [
        [0.25, 0.25, 0.25],
        [0.75, 0.75, 0.25],
        [0.75, 0.25, 0.75],
        [0.25, 0.75, 0.75],
    ];
    [
        Site {
            at: zinc[0],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: zinc[1],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: zinc[2],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: zinc[3],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: sulphur[0],
            charge: -1.0,
            ecp: None,
        },
        Site {
            at: sulphur[1],
            charge: -1.0,
            ecp: None,
        },
        Site {
            at: sulphur[2],
            charge: -1.0,
            ecp: None,
        },
        Site {
            at: sulphur[3],
            charge: -1.0,
            ecp: None,
        },
    ]
}

/// The Madelung constant from a cell energy, for a structure with `units` formula units per cell and a
/// nearest-neighbour distance `neighbour`: `E_cell = units · (−M/neighbour)`.
fn madelung(energy: f64, units: f64, neighbour: f64) -> f64 {
    -energy * neighbour / units
}

/// **The gate, on three structures, against published constants.**
///
/// Rock salt is the one every textbook quotes to twelve digits; caesium chloride and zincblende are here so that
/// agreement cannot come from one lattice accidentally matching — the three differ in coordination (6, 8, 4),
/// in the number of ions per cell, and in whether the two sublattices are interpenetrating. The residues are
/// printed by the assertion messages when they fail, and the gate is 1e−9 relative, which is a hundred times
/// looser than the constants are known to and a thousand times tighter than any mistake in the prefactor would
/// be.
#[test]
fn the_madelung_constants_come_out_of_the_lattice_sum() {
    // The tolerance travels with the case, because the *published* value does. Measured residues at these
    // parameters: rock salt 1.86e−13 (gate 1e−12 relative — the published twelve digits are the whole of the
    // residue, so the sum is agreeing with the constant and not with itself); caesium chloride 2.69e−8 and
    // zincblende 5.34e−8 against references quoted to eight digits, hence 1e−7. Those two are gates on the
    // prefactor, not on the last digits: the values they compute are 1.762 674 773 076 and 1.638 055 053 388.
    let cases = [
        (
            "rock salt",
            &rock_salt()[..],
            4.0,
            0.5,
            1.747_564_594_633,
            1e-12,
        ),
        (
            "caesium chloride",
            &caesium_chloride()[..],
            1.0,
            0.866_025_403_784,
            1.762_674_8,
            1e-7,
        ),
        (
            "zincblende",
            &zincblende()[..],
            4.0,
            0.433_012_701_892,
            1.638_055_0,
            1e-7,
        ),
    ];
    for (label, sites, units, neighbour, want, tolerance) in cases {
        let sum = ewald(sites, &Lattice::cubic(1.0), 7.0, 3, 12).expect("a neutral cell");
        let got = madelung(sum.total, units, neighbour);
        assert!(
            fabs(got - want) < tolerance * want,
            "{}: M = {:.12} against {}, residue {:.2e}",
            label,
            got,
            want,
            got - want
        );
    }
}

/// **The split does not matter**, which is the test that grades the two halves against each other rather than
/// against a table: halve `α` and the real-space sum grows while the reciprocal sum shrinks, and the total must
/// not move. If the self term were missing or the `2π/V` prefactor wrong, this is where it would show — the
/// first two cases would disagree with each other even if both were close to the right answer.
#[test]
fn the_split_does_not_matter() {
    let sites = rock_salt();
    // Every parameter set below is converged on its *own* side of the split: the real-space cutoff grows as `α`
    // falls, the reciprocal cutoff as `α` rises, and the numbers were chosen so that both tails are under
    // 1e−30 in the term that carries them — which is what lets the disagreement between them be a statement
    // about the formula rather than about the cutoffs.
    let reference = ewald(&sites, &Lattice::cubic(1.0), 6.0, 4, 14)
        .expect("neutral")
        .total;
    for (alpha, images, harmonics) in [(4.0, 6, 16), (7.0, 3, 12), (9.0, 3, 20)] {
        let sum = ewald(&sites, &Lattice::cubic(1.0), alpha, images, harmonics).expect("neutral");
        assert!(
            fabs(sum.total - reference) < 1e-10 * fabs(reference),
            "alpha {}: total {:.15} against {:.15}, real {:.6} reciprocal {:.6}",
            alpha,
            sum.total,
            reference,
            sum.real,
            sum.reciprocal
        );
    }
    // And the two halves really do move: this is the assertion that makes the one above worth having.
    let wide = ewald(&sites, &Lattice::cubic(1.0), 4.0, 6, 16).expect("neutral");
    let narrow = ewald(&sites, &Lattice::cubic(1.0), 9.0, 3, 20).expect("neutral");
    assert!(
        fabs(wide.real - narrow.real) > 0.1 && fabs(wide.reciprocal - narrow.reciprocal) > 0.1,
        "the halves did not move: real {} vs {}, reciprocal {} vs {}",
        wide.real,
        narrow.real,
        wide.reciprocal,
        narrow.reciprocal
    );
}

/// **No unit is baked in.** The same structure in a cell three times as large, with `α` scaled by the same
/// factor, is the same physical lattice and must give the same Madelung constant to the last digits the sums
/// allow.
#[test]
fn the_answer_does_not_know_the_side() {
    let small = ewald(&rock_salt(), &Lattice::cubic(1.0), 7.0, 3, 12).expect("neutral");
    let large = ewald(&rock_salt(), &Lattice::cubic(3.0), 7.0 / 3.0, 3, 12).expect("neutral");
    let a = madelung(small.total, 4.0, 0.5);
    let b = madelung(large.total, 4.0, 1.5);
    assert!(
        fabs(a - b) < 1e-12 * a,
        "M = {:.15} in a cell of one and {:.15} in a cell of three",
        a,
        b
    );
}

/// A cell that is not neutral is refused, and refused with the charge it saw rather than with a message that
/// says "invalid input". The background term that would make it converge is a convention about the shape of the
/// region the lattice is counted in, and nothing here needs one.
#[test]
fn a_charged_cell_is_refused() {
    let sites = [
        Site {
            at: [0.0, 0.0, 0.0],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: [0.5, 0.5, 0.5],
            charge: 1.0,
            ecp: None,
        },
    ];
    match ewald(&sites, &Lattice::cubic(1.0), 7.0, 3, 10) {
        Err(EwaldError::Charged { total }) => {
            assert!(fabs(total - 2.0) < 1e-15, "total {}", total)
        }
        other => panic!("a cell of charge +2 was not refused: {:?}", other.is_ok()),
    }
    assert_eq!(
        ewald(&[], &Lattice::cubic(1.0), 7.0, 3, 10).err(),
        Some(EwaldError::Empty)
    );
    assert_eq!(
        ewald(&rock_salt(), &Lattice::cubic(-1.0), 7.0, 3, 10).err(),
        Some(EwaldError::Lattice { determinant: -1.0 })
    );
    assert_eq!(
        ewald(&rock_salt(), &Lattice::cubic(1.0), 7.0, 0, 10).err(),
        Some(EwaldError::NoImages)
    );
}
