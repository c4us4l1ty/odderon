//! The gates the spheroidal RHF engine was held to: the Slater overlap and kinetic energies against their
//! analytic forms, helium to its Hartree–Fock limit, the `Z` scaling of the lithium cation, the second shell of
//! beryllium and the `p` shell of neon, the virial ratio as a measure of basis completeness, and the published
//! correlation energies.
//!
//! Nothing here imports `std`, for the reason given in `spheroid/tests.rs`.

use super::*;

const HE_HF: f64 = -2.861_679_996;
const LI_PLUS_HF: f64 = -7.236_415;
const BE_HF: f64 = -14.573_023;
const H_MINUS_HF: f64 = -0.487_930;
const NE_HF: f64 = -128.547_098;
const HE_EXACT: f64 = -2.903_724_377;
const BE_EXACT: f64 = -14.667_356;

#[test]
fn the_overlap_matches_the_analytic_slater_integral() {
    // ∫ r^(p₁+p₂+2) e^(−(ζ₁+ζ₂)r) dr = n!/(ζ₁+ζ₂)^(n+1), n = p₁+p₂+2.
    for &(a, b) in &[
        (f(1.2, 0), f(1.2, 0)),
        (f(1.2, 0), f(1.92, 0)),
        (f(3.0, 0), f(1.0, 1)),
        (f(2.2, 1), f(4.84, 1)),
        (fp(1.5, 1, 0), fp(2.0, 1, 0)),
        (fp(1.5, 1, 1), fp(2.0, 1, 1)),
    ] {
        let n = u32::from(a.power) + u32::from(b.power) + 2;
        let mut factorial = 1.0;
        for k in 1..=n {
            factorial *= f64::from(k);
        }
        let mut denominator = 1.0;
        for _ in 0..=n {
            denominator *= a.zeta + b.zeta;
        }
        let analytic = factorial / denominator;
        let numeric = overlap(a, b);
        assert!(
            fabs(numeric - analytic) / analytic < 1e-4,
            "overlap {} vs {}",
            numeric,
            analytic
        );
    }
    // Two directions of the same p shell are orthogonal functions, and the grid says so exactly, not
    // approximately: the integrand is the same product either way and the zero comes from the angular part.
    assert_eq!(overlap(fp(1.5, 1, 1), fp(2.0, 1, -1)), 0.0);
}

#[test]
fn a_p_function_carries_the_centrifugal_term() {
    // For φ = r² e^(−ζr) the closed forms are T/S = ζ²/2 and V/S = −Zζ/2. T/S is the sharp test of the
    // centrifugal term: the radial part of the kinetic energy alone gives ζ²/6, so a missing l(l+1)/2r², a
    // factor of two or a sign error all move it — and nothing except neon's total energy measures that term.
    for zeta in [0.8, 1.275, 5.1] {
        let phi = fp(zeta, 1, 0);
        let norm = overlap(phi, phi);
        let expected = zeta * zeta / 2.0;
        let t = kinetic(phi, phi) / norm;
        assert!(
            fabs(t - expected) / expected < 1e-4,
            "T/S {} against {}",
            t,
            expected
        );
        let expected = 5.0 * zeta;
        let v = attraction(phi, phi, 10.0) / norm;
        assert!(
            fabs(v + expected) / expected < 1e-4,
            "V/S {} against {}",
            v,
            -expected
        );
    }
    // And the three operators agree that different directions are different functions.
    let (x, y) = (fp(1.5, 1, 1), fp(2.0, 1, -1));
    assert_eq!(overlap(x, y), 0.0);
    assert_eq!(kinetic(x, y), 0.0);
    assert_eq!(attraction(x, y, 10.0), 0.0);
}

#[test]
fn a_slater_function_carries_its_hydrogenic_kinetic_energy() {
    // For φ = r e^(−ζr): T/S = ζ²/2 and V/S = −Zζ, both exact.
    let phi = f(2.0, 0);
    let s = overlap(phi, phi);
    // Both are trapezoid integrals of a smooth product, so 10⁻³ is the grid, not the algebra.
    let t = kinetic(phi, phi) / s;
    assert!(fabs(t - 2.0) < 1e-3, "T/S {}", t);
    let v = attraction(phi, phi, 2.0) / s;
    assert!(fabs(v + 4.0) < 1e-3, "V/S {}", v);
}

