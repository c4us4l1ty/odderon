//! The gates the spheroidal basis was held to: the axial function's identities, `Q_l^m` against its integral
//! representation, the one- and two-centre Coulomb elements against their closed forms, and the `m`-summed ERI
//! against the channel sum it must equal.
//!
//! Nothing here imports `std`: the crate is `no_std` and the kernel policy cannot tell a separate test file from
//! kernel code, so this file imports none.

use super::*;

/// One-centre integrals have closed forms that do not care where the other nucleus is, and they bracket every
/// part of the axial machinery: the overlap sees `(z − z_C)²`, the attraction sees it once against `1/r`, and the
/// kinetic sees it through both gradient parts. `T_pp/S_pp` is `ζ²/2` — the same value as for 1s, because the
/// three gradient terms of a `2p_σ` cancel against each other exactly. That identity is the one a missing `ẑ`
/// term or a mispaired `(z − z_C)/r` shows up in.
#[test]
fn the_axial_function_identities_hold() {
    let zeta = 1.3;
    let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
    let s = Slater::new(0, zeta);
    let p = Slater::axial(0, zeta, 1);

    let s_ss = spheroid.overlap(s, s);
    let s_pp = spheroid.overlap(p, p);
    let s_sp = spheroid.overlap(s, p);
    let exact_ss = PI / (zeta * zeta * zeta);
    let exact_pp = PI / (zeta * zeta * zeta * zeta * zeta);
    assert!(
        fabs(s_ss - exact_ss) / exact_ss < 1e-9,
        "S_ss {} vs {}",
        s_ss,
        exact_ss
    );
    assert!(
        fabs(s_pp - exact_pp) / exact_pp < 1e-9,
        "S_pp {} vs {}",
        s_pp,
        exact_pp
    );
    // s and p on one centre are orthogonal by parity about that centre, and no quadrature has to know it
    assert!(fabs(s_sp) < 1e-9, "S_sp {}", s_sp);

    let half_zeta_squared = 0.5 * zeta * zeta;
    let t_ss_ratio = spheroid.kinetic(s, s) / s_ss;
    let t_pp_ratio = spheroid.kinetic(p, p) / s_pp;
    assert!(
        fabs(t_ss_ratio - half_zeta_squared) < 1e-9,
        "T_ss/S_ss {} vs ζ²/2 {}",
        t_ss_ratio,
        half_zeta_squared
    );
    assert!(
        fabs(t_pp_ratio - half_zeta_squared) < 1e-9,
        "T_pp/S_pp {} vs ζ²/2 {} — the three gradient terms must cancel",
        t_pp_ratio,
        half_zeta_squared
    );
    // the attraction of the function to its *own* nucleus: adding the second one is a different integral,
    // −ζ − ⟨χ|1/r_B|χ⟩, and comparing that sum with −ζ would look like a factor-of-two failure
    let v_ss = spheroid.attraction(s, s, 0);
    let v_pp = spheroid.attraction(p, p, 0);
    assert!(
        fabs(v_ss / s_ss + zeta) < 1e-9,
        "V_ss/S_ss {} vs −ζ {}",
        v_ss / s_ss,
        -zeta
    );
    // the axial function sits further from its nucleus on average, and pays exactly half
    assert!(
        fabs(v_pp / s_pp + 0.5 * zeta) < 1e-9,
        "V_pp/S_pp {} vs −ζ/2 {}",
        v_pp / s_pp,
        -0.5 * zeta
    );
}

