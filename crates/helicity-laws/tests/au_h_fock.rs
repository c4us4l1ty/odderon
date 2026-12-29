//! **End-to-end periodic Fock on an ECP system (M3 rung 3):** gold with a hydrogen at the octahedral hole of
//! the primitive fcc cell — 42 Cartesian functions, 20 electrons, the Au site carrying
//! [`AU_DEF2`](helicity_laws::ecp::AU_DEF2) at charge 19. The reference is PySCF's pbc RHF on the identical cell
//! (def2-SVP, `def2-ECP`, Cartesian), evaluated by its FFT engine at mesh 105³ and cross-checked mesh-free
//! at 75³ (agreement 1e-12) and against density fitting (which sits 9.2e-6 Ha low):
//! `E = −136.36800011781244 Ha`, HOMO–LUMO gap 1.016 Ha.
//!
//! The gate is the Fock matrix and total energy at that certified converged density, transformed into this
//! tree's ordering — not the SCF loop. The loop's first step, Cholesky-orthonormalising the Γ-point Bloch
//! overlap, meets an indefinite matrix: the diffuse Au `s` shell makes the truncated Bloch overlap
//! near-singular (`S[5,5]` still growing at four image shells, smallest eigenvalue negative throughout;
//! measured offline, the junk eigenvalues sit at ~1e-7 absolute against the smallest genuine at 3.1e-4).
//! Canonical orthogonalisation is its own rung;
//! until it lands, the density-fixed Fock is the strongest statement the assembly can be held to, and it
//! exercises every term — ECP attraction, screened nuclear attraction, the reciprocal ERI sum, the
//! Madelung and `G = 0` corrections — with no diagonalisation to hide behind.
//!
//! Two library facts this gate forced, both recorded where they were fixed: the image windows are per-pair
//! (`image_radius`, envelope `e^{−32}`) rather than the caller's cube, and the reciprocal ERI's per-pair
//! wavevector cutoff is `70γ`, not `30γ` — at thirty the product-transform tail against a tight partner
//! left 2.2e-3 Ha on the tightest `s` Fock diagonal while leaving the energy's trace nearly clean.
//!
//! The assembly takes the better part of an hour, so this file runs only under `--features slow-tests`
//! (`.github/workflows/slow-tests.yml`, which names its test targets explicitly — a lib test would not be
//! reached there).

use helicity_dmath::{fabs, fmax};
use helicity_laws::basis::basis_cartesian;
use helicity_laws::contraction::{placement, Function};
use helicity_laws::ecp::{factor, AU_DEF2};
use helicity_laws::gaussian::Primitive;
use helicity_laws::periodic::{
    mesh_bands, periodic_fock, periodic_scf, Lattice, MonkhorstPack, Site, Split,
};
use helicity_laws::rhf::{Matrix, MAX_FUNCTIONS};

/// Half the conventional cube edge, in bohr: `2.039 Å × 1.8897261246257702`, the factor PySCF's Angstrom
/// conversion uses — the gate's lattice is then the reference's lattice bit for bit (the same constant as
/// the ECP lattice gates).
const HALF_EDGE: f64 = 3.853_151_568_111_945_5;

/// The system: primitive fcc gold (`a = 4.078 Å`) with hydrogen at `(½,½,½)` in primitive coordinates —
/// the octahedral hole, `(HALF_EDGE, HALF_EDGE, HALF_EDGE)` in bohr, 2.039 Å from the nearest gold.
fn au_h_lattice() -> Lattice {
    Lattice::new([
        [0.0, HALF_EDGE, HALF_EDGE],
        [HALF_EDGE, 0.0, HALF_EDGE],
        [HALF_EDGE, HALF_EDGE, 0.0],
    ])
    .expect("a primitive fcc cell")
}

