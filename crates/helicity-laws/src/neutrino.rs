//! Solar neutrinos from production to detection: matter (MSW) oscillation at the point of birth, then
//! neutrino–electron scattering in a detector. What a player's scintillator counts is this.
//!
//! Oscillation parameters: `sin²θ₁₂` from the Super-Kamiokande solar + KamLAND fit (arXiv:2312.12907), `sin²θ₁₃`
//! and `Δm²₂₁` from NuFIT 6.0/6.1. Cross sections: tree-level electroweak with `sin²θ_W = 0.23867` (the
//! zero-momentum value), radiative corrections (~1-2%) neglected. Earth-matter regeneration (< 1% below 2 MeV) is
//! neglected.

use crate::fusion::MEV_J;
use crate::star::{rates, Shell};
use helicity_dmath::{exp, sqrt, PI};
use helicity_units::constants::{ALPHA_INV, C, M_E};
use helicity_units::isotope::{H1, H2};

/// `sin²θ₁₂`.
pub const SIN2_THETA12: f64 = 0.307;
/// `sin²θ₁₃`.
pub const SIN2_THETA13: f64 = 0.0219;
/// `Δm²₂₁`, eV².
pub const DELTA_M2_21_EV2: f64 = 7.53e-5;
/// The Fermi coupling, MeV⁻² (CODATA).
const G_FERMI_MEV: f64 = 1.166_378_7e-11;
const SIN2_WEINBERG: f64 = 0.238_67;
/// `ħc`, MeV·m.
const HBAR_C_MEV_M: f64 = 1.973_269_804e-13;

fn electron_mev() -> f64 {
    M_E.value() * C * C / MEV_J
}

/// The probability that a neutrino of `e_mev` born where the electron density is `electrons_m3` arrives as ν_e:
/// adiabatic MSW conversion, `cos⁴θ₁₃ ½(1 + cos 2θ₁₂ cos 2θ₁₂ᵐ) + sin⁴θ₁₃`.
pub fn survival_probability(e_mev: f64, electrons_m3: f64) -> f64 {
    let cos2 = 1.0 - 2.0 * SIN2_THETA12;
    let sin2 = 2.0 * sqrt(SIN2_THETA12 * (1.0 - SIN2_THETA12));
    let c13 = 1.0 - SIN2_THETA13;
    // V = √2 G_F n_e in eV; β = 2 E V cos²θ₁₃ / Δm².
    let hbar_c_ev_m = HBAR_C_MEV_M * 1.0e6;
    let n_ev3 = electrons_m3 * hbar_c_ev_m * hbar_c_ev_m * hbar_c_ev_m;
    let v_ev = sqrt(2.0) * (G_FERMI_MEV * 1.0e-12) * n_ev3;
    let beta = 2.0 * e_mev * 1.0e6 * v_ev * c13 / DELTA_M2_21_EV2;
    let d = cos2 - beta;
    let cos2_matter = d / sqrt(d * d + sin2 * sin2);
    c13 * c13 * 0.5 * (1.0 + cos2 * cos2_matter) + SIN2_THETA13 * SIN2_THETA13
}

/// The total ν–e elastic cross section at `e_mev`, m², for an electron neutrino or for ν_μ/ν_τ.
pub fn electron_cross_section_m2(e_mev: f64, electron_flavour: bool) -> f64 {
    let m = electron_mev();
    let g_l = if electron_flavour {
        0.5 + SIN2_WEINBERG
    } else {
        -0.5 + SIN2_WEINBERG
    };
    let g_r = SIN2_WEINBERG;
    let t = 2.0 * e_mev * e_mev / (m + 2.0 * e_mev);
    let u = 1.0 - t / e_mev;
    let integral = g_l * g_l * t + g_r * g_r * e_mev / 3.0 * (1.0 - u * u * u)
        - g_l * g_r * m * t * t / (2.0 * e_mev * e_mev);
    2.0 * G_FERMI_MEV * G_FERMI_MEV * m / PI * integral * HBAR_C_MEV_M * HBAR_C_MEV_M
}

/// The end point of the pp neutrino spectrum, MeV: the atomic mass difference less the two electron masses.
pub fn pp_end_point_mev() -> f64 {
    (2.0 * H1.value() - H2.value()) * helicity_units::constants::ATOMIC_MASS_UNIT.value() * C * C
        / MEV_J
        - 2.0 * electron_mev()
}

/// The unnormalized pp spectrum: allowed β⁺ shape with the Coulomb factor of the deuteron.
pub fn pp_spectrum(e_mev: f64) -> f64 {
    let m = electron_mev();
    let w = pp_end_point_mev() - e_mev + m;
    if e_mev <= 0.0 || w <= m {
        return 0.0;
    }
    let p = sqrt(w * w - m * m);
    let x = 2.0 * PI * w / (ALPHA_INV.value() * p);
    e_mev * e_mev * p * w * x / (exp(x) - 1.0)
}

/// Solar neutrino components a low-energy scintillator separates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The pp continuum.
    Pp,
    /// ⁷Be: the 862 keV (89.56%) and 384 keV (10.44%) lines.
    Be7,
    /// The 1.442 MeV pep line.
    Pep,
}

/// `⟨f⟩` of a neutrino energy function over a source's spectrum.
fn over_spectrum(source: Source, f: impl Fn(f64) -> f64) -> f64 {
    match source {
        Source::Be7 => 0.8956 * f(0.8618) + 0.1044 * f(0.3843),
        Source::Pep => f(1.442),
        Source::Pp => {
            const N: usize = 64;
            let h = pp_end_point_mev() / N as f64;
            let (mut top, mut norm) = (0.0, 0.0);
            for i in 1..N {
                let e = h * i as f64;
                let w = if i % 2 == 1 { 4.0 } else { 2.0 } * pp_spectrum(e);
                top += w * f(e);
                norm += w;
            }
            top / norm
        }
    }
}

/// Trapezoidal integral over radius of `4πr² × g(shell)`.
fn volume_integral(shells: &[Shell], g: impl Fn(&Shell) -> f64) -> f64 {
    let mut total = 0.0;
    let mut previous: Option<(f64, f64)> = None;
    for shell in shells {
        let now = (shell.r_m, 4.0 * PI * shell.r_m * shell.r_m * g(shell));
        if let Some(before) = previous {
            total += 0.5 * (now.0 - before.0) * (before.1 + now.1);
        }
        previous = Some(now);
    }
    total
}

fn production(shell: &Shell, source: Source) -> f64 {
    let r = rates(shell);
    match source {
        Source::Pp => r.pp,
        Source::Be7 => r.be7_ec,
        Source::Pep => r.pep,
    }
}

/// The production-weighted probability of arriving as ν_e, over the structure and the spectrum.
pub fn mean_survival(shells: &[Shell], source: Source) -> f64 {
    let top = volume_integral(shells, |s| {
        production(s, source) * over_spectrum(source, |e| survival_probability(e, s.electrons))
    });
    top / volume_integral(shells, |s| production(s, source))
}

/// Neutrino–electron scatters per second in a detector holding `electrons` electrons at distance `d_m`.
pub fn scatters_per_s(shells: &[Shell], source: Source, electrons: f64, d_m: f64) -> f64 {
    let weighted = volume_integral(shells, |s| {
        production(s, source)
            * over_spectrum(source, |e| {
                let p = survival_probability(e, s.electrons);
                p * electron_cross_section_m2(e, true)
                    + (1.0 - p) * electron_cross_section_m2(e, false)
            })
    });
    weighted * electrons / (4.0 * PI * d_m * d_m)
}