/// The `m`-th component of `1/r₁₂`, against the φ-Fourier coefficient of the exact distance. This is the gate
/// for the whole `m ≠ 0` machinery at once: the λ-side continuation of `P_l^1`, the μ-side Condon–Shortley sign,
/// `Q_l^1` from the derivative identity, and whether the coefficient carries a `(−1)^m`. It does not.
#[test]
fn the_m_component_kernel_is_the_fourier_coefficient_of_the_distance() {
    let r = 1.4;
    // The series is truncated at L_MAX = 24, so the cases are chosen where that is converged: the terms go
    // like (λ_</λ_>)^l and (1.08/2.6)^24 is 1e−10. A pair like λ = 1.7 against 2.4 needs far more than twenty
    // four terms and looks like a kernel error when it is only truncation.
    let cases = [
        (1.02, 0.35, 2.4, -0.55),
        (1.10, 0.70, 3.0, 0.10),
        (1.08, 0.20, 2.6, -0.30),
    ];
    // The oracle is a midpoint rule, and its own error at m = 3 is 5e−13 — two orders inside the gate, so
    // the gate is measuring the kernel rather than the quadrature it is compared against.
    for &(lam1, mu1, lam2, mu2) in &cases {
        for m in [0usize, 1, 2, 3] {
            let series = neumann_m(lam1, mu1, lam2, mu2, r, m, 40);
            let exact = angle_average_m(lam1, mu1, lam2, mu2, r, m, 512);
            assert!(
                fabs(series - exact) < 1e-7 * fabs(exact) + 1e-13,
                "m = {} at ({}, {} | {}, {}): series {} vs fourier {}",
                m,
                lam1,
                mu1,
                lam2,
                mu2,
                series,
                exact
            );
        }
        // and the m = 0 branch is the kernel the s-only code already used, to the bit
        let both = neumann_m(lam1, mu1, lam2, mu2, r, 0, 40);
        let known = neumann(lam1, mu1, lam2, mu2, r, 40);
        assert!(fabs(both - known) < 1e-14, "{} vs {}", both, known);
    }
}

/// A π function `x exp(−ζr)` on one centre has closed forms for everything, because `⟨x² f(r)⟩ = ⅓⟨r² f(r)⟩`
/// and the radial moments are `∫ r^n e^{−αr} dr = n!/α^{n+1}` with `α = 2ζ`:
///
/// ```text
/// S = π/ζ⁵,        T/S = ζ²/2,        ⟨1/r_A⟩/S = −ζ/2
/// ```
///
/// Those three are the whole of the π one-electron machinery: `S` catches the transverse factor and the volume
/// element, `T/S` catches the gradient — including the sign of the `x̂·r̂` cross term, which flips the answer
/// from `ζ²/2` to `ζ² − ζ` if it is dropped — and `V/S` catches the attraction. The third closed form is also
/// the one that distinguishes a π function from a σ one: `⟨1/r⟩/S` is `−ζ` for 1s and `−ζ/2` for π.
#[test]
fn the_pi_one_electron_integrals_have_closed_forms() {
    let zeta = 1.19;
    let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
    let pi_x = Slater::pi(0, zeta, 1);
    let pi_y = Slater::pi(0, zeta, 2);

    let s = spheroid.overlap(pi_x, pi_x);
    let closed = PI / (zeta * zeta * zeta * zeta * zeta);
    assert!(fabs(s - closed) < 1e-10 * closed, "S = {} vs {}", s, closed);

    let t = spheroid.kinetic(pi_x, pi_x);
    assert!(
        fabs(t / s - 0.5 * zeta * zeta) < 1e-9,
        "T/S = {} vs {}",
        t / s,
        0.5 * zeta * zeta
    );

    let v = spheroid.attraction(pi_x, pi_x, 0);
    assert!(
        fabs(v / s + 0.5 * zeta) < 1e-9,
        "V/S = {} vs {}",
        v / s,
        -0.5 * zeta
    );

    // x and y are the same integral, and y's attraction to *its* nucleus is the same as x's
    assert!(
        fabs(s - spheroid.overlap(pi_y, pi_y)) < 1e-14,
        "x/y overlap differ"
    );
    assert!(
        fabs(t - spheroid.kinetic(pi_y, pi_y)) < 1e-14,
        "x/y kinetic differ"
    );
    assert!(
        fabs(v - spheroid.attraction(pi_y, pi_y, 0)) < 1e-14,
        "x/y attraction differ"
    );
}

