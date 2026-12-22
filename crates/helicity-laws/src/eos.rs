//! The equation of state of stellar matter, in cgs: nuclei as an ideal gas, electrons of any degeneracy,
//! radiation, the Debye–Hückel Coulomb correction, and Saha ionization of hydrogen and helium.
//!
//! Metals are fully ionized with the mean charge and mass of the Grevesse & Sauval (1998) mixture. Above 10⁶ K
//! everything is ionized (pressure ionization, which Saha alone misses); between 3×10⁵ K and 10⁶ K the Saha
//! fractions are blended into full ionization.

use helicity_dmath::{exp, fmax, fmin, ln, sqrt, PI};
use helicity_units::constants::{
    ALPHA_INV, ATOMIC_MASS_UNIT, C, ELEMENTARY_CHARGE, H, H_BAR, K_B, M_E,
};

/// Boltzmann's constant, erg K⁻¹.
pub const K_B_ERG: f64 = K_B * 1.0e7;
/// The atomic mass unit, g.
pub const M_U_G: f64 = ATOMIC_MASS_UNIT.value() * 1.0e3;
/// The electron mass, g.
pub const M_E_G: f64 = M_E.value() * 1.0e3;
/// Planck's constant, erg s.
pub const H_ERG_S: f64 = H * 1.0e7;
/// `e²` in Gaussian units, erg cm (`α ħ c`).
pub const E_SQUARED: f64 = H_BAR * C / ALPHA_INV.value() * 1.0e9;
/// The radiation constant `a = 4σ/c`, erg cm⁻³ K⁻⁴.
pub const RADIATION_A: f64 = 4.0 * 5.670_374_419e-5 / (C * 100.0);
/// One electron-volt, erg.
pub const EV_ERG: f64 = ELEMENTARY_CHARGE * 1.0e7;

/// Ionization energies, erg: H, He I, He II (NIST).
const CHI_H: f64 = 13.598_434 * EV_ERG;
const CHI_HE1: f64 = 24.587_389 * EV_ERG;
const CHI_HE2: f64 = 54.417_765 * EV_ERG;

/// Atomic weights used for number densities, u.
pub const A_H1: f64 = 1.007_825_03;
/// ³He, u.
pub const A_HE3: f64 = 3.016_029_32;
/// ⁴He, u.
pub const A_HE4: f64 = 4.002_603_25;

/// Grevesse & Sauval (1998) heavy elements: `(Z, atomic weight, mass fraction of Z)`, as listed in the header of
/// the opacity tables computed for the same mixture.
pub const GS98_METALS: [(f64, f64, f64); 15] = [
    (6.0, 12.011, 0.172_148),
    (7.0, 14.006_7, 0.050_426),
    (8.0, 15.999_4, 0.468_195),
    (10.0, 20.179, 0.105_008),
    (11.0, 22.989_77, 0.002_128),
    (12.0, 24.305, 0.039_997),
    (13.0, 26.981_54, 0.003_609),
    (14.0, 28.085_5, 0.044_137),
    (16.0, 32.06, 0.022_498),
    (18.0, 39.948, 0.004_673),
    (20.0, 40.08, 0.004_118),
    (24.0, 51.996, 0.001_299),
    (25.0, 54.938, 0.000_806),
    (26.0, 55.847, 0.076_441),
    (28.0, 58.70, 0.004_517),
];

/// `Σ Z^k x/A` over the metals, mol per gram of metals.
const fn metal_moment(power: u32) -> f64 {
    let mut sum = 0.0;
    let mut i = 0;
    while i < GS98_METALS.len() {
        let (z, a, x) = GS98_METALS[i];
        let mut term = x / a;
        let mut k = 0;
        while k < power {
            term *= z;
            k += 1;
        }
        sum += term;
        i += 1;
    }
    sum
}

/// Moles of metal nuclei per gram of metals.
pub const METAL_NUCLEI: f64 = metal_moment(0);
/// Moles of metal electrons per gram of metals (full ionization).
pub const METAL_ELECTRONS: f64 = metal_moment(1);
/// `Σ Z² x/A` of the metals.
pub const METAL_SQUARES: f64 = metal_moment(2);

