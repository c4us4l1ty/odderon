//! M1, the star: a solar structure (supplied) burned by this crate's nuclear physics, giving the luminosity, the
//! neutrino fluxes, the effective temperature and the irradiance at a distance.
//!
//! **What is input and what is derived.** The structure — `T(r)`, `ρ(r)` and composition — is a calibrated
//! standard solar model in the B23 format (Herrera & Serenelli, Zenodo 10.5281/zenodo.10822316, CC BY 4.0),
//! read from text the caller provides. Solving it from mass and composition needs radiative opacity tables that
//! this tree does not carry. Everything nuclear is computed here: [`crate::fusion`] rates with SF-III S-factors and
//! Salpeter screening, the ³He, ⁷Be and ⁸B abundances where they reach equilibrium, reaction energies from atomic
//! masses, and the integral over the structure. The structure's own pressure is checked against this module's
//! equation of state and hydrostatic balance in the tests.

use crate::fusion::{self, Channel, MEV_J};
use helicity_dmath::{pow, sqrt, PI};
use helicity_units::constants::{ATOMIC_MASS_UNIT, C, G, K_B};
use helicity_units::isotope::{
    B8, BE7, C12, C13, F17, H1, H2, HE3, HE4, LI7, N13, N14, N15, O15, O16, O17, O18,
};

/// The IAU 2015 nominal solar radius, m.
pub const SOLAR_RADIUS_M: f64 = 6.957e8;
/// The astronomical unit, m (IAU 2012, exact).
pub const AU_M: f64 = 1.495_978_707e11;
/// The Stefan–Boltzmann constant, W m⁻² K⁻⁴ (exact in the 2019 SI).
pub const STEFAN_BOLTZMANN: f64 = 5.670_374_419e-8;
/// The nominal solar mass parameter `GM☉`, m³ s⁻² (IAU 2015).
const GM_SUN: f64 = 1.327_124_4e20;

/// The eight solar neutrino sources, in the order of the model tables.
pub const NEUTRINO_SOURCES: [&str; 8] = ["pp", "pep", "hep", "7Be", "8B", "13N", "15O", "17F"];

/// One spherical shell of a stellar structure, SI units, number densities per m³.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shell {
    /// Radius as a fraction of the model's radius.
    pub r_frac: f64,
    /// Radius, m.
    pub r_m: f64,
    /// Mass inside the radius, kg.
    pub enclosed_mass_kg: f64,
    /// Temperature, K.
    pub t_k: f64,
    /// Density, kg m⁻³.
    pub rho: f64,
    /// The model's pressure, Pa.
    pub pressure_pa: f64,
    /// ¹H.
    pub h1: f64,
    /// ³He.
    pub he3: f64,
    /// ⁴He.
    pub he4: f64,
    /// ¹²C.
    pub c12: f64,
    /// ¹³C.
    pub c13: f64,
    /// ¹⁴N.
    pub n14: f64,
    /// ¹⁵N.
    pub n15: f64,
    /// ¹⁶O.
    pub o16: f64,
    /// Electrons, full ionization.
    pub electrons: f64,
    /// Nuclei of every species.
    pub ions: f64,
    /// `Σ n Z (Z + 1)` over nuclei: ions plus electrons, for screening.
    pub charge_sum: f64,
    /// The model's own production profile per unit `r_frac`, for comparison only.
    pub model_production: [f64; 8],
    /// The model's `log₁₀ n_e` in mol cm⁻³, for comparison only.
    pub model_log10_ne: f64,
}

/// Why a model file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelError {
    /// The header lacks a column.
    MissingColumn,
    /// A data row has a missing or unreadable number (1-based line).
    BadRow(usize),
    /// More rows than the caller's buffer holds.
    TooManyShells,
    /// Fewer than two shells, or radii that do not increase.
    NotAProfile,
}

/// Elements the model lists by total mass fraction: column, `Z`, standard atomic weight (CIAAW).
const HEAVY: [(&str, f64, f64); 19] = [
    ("Ne", 10.0, 20.180),
    ("Na", 11.0, 22.990),
    ("Mg", 12.0, 24.305),
    ("Al", 13.0, 26.982),
    ("Si", 14.0, 28.085),
    ("P", 15.0, 30.974),
    ("S", 16.0, 32.06),
    ("Cl", 17.0, 35.45),
    ("Ar", 18.0, 39.95),
    ("K", 19.0, 39.098),
    ("Ca", 20.0, 40.078),
    ("Sc", 21.0, 44.956),
    ("Ti", 22.0, 47.867),
    ("V", 23.0, 50.942),
    ("Cr", 24.0, 51.996),
    ("Mn", 25.0, 54.938),
    ("Fe", 26.0, 55.845),
    ("Co", 27.0, 58.933),
    ("Ni", 28.0, 58.693),
];