/// The π block does not mix with the σ block, and it splits into `x` and `y` blocks that are identical. Both
/// statements are exact by symmetry, so they are tested as zeros rather than as small numbers: a stray `φ`
/// factor that survived an integral would show up here as a nonzero σ–π element.
#[test]
fn the_pi_block_is_orthogonal_to_sigma_and_twofold_degenerate() {
    let zeta = 1.19;
    let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
    let s_a = Slater::new(0, zeta);
    let p_a = Slater::axial(0, zeta, 1);
    let pi_xa = Slater::pi(0, zeta, 1);
    let pi_ya = Slater::pi(0, zeta, 2);
    let pi_xb = Slater::pi(1, zeta, 1);

    assert_eq!(spheroid.overlap(s_a, pi_xa), 0.0, "σ–π_x overlap");
    assert_eq!(spheroid.overlap(p_a, pi_xa), 0.0, "p_σ–π_x overlap");
    assert_eq!(spheroid.overlap(pi_xa, pi_ya), 0.0, "π_x–π_y overlap");
    assert_eq!(spheroid.kinetic(s_a, pi_xa), 0.0, "σ–π_x kinetic");
    assert_eq!(spheroid.attraction(s_a, pi_xa, 0), 0.0, "σ–π_x attraction");
    assert_eq!(
        spheroid.attraction(pi_xa, pi_ya, 1),
        0.0,
        "π_x–π_y attraction"
    );

    // The one-electron π Hamiltonian in {π_xA, π_xB}: the σ_g orbital is below both, and the two combinations
    // are the π_g (bonding, lower) and π_u (antibonding, higher) orbitals.
    let h_aa = spheroid.kinetic(pi_xa, pi_xa)
        + spheroid.attraction(pi_xa, pi_xa, 0)
        + spheroid.attraction(pi_xa, pi_xa, 1);
    let h_bb = spheroid.kinetic(pi_xb, pi_xb)
        + spheroid.attraction(pi_xb, pi_xb, 0)
        + spheroid.attraction(pi_xb, pi_xb, 1);
    let h_ab = spheroid.kinetic(pi_xa, pi_xb)
        + spheroid.attraction(pi_xa, pi_xb, 0)
        + spheroid.attraction(pi_xa, pi_xb, 1);
    let s_ab = spheroid.overlap(pi_xa, pi_xb);
    assert!(
        fabs(h_aa - h_bb) < 1e-12,
        "the two centres differ: {} vs {}",
        h_aa,
        h_bb
    );
    assert!(
        s_ab > 0.0 && h_ab < 0.0,
        "the π overlap and hopping must be bonding: {} {}",
        s_ab,
        h_ab
    );

    // The two combinations, divided through by `S_aa` first. The overlaps here are of *unnormalised* Slater
    // functions, so `S_ab` is 1.016 — greater than one — while the normalised overlap is 0.772. Using the
    // unnormalised `S_ab` in `(H_aa ∓ H_ab)/(1 ∓ S_ab)` gives a McDonald's-sign denominator and a π_u of
    // −3.7 Ha; that arithmetic error is the one this test first made.
    let s_aa = spheroid.overlap(pi_xa, pi_xa);
    let s_norm = s_ab / s_aa;
    let sym = (h_aa + h_ab) / (s_aa * (1.0 + s_norm));
    let asym = (h_aa - h_ab) / (s_aa * (1.0 - s_norm));
    assert!(
        s_norm < 1.0,
        "the π overlap must be a proper overlap: {}",
        s_norm
    );
    assert!(sym < asym, "π_g {} is not below π_u {}", sym, asym);
    // and the π_g must sit above the σ_g: a π orbital has no density on the axis to bind with
    let s_s = spheroid.overlap(s_a, s_a);
    let h_ss = spheroid.kinetic(s_a, s_a)
        + spheroid.attraction(s_a, s_a, 0)
        + spheroid.attraction(s_a, s_a, 1);
    assert!(sym > h_ss / s_s, "π_g {} below σ_g {}", sym, h_ss / s_s);
}