/// def2-SVP gold (37 Cartesian) at the origin plus def2-SVP hydrogen (5 Cartesian) at the hole, in PySCF's
/// atom order — gold first, then hydrogen.
fn au_h_functions() -> Vec<Function> {
    let text = include_str!("fixtures/au-def2-svp.json");
    let au = basis_cartesian(text, 79).expect("gold is in the fixture");
    let h = basis_cartesian(text, 1).expect("hydrogen is in the fixture");
    assert_eq!(au.functions(), 37, "def2-SVP gold, Cartesian");
    assert_eq!(h.functions(), 5, "def2-SVP hydrogen, Cartesian");
    let placeholder = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
    let mut functions = vec![placeholder; 42];
    let written = placement([0.0; 3], &au, &mut functions).expect("room");
    assert_eq!(written, 37);
    let written = placement([HALF_EDGE; 3], &h, &mut functions[37..]).expect("room");
    assert_eq!(written, 5);
    functions
}

fn au_h_sites() -> [Site; 2] {
    [
        Site {
            at: [0.0; 3],
            charge: 19.0,
            ecp: Some(AU_DEF2),
        },
        Site {
            at: [0.5; 3],
            charge: 1.0,
            ecp: None,
        },
    ]
}

/// PySCF pbc RHF, def2-SVP Cartesian + def2-ECP, FFT engine (mesh-converged): the exact-functional energy.
const REFERENCE: f64 = -136.368_000_117_812_44;

/// **The Γ loop converges Au+H from a zero density to the certified energy.** The question the
/// density-fixed gate below cannot answer: `periodic_scf` must find the density itself, in the kept
/// subspace canonical orthogonalisation leaves of the indefinite truncated Bloch overlap — 38 of the 42
/// functions, the four near-null directions dropped (overlap spectrum measured offline: junk ~1e-7
/// absolute, smallest genuine 3.1e-4, indefinite at every image radius). Measured: E =
/// −136.367995444864, ΔE = 4.7e-6 against the certified −136.36800011781244 — inside the assembly's own
/// agreement with the reference density — converged in 33 iterations, projected stationarity 3.5e-11,
/// idempotency 1.3e-14. The energy tolerance is the Fock gate's; the rest are the loop's own certificates
/// with orders of magnitude of room.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "slow convergence study: cargo test --features slow-tests"
)]
fn the_scf_loop_from_zero_density_reaches_the_certified_energy() {
    let basis = au_h_functions();
    let sites = au_h_sites();
    let lattice = au_h_lattice();
    let split = Split {
        alpha: 0.6,
        images: 1,
        harmonics: 8,
        order: 12,
    };
    let scf = periodic_scf(&basis, &sites, &lattice, split, 20, 200)
        .expect("a neutral cell with a valid split");
    assert!(
        scf.converged,
        "the loop used {} iterations and stopped",
        scf.iterations
    );
    assert!(
        scf.iterations < 200,
        "convergence at the iteration cap is exhaustion, not convergence: {}",
        scf.iterations
    );
    assert!(
        fabs(scf.energy - REFERENCE) < 2e-5,
        "E = {} against the certified {}",
        scf.energy,
        REFERENCE
    );
    assert!(
        fabs(scf.electrons - 20.0) < 1e-9,
        "tr[DS] = {} electrons against 20",
        scf.electrons
    );
    assert!(
        scf.stationarity < 1e-9,
        "the projected stationarity is {:.3e}",
        scf.stationarity
    );
    assert!(
        scf.idempotency < 1e-12,
        "the density is {:.3e} from idempotent",
        scf.idempotency
    );
    assert_eq!(scf.occupied, 10);
    // The kept subspace itself: 42 functions minus the four near-null directions (overlap spectrum:
    // junk eigenvalues ~1e-7 absolute against the smallest genuine at 3.1e-4, measured offline).
    let nonzero = scf.eigenvalues[..42].iter().filter(|&&e| e != 0.0).count();
    assert_eq!(nonzero, 38, "kept eigenvalues of 42 functions");
}

