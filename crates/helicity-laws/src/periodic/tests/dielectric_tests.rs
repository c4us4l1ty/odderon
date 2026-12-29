//! B3.25: the dielectric instrument's unit gates — band points against the Γ solve they must
//! reduce to, the Bloch metric's orthonormality off Γ, momentum Hermiticity, and KK against an
//! analytic narrow-line ε₂. The pinning against an independent program's band structure and
//! ε₂(ω) lives in `tests/dielectric_offline.rs` (diamond), where the basis files are.

use crate::rhf::{orthonormaliser, solve_generalised};

use super::*;

fn split() -> Split {
    Split {
        alpha: 0.9,
        images: 2,
        harmonics: 5,
        order: QUADRATURE_ORDER,
    }
}

/// Tight shells, so image overlaps at Γ are below the comparison tolerance and the Γ point of
/// `bands_at_points` must reproduce the real periodic solve exactly.
fn basis() -> [Function; 2] {
    [
        Function::new(&[Primitive::s([0.0; 3], 2.5)], &[1.0]),
        Function::new(&[Primitive::p([0.8, 0.0, 0.0], 1.8, 0)], &[1.0]),
    ]
}

fn two_sites() -> [Site; 2] {
    [
        Site {
            at: [0.0; 3],
            charge: 2.0,
            ecp: None,
        },
        Site {
            at: [0.2, 0.0, 0.0],
            charge: 2.0,
            ecp: None,
        },
    ]
}

/// **Γ is the real solve.** At order 1 the only mesh point is k = 0, Δh vanishes identically, and
/// the heap eigensolve must return the generalised levels of `periodic_fock`'s matrix under the
/// Bloch overlap — each once, not twice (the embedding's doubling collapsed, not carried).
#[test]
#[allow(clippy::needless_range_loop)] // band and orbital indices are matrix positions
fn the_gamma_point_is_the_real_solve() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let basis = basis();
    let sites = two_sites();
    let scf = periodic_scf(&basis, &sites, &lattice, split, 2, 80).expect("toy cell converges");
    assert!(scf.converged, "the toy Γ solve did not settle");

    let reference = periodic_fock(&basis, &scf.density, &sites, &lattice, split).expect("Γ fock");
    let bloch = bloch_overlap(&basis, &lattice, [0.0; 3], 1);
    let mut overlap: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..2 {
        for j in 0..2 {
            assert!(fabs(bloch[i][j].1) < 1e-12, "S(Γ) must be real");
            overlap[i][j] = bloch[i][j].0;
        }
    }
    let x = orthonormaliser(&overlap, 2);
    let (expected, _) = solve_generalised(&reference.matrix, &x, 2);

    let mesh = MonkhorstPack::new(1, &lattice).unwrap();
    let points = bands_at_points(&basis, &sites, &scf.density, mesh, &lattice, split, 1).unwrap();
    assert_eq!(points.len(), 1);
    assert_eq!(
        points[0].energies.len(),
        2,
        "the doubling must be collapsed"
    );
    for level in 0..2 {
        let residue = fabs(points[0].energies[level] - expected[level]);
        assert!(
            residue < 1e-8,
            "Γ level {level}: {} against the real solve {}, residue {residue:e}",
            points[0].energies[level],
            expected[level]
        );
    }
}

/// **Off Γ, the coefficients are S(k)-orthonormal and the momenta Hermitian.** The two statements
/// the ε₂ sum silently relies on: `C†S(k)C = I` (else strengths are measured in a skewed metric)
/// and `P† = P` (else `|p_cv|²` depends on which side of the matrix element one stands).
#[test]
#[allow(clippy::needless_range_loop)] // band and orbital indices are matrix positions
fn band_points_are_s_orthonormal_with_hermitian_momenta() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let basis = basis();
    let sites = two_sites();
    let scf = periodic_scf(&basis, &sites, &lattice, split, 2, 80).expect("toy cell converges");
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let points = bands_at_points(&basis, &sites, &scf.density, mesh, &lattice, split, 1).unwrap();
    assert_eq!(points.len(), 8);
    for point in &points {
        let s = bloch_overlap(&basis, &lattice, point.wavevector, 1);
        for a in 0..2 {
            for b in 0..2 {
                let (mut re, mut im) = (0.0, 0.0);
                for mu in 0..2 {
                    for nu in 0..2 {
                        let (car, cai) = point.coefficients[a][mu];
                        let (sr, si) = s[mu][nu];
                        let (cbr, cbi) = point.coefficients[b][nu];
                        // conj(C_aμ) · S_μν · C_bν
                        let tr = sr * cbr - si * cbi;
                        let ti = sr * cbi + si * cbr;
                        re += car * tr + cai * ti;
                        im += car * ti - cai * tr;
                    }
                }
                let want = if a == b { 1.0 } else { 0.0 };
                assert!(
                    fabs(re - want) < 1e-8 && fabs(im) < 1e-8,
                    "S-orthonormality at k={:?}: ({a},{b}) = ({re}, {im})",
                    point.wavevector
                );
            }
        }
        for axis in 0..3 {
            for mu in 0..2 {
                for nu in 0..2 {
                    let (pr, pi) = point.momenta[axis][mu][nu];
                    let (qr, qi) = point.momenta[axis][nu][mu];
                    assert!(
                        fabs(pr - qr) < 1e-10 && fabs(pi + qi) < 1e-10,
                        "momenta axis {axis} not Hermitian at ({mu},{nu}): ({pr},{pi}) vs ({qr},{qi})"
                    );
                }
            }
        }
        assert!(
            point.energies[0] <= point.energies[1],
            "band energies must ascend"
        );
    }
}