/// The m-summed kernel has to leave the σ numbers where they were. Its coefficient at `m = 0` is
/// `A_0(σσ)² = 4π²`, the constant the old code carried, so this is the gate that says the generalisation did not
/// move the ladder — these four numbers are what the H₂ energies of B3.5–B3.9 are built from.
#[test]
fn the_m_summed_eri_leaves_the_sigma_numbers_where_they_were() {
    let zeta = 1.19;
    let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
    let a = Slater::new(0, zeta);
    let b = Slater::new(1, zeta);
    let rows = [
        ("(aa|aa)", (a, a, a, a), 2.584_907_407_460_553),
        ("(aa|ab)", (a, a, a, b), 1.537_889_364_087),
        ("(aa|bb)", (a, a, b, b), 1.937_740_470_429),
        ("(ab|ab)", (a, b, a, b), 1.057_056_588_461),
    ];
    for (name, (i, j, k, l), anchor) in rows {
        let value = spheroid.eri(i, j, k, l);
        assert!(
            fabs(value - anchor) / anchor < 1e-9,
            "{} moved: {} vs {}",
            name,
            value,
            anchor
        );
    }
}

/// The one-centre π Coulomb integrals, against a route that shares nothing with this file.
///
/// Expand both densities about the common centre and use `1/r₁₂ = Σ_l r_<^l r_>^{−l−1} P_l(cos γ)`. A density
/// `x e^{−2ζr}` then interacts only through the angular projections of its factor onto `P_l(μ)` and
/// `P_l^m(μ)cos(mφ)`, and the whole angular content is three numbers: `l = 1` gives `16π²/9` for two
/// `x e^{−2ζr}` factors, and `l = 2` gives `64π²/225` for two `x²` densities and `−32π²/225` for `x²` against
/// `y²`. Those are hand derivations from the addition theorem in its `P_l` form, checked against a quadrature in
/// the prototype rather than here. The radial factors are 2-D quadratures split at `r₁ = r₂`, and the oracle
/// first reproduces the one-centre σ element from `π²·5/(8ζ⁵)` to 1e−10 — which is what makes it usable as the
/// other side of a comparison.
///
/// Each row exercises a different `m`, and there are only three: `m = 0` alone for `(π_x π_x|σσ)`, `m = 1`
/// alone for `(π_x σ|π_x σ)` — whose `A_0` is zero — and `(π_x π_x|π_x π_x)` for `m = 0` and `m = 2` together.
/// `(π_x π_y|π_x π_y)` is the only row that is nonzero through the *sine* half of the addition theorem alone.
///
/// The gate is 2e−5 rather than 1e−12 because the quadrature, not the formula, is the limit here: the σ element
/// on this geometry is already 8e−8 off, and the rest is the `m = 2` kernel's own resolution in λ.
#[test]
fn the_one_centre_pi_coulomb_integrals_are_the_channel_sum() {
    let zeta = 1.19;
    let spheroid = Spheroid::new(1.4, zeta, DEFAULT);
    let sigma = Slater::new(0, zeta);
    let pi_x = Slater::pi(0, zeta, 1);
    let pi_y = Slater::pi(0, zeta, 2);
    let rows = [
        ((pi_x, pi_x, pi_x, pi_x), 0.807_244_043_4),
        ((pi_x, pi_x, pi_y, pi_y), 0.720_235_703_4),
        ((pi_x, pi_y, pi_x, pi_y), 0.043_504_170_0),
        ((pi_x, pi_x, sigma, sigma), 1.277_759_365_9),
        ((sigma, sigma, pi_x, pi_x), 1.277_759_365_9),
        ((pi_x, sigma, pi_x, sigma), 0.212_959_894_3),
        // the same integral through the sine half: `σ·π_y` has no cosine content at all
        ((pi_y, sigma, pi_y, sigma), 0.212_959_894_3),
    ];
    for ((i, j, k, l), anchor) in rows {
        let value = spheroid.eri(i, j, k, l);
        assert!(
            fabs(value - anchor) / anchor < 2e-5,
            "one-centre π Coulomb: {} vs {}",
            value,
            anchor
        );
    }
    // Orthogonal by symmetry, and exactly so: every azimuthal coefficient of an `x·y` pair against an `x·x`
    // pair vanishes, in both halves of the table.
    assert_eq!(spheroid.eri(pi_x, pi_x, pi_x, pi_y), 0.0);
    assert_eq!(spheroid.eri(pi_x, sigma, pi_y, sigma), 0.0);
    // `y` is `x` after a quarter turn, which is a symmetry of the molecule and one of the integral too
    let cube = spheroid.eri(pi_x, pi_x, pi_x, pi_x);
    let turned = spheroid.eri(pi_y, pi_y, pi_y, pi_y);
    assert!(fabs(turned - cube) < 1e-12, "x vs y: {} {}", turned, cube);
    // A σ–π pair has no m = 0 content at all, so the whole of `(π_x σ|π_x σ)` is the m = 1 kernel: if the sum
    // over m were wired to m = 0 only, this would be exactly zero rather than a fifth of a hartree.
    assert_eq!(azimuthal_cos(pi_x.w, sigma.w, 0), 0.0);
    // The coefficient is `A_1² = π²`, so the kernel itself is a fortieth of the integral.
    assert!(fabs(spheroid.kernel(pi_x, sigma, pi_x, sigma, 1)) > 1e-3);
}

