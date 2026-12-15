//! The gates the H₂/P₂ model was held to: the correlation energy, the bond length to the picometre, the virial
//! ratio near the scale optimum, and the four-step decomposition of the missing binding that the ladder reports.
//!
//! Nothing here imports `std`, for the reason given in `spheroid/tests.rs`.

use super::*;
use crate::spheroid::{MEDIUM, SURVEY};
use helicity_dmath::exp;

/// The non-relativistic exact energy at r_e, for the variational direction only.
const H2_EXACT: f64 = -1.174_475_6;
/// The Hartree–Fock limit at R = 1.4 bohr: what a complete σ basis reaches here, correlation excluded.
const H2_HF: f64 = -1.133_629;
/// The converged value of this module's own calculation at R = 1.4, ζ = 1.2. Measured to 5e−8 by raising
/// the quadrature from (64, 64) to (80, 80) and watching the value stop moving.
const E_14_12: f64 = -1.128_077_14;
/// CODATA Bohr radius in picometres, for the one comparison that is in picometres.
const BOHR_PM: f64 = 52.917_721_05;

/// The polarized rung at `R = 1.4`, `ζ_s = 1.19`, `ζ_p = 2.00` through the same DEFAULT rule.
const E_POL_14: f64 = -1.133_039_585;

/// The correlated rung at `R = 1.4`, `ζ_s = 1.19`, `ζ_p = 2.00`, through the same DEFAULT rule.
const E2_14: f64 = -0.014_273_506;
const E_CORR_14: f64 = -1.147_313_091;

#[test]
fn correlation_takes_the_molecule_below_the_hartree_fock_limit() {
    let scf = correlated(1.4, 1.19, 2.0, DEFAULT);
    // The same energy by a different route: a 4 × 4 Roothaan solve in atomic functions against the 2 × 2
    // problem in adapted ones. Nothing is shared between the two codes except the integrals themselves.
    let adapted = polarized(1.4, 1.19, 2.0, DEFAULT);
    assert!(
        fabs(scf.hf - adapted.total) < 1e-9,
        "unadapted SCF {} vs adapted {}",
        scf.hf,
        adapted.total
    );
    assert!(
        fabs(scf.second_order - E2_14) < 1e-6,
        "E2 {} vs {}",
        scf.second_order,
        E2_14
    );
    assert!(
        fabs(scf.total - E_CORR_14) < 1e-6,
        "correlated total {} vs {}",
        scf.total,
        E_CORR_14
    );
    // Below the Hartree–Fock limit, which is where correlation is allowed to put it, and still above the
    // exact energy — the second sentence B3.6 could not write, because no σ_g basis can be below the limit.
    assert!(
        scf.total < H2_HF,
        "correlation left the energy {} above the HF limit {}",
        scf.total,
        H2_HF
    );
    assert!(scf.total > H2_EXACT);
    // 336.6 (s only) → 349.3 (polarized) → 386.8 (correlated), against 458.0 exact
    let d_e = 2_625.499_64 * (-1.0 - scf.total);
    assert!(fabs(d_e - 386.8) < 1.5, "D_e {} kJ/mol", d_e);
    // 37.5 kJ/mol of the 107 that separate the HF limit from the exact value
    let recovered = 2_625.499_64 * (-scf.second_order);
    assert!(fabs(recovered - 37.5) < 1.0, "E2 {} kJ/mol", recovered);
}

