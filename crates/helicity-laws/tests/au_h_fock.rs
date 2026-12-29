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
//! [`probe_au_h_overlap_spectrum`] measures it directly). Canonical orthogonalisation is its own rung;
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

use helicity_dmath::{fabs, sqrt};
use helicity_laws::basis::basis_cartesian;
use helicity_laws::contraction::{placement, Function};
use helicity_laws::ecp::{factor, AU_DEF2};
use helicity_laws::gaussian::Primitive;
use helicity_laws::periodic::{lattice_overlap, periodic_fock, periodic_scf, Lattice, Site, Split};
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

/// The direct Bloch overlap `Σ_T ⟨φ_μ|φ_ν(T)⟩` over a `(2R+1)³` box ([`lattice_overlap`]). Its spectrum
/// says whether the `periodic_scf` failure at `images = 1` (a negative Cholesky pivot in the
/// orthonormaliser) is the truncation's indefiniteness or an assembly bug: measured, `S[5,5]` grows 8.920
/// (R=1) → 12.361 (R=2) → 12.726 (R=3) → 12.739 (R=4) against the converged 12.738988, and the smallest
/// eigenvalue stays negative at every radius (−0.354, −0.117, −0.0055, −6.2e-5) — the truncated Bloch
/// overlap is indefinite because the diffuse shell's tail is cut. At R=6 the four junk eigenvalues sit at
/// ~1e-7 absolute (relative ~4e-9) with the smallest genuine one at 3.1e-4: the gap `1e-6` relative
/// (canonical orthogonalisation's cutoff in the Γ loop) drops exactly the junk. The gate below therefore
/// fixes the density, and `the_scf_loop_from_zero_density_reaches_the_certified_energy` converges it.
#[test]
#[ignore = "offline measurement: Bloch overlap conditioning vs image box"]
#[allow(clippy::needless_range_loop)] // the Jacobi rotations index four entries of one matrix at once
fn probe_au_h_overlap_spectrum() {
    let basis = au_h_functions();
    let lattice = au_h_lattice();
    let n = basis.len();
    let mut report = format!(
        "fn5: angular={} centre={:?}\n",
        basis[5].angular(),
        basis[5].centre()
    );
    for radius in [1i32, 2, 3, 4, 6] {
        let mut s = vec![vec![0.0; n]; n];
        for i in 0..n {
            for j in 0..n {
                s[i][j] = lattice_overlap(&basis[i], &basis[j], &lattice, radius);
            }
        }
        // Cyclic Jacobi eigenvalues of the symmetric matrix.
        let mut a = s.clone();
        for _ in 0..100 {
            let mut off = 0.0;
            for i in 0..n {
                for j in i + 1..n {
                    off += a[i][j] * a[i][j];
                }
            }
            if off < 1e-28 {
                break;
            }
            for p in 0..n {
                for q in p + 1..n {
                    if fabs(a[p][q]) < 1e-16 {
                        continue;
                    }
                    let theta = 0.5 * (a[q][q] - a[p][p]) / a[p][q];
                    let t = (if theta >= 0.0 { 1.0 } else { -1.0 })
                        / (fabs(theta) + sqrt(theta * theta + 1.0));
                    let c = 1.0 / sqrt(t * t + 1.0);
                    let sn = t * c;
                    let tau = sn / (1.0 + c);
                    let app = a[p][p];
                    let aqq = a[q][q];
                    let apq = a[p][q];
                    a[p][p] = app - t * apq;
                    a[q][q] = aqq + t * apq;
                    a[p][q] = 0.0;
                    a[q][p] = 0.0;
                    for k in 0..n {
                        if k != p && k != q {
                            let akp = a[k][p];
                            let akq = a[k][q];
                            a[k][p] = akp - sn * (akq + tau * akp);
                            a[p][k] = a[k][p];
                            a[k][q] = akq + sn * (akp - tau * akq);
                            a[q][k] = a[k][q];
                        }
                    }
                }
            }
        }
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        let mut negative = 0usize;
        for i in 0..n {
            if a[i][i] < lo {
                lo = a[i][i];
            }
            if a[i][i] > hi {
                hi = a[i][i];
            }
            if a[i][i] < 0.0 {
                negative += 1;
            }
        }
        report += &format!(
            "R={} S55={:.6} lambda_min={:.6e} lambda_max={:.6} negative={}\n",
            radius, s[5][5], lo, hi, negative
        );
        let mut eig: Vec<f64> = (0..n).map(|i| a[i][i]).collect();
        eig.sort_by(|x, y| x.partial_cmp(y).unwrap());
        report += &format!("  small={:?}\n", &eig[..14.min(n)]);
    }
    panic!("{report}");
}

/// **The Γ loop converges Au+H from a zero density to the certified energy.** The question the
/// density-fixed gate below cannot answer: `periodic_scf` must find the density itself, in the kept
/// subspace canonical orthogonalisation leaves of the indefinite truncated Bloch overlap — 38 of the 42
/// functions, the four near-null directions dropped (see the spectrum probe). Measured: E =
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
    // The kept subspace itself: 42 functions minus the four near-null directions (see the spectrum probe).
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