/// The symmetries the m-summed integral has to keep: the two functions of a pair enter only through their
/// product, the two electrons are interchangeable, and the molecule's quarter turn holds. `COARSE` because the
/// statements are identities of the arithmetic rather than approximations to a quadrature limit.
#[test]
fn the_m_summed_eri_respects_its_symmetries() {
    let zeta = 1.19;
    let spheroid = Spheroid::new(1.4, zeta, COARSE);
    let sigma_a = Slater::new(0, zeta);
    let sigma_b = Slater::new(1, zeta);
    let pi_xa = Slater::pi(0, zeta, 1);
    let pi_ya = Slater::pi(0, zeta, 2);
    let pi_xb = Slater::pi(1, zeta, 1);
    let pi_yb = Slater::pi(1, zeta, 2);

    // A π–σ pair has no m = 0 content, so this number is entirely the m = 1 term, on two centres
    let direct = spheroid.eri(pi_xa, sigma_a, pi_xb, sigma_b);
    assert!(fabs(direct) > 1e-3, "π σ vanished: {}", direct);
    let pair = spheroid.eri(sigma_a, pi_xa, pi_xb, sigma_b) - direct;
    assert!(fabs(pair) < 1e-12, "pair swap: {}", pair);
    let electrons = spheroid.eri(pi_xb, sigma_b, pi_xa, sigma_a) - direct;
    assert!(fabs(electrons) < 1e-12, "electron swap: {}", electrons);
    let turned = spheroid.eri(pi_ya, sigma_a, pi_yb, sigma_b) - direct;
    assert!(fabs(turned) < 1e-12, "x against y: {}", turned);
    // The mixed π pair is the sine half of the table on both sides, so it is the only element here that can
    // see that half at all — and it is not zero.
    let mixed = spheroid.eri(pi_xa, pi_ya, pi_xb, pi_yb);
    assert!(fabs(mixed) > 1e-6, "mixed pair: {}", mixed);
    let reflected = spheroid.eri(pi_ya, pi_xa, pi_yb, pi_xb) - mixed;
    assert!(fabs(reflected) < 1e-12, "π_x π_y: {}", reflected);
}