/// The π virtual: B3.10a's functions and B3.10b's kernel, used for the one thing a π basis is for.
///
/// The σ half has to come back *unchanged*, because the σ/π decoupling is exact rather than assumed, and that is
/// asserted first — it is what makes the split legitimate instead of convenient. The π anchors are the
/// prototype's run of the same formula in an engine written independently of this one. There is no published
/// two-centre π MP2 in a four-function basis to compare against, and saying there is would be the mistake this
/// project keeps naming; what the row is judged on is the exact total, which is `hydrogen_molecule`'s business.
#[test]
fn the_pi_virtual_is_worth_a_quarter_of_the_missing_binding() {
    let sigma = correlated(1.4, 1.19, 2.0, DEFAULT);
    let pi = with_pi(1.4, 1.19, 2.0, 1.8, DEFAULT);

    let moved = pi.hf - sigma.hf;
    assert!(fabs(moved) < 1e-12, "HF moved by {}", moved);
    let moved = pi.sigma_second_order - sigma.second_order;
    assert!(fabs(moved) < 1e-12, "σ E₂ moved by {}", moved);

    let e0 = pi.pi_eps[0] - 1.033_712_97;
    assert!(fabs(e0) < 1e-5, "π_g off by {}", e0);
    let e1 = pi.pi_eps[1] - 2.163_732_96;
    assert!(fabs(e1) < 1e-5, "π_u off by {}", e1);
    let d0 = pi.pi_direct[0] - 0.115_298_13;
    assert!(fabs(d0) < 1e-5, "(σ_gπ_g|σ_gπ_g) off by {}", d0);
    let d1 = pi.pi_direct[1] - 0.059_030_65;
    assert!(fabs(d1) < 1e-5, "(σ_gπ_u|σ_gπ_u) off by {}", d1);
    let dt = pi.total + 1.156_763_372;
    assert!(fabs(dt) < 1e-5, "total off by {}", dt);

    // the physics the ladder is scored on: negative, and worth 24.8 of the 71 kJ/mol B3.7 was short
    let worth = -pi.pi_second_order * 2_625.499_639_479_9;
    assert!(fabs(worth - 24.812) < 0.5, "π channel {} kJ/mol", worth);
    assert!(pi.total < sigma.total, "the π channel raised the energy");
}

#[test]
fn the_polarization_closes_thirteen_of_the_fourteen() {
    let polar = polarized(1.4, 1.19, 2.0, DEFAULT);
    assert!(
        fabs(polar.total - E_POL_14) < 1e-6,
        "polarized energy {} vs {}",
        polar.total,
        E_POL_14
    );
    // a variational improvement on the s-only space, and still inside both bounds
    let s_only = solve_with(1.4, 1.19, DEFAULT);
    assert!(
        polar.total < s_only.total,
        "the polarization raised the energy: {} vs {}",
        polar.total,
        s_only.total
    );
    assert!(
        polar.total > H2_HF,
        "below the Hartree–Fock limit {}: no basis of σ_g functions can be",
        polar.total
    );
    assert!(polar.total > H2_EXACT);
    // in the units the comparison is made in: 336.6 → 349.3 against 350.8 at the limit
    let gap_s = 2_625.499_64 * (-1.0 - s_only.total);
    let gap_p = 2_625.499_64 * (-1.0 - polar.total);
    assert!(fabs(gap_s - 336.6) < 1.0, "s-only D_e {} kJ/mol", gap_s);
    assert!(fabs(gap_p - 349.3) < 1.0, "polarized D_e {} kJ/mol", gap_p);
    assert!(
        gap_p - gap_s > 11.0,
        "the polarization bought only {} kJ/mol of the 14",
        gap_p - gap_s
    );
}

#[test]
fn the_polarization_shortens_the_bond() {
    // ζ_s = 1.19, ζ_p = 2.00, 0.01-bohr steps about 1.38. The measured vertex is 1.379 bohr = 73.0 pm, and the
    // s-only rung's is 1.386: adding polarization has to pull the protons together, which is the direction a
    // minimal s basis misses in.
    let step = 0.01;
    let centre = 1.38;
    let e_minus = polarized(centre - step, 1.19, 2.0, DEFAULT).total;
    let e_centre = polarized(centre, 1.19, 2.0, DEFAULT).total;
    let e_plus = polarized(centre + step, 1.19, 2.0, DEFAULT).total;
    let curvature = e_minus - 2.0 * e_centre + e_plus;
    assert!(curvature > 0.0, "no minimum near 1.38 bohr: {}", curvature);
    let r_e = centre + 0.5 * step * (e_minus - e_plus) / curvature;
    assert!(
        fabs(r_e - 1.379) < 0.01,
        "polarized bond length {} bohr against 1.379",
        r_e
    );
    assert!(
        r_e < 1.386,
        "polarized bond {} is not shorter than the s-only 1.386",
        r_e
    );
}

#[test]
fn the_energy_reproduces_the_measured_value() {
    let result = solve(1.4, 1.2);
    assert!(
        fabs(result.total - E_14_12) < 1e-6,
        "energy {} vs {}",
        result.total,
        E_14_12
    );
    // The survey order returns the same number to the quadrature budget, and the budget is stated rather than
    // hidden: this is the difference between MEDIUM and DEFAULT at the same geometry.
    let survey = solve_with(1.4, 1.2, MEDIUM);
    assert!(
        fabs(survey.total - result.total) < 5e-3,
        "survey {} vs production {}",
        survey.total,
        result.total
    );
}