/// **ε₂ is a spectrum**: non-negative everywhere, zero at ω = 0 by the limit, and bounded by the
/// f-sum rule the full in-basis transition set saturates from above — a truncated basis can only
/// undershoot `∫ωε₂ = (π/2)ω_p²`, never exceed it.
#[test]
fn eps2_is_a_nonnegative_spectrum_under_the_sum_rule() {
    let side = 4.0;
    let lattice = Lattice::cubic(side);
    let split = split();
    let basis = basis();
    let sites = two_sites();
    let scf = periodic_scf(&basis, &sites, &lattice, split, 2, 80).expect("toy cell converges");
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let points = bands_at_points(&basis, &sites, &scf.density, mesh, &lattice, split, 1).unwrap();
    // The grid follows the toy bands' own gaps (plus margin for the Gaussian tails): a fixed
    // window that happened to miss every transition would pass vacuously.
    let widest = points
        .iter()
        .map(|p| p.energies[p.energies.len() - 1] - p.energies[0])
        .fold(0.0f64, fmax);
    let mut omegas = vec![0.0];
    let mut w = 0.05;
    while w <= widest + 0.3001 {
        omegas.push(w);
        w += 0.025;
    }
    let eps2 = dielectric_e2(&points, 1, side * side * side, &omegas, 0.03);
    assert_eq!(eps2[0], 0.0, "ε₂(0) is zero by the limit");
    for (i, value) in eps2.iter().enumerate() {
        assert!(*value >= 0.0, "ε₂ negative at ω={}: {value}", omegas[i]);
    }
    // ∫ωε₂dω by trapezoid against (π/2)·(4πN_e/V), N_e = 2 for the toy cell.
    let mut integral = 0.0;
    for i in 1..omegas.len() {
        integral +=
            0.5 * (omegas[i] - omegas[i - 1]) * (omegas[i] * eps2[i] + omegas[i - 1] * eps2[i - 1]);
    }
    let omega_p2 = 4.0 * PI * 2.0 / (side * side * side);
    let bound = 0.5 * PI * omega_p2;
    assert!(
        integral > 0.0,
        "an empty spectrum: the transitions vanished"
    );
    assert!(
        integral <= bound * 1.0001,
        "f-sum violated: ∫ωε₂ = {integral} over the bound {bound}"
    );
}

/// **KK against a narrow line.** For ε₂ a Gaussian peak of area `A` at `ω₀`, far from its own
/// width, Kramers–Kronig must return `ε₁(ω) ≈ 1 + (2/π)·Aω₀/(ω₀² − ω²)` — at `ω = 0` the direct
/// integral `1 + (2/π)A/ω₀`. The grid resolution sets the tolerance.
#[test]
fn kk_recovers_the_narrow_line_limits() {
    let mut omegas = Vec::new();
    let mut w = 0.0;
    while w <= 4.0001 {
        omegas.push(w);
        w += 0.005;
    }
    let peak = 1.0;
    let width = 0.02;
    let area = 0.7;
    let eps2: Vec<f64> = omegas
        .iter()
        .map(|x| {
            let z = (x - peak) / width;
            area / (width * sqrt(2.0 * PI)) * exp(-0.5 * z * z)
        })
        .collect();
    let targets = [0.0, 0.25, 0.5];
    let eps1 = kk_eps1(&omegas, &eps2, &targets);
    for (omega, value) in targets.iter().zip(eps1.iter()) {
        let expect = 1.0 + 2.0 / PI * area * peak / (peak * peak - omega * omega);
        let tolerance = 0.03 * (expect - 1.0) + 0.01;
        assert!(
            fabs(value - expect) < tolerance,
            "KK at ω={omega}: {value} against the narrow-line {expect}"
        );
    }
}

/// **Off Γ, the hoisted direct term is the per-point one.** `bands_at_points` contracts `J` once and
/// shares it across points (as `mesh_bands` does); the energies at a `k ≠ 0` point must still be the
/// spectrum of `fock_at_transfer`'s per-point assembly plus `Δh`, under `S(k)` — the hoist changes
/// the cost, never the matrix.
#[test]
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
fn band_points_off_gamma_match_the_per_point_assembly() {
    let lattice = Lattice::cubic(4.0);
    let split = split();
    let basis = basis();
    let sites = two_sites();
    let scf = periodic_scf(&basis, &sites, &lattice, split, 2, 80).expect("toy cell converges");
    let mesh = MonkhorstPack::new(2, &lattice).unwrap();
    let points = bands_at_points(&basis, &sites, &scf.density, mesh, &lattice, split, 1).unwrap();
    let point = points
        .iter()
        .find(|p| p.wavevector != [0.0; 3])
        .expect("an off-Γ point");
    let (one, _, _) = home_one_electron(&basis, &sites, &lattice, split);
    let (re, im) = fock_at_transfer(
        &basis,
        &scf.density,
        &one,
        &lattice,
        split,
        point.wavevector,
    )
    .unwrap();
    let delta = bloch_delta_h(&basis, &sites, &lattice, point.wavevector, 1);
    let mut fock: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..2 {
        for j in 0..2 {
            fock[i][j] = (re[i][j] + delta[i][j].0, im[i][j] + delta[i][j].1);
        }
    }
    let overlap = bloch_overlap(&basis, &lattice, point.wavevector, 1);
    let (expected, _) = bloch_eigen(&fock, &overlap, 2);
    assert_eq!(point.energies.len(), expected.len());
    for (level, (got, want)) in point.energies.iter().zip(expected.iter()).enumerate() {
        let residue = fabs(got - want);
        assert!(
            residue < 1e-10,
            "level {level}: {got} against the per-point assembly {want}, residue {residue:e}"
        );
    }
}
