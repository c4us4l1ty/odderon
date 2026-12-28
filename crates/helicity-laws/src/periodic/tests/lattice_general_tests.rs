//! **The general-lattice rung (M3): every sum in this module read a bare `side` until the cell became a
//! [`Lattice`], and cubic is now one row set among many.** The gates here therefore refuse the degenerate
//! cells a `side` could not express, check the fractional/Cartesian and reciprocal algebra on a primitive
//! fcc cell, and — the rung's real content — require the *same crystal* described two ways to agree where
//! agreement is a theorem: the theta identity on a non-cubic lattice, the Madelung energy per formula
//! unit (primitive against conventional), and a converged Γ SCF energy invariant under a fractional
//! translation of the whole crystal. (A Γ-only SCF energy is *not* cell-choice invariant — the
//! conventional Γ folds primitive Γ and X together — so that comparison is deliberately not made: it
//! would grade band dispersion, not lattice algebra.) A lattice sum that silently kept a cubic assumption
//! (a per-axis `2πm/side`, a `side³` volume) fails one of these by a wide margin, not by a rounding error.

use super::*;

/// Primitive fcc rows for a conventional cube of side `a`: the three face diagonals.
fn fcc_primitive(a: f64) -> Lattice {
    Lattice::new([
        [0.0, a / 2.0, a / 2.0],
        [a / 2.0, 0.0, a / 2.0],
        [a / 2.0, a / 2.0, 0.0],
    ])
    .expect("a primitive fcc cell")
}

/// Rock salt in the conventional cubic cell: four formula units, Na at the fcc translations of the
/// origin, Cl offset by half a cube edge along the body diagonal's complement — the (½,½,½) body centre
/// and its fcc translates.
fn rock_salt_conventional() -> [Site; 8] {
    let entries: [([f64; 3], f64); 8] = [
        ([0.0, 0.0, 0.0], 1.0),
        ([0.0, 0.5, 0.5], 1.0),
        ([0.5, 0.0, 0.5], 1.0),
        ([0.5, 0.5, 0.0], 1.0),
        ([0.5, 0.5, 0.5], -1.0),
        ([0.5, 0.0, 0.0], -1.0),
        ([0.0, 0.5, 0.0], -1.0),
        ([0.0, 0.0, 0.5], -1.0),
    ];
    core::array::from_fn(|slot| {
        let (at, charge) = entries[slot];
        Site {
            at,
            charge,
            ecp: None,
        }
    })
}

/// Rock salt in the primitive fcc cell: one Na at the corner, one Cl at (½,½,½) — the conventional body
/// centre, which is half way along every primitive translation's sum.
fn rock_salt_primitive() -> [Site; 2] {
    [
        Site {
            at: [0.0; 3],
            charge: 1.0,
            ecp: None,
        },
        Site {
            at: [0.5; 3],
            charge: -1.0,
            ecp: None,
        },
    ]
}