/// What the matter is made of, by mass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mass {
    /// ¹H.
    pub h: f64,
    /// ³He.
    pub he3: f64,
    /// ⁴He.
    pub he4: f64,
    /// Every element heavier than helium.
    pub z: f64,
}

impl Mass {
    /// Nuclei per gram: hydrogen, helium, metals.
    fn nuclei(&self) -> (f64, f64, f64) {
        (
            self.h / (A_H1 * M_U_G),
            (self.he3 / A_HE3 + self.he4 / A_HE4) / M_U_G,
            self.z * METAL_NUCLEI / M_U_G,
        )
    }
}

/// Pressure, internal energy and free-electron density of one state.
#[derive(Clone, Copy, Debug, Default)]
pub struct Matter {
    /// dyn cm⁻².
    pub p: f64,
    /// erg g⁻¹.
    pub u: f64,
    /// cm⁻³.
    pub n_e: f64,
}

/// Fermi–Dirac integrals `F_{−½}, F_{½}, F_{³⁄₂}` at `eta` (`F_j = ∫ x^j / (e^{x−η} + 1) dx`).
pub fn fermi(eta: f64) -> (f64, f64, f64) {
    let sqrt_pi = sqrt(PI);
    if eta <= -1.0 {
        // Alternating series in e^η, absolutely convergent here.
        let z = exp(eta);
        let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
        let mut power = 1.0;
        for k in 1..80 {
            power *= -z;
            let kf = k as f64;
            let root = sqrt(kf);
            let term = -power;
            a += term / root;
            b += term / (kf * root);
            c += term / (kf * kf * root);
            if helicity_dmath::fabs(power) < 1.0e-17 {
                break;
            }
        }
        (sqrt_pi * a, 0.5 * sqrt_pi * b, 0.75 * sqrt_pi * c)
    } else {
        // x = t²: smooth even integrands, so the trapezoidal rule converges exponentially.
        let h = 0.125;
        let t_max = sqrt(fmax(eta, 0.0) + 40.0);
        let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
        let mut i = 0;
        loop {
            let t = h * i as f64;
            let weight = if i == 0 { 0.5 } else { 1.0 };
            let x = t * t;
            let f = weight / (exp(x - eta) + 1.0);
            a += f;
            b += f * x;
            c += f * x * x;
            if t > t_max {
                break;
            }
            i += 1;
        }
        (2.0 * h * a, 2.0 * h * b, 2.0 * h * c)
    }
}

/// `η` such that `F_{½}(η) = target`.
fn degeneracy(target: f64) -> f64 {
    let gamma = 0.5 * sqrt(PI);
    let mut eta = if target < 0.5 {
        ln(target / gamma)
    } else {
        helicity_dmath::pow(1.5 * target, 2.0 / 3.0) - 1.0
    };
    for _ in 0..60 {
        let (minus, half, _) = fermi(eta);
        let step = fmin(fmax((target - half) / (0.5 * minus), -2.0), 2.0);
        eta += step;
        if helicity_dmath::fabs(step) < 1.0e-12 {
            break;
        }
    }
    eta
}

