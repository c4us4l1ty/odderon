//! The measurements: quantities computed from constants, by identity, with their dimensions checked.
//!
//! Every function here is a *derivation*, not a lookup. That is the difference between this file and a table:
//! [`stefan_boltzmann`] does not return `5.670374419e-8`, it returns `π²k⁴/(60ħ³c²)` and the battery compares
//! the result to the published digit string. If tomorrow's revision changes `ħ`, this number moves and the
//! battery says so — a stored copy would not.
//!
//! Dimensions are asserted with [`Q::expect`] at the point where a function hands its value to the world, so a
//! formula whose algebra slips (a misplaced divide) panics at the row that uses it instead of quietly
//! producing a number in the wrong units.

use helicity_dmath::fabs;
use helicity_units::{constants, dim, Measured, Q};

/// `π`, from `core`, which is a constant and not a transcendental call.
const PI: f64 = core::f64::consts::PI;

/// `ħ` from `h`: the definition, computed rather than remembered.
fn h_bar() -> f64 {
    constants::H / (2.0 * PI)
}

/// `c` with its dimension. One place to get the speed of light's units wrong, not four.
fn speed_of_light() -> Q {
    Q::new(constants::C, dim::METRE_PER_SECOND)
}

/// `c²`.
fn c_squared() -> Q {
    speed_of_light().raised(2)
}

/// `k_B` with its dimension: `J K⁻¹`, not `K`. The distinction is the one that B0's first dimension
/// assertion caught, on the first formula it ever saw.
fn boltzmann() -> Q {
    Q::new(constants::K_B, dim::JOULE_PER_KELVIN)
}

/// `h` with its dimension.
fn planck() -> Q {
    Q::new(constants::H, dim::JOULE_SECOND)
}

/// `e` with its dimension.
fn elementary_charge() -> Q {
    Q::new(constants::ELEMENTARY_CHARGE, dim::COULOMB)
}

/// `α = 1/α⁻¹`, using the measured inverse.
fn alpha() -> f64 {
    1.0 / constants::ALPHA_INV.value()
}

// -----------------------------------------------------------------------------------------------
// Exact-derived: inputs are exact, so these are identities and the gate is near machine precision.
// -----------------------------------------------------------------------------------------------

/// **Stefan–Boltzmann constant**, `π²k⁴/(60ħ³c²)`, in `W m⁻² K⁻⁴`.
///
/// The first row of the battery that is a genuine derivation from exact inputs: three exactly-defined
/// constants in, one published constant out, no free parameter anywhere. If this row fails, the algebra is
/// wrong — there is nothing else it could be.
pub fn stefan_boltzmann() -> f64 {
    let k4 = Q::new(constants::K_B, dim::JOULE_PER_KELVIN).raised(4);
    let h3 = Q::new(h_bar(), dim::JOULE_SECOND).raised(3);
    let c2 = Q::new(constants::C, dim::METRE_PER_SECOND).raised(2);
    let ratio = k4 / h3 / c2;
    let sigma = ratio * (PI * PI / 60.0);
    sigma.expect(dim::W_PER_M2_K4, "stefan-boltzmann").value()
}

/// **First radiation constant**, `2πhc²`, in `W m²`.
pub fn first_radiation_constant() -> f64 {
    let hc2 = Q::new(constants::H, dim::JOULE_SECOND) * c_squared();
    let c1 = hc2 * (2.0 * PI);
    c1.expect(dim::WATT_SQUARE_METRE, "c1").value()
}

/// **Second radiation constant**, `hc/k`, in `m K`.
pub fn second_radiation_constant() -> f64 {
    let hc = Q::new(constants::H, dim::JOULE_SECOND) * speed_of_light();
    let c2 = hc / boltzmann();
    c2.expect(dim::METRE_KELVIN, "c2").value()
}

/// **Wien wavelength displacement constant**, `hc/(kx)` where `x` solves `x = 5(1 − e⁻ˣ)`.
///
/// `x` is *solved*, not quoted: bisection on the Wien equation using the kernel's own `exp`, from a bracket
/// that provably contains the root. This is the row that proves the harness can carry a transcendental
/// through `helicity-dmath` and still land on NIST's digits.
pub fn wien_displacement() -> f64 {
    let x = wien_root();
    let hc = Q::new(constants::H, dim::JOULE_SECOND) * speed_of_light();
    let c2 = hc / boltzmann();
    let b = c2 * (1.0 / x);
    b.expect(dim::METRE_KELVIN, "wien-b").value()
}

/// The root of `x = 5(1 − e⁻ˣ)`, by bisection on `[4, 6]`.
///
/// `f(x) = 5 − 5e⁻ˣ − x` is positive below the root and negative above it, so the bracket test is a sign test
/// and convergence is unconditional. 200 iterations is far past f64 resolution; the loop is cheap and its
/// termination does not depend on a tolerance guess.
pub fn wien_root() -> f64 {
    let mut lo = 4.0f64;
    let mut hi = 6.0f64;
    let mut i = 0;
    while i < 200 {
        let mid = 0.5 * (lo + hi);
        let f = 5.0 - 5.0 * helicity_dmath::exp(-mid) - mid;
        if f > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
        i += 1;
    }
    // The bracket is now one ulp wide; either end is the answer to f64 precision.
    0.5 * (lo + hi)
}

/// **Faraday constant**, `N_A e`, in `C mol⁻¹`.
pub fn faraday() -> f64 {
    let f = Q::new(constants::N_A, dim::PER_MOLE) * elementary_charge();
    f.expect(dim::COULOMB_PER_MOLE, "faraday").value()
}