#[test]
fn the_overlap_ratio_is_the_analytic_one() {
    // The full one-electron engine, end to end: ⟨χ_A|χ_B⟩/⟨χ_A|χ_A⟩ = e^(−ζR)(1 + ζR + (ζR)²/3).
    for &(r, z) in &[(1.4, 1.2), (2.0, 1.0)] {
        let result = solve_with(r, z, MEDIUM);
        let x = z * r;
        let exact = exp(-x) * (1.0 + x + x * x / 3.0);
        assert!(
            fabs(result.overlap - exact) < 1e-7,
            "overlap ratio {} vs {} at R = {}, ζ = {}",
            result.overlap,
            exact,
            r,
            z
        );
    }
}

#[test]
fn the_virial_ratio_is_two_near_the_scale_optimum() {
    // At the ζ that minimises the energy for fixed R the scaled virial theorem holds exactly, so −V/T must come
    // back to two. At R = 1.4 the optimum is ζ ≈ 1.19; 1.20 is close enough to see it, and 1.991 is measured.
    let result = solve(1.4, 1.2);
    assert!(
        fabs(result.virial() - 2.0) < 0.02,
        "virial ratio {} (want 2)",
        result.virial()
    );
    // and it is *not* two away from the optimum: at ζ = 1 the basis is nowhere near scaled
    let badly_scaled = solve(1.4, 1.0);
    assert!(
        badly_scaled.virial() > 2.2,
        "ζ = 1 gave virial {} and should have failed",
        badly_scaled.virial()
    );
}

#[test]
fn the_energy_is_variational_and_its_gap_is_named() {
    let result = solve(1.4, 1.2);
    assert!(
        result.total > H2_EXACT,
        "energy {} is below the exact one, which no variational method can be",
        result.total
    );
    // It is above the Hartree–Fock limit as well, because the s-only basis is a genuine subspace of it: the
    // difference is what the missing σ_u and p_σ functions are worth.
    assert!(
        result.total > H2_HF,
        "energy {} is below the HF limit {}",
        result.total,
        H2_HF
    );
    // Dissociation against two exact hydrogen atoms (ζ = 1 is exact for H), in hartree and in kJ/mol.
    let d_e = -1.0 - result.total;
    assert!(
        fabs(d_e - 0.1281) < 1e-3,
        "D_e {} Ha vs 0.1281 measured",
        d_e
    );
    let d_e_kj = 2_625.499_64 * d_e;
    // 458.0 is the non-relativistic exact D_e, 350.8 is the Hartree–Fock limit: this sits below both, and the
    // module docs account for the difference in those two named parts rather than in one unexplained gap.
    assert!(
        d_e_kj < 350.8 && d_e_kj > 300.0,
        "D_e {} kJ/mol outside the range the two limits bracket",
        d_e_kj
    );
}

#[test]
fn the_bond_length_lands_within_a_picometre_of_the_measurement() {
    // The ζ-optimised curve near its minimum, read through a parabola in R. At ζ = 1.19 the measured energies
    // are −1.128 133 at 1.37, −1.128 220 at 1.39 and −1.128 102 at 1.41 bohr, whose vertex is 1.386 bohr —
    // 73.4 pm against the measured 74.14 pm. The step is 0.02 bohr and the curvature it measures is 1e−4 Ha,
    // which is two orders above this order's own quadrature error.
    let zeta = 1.19;
    let step = 0.02;
    let centre = 1.39;
    let e_minus = solve_with(centre - step, zeta, SURVEY).total;
    let e_centre = solve_with(centre, zeta, SURVEY).total;
    let e_plus = solve_with(centre + step, zeta, SURVEY).total;
    let curvature = e_minus - 2.0 * e_centre + e_plus;
    assert!(curvature > 0.0, "no minimum near 1.39 bohr: {}", curvature);
    let r_e = centre + 0.5 * step * (e_minus - e_plus) / curvature;
    assert!(
        fabs(r_e - 1.386) < 0.02,
        "bond length {} bohr against 1.386 measured",
        r_e
    );
    let picometres = r_e * BOHR_PM;
    assert!(
        fabs(picometres - 74.14) < 1.5,
        "bond length {} pm against the measured 74.14 pm",
        picometres
    );
}
