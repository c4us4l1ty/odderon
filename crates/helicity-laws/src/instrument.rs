//! M6, instruments: what a player reads, with the noise a real instrument has. Readings are reproducible from the
//! seed of the [`Rng`] that draws the noise.

use crate::planck::Cdf;
use crate::rng::Rng;
use helicity_dmath::{cos, exp, ln, sqrt, PI};
use helicity_units::constants::{C, H, K_B};

/// A standard normal draw (Box–Muller).
pub fn standard_normal(rng: &mut Rng) -> f64 {
    let u = 1.0 - rng.next_f64();
    let v = rng.next_f64();
    sqrt(-2.0 * ln(u)) * cos(2.0 * PI * v)
}

/// A Poisson count of mean `mean`: Knuth's product for small means, the normal approximation above 30.
pub fn poisson(mean: f64, rng: &mut Rng) -> u64 {
    if mean <= 0.0 {
        return 0;
    }
    if mean > 30.0 {
        let x = mean + sqrt(mean) * standard_normal(rng) + 0.5;
        return if x < 0.0 { 0 } else { x as u64 };
    }
    let limit = exp(-mean);
    let (mut count, mut product) = (0u64, rng.next_f64());
    while product > limit {
        count += 1;
        product *= rng.next_f64();
    }
    count
}

/// One reading with its standard uncertainty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The measured value.
    pub value: f64,
    /// Its one-sigma noise.
    pub sigma: f64,
}

/// A bolometer: an absorber behind an aperture, limited by its noise-equivalent power.
#[derive(Clone, Copy, Debug)]
pub struct Bolometer {
    /// Aperture area, m².
    pub aperture_m2: f64,
    /// Fraction of the incident power absorbed.
    pub absorptance: f64,
    /// Noise-equivalent power, W Hz^(−½).
    pub nep_w_per_rthz: f64,
}

impl Bolometer {
    /// The irradiance read after integrating for `seconds`, W m⁻² (bandwidth `1/2τ`).
    pub fn read(&self, irradiance_w_m2: f64, seconds: f64, rng: &mut Rng) -> Reading {
        let gain = self.aperture_m2 * self.absorptance;
        let noise = self.nep_w_per_rthz * sqrt(0.5 / seconds);
        let power = gain * irradiance_w_m2 + noise * standard_normal(rng);
        Reading {
            value: power / gain,
            sigma: noise / gain,
        }
    }
}

/// `L_G = W₀/c²`, the rate by which a clock on the geoid runs slow against geocentric coordinate time (a defining
/// constant: IAU 2000 Resolution B1.9).
pub const L_G: f64 = 6.969_290_134e-10;

/// The fractional rate, against coordinate time, of a clock at distance `r_m` from a body of `gm` (m³ s⁻²) moving
/// with speed squared `v2`, to first order: `−(GM/r + v²/2)/c²`.
pub fn clock_rate(gm: f64, r_m: f64, v2: f64) -> f64 {
    -(gm / r_m + 0.5 * v2) / (C * C)
}

/// An atomic clock with white frequency noise: Allan deviation `allan_1s / √τ`.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    /// Allan deviation at 1 s.
    pub allan_1s: f64,
}

impl Clock {
    /// The fractional frequency offset read after averaging for `seconds`.
    pub fn read(&self, offset: f64, seconds: f64, rng: &mut Rng) -> Reading {
        let sigma = self.allan_1s / sqrt(seconds);
        Reading {
            value: offset + sigma * standard_normal(rng),
            sigma,
        }
    }
}

/// The part of a blackbody's irradiance `total` at temperature `t` between wavelengths `lo_m` and `hi_m`.
pub fn blackbody_band(cdf: &Cdf, total: f64, t: f64, lo_m: f64, hi_m: f64) -> f64 {
    let x = |wavelength: f64| H * C / (wavelength * K_B * t);
    total * cdf.between(x(hi_m), x(lo_m))
}

/// The temperature of the blackbody whose band shape best fits spectrometer readings `(lo_m, hi_m, W m⁻²)`:
/// golden-section search on the squared residual, each model scaled to the readings' total.
pub fn fit_temperature(cdf: &Cdf, bands: &[(f64, f64, f64)], lo_k: f64, hi_k: f64) -> f64 {
    let measured: f64 = bands.iter().map(|b| b.2).sum();
    let misfit = |t: f64| {
        let model: f64 = bands
            .iter()
            .map(|b| blackbody_band(cdf, 1.0, t, b.0, b.1))
            .sum();
        bands
            .iter()
            .map(|b| {
                let d = b.2 - measured * blackbody_band(cdf, 1.0, t, b.0, b.1) / model;
                d * d
            })
            .sum::<f64>()
    };
    let golden = 0.618_033_988_749_894_9;
    let (mut a, mut b) = (lo_k, hi_k);
    for _ in 0..60 {
        let c = b - golden * (b - a);
        let d = a + golden * (b - a);
        if misfit(c) < misfit(d) {
            b = d;
        } else {
            a = c;
        }
    }
    0.5 * (a + b)
}