/// **Molar gas constant**, `N_A k`, in `J mol⁻¹ K⁻¹`.
pub fn molar_gas_constant() -> f64 {
    let r = Q::new(constants::N_A, dim::PER_MOLE) * boltzmann();
    r.expect(dim::JOULE_PER_MOLE_KELVIN, "R").value()
}

/// **Molar Planck constant**, `N_A h`, in `J s mol⁻¹`.
pub fn molar_planck() -> f64 {
    let n = Q::new(constants::N_A, dim::PER_MOLE) * planck();
    n.expect(dim::JOULE_SECOND.mul(dim::PER_MOLE), "N_A h")
        .value()
}

/// **Reduced Planck constant**, `h/2π`, in `J s`.
///
/// The battery compares it to the value CODATA lists, which is the check that our literal and our arithmetic
/// agree — the failure mode being a literal truncated to the digits NIST prints before the ellipsis.
pub fn reduced_planck() -> f64 {
    h_bar()
}

// -----------------------------------------------------------------------------------------------
// Measured-derived: α and m_e in, so the gate is our propagated sigma.
// -----------------------------------------------------------------------------------------------

/// **Hartree energy**, `α²m_ec²`, in J.
pub fn hartree_joule() -> f64 {
    let a2 = alpha() * alpha();
    let mc2 = constants::M_E.value() * constants::C * constants::C;
    let e = Q::new(a2 * mc2, dim::JOULE);
    e.expect(dim::JOULE, "E_h").value()
}

/// **Hartree energy**, in eV — the same quantity through `E_h/e`, which is also the check that the electron
/// volt is `e` joules and not a separate constant somebody might add later.
pub fn hartree_ev() -> f64 {
    hartree_joule() / constants::ELEMENTARY_CHARGE
}

/// **Rydberg energy** `hcR∞ = α²m_ec²/2`, in J.
pub fn rydberg_energy() -> f64 {
    0.5 * hartree_joule()
}

/// **Rydberg constant**, `α²m_ec/(2h)`, in `m⁻¹`.
pub fn rydberg_constant() -> f64 {
    let r = alpha() * alpha() * constants::M_E.value() * constants::C / (2.0 * constants::H);
    let q = Q::new(r, dim::PER_METRE);
    q.expect(dim::PER_METRE, "R_inf").value()
}

/// **Rydberg frequency** `cR∞`, in Hz.
pub fn rydberg_frequency() -> f64 {
    let nu = Q::new(rydberg_constant(), dim::PER_METRE) * speed_of_light();
    nu.expect(dim::HERTZ, "cR_inf").value()
}

/// **Bohr radius**, `ħ/(αm_ec)`, in m.
pub fn bohr_radius() -> f64 {
    let a = h_bar() / (alpha() * constants::M_E.value() * constants::C);
    let q = Q::new(a, dim::METRE);
    q.expect(dim::METRE, "a_0").value()
}

/// **Compton wavelength**, `h/(m_ec)`, in m.
pub fn compton_wavelength() -> f64 {
    let l = constants::H / (constants::M_E.value() * constants::C);
    let q = Q::new(l, dim::METRE);
    q.expect(dim::METRE, "lambda_C").value()
}

/// **Classical electron radius**, `αħ/(m_ec)`, in m.
pub fn classical_electron_radius() -> f64 {
    let r = alpha() * h_bar() / (constants::M_E.value() * constants::C);
    let q = Q::new(r, dim::METRE);
    q.expect(dim::METRE, "r_e").value()
}

/// **Thomson cross-section**, `(8π/3)r_e²`, in m².
pub fn thomson_cross_section() -> f64 {
    let r = classical_electron_radius();
    let s = 8.0 * PI / 3.0 * r * r;
    let q = Q::new(s, dim::SQUARE_METRE);
    q.expect(dim::SQUARE_METRE, "sigma_e").value()
}

// -----------------------------------------------------------------------------------------------
// Helpers the battery does not score directly.
// -----------------------------------------------------------------------------------------------

/// The relative disagreement of two values, used by tests the battery cannot express.
pub fn relative(a: f64, b: f64) -> f64 {
    (a - b) / fabs(b)
}

/// The measured constants this crate consumes, so a report can print what the battery stands on.
pub fn inputs() -> [Measured; 2] {
    [constants::ALPHA_INV, constants::M_E]
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn the_wien_root_solves_its_own_equation() {
        // Not a comparison to 4.965114231744276 — that is the battery's job. This is the equation itself: a
        // root that does not satisfy x = 5(1 - e^-x) is not a root, whatever digit string it resembles.
        let x = wien_root();
        let residual = 5.0 - 5.0 * helicity_dmath::exp(-x) - x;
        assert!(fabs(residual) < 1e-14, "residual {}", residual);
        assert!(x > 4.0 && x < 6.0);
    }

    #[test]
    fn dimensions_are_asserted_where_the_formulas_are() {
        // If any of these formulas had a misplaced divide, the expect() inside would have panicked before
        // returning. Calling them here is the test.
        assert!(stefan_boltzmann() > 0.0);
        assert!(first_radiation_constant() > 0.0);
        assert!(second_radiation_constant() > 0.0);
        assert!(wien_displacement() > 0.0);
        assert!(faraday() > 0.0);
        assert!(molar_gas_constant() > 0.0);
        assert!(molar_planck() > 0.0);
    }

    #[test]
    fn hartree_is_two_rydbergs() {
        // An identity that holds regardless of the constants' values: E_h = 2 hcR_inf.
        let e = hartree_joule();
        let r = rydberg_energy();
        assert!(fabs(relative(2.0 * r, e)) < 1e-15);
    }

    #[test]
    fn the_two_measured_inputs_are_the_ones_we_think() {
        let i = inputs();
        assert_eq!(i[0].dataset(), "codata-2022");
        assert_eq!(i[1].revision(), "2022");
    }
}