#[test]
fn the_gauss_rule_is_exact_to_its_degree() {
    let mut x = [0.0; N_MAX];
    let mut w = [0.0; N_MAX];
    for n in [8usize, 24, 64] {
        gauss_legendre(n, -1.0, 1.0, &mut x, &mut w);
        let sum: f64 = w.iter().take(n).sum();
        assert!(fabs(sum - 2.0) < 1e-14, "weights sum to {}", sum);
        // ∫ x^(2n-2) dx = 2/(2n-1)
        let mut moment = 0.0;
        for i in 0..n {
            let mut power = 1.0;
            for _ in 0..(2 * n - 2) {
                power *= x[i];
            }
            moment += w[i] * power;
        }
        let exact = 2.0 / (2.0 * n as f64 - 1.0);
        assert!(
            fabs(moment - exact) / exact < 1e-12,
            "top moment {} vs {}",
            moment,
            exact
        );
    }
}

#[test]
fn q_l_matches_its_integral_representation() {
    // Q_l(x) = ∫₀^∞ (x + √(x²−1) cosh t)^(−l−1) dt, which knows nothing about any recurrence.
    let x = 2.9;
    let mut q = [0.0; N_MAX];
    legendre_q(x, 30, &mut q);
    let a = sqrt(x * x - 1.0);
    let mut t = [0.0; N_MAX];
    let mut w = [0.0; N_MAX];
    // to t = 22: the integrand is e^(−22) there for l = 0, and beyond it `amplitude^(l+1)` overflows for l = 30
    gauss_legendre(48, 0.0, 22.0, &mut t, &mut w);
    for l in [0usize, 5, 20, 30] {
        let mut reference = 0.0;
        for i in 0..48 {
            let amplitude = x + a * helicity_dmath::cosh(t[i]);
            reference += w[i] / helicity_dmath::pow(amplitude, l as f64 + 1.0);
        }
        // 1e−7, not 1e−12: at high degree the reference is the less accurate side, being 48 nodes against an
        // integrand that is `amplitude^(−l−1)` and consequently very sharp. Miller's side is exact.
        assert!(
            fabs(q[l] - reference) / fabs(reference) < 1e-7,
            "Q_{} {} vs {}",
            l,
            q[l],
            reference
        );
    }
}

#[test]
fn the_kernel_is_the_angle_average() {
    // The m = 0 part of the addition theorem is the φ-average of 1/r₁₂, and nothing else is.
    let r = 1.4;
    // The series converges like (λ_</λ_>)^l, so the pairs are chosen with that ratio well below one:
    // at equal λ it converges only conditionally, which is why a point on the diagonal is *not* a test.
    for &(l1, m1, l2, m2) in &[
        (1.05, 0.2, 4.0, 0.7),
        (1.1, -0.3, 4.5, 0.5),
        (2.0, 0.4, 7.0, -0.6),
    ] {
        let series = neumann(l1, m1, l2, m2, r, L_MAX);
        let average = angle_average(l1, m1, l2, m2, r, 4000);
        assert!(
            fabs(series - average) / average < 1e-9,
            "series {} vs average {} at ({}, {}, {}, {})",
            series,
            average,
            l1,
            m1,
            l2,
            m2
        );
    }
}

#[test]
fn the_overlap_is_the_analytic_two_centre_integral() {
    // ⟨exp(−ζr_A)|exp(−ζr_B)⟩ = (π/ζ³) e^(−ζR)(1 + ζR + (ζR)²/3), equal exponents and unnormalised:
    // the normalisation π/ζ³ is the one-centre overlap ⟨χ|χ⟩, which the next test pins separately.
    for &(r, z) in &[(1.4, 1.0), (1.4, 1.2), (2.0, 0.8), (3.2, 1.2)] {
        let spheroid = Spheroid::new(r, z, DEFAULT);
        let a = Slater::new(0, z);
        let b = Slater::new(1, z);
        let numeric = spheroid.overlap(a, b);
        let exact =
            PI * exp(-z * r) * (1.0 + z * r + z * z * r * r / 3.0) / helicity_dmath::pow(z, 3.0);
        // 1e−9 rather than 1e−12: the λ rule is what limits the one-electron integrals, while the identity
        // itself is exact. The two-electron values below are the tight gates.
        assert!(
            fabs(numeric - exact) / exact < 1e-9,
            "overlap {} vs {} at R = {}, ζ = {}",
            numeric,
            exact,
            r,
            z
        );
    }
}

