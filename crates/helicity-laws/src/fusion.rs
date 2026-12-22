//! Charged-particle reactions of hydrogen burning: the Gamow-peak integral over a measured S-factor, weak
//! (Salpeter) screening, and the two weak captures that have no S-factor.
//!
//! S-factors: Solar Fusion III (Acharya et al., Rev. Mod. Phys. 97, 035002, 2025; arXiv:2405.06470), Table I.
//! ⁷Be electron capture and the pep/pp coefficient: Solar Fusion II (Adelberger et al., Rev. Mod. Phys. 83, 195,
//! 2011).
//! Nuclear masses are AME2020 atomic masses less `Z` electrons.

use helicity_dmath::{exp, fmax, pow, sqrt, PI};
use helicity_units::constants::{
    Measured, ALPHA_INV, ATOMIC_MASS_UNIT, C, ELEMENTARY_CHARGE, H_BAR, K_B, M_E, N_A,
};
use helicity_units::isotope::{BE7, C12, C13, H1, HE3, HE4, N14, N15, O16};

/// One MeV in joules.
pub const MEV_J: f64 = ELEMENTARY_CHARGE * 1.0e6;
/// One barn in square metres.
pub const BARN_M2: f64 = 1.0e-28;

/// `S(E) = S(0) + S′(0) E + ½ S″(0) E²`, with `E` in MeV and `S` in MeV·b.
#[derive(Clone, Copy, Debug)]
pub struct SFactor {
    /// `S(0)`, MeV·b, with its recommended uncertainty.
    pub s0: Measured,
    /// `S′(0)`, b.
    pub s1: f64,
    /// `S″(0)`, b/MeV.
    pub s2: f64,
}

impl SFactor {
    /// The S-factor at `e_mev`, never negative.
    pub fn at(&self, e_mev: f64) -> f64 {
        fmax(
            self.s0.value() + e_mev * (self.s1 + 0.5 * self.s2 * e_mev),
            0.0,
        )
    }
}

/// One entrance channel: charges, nuclear masses (u), and the S-factor.
#[derive(Clone, Copy, Debug)]
pub struct Channel {
    /// Charge number of the first nucleus.
    pub z1: f64,
    /// Charge number of the second.
    pub z2: f64,
    /// Nuclear mass of the first, u.
    pub m1_u: f64,
    /// Nuclear mass of the second, u.
    pub m2_u: f64,
    /// The measured S-factor.
    pub s: SFactor,
}

/// Atomic mass less `z` electrons, u. The electron binding neglected here shifts ⟨σv⟩ by < 10⁻⁵.
const fn nuclear(atomic_u: f64, z: f64) -> f64 {
    atomic_u - z * (M_E.value() / ATOMIC_MASS_UNIT.value())
}

const fn s(s0: f64, fractional: f64, s1: f64, s2: f64) -> SFactor {
    SFactor {
        s0: Measured::new(s0, s0 * fractional, "solar-fusion-iii", "2025"),
        s1,
        s2,
    }
}

const fn channel(z1: f64, a: f64, z2: f64, b: f64, s: SFactor) -> Channel {
    Channel {
        z1,
        z2,
        m1_u: nuclear(a, z1),
        m2_u: nuclear(b, z2),
        s,
    }
}

/// p(p,e⁺ν)d.
pub const PP: Channel = channel(
    1.0,
    H1.value(),
    1.0,
    H1.value(),
    s(4.09e-25, 0.015, 4.499e-24, 9.898e-23),
);
/// ³He(³He,2p)⁴He.
pub const HE3_HE3: Channel = channel(
    2.0,
    HE3.value(),
    2.0,
    HE3.value(),
    s(5.21, 0.0226, -4.90, 22.42),
);
/// ³He(α,γ)⁷Be.
pub const HE3_HE4: Channel = channel(
    2.0,
    HE3.value(),
    2.0,
    HE4.value(),
    s(5.61e-4, 0.0507, -3.029e-4, 0.0),
);
/// ³He(p,e⁺ν)⁴He (hep).
pub const HEP: Channel = channel(
    2.0,
    HE3.value(),
    1.0,
    H1.value(),
    s(8.6e-23, 0.302, 0.0, 0.0),
);
/// ⁷Be(p,γ)⁸B.
pub const BE7_P: Channel = channel(
    4.0,
    BE7.value(),
    1.0,
    H1.value(),
    s(2.05e-5, 0.0341, 0.0, 0.0),
);
/// ¹²C(p,γ)¹³N.
pub const C12_P: Channel = channel(
    6.0,
    C12,
    1.0,
    H1.value(),
    s(1.44e-3, 0.0417, 2.71e-3, 3.74e-2),
);
/// ¹³C(p,γ)¹⁴N.
pub const C13_P: Channel = channel(
    6.0,
    C13.value(),
    1.0,
    H1.value(),
    s(6.1e-3, 0.0656, 1.04e-2, 9.20e-2),
);
/// ¹⁴N(p,γ)¹⁵O, the CNO bottleneck.
pub const N14_P: Channel = channel(
    7.0,
    N14.value(),
    1.0,
    H1.value(),
    s(1.68e-3, 0.084, 0.0, 0.0),
);
/// ¹⁵N(p,α)¹²C.
pub const N15_PA: Channel = channel(
    7.0,
    N15.value(),
    1.0,
    H1.value(),
    s(73.0, 0.0685, 3.37e2, 1.32e4),
);
/// ¹⁶O(p,γ)¹⁷F.
pub const O16_P: Channel = channel(
    8.0,
    O16.value(),
    1.0,
    H1.value(),
    s(1.092e-2, 0.0403, -4.9e-2, 3.11e-1),
);