/// Column positions found in the header.
struct Columns {
    r: usize,
    mass: usize,
    log_r: usize,
    log_t: usize,
    log_p: usize,
    log_rho: usize,
    log_ne: usize,
    production: [usize; 8],
    light: [usize; 10],
    heavy: [usize; 19],
}

const WIDEST: usize = 64;

fn columns(header: &str) -> Result<Columns, ModelError> {
    let find = |name: &str| {
        header
            .split_whitespace()
            .filter(|token| *token != "#")
            .position(|token| token == name)
            .filter(|&i| i < WIDEST)
            .ok_or(ModelError::MissingColumn)
    };
    let mut production = [0; 8];
    for (slot, source) in production.iter_mut().zip([
        "nu_pp", "nu_pep", "nu_hep", "nu_7Be", "nu_8B", "nu_13N", "nu_15O", "nu_17F",
    ]) {
        *slot = find(source)?;
    }
    let mut light = [0; 10];
    for (slot, name) in light.iter_mut().zip([
        "H1", "He4", "He3", "C12", "C13", "N14", "N15", "O16", "O17", "O18",
    ]) {
        *slot = find(name)?;
    }
    let mut heavy = [0; 19];
    for (slot, element) in heavy.iter_mut().zip(HEAVY.iter()) {
        *slot = find(element.0)?;
    }
    Ok(Columns {
        r: find("R_sun")?,
        mass: find("mass_sun")?,
        log_r: find("logR")?,
        log_t: find("logT")?,
        log_p: find("logP")?,
        log_rho: find("logRho")?,
        log_ne: find("log_ne")?,
        production,
        light,
        heavy,
    })
}

fn row(line: &str, number: usize) -> Result<[f64; WIDEST], ModelError> {
    let mut values = [f64::NAN; WIDEST];
    for (slot, token) in values.iter_mut().zip(line.split_whitespace()) {
        *slot = token.parse().map_err(|_| ModelError::BadRow(number))?;
    }
    Ok(values)
}

/// Read a B23-format model into `shells`, returning how many were filled. The model's radius unit is taken from
/// the `logR` (cm) of its last row.
///
/// # Errors
///
/// [`ModelError`] for a missing column, an unreadable row, a buffer that is too small, or a non-profile.
pub fn read_model(text: &str, shells: &mut [Shell]) -> Result<usize, ModelError> {
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty());
    let (_, header) = lines.next().ok_or(ModelError::NotAProfile)?;
    let columns = columns(header)?;
    let (last_number, last) = lines.clone().last().ok_or(ModelError::NotAProfile)?;
    let last = row(last, last_number + 1)?;
    let radius_m = pow(10.0, last[columns.log_r]) / 100.0 / last[columns.r];
    let mass_unit = GM_SUN / G.value();

    let mut count = 0;
    for (number, line) in lines {
        let v = row(line, number + 1)?;
        let get = |i: usize| {
            let x = v[i];
            if x.is_finite() {
                Ok(x)
            } else {
                Err(ModelError::BadRow(number + 1))
            }
        };
        let slot = shells.get_mut(count).ok_or(ModelError::TooManyShells)?;
        let rho = pow(10.0, get(columns.log_rho)?) * 1000.0;
        let unit = rho / ATOMIC_MASS_UNIT.value();
        let mut electrons = 0.0;
        let mut ions = 0.0;
        let mut charge_sum = 0.0;
        let mut add = |fraction: f64, z: f64, a: f64| {
            let n = unit * fraction / a;
            ions += n;
            electrons += n * z;
            charge_sum += n * z * (z + 1.0);
            n
        };
        let [h1, he4, he3, c12, c13, n14, n15, o16, o17, o18] = columns.light.map(|i| v[i]);
        let nh1 = add(h1, 1.0, H1.value());
        let nhe4 = add(he4, 2.0, HE4.value());
        let nhe3 = add(he3, 2.0, HE3.value());
        let nc12 = add(c12, 6.0, C12);
        let nc13 = add(c13, 6.0, C13.value());
        let nn14 = add(n14, 7.0, N14.value());
        let nn15 = add(n15, 7.0, N15.value());
        let no16 = add(o16, 8.0, O16.value());
        add(o17, 8.0, O17.value());
        add(o18, 8.0, O18.value());
        for (element, &i) in HEAVY.iter().zip(columns.heavy.iter()) {
            add(get(i)?, element.1, element.2);
        }
        let mut model_production = [0.0; 8];
        for (p, &i) in model_production.iter_mut().zip(columns.production.iter()) {
            *p = get(i)?;
        }
        let r_frac = get(columns.r)?;
        *slot = Shell {
            r_frac,
            r_m: r_frac * radius_m,
            enclosed_mass_kg: get(columns.mass)? * mass_unit,
            t_k: pow(10.0, get(columns.log_t)?),
            rho,
            pressure_pa: pow(10.0, get(columns.log_p)?) / 10.0,
            h1: nh1,
            he3: nhe3,
            he4: nhe4,
            c12: nc12,
            c13: nc13,
            n14: nn14,
            n15: nn15,
            o16: no16,
            electrons,
            ions,
            charge_sum,
            model_production,
            model_log10_ne: get(columns.log_ne)?,
        };
        if !electrons.is_finite() {
            return Err(ModelError::BadRow(number + 1));
        }
        count += 1;
    }
    if count < 2 || shells[..count].windows(2).any(|w| w[1].r_m <= w[0].r_m) {
        return Err(ModelError::NotAProfile);
    }
    Ok(count)
}