/// Ionized fractions `(H⁺, He⁺, He⁺⁺)` and the electron density.
fn ionization(t: f64, n_h: f64, n_he: f64, n_metal: f64) -> (f64, f64, f64, f64) {
    let full = n_h + 2.0 * n_he + n_metal;
    if t >= 1.0e6 {
        return (1.0, 0.0, 1.0, full);
    }
    let kt = K_B_ERG * t;
    let thermal = 2.0 * PI * M_E_G * kt / (H_ERG_S * H_ERG_S);
    let lambda3 = thermal * sqrt(thermal);
    let s_h = lambda3 * exp(-CHI_H / kt);
    let s_1 = 4.0 * lambda3 * exp(-CHI_HE1 / kt);
    let s_2 = lambda3 * exp(-CHI_HE2 / kt);
    let w = {
        let s = fmin(fmax(ln(t / 3.0e5) / ln(1.0e6 / 3.0e5), 0.0), 1.0);
        s * s * (3.0 - 2.0 * s)
    };
    let fractions = |n_e: f64| {
        let f_h = s_h / (n_e + s_h);
        let (r1, r2) = (s_1 / n_e, s_2 / n_e);
        let f0 = 1.0 / (1.0 + r1 + r1 * r2);
        let (f1, f2) = (r1 * f0, r1 * r2 * f0);
        (f_h + (1.0 - f_h) * w, f1 * (1.0 - w), f2 + (1.0 - f2) * w)
    };
    let electrons = |n_e: f64| {
        let (f_h, f1, f2) = fractions(n_e);
        fmax(n_h * f_h + n_he * (f1 + 2.0 * f2) + n_metal, 1.0e-30)
    };
    // Secant iteration on ln n_e; the map is monotonically decreasing.
    let mut a = ln(full);
    let mut fa = ln(electrons(exp(a))) - a;
    let mut b = a - 0.5;
    let mut fb = ln(electrons(exp(b))) - b;
    for _ in 0..100 {
        if helicity_dmath::fabs(fb) < 1.0e-12 || fb == fa {
            break;
        }
        let next = b - fb * (b - a) / (fb - fa);
        let next = fmin(fmax(next, b - 5.0), b + 5.0);
        a = b;
        fa = fb;
        b = next;
        fb = ln(electrons(exp(b))) - b;
    }
    let n_e = exp(b);
    let (f_h, f1, f2) = fractions(n_e);
    (f_h, f1, f2, n_e)
}

/// Pressure and energy at density `rho` (g cm⁻³) and temperature `t` (K).
pub fn matter(rho: f64, t: f64, mass: &Mass) -> Matter {
    let kt = K_B_ERG * t;
    let (h, he, metal) = mass.nuclei();
    let (n_h, n_he, n_z) = (rho * h, rho * he, rho * metal);
    let z_bar = METAL_ELECTRONS / METAL_NUCLEI;
    let (f_h, f1, f2, n_e) = ionization(t, n_h, n_he, n_z * z_bar);
    let thermal = 2.0 * M_E_G * kt / (H_ERG_S * H_ERG_S);
    let eta = degeneracy(n_e / (4.0 * PI * thermal * sqrt(thermal)));
    let (minus, half, three_halves) = fermi(eta);
    let p_e = n_e * kt * (2.0 / 3.0) * three_halves / half;
    let theta = 0.5 * minus / half;
    let n_nuclei = n_h + n_he + n_z;
    let charges =
        n_h * f_h + n_he * (f1 + 4.0 * f2) + n_z * METAL_SQUARES / METAL_NUCLEI + n_e * theta;
    let inverse_debye = sqrt(4.0 * PI * E_SQUARED * charges / kt);
    let gas = n_nuclei * kt + p_e;
    let coulomb = fmax(
        -kt * inverse_debye * inverse_debye * inverse_debye / (24.0 * PI),
        -0.2 * gas,
    );
    let t2 = t * t;
    let radiation = RADIATION_A * t2 * t2;
    let ionized = n_h * f_h * CHI_H + n_he * (f1 * CHI_HE1 + f2 * (CHI_HE1 + CHI_HE2));
    Matter {
        p: gas + radiation / 3.0 + coulomb,
        u: (1.5 * n_nuclei * kt + 1.5 * p_e + radiation + 3.0 * coulomb + ionized) / rho,
        n_e,
    }
}

/// The density at which [`matter`] has pressure `p`, g cm⁻³, starting from `guess` (or from the ideal gas when
/// `guess` is not positive).
pub fn density(p: f64, t: f64, mass: &Mass, guess: f64) -> f64 {
    let mut ln_rho = if guess > 0.0 {
        ln(guess)
    } else {
        let (h, he, metal) = mass.nuclei();
        let particles = 2.0 * h + 3.0 * he + metal * (1.0 + METAL_ELECTRONS / METAL_NUCLEI);
        let t2 = t * t;
        let gas = fmax(p - RADIATION_A * t2 * t2 / 3.0, 0.01 * p);
        ln(gas / (particles * K_B_ERG * t))
    };
    let target = ln(p);
    for _ in 0..100 {
        let rho = exp(ln_rho);
        let value = ln(fmax(matter(rho, t, mass).p, 1.0e-300));
        let step_h = 1.0e-6;
        let slope = (ln(fmax(matter(rho * (1.0 + step_h), t, mass).p, 1.0e-300)) - value)
            / ln(1.0 + step_h);
        let step = fmin(fmax((target - value) / fmax(slope, 0.05), -1.0), 1.0);
        ln_rho += step;
        if helicity_dmath::fabs(step) < 1.0e-11 {
            break;
        }
    }
    exp(ln_rho)
}