impl Channel {
    /// Reduced mass, kg.
    pub fn reduced_mass_kg(&self) -> f64 {
        self.m1_u * self.m2_u / (self.m1_u + self.m2_u) * ATOMIC_MASS_UNIT.value()
    }

    /// The Gamow energy `E_G = 2μc²(παZ₁Z₂)²`, J: the barrier penetrability is `exp(−√(E_G/E))`.
    pub fn gamow_energy_j(&self) -> f64 {
        let x = PI * self.z1 * self.z2 / ALPHA_INV.value();
        2.0 * self.reduced_mass_kg() * C * C * x * x
    }

    /// The most probable reaction energy at temperature `t`, J: `(E_G (kT)² / 4)^⅓`.
    pub fn gamow_peak_j(&self, t: f64) -> f64 {
        let kt = K_B * t;
        pow(0.25 * self.gamow_energy_j() * kt * kt, 1.0 / 3.0)
    }

    /// The Maxwellian reaction rate coefficient ⟨σv⟩, m³ s⁻¹, at temperature `t` K (zero for `t ≤ 0`).
    ///
    /// `⟨σv⟩ = √(8/(πμ)) (kT)^(−3/2) ∫ S(E) exp(−E/kT − √(E_G/E)) dE`, by Simpson's rule over the Gamow peak.
    pub fn sigma_v(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        const N: usize = 240;
        let kt = K_B * t;
        let e_g = self.gamow_energy_j();
        let e0 = self.gamow_peak_j(t);
        let width = 4.0 * sqrt(e0 * kt / 3.0);
        let lo = fmax(e0 - 5.0 * width, 1.0e-3 * e0);
        let hi = e0 + 7.0 * width;
        let h = (hi - lo) / N as f64;
        let mut sum = 0.0;
        for i in 0..=N {
            let e = lo + h * i as f64;
            let weight = if i == 0 || i == N {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            sum += weight * self.s.at(e / MEV_J) * exp(-e / kt - sqrt(e_g / e));
        }
        let integral = sum * h / 3.0 * MEV_J * BARN_M2;
        sqrt(8.0 / (PI * self.reduced_mass_kg())) * integral / (kt * sqrt(kt))
    }
}

/// Salpeter's weak-screening enhancement `exp(Z₁Z₂ α ħc / (λ_D kT))`, with the Debye length from
/// `charge_sum = Σ nᵢ Zᵢ (Zᵢ + 1)` per m³ (ions and electrons). Electron degeneracy, a ~2% change of the
/// exponent at the solar centre, is neglected.
pub fn screening(z1: f64, z2: f64, charge_sum: f64, t: f64) -> f64 {
    let kt = K_B * t;
    let alpha_hbar_c = H_BAR * C / ALPHA_INV.value();
    let inverse_debye = sqrt(4.0 * PI * alpha_hbar_c * charge_sum / kt);
    exp(z1 * z2 * alpha_hbar_c * inverse_debye / kt)
}

/// `ρ/μ_e` in g cm⁻³ (electron moles per cm³), the density variable of the capture formulae.
fn rho_over_mu_e(electrons_m3: f64) -> f64 {
    electrons_m3 / N_A / 1.0e6
}

/// ⁷Be electron capture (bound and continuum), s⁻¹:
/// `5.60×10⁻⁹ (ρ/μ_e) T₆^(−1/2) [1 + 0.004 (T₆ − 16)]` (Solar Fusion II).
pub fn be7_capture_per_s(electrons_m3: f64, t: f64) -> f64 {
    let t6 = t / 1.0e6;
    5.60e-9 * rho_over_mu_e(electrons_m3) / sqrt(t6) * (1.0 + 0.004 * (t6 - 16.0))
}

/// The ratio of the pep to the pp reaction rate:
/// `1.130×10⁻⁴ (ρ/μ_e) T₆^(−1/2) (1 + 0.02 T₆)` (Bahcall, *Neutrino Astrophysics*, eq. 3.17, with the Solar
/// Fusion II coefficient).
pub fn pep_over_pp(electrons_m3: f64, t: f64) -> f64 {
    let t6 = t / 1.0e6;
    1.130e-4 * rho_over_mu_e(electrons_m3) / sqrt(t6) * (1.0 + 0.02 * t6)
}