/// Reaction rates in one shell, m⁻³ s⁻¹.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rates {
    /// p + p.
    pub pp: f64,
    /// p + e⁻ + p.
    pub pep: f64,
    /// ³He + p.
    pub hep: f64,
    /// ³He + ³He.
    pub he3_he3: f64,
    /// ³He + ⁴He.
    pub he3_he4: f64,
    /// ⁷Be electron capture.
    pub be7_ec: f64,
    /// ⁷Be + p.
    pub be7_p: f64,
    /// ¹²C + p.
    pub c12_p: f64,
    /// ¹³C + p.
    pub c13_p: f64,
    /// ¹⁴N + p.
    pub n14_p: f64,
    /// ¹⁵N + p → ¹²C + α.
    pub n15_p: f64,
    /// ¹⁶O + p.
    pub o16_p: f64,
}

/// ⟨σv⟩ with screening, for one shell, taking the unscreened coefficient from `sigma_v`.
fn screened(channel: &Channel, shell: &Shell, sigma_v: &impl Fn(&Channel) -> f64) -> f64 {
    sigma_v(channel) * fusion::screening(channel.z1, channel.z2, shell.charge_sum, shell.t_k)
}

/// The rates of the pp chains and the CNO cycles. ³He (see [`he3_density`]), ⁷Be, ⁸B and the β⁺ emitters are in
/// equilibrium with their production; the other abundances are the model's.
pub fn rates(shell: &Shell) -> Rates {
    rates_with(shell, |channel| channel.sigma_v(shell.t_k))
}

/// [`rates`] with the unscreened ⟨σv⟩ of each channel supplied, so a solver that needs millions of shells can
/// tabulate it instead of integrating the Gamow peak every time.
pub fn rates_with(shell: &Shell, sigma_v: impl Fn(&Channel) -> f64) -> Rates {
    rates_at(shell, he3_density_with(shell, &sigma_v), sigma_v)
}

/// [`rates_with`] at a ³He density `he3` (m⁻³) taken as given, as an evolving star carries it.
pub fn rates_at(shell: &Shell, he3: f64, sigma_v: impl Fn(&Channel) -> f64) -> Rates {
    let s = |channel: &Channel| screened(channel, shell, &sigma_v);
    let pp = 0.5 * shell.h1 * shell.h1 * s(&fusion::PP);
    let he3_he4 = he3 * shell.he4 * s(&fusion::HE3_HE4);
    let capture = fusion::be7_capture_per_s(shell.electrons, shell.t_k);
    let proton = shell.h1 * s(&fusion::BE7_P);
    let be7_p = he3_he4 * proton / (capture + proton);
    Rates {
        pp,
        pep: pp * fusion::pep_over_pp(shell.electrons, shell.t_k),
        hep: he3 * shell.h1 * s(&fusion::HEP),
        he3_he3: 0.5 * he3 * he3 * s(&fusion::HE3_HE3),
        he3_he4,
        be7_ec: he3_he4 - be7_p,
        be7_p,
        c12_p: shell.c12 * shell.h1 * s(&fusion::C12_P),
        c13_p: shell.c13 * shell.h1 * s(&fusion::C13_P),
        n14_p: shell.n14 * shell.h1 * s(&fusion::N14_P),
        n15_p: shell.n15 * shell.h1 * s(&fusion::N15_PA),
        o16_p: shell.o16 * shell.h1 * s(&fusion::O16_P),
    }
}