/// A thermodynamic state at given pressure and temperature.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    /// g cm⁻³.
    pub rho: f64,
    /// `∂ln P/∂ln ρ` at fixed `T`.
    pub chi_rho: f64,
    /// `δ = −∂ln ρ/∂ln T` at fixed `P`.
    pub delta: f64,
    /// Specific heat at constant pressure, erg g⁻¹ K⁻¹.
    pub c_p: f64,
    /// `∇_ad = ∂ln T/∂ln P` at constant entropy.
    pub grad_ad: f64,
    /// Free electrons, cm⁻³.
    pub n_e: f64,
}

/// The state at `(p, t)`; derivatives by central differences.
pub fn state(p: f64, t: f64, mass: &Mass, guess: f64) -> State {
    let rho = density(p, t, mass, guess);
    let h = 1.0e-4;
    let (up, down) = (exp(h), exp(-h));
    let here = matter(rho, t, mass);
    let chi_rho = ln(matter(rho * up, t, mass).p / matter(rho * down, t, mass).p) / (2.0 * h);
    let hot = matter(rho, t * up, mass);
    let cold = matter(rho, t * down, mass);
    let chi_t = ln(hot.p / cold.p) / (2.0 * h);
    let c_v = (hot.u - cold.u) / (t * (up - down));
    let gamma3 = here.p * chi_t / (rho * c_v * t);
    let gamma1 = chi_rho + chi_t * gamma3;
    State {
        rho,
        chi_rho,
        delta: chi_t / chi_rho,
        c_p: c_v * gamma1 / chi_rho,
        grad_ad: gamma3 / gamma1,
        n_e: here.n_e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fully ionized, dilute, hot gas is the textbook ideal gas with `∇_ad = 0.4`.
    #[test]
    fn a_hot_dilute_plasma_is_an_ideal_gas() {
        let mass = Mass {
            h: 0.7,
            he3: 0.0,
            he4: 0.28,
            z: 0.02,
        };
        // Dense enough that radiation is 0.2 % of the pressure, dilute enough that electrons are not degenerate.
        let s = state(1.0e14, 3.0e6, &mass, 0.0);
        assert!(
            helicity_dmath::fabs(s.chi_rho - 1.0) < 0.02,
            "{}",
            s.chi_rho
        );
        assert!(helicity_dmath::fabs(s.delta - 1.0) < 0.03, "{}", s.delta);
        assert!(
            helicity_dmath::fabs(s.grad_ad - 0.4) < 0.01,
            "{}",
            s.grad_ad
        );
    }

    /// The series and the quadrature agree where they meet, and the classical limit is Maxwell–Boltzmann.
    #[test]
    fn fermi_integrals_join_smoothly() {
        let (a, b, c) = fermi(-1.0);
        let (d, e, f) = fermi(-1.0 + 1.0e-9);
        assert!(helicity_dmath::fabs(a / d - 1.0) < 1.0e-8, "{a} {d}");
        assert!(helicity_dmath::fabs(b / e - 1.0) < 1.0e-8, "{b} {e}");
        assert!(helicity_dmath::fabs(c / f - 1.0) < 1.0e-8, "{c} {f}");
        let (_, half, three_halves) = fermi(-20.0);
        assert!(helicity_dmath::fabs(three_halves / half - 1.5) < 1.0e-7);
    }

    /// Ionization zones lower `∇_ad`: a half-ionized hydrogen layer is far softer than an ideal gas.
    #[test]
    fn hydrogen_ionization_softens_the_gas() {
        let mass = Mass {
            h: 0.73,
            he3: 0.0,
            he4: 0.25,
            z: 0.02,
        };
        let s = state(1.0e6, 1.2e4, &mass, 0.0);
        assert!(s.grad_ad < 0.2, "{}", s.grad_ad);
    }
}