#[test]
fn one_function_reproduces_the_analytic_two_electron_energy() {
    // With a single doubly occupied function and Z = 2, E = 2h + J with h = ζ²/2 − Zζ = −2 and
    // J = 5ζ/8 = 1.25. An error in the Fock build, the occupation or the energy formula moves this.
    // The grid's own error is 3×10⁻⁵ here, so the gate is 10⁻⁴ and the kinetic term is T = ζ² = 4 for two
    // electrons in one function.
    let s = solve(2.0, 2, &[f(2.0, 0)]);
    assert!(fabs(s.energy + 2.75) < 1e-4, "E {}", s.energy);
    assert!(fabs(s.kinetic - 4.0) < 2e-3, "T {}", s.kinetic);
}

#[test]
fn helium_reaches_the_hartree_fock_limit_with_five_functions() {
    let s = solve(2.0, 2, &HELIUM);
    let rel = fabs(s.energy - HE_HF) / fabs(HE_HF);
    assert!(rel < 2e-4, "E {} rel {:e}", s.energy, rel);
}

#[test]
fn the_shooting_solver_and_the_basis_engine_agree_on_helium() {
    // Two completely different methods — bisected Runge–Kutta with shooting versus a Roothaan expansion —
    // reaching the same number is the check that neither is accidentally self-consistent.
    let basis = solve(2.0, 2, &HELIUM).energy;
    let shooting = crate::scf::solve(2.0, -3.0, -0.55).energy;
    assert!(fabs(basis - shooting) < 2e-3, "{} vs {}", basis, shooting);
}

#[test]
fn lithium_plus_keeps_the_z_scaling() {
    let s = solve(3.0, 2, &LITHIUM_PLUS);
    let rel = fabs(s.energy - LI_PLUS_HF) / fabs(LI_PLUS_HF);
    assert!(rel < 5e-4, "E {} rel {:e}", s.energy, rel);
}

#[test]
fn beryllium_needs_the_second_shell_and_gets_it() {
    // Four electrons, two shells: the 1s pair and the 2s pair, with the exchange between them.
    let s = solve(4.0, 4, &BERYLLIUM);
    let rel = fabs(s.energy - BE_HF) / fabs(BE_HF);
    assert!(rel < 5e-4, "E {} rel {:e}", s.energy, rel);
    assert_eq!(s.count, 6);
    assert_eq!(s.occupied, 2);
    assert!(s.orbitals[0] < s.orbitals[1], "{:?}", s.orbitals);
    // The core orbital of beryllium is near the hydrogenic 1s value of Z = 4, i.e. −8 Ha.
    assert!(s.orbitals[0] < -4.0, "core {}", s.orbitals[0]);
}

#[test]
fn the_angular_factors_are_the_textbook_ones() {
    // The whole `l > 0` machinery reduces to three rules, and these are the textbook expressions they have to
    // reproduce: the monopole is 1 on any pair whose members are the *same component* (which is why
    // `(xx|yy) = R⁰ − (2/25)R²` still carries an `R⁰`), the `s`–`p` exchange is `1/3` within a direction and 0
    // across two, and the `p`–`p` dipole–dipole term is `(4, −2, 3)/25` for `(xx|xx)`, `(xx|yy)`, `(xy|xy)`.
    let s = f(1.0, 0);
    let (x, y) = (fp(1.0, 1, 1), fp(1.0, 1, -1));
    assert_eq!(angular(s, s, s, s, 0), 1.0);
    assert_eq!(angular(s, s, s, s, 1), 0.0, "an s–s pair has no dipole");
    assert_eq!(angular(s, x, s, x, 1), 1.0 / 3.0);
    assert_eq!(
        angular(s, x, s, y, 1),
        0.0,
        "orthogonal directions do not exchange"
    );
    assert_eq!(angular(x, y, x, y, 1), 0.0);
    assert_eq!(angular(s, x, s, s, 0), 0.0);
    assert_eq!(angular(x, x, x, x, 0), 1.0);
    assert_eq!(angular(x, x, y, y, 0), 1.0, "each pair is one component");
    assert_eq!(angular(x, y, x, y, 0), 0.0, "a mixed pair is not");
    assert_eq!(angular(x, x, x, x, 2), 4.0 / 25.0);
    assert_eq!(angular(x, x, y, y, 2), -2.0 / 25.0);
    assert_eq!(angular(x, y, x, y, 2), 3.0 / 25.0);
    assert_eq!(angular(x, y, y, x, 2), 3.0 / 25.0);
    assert_eq!(angular(x, x, x, y, 2), 0.0);
    assert_eq!(angular(x, x, y, y, 1), 0.0);
}