/// ³He is computed rather than taken from the model where its lifetime is below this, s (10⁸ yr): far shorter than
/// the ~10⁹ yr over which the core changes, so it has reached equilibrium with these rates.
pub const HE3_EQUILIBRIUM_LIFETIME_S: f64 = 3.156e15;

/// The mean time before a ³He nucleus in this shell is destroyed, s (infinite where nothing burns).
pub fn he3_lifetime_s(shell: &Shell) -> f64 {
    he3_lifetime_with(shell, &|channel: &Channel| channel.sigma_v(shell.t_k))
}

fn he3_lifetime_with(shell: &Shell, sigma_v: &impl Fn(&Channel) -> f64) -> f64 {
    1.0 / (shell.he3 * screened(&fusion::HE3_HE3, shell, sigma_v)
        + shell.he4 * screened(&fusion::HE3_HE4, shell, sigma_v))
}

/// The ³He density the network burns, m⁻³: its own equilibrium where that is reached, else the model's.
pub fn he3_density(shell: &Shell) -> f64 {
    he3_density_with(shell, &|channel: &Channel| channel.sigma_v(shell.t_k))
}

fn he3_density_with(shell: &Shell, sigma_v: &impl Fn(&Channel) -> f64) -> f64 {
    if he3_lifetime_with(shell, sigma_v) < HE3_EQUILIBRIUM_LIFETIME_S {
        he3_equilibrium_with(shell, sigma_v)
    } else {
        shell.he3
    }
}

/// The ³He density at which its production by deuterium burning balances its destruction, m⁻³.
pub fn he3_equilibrium(shell: &Shell) -> f64 {
    he3_equilibrium_with(shell, &|channel: &Channel| channel.sigma_v(shell.t_k))
}

fn he3_equilibrium_with(shell: &Shell, sigma_v: &impl Fn(&Channel) -> f64) -> f64 {
    let pp = 0.5 * shell.h1 * shell.h1 * screened(&fusion::PP, shell, sigma_v);
    let production = pp * (1.0 + fusion::pep_over_pp(shell.electrons, shell.t_k));
    // ½ n² ⟨σv⟩₃₃ × 2 + n n₄ ⟨σv⟩₃₄ = production
    let a = screened(&fusion::HE3_HE3, shell, sigma_v);
    let b = shell.he4 * screened(&fusion::HE3_HE4, shell, sigma_v);
    (sqrt(b * b + 4.0 * a * production) - b) / (2.0 * a)
}

/// Neutrinos emitted per m³ per second, in [`NEUTRINO_SOURCES`] order.
pub fn neutrino_rates(r: &Rates) -> [f64; 8] {
    [
        r.pp, r.pep, r.hep, r.be7_ec, r.be7_p, r.c12_p, r.n14_p, r.o16_p,
    ]
}

/// Mean neutrino energies, MeV (Bahcall, *Neutrino Astrophysics*, 1989, Table 6.1): pp, pep, hep, ⁷Be (both
/// lines), ⁸B, ¹³N, ¹⁵O, ¹⁷F.
pub const MEAN_NEUTRINO_MEV: [f64; 8] =
    [0.2668, 1.442, 9.628, 0.8139, 6.735, 0.7063, 0.9964, 0.9977];

/// Energy released by `reactants → products` (atomic masses, u), MeV.
fn q_mev(reactants: &[f64], products: &[f64]) -> f64 {
    let defect = reactants.iter().sum::<f64>() - products.iter().sum::<f64>();
    defect * ATOMIC_MASS_UNIT.value() * C * C / MEV_J
}