#[test]
fn lattice_new_refuses_what_no_reciprocal_lattice_can_sum() {
    // Degenerate: two equal rows, determinant zero.
    assert!(matches!(
        Lattice::new([[1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
        Err(EwaldError::Lattice { .. })
    ));
    // Left-handed: the cubic rows with two swapped, determinant −1.
    assert!(matches!(
        Lattice::new([[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
        Err(EwaldError::Lattice { .. })
    ));
    // Non-finite component.
    assert!(matches!(
        Lattice::new([[f64::NAN, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        Err(EwaldError::Lattice { .. })
    ));
    // The unchecked cubic constructor carries the old contract: invalid cells exist, `is_valid`
    // says so, and the sums refuse them with the lattice error rather than evaluating nonsense.
    assert!(!Lattice::cubic(0.0).is_valid());
    assert!(!Lattice::cubic(-2.0).is_valid());
    assert!(!Lattice::cubic(f64::NAN).is_valid());
    assert!(Lattice::cubic(5.0).is_valid());
    assert_eq!(Lattice::cubic(5.0).volume(), 125.0);
    assert!(matches!(
        ewald(&rock_salt_primitive(), &Lattice::cubic(0.0), 0.6, 2, 4),
        Err(EwaldError::Lattice { .. })
    ));
}

#[test]
fn fractional_and_reciprocal_algebra_on_primitive_fcc() {
    let a = 10.0;
    let cell = fcc_primitive(a);
    assert!(!cell.is_cubic());
    // The primitive cell is a quarter of the conventional cube.
    assert!(fabs(cell.volume() - a * a * a / 4.0) < 1e-12 * a * a * a);
    for frac in [
        [0.1, 0.2, 0.3],
        [0.9, 0.05, 0.5],
        [1.0 / 3.0, 2.0 / 3.0, 0.11],
    ] {
        let back = cell.to_fractional(cell.to_cartesian(frac));
        for axis in 0..3 {
            assert!(
                fabs(back[axis] - frac[axis]) < 1e-13,
                "round trip {frac:?}: component {axis} came back {}",
                back[axis]
            );
        }
    }
    // b_i · a_j = 2π δij, the defining relation every reciprocal sum stands on.
    let rows = cell.rows();
    for i in 0..3 {
        let mut e = [0i32; 3];
        e[i] = 1;
        let b = cell.recip_vector(e);
        for (j, row) in rows.iter().enumerate() {
            let dot = b[0] * row[0] + b[1] * row[1] + b[2] * row[2];
            let want = if i == j { 2.0 * PI } else { 0.0 };
            assert!(
                fabs(dot - want) < 1e-12,
                "b{i}·a{j} = {dot}, against 2π δij = {want}"
            );
        }
    }
    // A cubic cell built the checked way is the cubic cell: same rows, same volume.
    let checked =
        Lattice::new([[5.0, 0.0, 0.0], [0.0, 5.0, 0.0], [0.0, 0.0, 5.0]]).expect("cubic rows");
    assert!(checked.is_cubic());
    assert_eq!(checked.rows(), Lattice::cubic(5.0).rows());
    assert_eq!(checked.volume(), Lattice::cubic(5.0).volume());
}

#[test]
fn gaussian_theta_identity_holds_off_cubic() {
    // The identity that grades the direct against the reciprocal lattice sum must hold for *any* cell:
    // a leftover per-axis `2πm/side` or `side³` anywhere in either sum breaks it at O(1).
    let cells = [
        fcc_primitive(10.0),
        Lattice::new([[7.0, 0.0, 0.0], [2.0, 6.5, 0.0], [1.0, 2.0, 6.0]]).expect("a skewed cell"),
    ];
    for cell in &cells {
        for alpha in [0.7, 2.5, 9.0] {
            let r = [0.31, -0.47, 0.83];
            let direct = gaussian_lattice_direct(alpha, r, cell, 8);
            let reciprocal = gaussian_lattice_reciprocal(alpha, r, cell, 48);
            assert!(
                fabs(direct - reciprocal) < 1e-11 * fabs(direct),
                "alpha {alpha}: direct {direct:.16} against reciprocal {reciprocal:.16} on rows {:?}",
                cell.rows()
            );
        }
    }
}

#[test]
fn madelung_energy_agrees_primitive_against_conventional() {
    let a = 10.0;
    let conventional = ewald(&rock_salt_conventional(), &Lattice::cubic(a), 0.55, 3, 14)
        .expect("the conventional cell")
        .total;
    let primitive = ewald(&rock_salt_primitive(), &fcc_primitive(a), 0.55, 4, 14)
        .expect("the primitive cell")
        .total;
    // Four formula units against one: the same crystal must carry the same energy per unit.
    assert!(
        fabs(conventional / 4.0 - primitive) < 1e-9 * fabs(primitive),
        "conventional/f.u. {:.15} against primitive/f.u. {:.15}",
        conventional / 4.0,
        primitive
    );
}

#[test]
fn scf_energy_on_primitive_fcc_is_translation_invariant() {
    // A Γ-only energy is *not* invariant under cell choice — the conventional cubic cell's Γ folds the
    // primitive Γ and X points together, so the two descriptions legitimately differ by the Γ→X band
    // dispersion (measured here at 1e-2 Ha/f.u. when this gate instead compared them). What must hold on
    // any lattice is invariance under translating the whole crystal by a fractional shift: the sites and
    // the shells move together, some centres wrap across the cell face, and every lattice sum — image
    // cubes centred on the pair's own cell included — is defined so that nothing notices.
    let a = 10.0;
    let split = Split {
        alpha: 0.6,
        images: 3,
        harmonics: 10,
        order: 12,
    };
    let solve = |shift: [f64; 3]| {
        let cell = fcc_primitive(a);
        let sites: Vec<Site> = rock_salt_primitive()
            .iter()
            .map(|site| Site {
                at: (0..3)
                    .map(|axis| wrap_unit(site.at[axis] + shift[axis]))
                    .collect::<Vec<_>>()
                    .try_into()
                    .unwrap(),
                charge: site.charge,
                ecp: None,
            })
            .collect();
        let basis: Vec<Function> = sites
            .iter()
            .map(|site| Function::new(&[Primitive::s(cell.to_cartesian(site.at), 0.5)], &[1.0]))
            .collect();
        let solved =
            periodic_scf(&basis, &sites, &cell, split, 2, 80).expect("the primitive solve");
        assert!(
            solved.converged,
            "the SCF did not settle at shift {shift:?}"
        );
        solved.energy
    };
    let home = solve([0.0; 3]);
    let moved = solve([0.25, 0.125, 0.375]);
    assert!(
        fabs(home - moved) < 1e-9,
        "energy at the origin {home:.12} against energy moved {moved:.12}"
    );
}

/// **Regression: an equal-exponent pair's centre can fall exactly on a cell face, and the two directed
/// evaluations of its attraction then centre their image cubes a cell apart.** On dyadic sites (diamond's
/// conventional cell: quarters and halves), an `s`/`p` pair sharing a shell exponent averages to a centre
/// whose fractional coordinate is an integer in exact arithmetic — `cell_of`'s floor is then decided by the
/// last rounding bit, independently at the two ends of a matrix element, and the cube-boundary nuclei enter
/// one end and not the other. For a diffuse primitive that difference is ~1e-5 absolute on the element:
/// the Γ core came back asymmetric, and no density built from an asymmetric core can be stationary, which
/// cost the diamond gate its convergence while its energy and idempotency sat still. Two guards, both
/// asserted here: [`cell_of`] snaps near-integer coordinates so the cube choice is translation-covariant,
/// and `home_one_electron` evaluates each unordered pair once and fills both triangles from the one value,
/// so the symmetry does not rest on the snap. The toy basis (one `s` and three `p` primitives per site, all
/// exponent 0.8) puts every cross-sublattice pair centre on a face for some image — the geometry that
/// broke, at toy price.
#[test]
fn the_home_core_is_symmetric_where_pair_centres_fall_on_cell_faces() {
    let side = 6.74;
    let lattice = Lattice::cubic(side);
    let frac8: [[f64; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [0.0, 0.5, 0.5],
        [0.5, 0.0, 0.5],
        [0.5, 0.5, 0.0],
        [0.25, 0.25, 0.25],
        [0.25, 0.75, 0.75],
        [0.75, 0.25, 0.75],
        [0.75, 0.75, 0.25],
    ];
    let sites: Vec<Site> = frac8
        .iter()
        .map(|f| Site {
            at: *f,
            charge: 6.0,
            ecp: None,
        })
        .collect();
    let split = Split {
        alpha: 0.9,
        images: 1,
        harmonics: 4,
        order: 16,
    };
    let mut basis: Vec<Function> = Vec::new();
    for f in frac8 {
        let c = lattice.to_cartesian(f);
        basis.push(Function::new(&[Primitive::s(c, 0.8)], &[1.0]));
        for axis in 0..3u8 {
            basis.push(Function::new(&[Primitive::p(c, 0.8, axis)], &[1.0]));
        }
    }
    let (one, overlap, _) = home_one_electron(&basis, &sites, &lattice, split);
    let n = basis.len();
    for i in 0..n {
        for j in 0..n {
            assert_eq!(one[i][j], one[j][i], "core asymmetric at ({i}, {j})");
            assert_eq!(
                overlap[i][j], overlap[j][i],
                "overlap asymmetric at ({i}, {j})"
            );
        }
    }
    // The covariance the snap restores, per image: the same pair read from either end sums the same cubes.
    let a = Primitive::s(lattice.to_cartesian(frac8[5]), 0.8);
    let b = Primitive::p(lattice.to_cartesian(frac8[6]), 0.8, 0);
    for nx in -1..=1 {
        for ny in -1..=1 {
            for nz in -1..=1 {
                let n = [nx, ny, nz];
                let mn = [-nx, -ny, -nz];
                let t1 =
                    attraction_piece(&translated(&a, n, &lattice), &b, &sites, &lattice, split);
                let t2 =
                    attraction_piece(&translated(&b, mn, &lattice), &a, &sites, &lattice, split);
                assert!(
                    (t1 - t2).abs() < 1e-11,
                    "attraction not covariant at image {n:?}: {t1} against {t2}"
                );
            }
        }
    }
}