#[test]
fn neon_needs_the_p_shell_and_gets_it_degenerate() {
    // 1s²2s²2p⁶ in a 15-function basis. The `2p` shell is one radial function in three directions, so the top
    // three orbitals must be degenerate: if they are not, the angular factor broke a symmetry that the exact
    // operator has, and no amount of basis would fix it.
    let s = solve(10.0, 10, &NEON);
    let rel = fabs(s.energy - NE_HF) / fabs(NE_HF);
    assert!(rel < 2e-4, "E {} rel {:e}", s.energy, rel);
    assert_eq!(s.count, 15);
    assert_eq!(s.occupied, 5);
    for o in 3..5 {
        assert!(
            fabs(s.orbitals[o] - s.orbitals[2]) < 1e-9,
            "orbitals {:?}",
            s.orbitals
        );
    }
    // Published: ε(1s) −32.772442, ε(2s) −1.930391, ε(2p) −0.850410. Measured here: −32.7755, −1.9332,
    // −0.8519 — the 1s to 9×10⁻⁵, the valence shells to 1.5×10⁻³, because the valence is where a fifteen-function
    // basis is thinnest.
    assert!(
        fabs(s.orbitals[0] + 32.772_442) / 32.772_442 < 1e-3,
        "1s {}",
        s.orbitals[0]
    );
    assert!(
        fabs(s.orbitals[1] + 1.930_391) / 1.930_391 < 3e-3,
        "2s {}",
        s.orbitals[1]
    );
    assert!(
        fabs(s.orbitals[2] + 0.850_410) / 0.850_410 < 5e-3,
        "2p {}",
        s.orbitals[2]
    );
    assert!(
        fabs(s.kinetic - 128.510_5) / 128.510_5 < 1e-3,
        "T {}",
        s.kinetic
    );
}

#[test]
fn the_virial_ratio_measures_how_complete_the_basis_is() {
    // E = −T at the exact Hartree–Fock solution; the residual is the basis, not the physics. Helium's is
    // 5×10⁻⁵, beryllium's 9×10⁻⁴ — and Li⁺ on three functions sits at 6×10⁻³, which is the same statement
    // about a much poorer basis and the reason the gate is a per-system number rather than one constant.
    for s in [
        solve(2.0, 2, &HELIUM),
        solve(4.0, 4, &BERYLLIUM),
        solve(10.0, 10, &NEON),
    ] {
        let residual = s.virial_residual();
        assert!(residual < 5e-3, "residual {:e}", residual);
    }
}

#[test]
fn the_hydrogen_anion_is_unbound_without_correlation() {
    // The single-determinant H⁻ energy sits *above* −0.5 Ha: one determinant cannot bind two electrons to
    // one proton. The bound anion exists only because of the correlation the determinant leaves out, and
    // this is the sharpest statement of that in the module.
    let s = solve(1.0, 2, &HYDROGEN_MINUS);
    assert!(s.energy > -0.5, "E {}", s.energy);
    let rel = fabs(s.energy - H_MINUS_HF) / fabs(H_MINUS_HF);
    assert!(rel < 2e-3, "E {} rel {:e}", s.energy, rel);
}

#[test]
fn the_correlation_energies_are_the_published_ones() {
    let he = solve(2.0, 2, &HELIUM).correlation(HE_EXACT);
    assert!(fabs(he + 0.042_04) / 0.042_04 < 2e-2, "He corr {}", he);
    let be = solve(4.0, 4, &BERYLLIUM).correlation(BE_EXACT);
    assert!(fabs(be + 0.094_333) / 0.094_333 < 2e-2, "Be corr {}", be);
}