#[test]
fn the_same_centre_elements_are_the_slater_identities() {
    // ⟨χ|T|χ⟩/⟨χ|χ⟩ = ζ²/2 and ⟨χ|1/r|χ⟩/⟨χ|χ⟩ = ζ, both exact for an unnormalised 1s.
    let z = 1.37;
    let spheroid = Spheroid::new(1.4, z, DEFAULT);
    let a = Slater::new(0, z);
    let s = spheroid.overlap(a, a);
    let norm = PI / helicity_dmath::pow(z, 3.0);
    assert!(
        fabs(s - norm) / norm < 1e-9,
        "self overlap {} vs {}",
        s,
        norm
    );
    assert!(
        fabs(spheroid.kinetic(a, a) / s - z * z / 2.0) < 1e-9,
        "kinetic ratio"
    );
    assert!(
        fabs(spheroid.attraction(a, a, 0) / s + z) < 1e-9,
        "own-centre attraction"
    );
}

#[test]
fn the_one_centre_coulomb_integral_is_the_closed_form() {
    // (χχ|χχ) for χ = exp(−ζr) is π²·5/(8ζ⁵); putting all four indices on one centre tests the kernel at zero
    // separation between the charge clouds, which is the hardest case for a two-centre expansion.
    let z = 1.0;
    let spheroid = Spheroid::new(1.4, z, MEDIUM);
    let a = Slater::new(0, z);
    let numeric = spheroid.eri(a, a, a, a);
    let exact = PI * PI * 5.0 / (8.0 * helicity_dmath::pow(z, 5.0));
    assert!(
        fabs(numeric - exact) / exact < 5e-3,
        "one-centre coulomb {} vs {}",
        numeric,
        exact
    );
}

#[test]
fn the_two_centre_coulomb_integral_is_the_closed_form() {
    // For equal exponents, (aa|bb) = π² J(ζR)/ζ⁵ with J(z) = (1/z)[1 − e^(−2z)(1 + 11z/8 + 3z²/4 + z³/6)].
    // This one is independent of everything in this file: it is the textbook two-centre integral.
    for &(r, z) in &[(1.4, 1.0), (1.4, 1.2), (2.0, 1.0)] {
        let spheroid = Spheroid::new(r, z, DEFAULT);
        let a = Slater::new(0, z);
        let b = Slater::new(1, z);
        let numeric = spheroid.eri(a, a, b, b);
        let x = z * r;
        let j = (1.0
            - exp(-2.0 * x) * (1.0 + 11.0 * x / 8.0 + 3.0 * x * x / 4.0 + x * x * x / 6.0))
            / x;
        let exact = PI * PI * j / helicity_dmath::pow(z, 5.0);
        assert!(
            fabs(numeric - exact) / exact < 1e-6,
            "coulomb {} vs {} at R = {}, ζ = {}",
            numeric,
            exact,
            r,
            z
        );
    }
}

#[test]
fn the_mirror_integrals_agree() {
    // equal exponents make (bb|bb) = (aa|aa) and (ab|bb) = (aa|ab); the energy relies on it.
    let z = 1.2;
    let spheroid = Spheroid::new(1.4, z, COARSE);
    let a = Slater::new(0, z);
    let b = Slater::new(1, z);
    // relative, and only to the quadrature's own accuracy: the two are equal by symmetry of the molecule,
    // not term by term in the rule, so the coarse order cannot do better than its budget.
    let i_aaaa = spheroid.eri(a, a, a, a);
    let i_aaab = spheroid.eri(a, a, a, b);
    assert!(fabs(spheroid.eri(b, b, b, b) - i_aaaa) / i_aaaa < 1e-2);
    assert!(fabs(spheroid.eri(a, b, b, b) - i_aaab) / i_aaab < 1e-2);
}