/// Same translation as the ECP lattice gates, extended to the hydrogen block (identity, `g = 1` for `s`
/// and `p`): `map[pyscf] = ours`, and a matrix element in PySCF's basis is `g_i g_j` times ours. The `g`
/// entries are `factor(powers)` per PySCF component — `factor(1, 1, 1)` at the `xyz` slot, whose squared
/// ratio against its neighbours is itself (105/15 = 7): the overlap diagonals arbitrate every entry
/// (`S_pyscf/S_ours = g²` to the Bloch truncation).
fn translation_42() -> ([usize; 42], [f64; 42]) {
    let mut map = [0usize; 42];
    for (i, slot) in map.iter_mut().enumerate() {
        *slot = i;
    }
    let mut g = [1.0f64; 42];
    let d = [0usize, 3, 4, 1, 5, 2];
    for base in [15usize, 21] {
        for (p, o) in d.iter().enumerate() {
            map[base + p] = base + o;
        }
    }
    let gd = [
        factor(2, 0, 0),
        factor(1, 1, 0),
        factor(1, 1, 0),
        factor(2, 0, 0),
        factor(1, 1, 0),
        factor(2, 0, 0),
    ];
    for base in [15usize, 21] {
        for (slot, value) in g[base..base + 6].iter_mut().zip(&gd) {
            *slot = *value;
        }
    }
    let f = [0usize, 3, 4, 5, 9, 7, 1, 6, 8, 2];
    for (p, o) in f.iter().enumerate() {
        map[27 + p] = 27 + o;
    }
    let gf = [
        factor(3, 0, 0),
        factor(2, 1, 0),
        factor(2, 1, 0),
        factor(2, 1, 0),
        factor(1, 1, 1),
        factor(2, 1, 0),
        factor(3, 0, 0),
        factor(2, 1, 0),
        factor(2, 1, 0),
        factor(3, 0, 0),
    ];
    for (slot, value) in g[27..37].iter_mut().zip(&gf) {
        *slot = *value;
    }
    (map, g)
}

fn load_matrix(text: &str, n: usize) -> Vec<Vec<f64>> {
    let mut matrix = vec![vec![0.0; n]; n];
    let mut row = 0;
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        for (col, tok) in line.split_whitespace().enumerate() {
            matrix[row][col] = tok.parse::<f64>().expect("fixture number");
        }
        row += 1;
    }
    assert_eq!(row, n);
    matrix
}

/// **The Fock matrix at PySCF's converged density is PySCF's Fock matrix.** `periodic_fock` on the
/// transformed reference density must return the certified energy, the electron count the assembly's own
/// overlap sees, and every Fock element — the tolerances are the reference's own uncertainty (mesh
/// agreement 1e-12, density-fitting offset 9.2e-6 Ha) with an order of magnitude of room, against
/// measured residuals of 5e-6 Ha in the energy and ~1e-5 Ha in the worst element. The split's `images`
/// is a floor: the per-pair radii decide the windows, so one caller image shell is the honest setting.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "slow convergence study: cargo test --features slow-tests"
)]
fn the_fock_at_the_reference_density_matches_pyscf() {
    let basis = au_h_functions();
    let sites = au_h_sites();
    let lattice = au_h_lattice();
    let (map, g) = translation_42();
    let dm_p = load_matrix(include_str!("fixtures/auh-pbc-fft-dm.txt"), 42);
    let f_p = load_matrix(include_str!("fixtures/auh-pbc-fft-fock.txt"), 42);
    // The density in our ordering and normalisation: D_ours[map i][map j] = g_i g_j D_p[i][j] (the same
    // scaling a matrix element takes, which tr[DS] = 20 confirms below).
    let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..42 {
        for j in 0..42 {
            density[map[i]][map[j]] = g[i] * g[j] * dm_p[i][j];
        }
    }
    let split = Split {
        alpha: 0.6,
        images: 1,
        harmonics: 8,
        order: 12,
    };
    let fock = periodic_fock(&basis, &density, &sites, &lattice, split)
        .expect("a neutral cell with a valid split");
    let mut worst = 0.0f64;
    let mut at = (0usize, 0usize);
    for i in 0..42 {
        for j in 0..42 {
            let ours = g[i] * g[j] * fock.matrix[map[i]][map[j]];
            let diff = fabs(ours - f_p[i][j]);
            if diff > worst {
                worst = diff;
                at = (map[i], map[j]);
            }
        }
    }
    assert!(
        fabs(fock.total - REFERENCE) < 2e-5,
        "E = {} against the certified {}",
        fock.total,
        REFERENCE
    );
    assert!(
        worst < 1e-4,
        "worst Fock element at {:?} differs by {} Ha",
        at,
        worst
    );
    assert!(
        fabs(fock.electrons - 20.0) < 1e-9,
        "tr[DS] = {} electrons against 20",
        fock.electrons
    );
}