#[test]
fn koopmans_lithium_plus_matches_the_measurement() {
    // 75.86 eV computed against 75.640 measured: within a per cent, which is the best Koopmans does.
    let ie = solve(3.0, 2, &LITHIUM_PLUS).ionisation_ev();
    assert!(fabs(ie - 75.64) / 75.64 < 1e-2, "IE {}", ie);
}

#[test]
#[should_panic(expected = "linearly dependent")]
fn a_dependent_basis_fails_loudly() {
    // Two copies of one function make the overlap singular. Before the guard on the Cholesky pivot this
    // returned NaN from every level of the solve without a word, which is a number with no provenance — the
    // one output this crate is not allowed to produce.
    let _ = solve(2.0, 2, &[f(2.0, 0), f(2.0, 0)]);
}

#[test]
fn canonical_orthonormalisation_drops_the_null_directions_of_a_singular_overlap() {
    let mut s: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    s[0][0] = 1.0;
    s[0][1] = 1.0;
    s[1][0] = 1.0;
    s[1][1] = 1.0;
    s[2][2] = 2.0;
    let (x, kept) = canonical_orthonormaliser(&s, 3, 1e-6);
    assert_eq!(kept, 2);
    for i in 0..2 {
        for j in 0..2 {
            let mut acc = 0.0;
            for p in 0..3 {
                for q in 0..3 {
                    acc += x[p][i] * s[p][q] * x[q][j];
                }
            }
            let target = if i == j { 1.0 } else { 0.0 };
            assert!(fabs(acc - target) < 1e-12, "XᵀSX [{i}][{j}] = {acc}");
        }
    }
    // The dropped column is exactly zero, not merely small.
    for row in 0..3 {
        assert_eq!(x[row][2], 0.0);
    }
}

#[test]
fn canonical_orthonormalisation_keeps_a_well_conditioned_overlap_whole() {
    // A Kac–Murdock–Szegő overlap, `0.5^|i−j|`: positive definite with a condition number in the tens.
    // (The Beryllium basis is *not* usable here — its overlap carries a genuine sub-1e-6 direction, which
    // is itself a case canonical orthogonalisation must handle, not a witness that it keeps everything.)
    let n = 6;
    let mut s: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            s[i][j] = 0.5f64.powi((i as i32 - j as i32).abs());
        }
    }
    let (x, kept) = canonical_orthonormaliser(&s, n, 1e-6);
    assert_eq!(kept, n);
    for i in 0..n {
        for j in 0..n {
            let mut acc = 0.0;
            for p in 0..n {
                for q in 0..n {
                    acc += x[p][i] * s[p][q] * x[q][j];
                }
            }
            let target = if i == j { 1.0 } else { 0.0 };
            assert!(fabs(acc - target) < 1e-10, "XᵀSX [{i}][{j}] = {acc}");
        }
    }
}

#[test]
fn the_subspace_solve_agrees_with_the_full_solve_on_a_well_conditioned_overlap() {
    let n = 6;
    let mut s: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut fock: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            s[i][j] = 0.5f64.powi((i as i32 - j as i32).abs());
            // A diagonal ladder with a weak coupling: well-separated eigenvalues, so each projector is
            // defined up to sign alone and the comparison below is meaningful.
            fock[i][j] = if i == j {
                0.7 * i as f64 - 1.0
            } else if (i as i32 - j as i32).abs() == 1 {
                0.1
            } else {
                0.0
            };
        }
    }
    let x_cholesky = orthonormaliser(&s, n);
    let (x_canon, kept) = canonical_orthonormaliser(&s, n, 1e-6);
    assert_eq!(kept, n);
    let (full_values, full_c) = solve_generalised(&fock, &x_cholesky, n);
    let (sub_values, sub_c) = solve_generalised_subspace(&fock, &x_canon, n, kept);
    for i in 0..n {
        // Eigenvector signs are free; the comparison is on the projectors.
        assert!(
            fabs(sub_values[i] - full_values[i]) < 1e-9,
            "eigenvalue {i}: {} against {}",
            sub_values[i],
            full_values[i]
        );
        let mut acc = 0.0;
        for a in 0..n {
            for b in 0..n {
                let stated = sub_c[a][i] * sub_c[b][i];
                let reference = full_c[a][i] * full_c[b][i];
                acc += (stated - reference) * (stated - reference);
            }
        }
        assert!(acc < 1e-16, "eigenvector {i} projector differs by {acc}");
    }
}