/// Power deposited per m³ (neutrino energy removed), W, split into the pp chains and the CNO cycles.
pub fn heat_w_m3(r: &Rates) -> (f64, f64) {
    let (h1, h2, he3, he4) = (H1.value(), H2.value(), HE3.value(), HE4.value());
    let nu = MEAN_NEUTRINO_MEV;
    let d_to_he3 = q_mev(&[h2, h1], &[he3]);
    let pp_chain = r.pp * (q_mev(&[h1, h1], &[h2]) - nu[0] + d_to_he3)
        + r.pep * (q_mev(&[h1, h1], &[h2]) - nu[1] + d_to_he3)
        + r.he3_he3 * q_mev(&[he3, he3], &[he4, h1, h1])
        + r.he3_he4 * q_mev(&[he3, he4], &[BE7.value()])
        + r.be7_ec
            * (q_mev(&[BE7.value()], &[LI7.value()]) - nu[3]
                + q_mev(&[LI7.value(), h1], &[he4, he4]))
        + r.be7_p
            * (q_mev(&[BE7.value(), h1], &[B8.value()]) + q_mev(&[B8.value()], &[he4, he4])
                - nu[4])
        + r.hep * (q_mev(&[he3, h1], &[he4]) - nu[2]);
    let (n13, o15, f17) = (N13.value(), O15.value(), F17.value());
    let cno = r.c12_p * (q_mev(&[C12, h1], &[n13]) + q_mev(&[n13], &[C13.value()]) - nu[5])
        + r.c13_p * q_mev(&[C13.value(), h1], &[N14.value()])
        + r.n14_p * (q_mev(&[N14.value(), h1], &[o15]) + q_mev(&[o15], &[N15.value()]) - nu[6])
        + r.n15_p * q_mev(&[N15.value(), h1], &[C12, he4])
        + r.o16_p
            * (q_mev(&[O16.value(), h1], &[f17]) + q_mev(&[f17], &[O17.value()]) - nu[7]
                + q_mev(&[O17.value(), h1], &[N14.value(), he4]));
    (pp_chain * MEV_J, cno * MEV_J)
}

/// The star's outputs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Burning {
    /// Nuclear luminosity carried by photons (neutrinos removed), W.
    pub luminosity_w: f64,
    /// The part of it from the CNO cycles, W.
    pub cno_w: f64,
    /// Neutrinos emitted per second, in [`NEUTRINO_SOURCES`] order.
    pub neutrinos_per_s: [f64; 8],
}

/// Integrate the reactions over the structure (trapezoidal in radius).
pub fn burn(shells: &[Shell]) -> Burning {
    let mut total = Burning::default();
    let mut previous: Option<(f64, f64, f64, [f64; 8])> = None;
    for shell in shells {
        let r = rates(shell);
        let (pp_w, cno_w) = heat_w_m3(&r);
        let area = 4.0 * PI * shell.r_m * shell.r_m;
        let now = (
            shell.r_m,
            area * (pp_w + cno_w),
            area * cno_w,
            neutrino_rates(&r).map(|x| area * x),
        );
        if let Some(before) = previous {
            let half = 0.5 * (now.0 - before.0);
            total.luminosity_w += half * (before.1 + now.1);
            total.cno_w += half * (before.2 + now.2);
            for i in 0..8 {
                total.neutrinos_per_s[i] += half * (before.3[i] + now.3[i]);
            }
        }
        previous = Some(now);
    }
    total
}

/// The flux at distance `d_m` from an isotropic emission of `per_s`, per cm² per second.
pub fn flux_per_cm2_s(per_s: f64, d_m: f64) -> f64 {
    per_s / (4.0 * PI * d_m * d_m) / 1.0e4
}

/// The effective temperature of a sphere of radius `r_m` radiating `l_w`, K.
pub fn effective_temperature_k(l_w: f64, r_m: f64) -> f64 {
    sqrt(sqrt(l_w / (4.0 * PI * r_m * r_m * STEFAN_BOLTZMANN)))
}

/// The irradiance at distance `d_m` from a source of luminosity `l_w`, W m⁻².
pub fn irradiance_w_m2(l_w: f64, d_m: f64) -> f64 {
    l_w / (4.0 * PI * d_m * d_m)
}

/// Ideal gas plus radiation pressure of a fully ionized shell, Pa.
pub fn equation_of_state_pa(shell: &Shell) -> f64 {
    let t2 = shell.t_k * shell.t_k;
    (shell.ions + shell.electrons) * K_B * shell.t_k + 4.0 * STEFAN_BOLTZMANN / (3.0 * C) * t2 * t2
}
