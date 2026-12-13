//! The Planck spectrum, treated as a distribution rather than as a formula to quote.
//!
//! `docs/BLOCKS.md` B2's exit condition is that distributions pass a KL gate against the analytic form, which
//! means the code has to be able to *draw* from one. This file supplies the analytic side: the shape
//! `x³/(eˣ − 1)`, its cumulative integral on a fixed grid, its mode solved by bisection, and the two numbers the
//! quadrature can be held to — the total, which is `π⁴/15`, and the mean, which is not a closed form at all.
//!
//! One approximation is used one way: a trapezoid sum on a 1000-step grid over `x ∈ [0, 40]`. The sampler inverts
//! that same sum, the analytic bin masses come from it, and the test holds it to `π⁴/15` at 10⁻⁸. Nothing else
//! in the file integrates anything.

use helicity_dmath::{exp, pow};
use helicity_units::constants::{H, K_B};

/// Upper edge of the grid, in units of `x = hν/kT`. `e⁻⁴⁰` is 4×10⁻¹⁸: the tail is gone to machine precision.
pub const X_MAX: f64 = 40.0;

/// Grid steps between zero and [`X_MAX`]. Trapezoid on a smooth integrand: the total lands on `π⁴/15` to 1.6×10⁻⁹.
pub const GRID: usize = 1000;

/// The Planck shape `x³/(eˣ − 1)`, with the origin's removable singularity taken by its series.
///
/// Below 10⁻³ the two leading terms of `x³/(eˣ − 1) = x²(1 − x/2 + x²/12 − …)` are already exact to 10⁻¹⁰; at
/// the origin the naive expression is 0/0.
pub fn shape(x: f64) -> f64 {
    if x < 1e-3 {
        return x * x * (1.0 - 0.5 * x);
    }
    pow(x, 3.0) / (exp(x) - 1.0)
}

/// The mode of [`shape`]: the root of `3(1 − e⁻ˣ) = x`, bisected from a bracket that holds no other root.
///
/// `2.821 439 372…`, the number behind "160.23 GHz" — solved here, not quoted.
pub fn peak_x() -> f64 {
    let mut lo = 2.0;
    let mut hi = 4.0;
    for _ in 0..80 {
        let m = 0.5 * (lo + hi);
        // f(x) = 3(1 − e⁻ˣ) − x is *decreasing*: f(2) = +0.59, f(3) = −0.15. So f(m) > 0 puts the root above m.
        // Getting this branch backwards moves `lo` past the root on every step and returns the top of the
        // bracket — which is how this was found: the CMB peak row came out at exactly 4.0 k T / h and failed its
        // gate by 41 per cent.
        if 3.0 * (1.0 - exp(-m)) - m > 0.0 {
            lo = m;
        } else {
            hi = m;
        }
    }
    0.5 * (lo + hi)
}

/// The frequency at which a Planck spectrum at temperature `t` peaks, Hz: `hν = x_peak · kT`.
pub fn peak_frequency_hz(t: f64) -> f64 {
    peak_x() * K_B * t / H
}

/// The cumulative distribution of [`shape`] over `[0, X_MAX]`, normalized, with the raw total and mean kept.
///
/// Copyable and 16 kB: it lives on the stack, because this crate has no allocator and intends to keep it that way.
#[derive(Clone, Copy)]
pub struct Cdf {
    cdf: [f64; GRID + 1],
    mass: f64,
    mean: f64,
}

impl Default for Cdf {
    fn default() -> Cdf {
        Cdf::new()
    }
}

impl Cdf {
    /// Build the grid. The only integration in the module.
    #[allow(clippy::needless_range_loop)] // the trapezoid reads two neighbouring grid points, by index
    pub fn new() -> Cdf {
        let dx = X_MAX / GRID as f64;
        let mut cdf = [0.0; GRID + 1];
        let mut acc = 0.0;
        let mut first = 0.0;
        for i in 1..=GRID {
            let x0 = dx * (i - 1) as f64;
            let x1 = dx * i as f64;
            let f0 = shape(x0);
            let f1 = shape(x1);
            acc += 0.5 * (f0 + f1) * dx;
            first += 0.5 * (x0 * f0 + x1 * f1) * dx;
            cdf[i] = acc;
        }
        let mass = acc;
        let mean = first / mass;
        for c in cdf.iter_mut() {
            *c /= mass;
        }
        Cdf { cdf, mass, mean }
    }

    /// The raw integral of [`shape`] over the grid. `π⁴/15 = 6.493 939 402…`, which a test holds it to.
    pub fn mass(&self) -> f64 {
        self.mass
    }

    /// The mean of `x`, from the same trapezoid.
    pub fn mean(&self) -> f64 {
        self.mean
    }

    /// The cumulative probability at `x`, linearly interpolated between grid points.
    pub fn at(&self, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= X_MAX {
            return 1.0;
        }
        let t = x / (X_MAX / GRID as f64);
        let j = t as usize;
        let frac = t - j as f64;
        self.cdf[j] + frac * (self.cdf[j + 1] - self.cdf[j])
    }