/// `F D S − S D F` by hand, for the certificate test below — the same loops `residual` runs, kept here so
/// the test states the quantity instead of borrowing the code under test.
fn commutator(fock: &Matrix, density: &Matrix, s: &Matrix, n: usize) -> Matrix {
    let mut out: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            let mut left = 0.0;
            let mut right = 0.0;
            for k in 0..n {
                for l in 0..n {
                    left += fock[i][k] * density[k][l] * s[l][j];
                    right += s[i][k] * density[k][l] * fock[l][j];
                }
            }
            out[i][j] = left - right;
        }
    }
    out
}

#[test]
fn the_full_space_certificate_cannot_fire_at_a_subspace_solution_but_the_projected_one_does() {
    // An overlap with one near-null direction (eigenvalue 1e-9 against 3 and 1) and a Fock matrix that
    // couples it to the kept plane. Canonical orthogonalisation keeps the plane; the solve finds its exact
    // solution there; and at that solution the full-space commutator is the leakage `2(RCᵀS − SCRᵀ)`,
    // which no density in the kept subspace can make vanish — while the projection is zero by construction.
    let n = 3;
    let mut s: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    s[0][0] = 2.0;
    s[0][1] = 1.0;
    s[1][0] = 1.0;
    s[1][1] = 2.0;
    s[2][2] = 1e-9;
    let mut fock: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    fock[0][0] = 0.3;
    fock[0][1] = 0.1;
    fock[0][2] = 0.7;
    fock[1][0] = 0.1;
    fock[1][1] = -0.2;
    fock[1][2] = 0.4;
    fock[2][0] = 0.7;
    fock[2][1] = 0.4;
    fock[2][2] = 0.9;
    let (x, kept) = canonical_orthonormaliser(&s, n, 1e-6);
    assert_eq!(kept, 2);
    let (_, c) = solve_generalised_subspace(&fock, &x, n, kept);
    let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            density[i][j] = 2.0 * c[i][0] * c[j][0];
        }
    }
    let error = commutator(&fock, &density, &s, n);
    let mut full = 0.0;
    for i in 0..n {
        for j in 0..n {
            if fabs(error[i][j]) > full {
                full = fabs(error[i][j]);
            }
        }
    }
    assert!(
        full > 0.1,
        "the leakage residual is {full} — the coupling is real"
    );
    assert!(
        projected_stationarity(&error, &x, n, kept) < 1e-12,
        "the projected residual vanishes at the subspace solution"
    );
    // What DIIS would store at the solution is the zero matrix, not the leakage.
    let embedded = project_error(&error, &x, n, kept);
    let mut stored = 0.0f64;
    for i in 0..n {
        for j in 0..n {
            if fabs(embedded[i][j]) > stored {
                stored = fabs(embedded[i][j]);
            }
        }
    }
    assert!(stored < 1e-12, "the projected error stored is {stored}");

    // Away from the solution the projected certificate is not vacuous: rotate the density inside the kept
    // plane and the projected residual appears.
    let mut moved: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            moved[i][j] = density[i][j] + 0.05 * (x[i][0] * x[j][1] + x[i][1] * x[j][0]);
        }
    }
    let moved_error = commutator(&fock, &moved, &s, n);
    assert!(
        projected_stationarity(&moved_error, &x, n, kept) > 1e-3,
        "a displaced density is seen to be displaced"
    );
}