/// **The Au+H bands on a mesh (B3.46).** The fixed-density spectrum on the 2×2×2 Monkhorst–Pack mesh of
/// the primitive fcc cell, at the certified density: 8 points, the 38 levels the assembly's canonical
/// subspace keeps (the same 38 of 42 the certified Γ Fock carries — the Γ point builds one assembly and
/// the mesh inherits its subspace), time-reversal pairing between opposite points, and the spectrum
/// checksum as the regression pin.
/// Before B3.46 this system could not be asked at all: the kernel walk behind `mesh_bands` cost ~15 ms a
/// quartet (~25 hours a point) and the embedding's thirty-three-shell cap refused the basis outright; the
/// Poisson factorisation and the subspace Hermitian solve are what the two numbers below rest on.
#[test]
#[cfg_attr(
    not(feature = "slow-tests"),
    ignore = "slow convergence study: cargo test --features slow-tests"
)]
fn bands_on_the_au_h_mesh_are_the_fixed_density_spectrum() {
    let basis = au_h_functions();
    let sites = au_h_sites();
    let lattice = au_h_lattice();
    let (map, g) = translation_42();
    let dm_p = load_matrix(include_str!("fixtures/auh-pbc-fft-dm.txt"), 42);
    // The certified density in our ordering and normalisation — the same translation the Fock gate uses.
    let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..42 {
        for j in 0..42 {
            density[map[i]][map[j]] = g[i] * g[j] * dm_p[i][j];
        }
    }
    let split = Split {
        alpha: 0.6,
        images: 1,
        harmonics: 8,
        order: 12,
    };
    let mesh = MonkhorstPack::new(2, &lattice).expect("a valid lattice");
    assert_eq!(mesh.points(), 8);
    let mut values = [[0.0; MAX_FUNCTIONS]; 8];
    let bands = mesh_bands(&basis, &sites, &density, mesh, &lattice, split, &mut values)
        .expect("a neutral cell with a valid split");
    assert_eq!(bands.points, 8);
    assert_eq!(bands.levels, 38);
    assert!(
        bands.biggest_imaginary > 1e-3,
        "the largest imaginary Fock element on the mesh is {:.3e}: the mesh is not leaving Γ",
        bands.biggest_imaginary
    );
    for point in values.iter() {
        for level in 0..bands.levels {
            assert!(point[level].is_finite(), "a non-finite level");
            if level > 0 {
                assert!(
                    point[level] >= point[level - 1],
                    "levels not ascending: {} after {}",
                    point[level],
                    point[level - 1]
                );
            }
        }
        for level in point[bands.levels..].iter() {
            assert_eq!(*level, 0.0, "an unwritten level was touched");
        }
    }
    // Time reversal: the spectrum at `-k` is the spectrum at `k`.
    let mut worst_tr = 0.0f64;
    for q in 0..mesh.points() {
        let (kq, _) = mesh.point(q).expect("a mesh point");
        let partner = (0..mesh.points())
            .find(|&r| {
                let (kr, _) = mesh.point(r).expect("a mesh point");
                (0..3).all(|axis| fabs(kr[axis] + kq[axis]) < 1e-12)
            })
            .expect("the mesh pairs every point with its time reverse");
        for level in 0..bands.levels {
            worst_tr = fmax(worst_tr, fabs(values[q][level] - values[partner][level]));
        }
    }
    assert!(
        worst_tr < 1e-9,
        "time reversal differs by {worst_tr:.3e} in the levels"
    );
    // The checksum: every level at every point, summed — the regression pin for the whole assembly.
    let checksum: f64 = values
        .iter()
        .flat_map(|row| row[..bands.levels].iter())
        .sum();
    let expected = -1551.2394204493;
    assert!(
        fabs(checksum - expected) < 1e-6,
        "band checksum {checksum:.10}, expected {expected:.10}"
    );
}