    /// The probability mass between `lo` and `hi`.
    pub fn between(&self, lo: f64, hi: f64) -> f64 {
        self.at(hi) - self.at(lo)
    }

    /// Draw one `x` by inverting the cumulative distribution: binary search, then linear interpolation inside the
    /// bracket. The draws are exact to the grid, which is why the analytic bins use the same grid.
    pub fn sample(&self, rng: &mut crate::rng::Rng) -> f64 {
        let u = rng.next_f64();
        let mut lo = 0;
        let mut hi = GRID;
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.cdf[mid] <= u {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let span = self.cdf[hi] - self.cdf[lo];
        let frac = if span > 0.0 {
            (u - self.cdf[lo]) / span
        } else {
            0.0
        };
        (X_MAX / GRID as f64) * (lo as f64 + frac)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::f64::consts::PI;

    use helicity_dmath::fabs;

    use super::*;

    #[test]
    fn the_total_is_pi_four_over_fifteen() {
        // The one closed form this quadrature can be held to: ∫₀^∞ x³/(eˣ−1) dx = π⁴/15.
        let cdf = Cdf::new();
        let exact = PI * PI * PI * PI / 15.0;
        let rel = fabs(cdf.mass() - exact) / exact;
        assert!(rel < 1e-8, "mass {:e} rel {:e}", cdf.mass(), rel);
    }

    #[test]
    fn the_mode_bisection_brackets_the_root() {
        // A bracket, not a restatement: if the bisection stops early it lands on an end point, and the end point
        // is the one number this test can name without repeating the solve.
        let x = peak_x();
        assert!(
            x > 2.8 && x < 2.85,
            "peak_x {} exp(-3) {} exp(-4) {} hz {} k {} h {}",
            x,
            exp(-3.0),
            exp(-4.0),
            peak_frequency_hz(2.725_48),
            K_B,
            H
        );
    }

    #[test]
    fn the_mode_solves_its_own_equation() {
        // d/dx [x³/(eˣ−1)] = 0  ⇔  3(1 − e⁻ˣ) = x, and there is one root above zero.
        let x = peak_x();
        assert!(fabs(3.0 * (1.0 - exp(-x)) - x) < 1e-12);
        assert!(fabs(x - 2.821_439_372) < 1e-9);
    }

    #[test]
    fn the_peak_frequency_of_the_cmb_is_160_ghz() {
        let ghz = peak_frequency_hz(2.725_48) / 1e9;
        assert!(fabs(ghz - 160.23) < 0.01, "got {} GHz", ghz);
    }

    #[test]
    fn the_mean_of_the_shape_is_what_the_quadrature_says() {
        // 3.8322…: no closed form worth quoting, so the sampler is checked against the grid, and the grid against
        // the closed form of its total above.
        let cdf = Cdf::new();
        assert!(fabs(cdf.mean() - 3.8322) < 1e-3);
    }

    #[test]
    fn the_sampler_reproduces_the_distribution() {
        use crate::ensemble::{analytic_bins, histogram, kl_divergence};
        use crate::rng::Rng;

        let cdf = Cdf::new();
        let mut rng = Rng::new(0x5EED_1234);
        let draws = 100_000;
        let (p, outside) = histogram::<48>(&cdf, &mut rng, draws, 0.0, 12.0);
        let q = analytic_bins::<48>(&cdf, 0.0, 12.0);
        let kl = kl_divergence(&p, &q);
        // 48 bins, 10⁵ draws: E[KL] = 47/(2·10⁵) = 2.35×10⁻⁴. The gate is three times that; a uniform sampler
        // fails it by orders of magnitude, which `the_kl_gate_can_fail` asserts rather than asserts-in-prose.
        assert!(kl < 7.1e-4, "KL {:e}", kl);
        assert!(outside < 5e-3, "outside {}", outside);
    }

    #[test]
    fn the_kl_gate_can_fail() {
        use crate::ensemble::{analytic_bins, kl_divergence};

        let cdf = Cdf::new();
        let q = analytic_bins::<48>(&cdf, 0.0, 12.0);
        let flat = [1.0 / 48.0; 48];
        assert!(kl_divergence(&flat, &q) > 7.1e-4);
    }

    #[test]
    fn sampling_is_reproducible_from_the_seed() {
        let cdf = Cdf::new();
        let mut a = crate::rng::Rng::new(11);
        let mut b = crate::rng::Rng::new(11);
        let mut c = crate::rng::Rng::new(12);
        let xa = cdf.sample(&mut a);
        let xb = cdf.sample(&mut b);
        let xc = cdf.sample(&mut c);
        assert_eq!(xa.to_bits(), xb.to_bits());
        assert_ne!(xa.to_bits(), xc.to_bits());
    }
}