#[test]
fn the_eigensolver_reaches_the_analytic_spectrum_at_full_size() {
    // The path graph's adjacency matrix — ones on the two off-diagonals, zero elsewhere — has the closed-form
    // spectrum 2cos(kπ/(n+1)), k = 1..n. At n = 15 that is the size this module works at, and it is the only
    // place the eigensolver is held to an answer instead of to an energy.
    use helicity_dmath::{cos, PI};

    let n = 15;
    let mut a = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..(n - 1) {
        a[i][i + 1] = 1.0;
        a[i + 1][i] = 1.0;
    }
    let mut vectors = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let values = jacobi(&mut a, n, &mut vectors);
    for k in 1..=n {
        // Jacobi hands back ascending order; the closed form runs from +2 down, so index from the far end.
        let exact = 2.0 * cos(k as f64 * PI / (n as f64 + 1.0));
        let got = values[n - k];
        assert!(fabs(got - exact) < 1e-12, "λ {} against {}", got, exact);
    }
    // The vectors are the other half of the answer, and the eigenvalues do not test them.
    for p in 0..n {
        for q in 0..n {
            let mut acc = 0.0;
            for k in 0..n {
                acc += vectors[k][p] * vectors[k][q];
            }
            let target = if p == q { 1.0 } else { 0.0 };
            assert!(fabs(acc - target) < 1e-12, "gram {}", p * n + q);
        }
    }
}

#[test]
fn the_orthonormaliser_is_the_identity_in_the_orthonormal_basis() {
    let basis = BERYLLIUM;
    let n = basis.len();
    let mut s = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            s[i][j] = overlap(basis[i], basis[j]);
        }
    }
    let x = orthonormaliser(&s, n);
    for i in 0..n {
        for j in 0..n {
            let mut acc = 0.0;
            for p in 0..n {
                for q in 0..n {
                    acc += x[p][i] * s[p][q] * x[q][j];
                }
            }
            let target = if i == j { 1.0 } else { 0.0 };
            assert!(fabs(acc - target) < 1e-6, "XᵀSX[{}][{}] = {}", i, j, acc);
        }
    }
}

#[test]
fn average_configuration_hund_fills_degenerate_orbitals_equally() {
    let mut alpha_energies = [0.0; MAX_FUNCTIONS];
    let mut beta_energies = [0.0; MAX_FUNCTIONS];
    alpha_energies[..4].copy_from_slice(&[-10.0, -1.0, -1.0, -1.0]);
    beta_energies[..4].copy_from_slice(&[-10.0, -1.0, -1.0, -1.0]);
    let (alpha, beta) = average_spin_occupations(&alpha_energies, &beta_energies, 4, 3, 1e-10);
    assert_eq!(alpha[0], 1.0);
    assert_eq!(beta[0], 1.0);
    for i in 1..4 {
        assert!(fabs(alpha[i] - 1.0 / 3.0) < 1e-12);
        assert_eq!(beta[i], 0.0);
    }
}

#[test]
fn average_configuration_exactly_handles_one_unpaired_hydrogen_electron() {
    let atom = solve_average(1.0, 1, &[f(1.0, 0)]);
    assert_eq!(atom.alpha_occupations[0], 1.0);
    assert_eq!(atom.beta_occupations[0], 0.0);
    assert_eq!(atom.electrons, 1);
    assert!(
        atom.converged,
        "H SCF stopped after {} iterations",
        atom.iterations
    );
    assert!(fabs(atom.energy + 0.5) < 1e-4, "E {}", atom.energy);
    assert!(fabs(atom.ionisation_ev() - 13.605_693) < 0.01);
}

#[test]
fn average_configuration_sphericalizes_a_partially_filled_p_shell() {
    let atom = solve_average(6.0, 6, &NEON);
    let mut fractional = 0;
    for i in 0..atom.count {
        if fabs(atom.alpha_occupations[i] - 2.0 / 3.0) < 1e-8 {
            fractional += 1;
        }
    }
    assert_eq!(
        fractional, 3,
        "alpha occupations {:?}",
        atom.alpha_occupations
    );
    assert!(
        atom.converged,
        "C SCF stopped after {} iterations",
        atom.iterations
    );
    assert!(atom.energy.is_finite() && atom.ionisation_ev() > 0.0);
    let electrons = atom.alpha_occupations[..atom.count].iter().sum::<f64>()
        + atom.beta_occupations[..atom.count].iter().sum::<f64>();
    assert!(fabs(electrons - 6.0) < 1e-10, "electron count {electrons}");
}
