//! Two slits: an amplitude sum, the fringe it makes, and the fringe recovered from counts.
//!
//! The intensity is `sinc²(β)·cos²(φ/2)` with `β = π a y/(λL)` the single-slit envelope and `φ = 2π d y/(λL)`
//! the two-slit phase. The claim B2 makes is not that this formula is right — it is that a detector counting
//! photons would see it, so the test does not check the formula against itself: it draws counts from it and
//! recovers the fringe spacing from the counts, which is what an experiment measures.
//!
//! The recovery is a periodogram: scan the trial spacing `f`, and take the one that maximises
//! `|Σ cⱼ e^{2πi yⱼ/f}|`. That is a fit to the data, with the grid resolution and the shot noise left in.

use core::f64::consts::PI;

use helicity_dmath::{cos, fabs, sin};

use crate::rng::Rng;

/// A two-slit setup. Lengths in metres.
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    /// Wavelength.
    pub lambda: f64,
    /// Centre-to-centre slit separation `d`.
    pub separation: f64,
    /// Width of each slit `a`.
    pub width: f64,
    /// Slit-to-screen distance `L`.
    pub distance: f64,
}

impl Setup {
    /// `λL/d`, the fringe spacing on the screen.
    pub fn fringe_spacing(&self) -> f64 {
        self.lambda * self.distance / self.separation
    }

    /// The intensity at screen position `y`, normalized to one at the centre.
    pub fn intensity(&self, y: f64) -> f64 {
        let scale = self.lambda * self.distance;
        let beta = PI * self.width * y / scale;
        let envelope = if fabs(beta) < 1e-12 {
            1.0
        } else {
            let s = sin(beta) / beta;
            s * s
        };
        let c = cos(PI * self.separation * y / scale);
        envelope * c * c
    }
}

/// Bin centres for `BINS` equal bins over `[-half_width, half_width]`.
fn centres<const BINS: usize>(half_width: f64) -> [f64; BINS] {
    let mut out = [0.0; BINS];
    let width = 2.0 * half_width / BINS as f64;
    for (i, y) in out.iter_mut().enumerate() {
        *y = -half_width + width * (i as f64 + 0.5);
    }
    out
}

/// Counts in `BINS` bins over `[-half_width, half_width]` from `n` photons drawn from the intensity.
pub fn counts<const BINS: usize>(
    setup: &Setup,
    rng: &mut Rng,
    n: usize,
    half_width: f64,
) -> [f64; BINS] {
    let ys = centres::<BINS>(half_width);
    let mut cdf = [0.0; BINS];
    let mut acc = 0.0;
    for (c, y) in cdf.iter_mut().zip(ys.iter()) {
        acc += setup.intensity(*y);
        *c = acc;
    }
    let mut out = [0.0; BINS];
    for _ in 0..n {
        let u = rng.next_f64() * acc;
        let mut lo = 0;
        let mut hi = BINS - 1;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if u < cdf[mid] {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        out[lo] += 1.0;
    }
    out
}

/// The spacing that best fits the counts: the periodogram maximum over a scan of ±10 % about `guess`.
pub fn recovered_spacing<const BINS: usize>(
    counts: &[f64; BINS],
    half_width: f64,
    guess: f64,
) -> f64 {
    let ys = centres::<BINS>(half_width);
    let mut best = 0.0;
    let mut best_at = guess;
    for step in 0..400 {
        let f = guess * (0.9 + 0.2 * step as f64 / 400.0);
        let mut re = 0.0;
        let mut im = 0.0;
        for (c, y) in counts.iter().zip(ys.iter()) {
            let phase = 2.0 * PI * y / f;
            re += c * cos(phase);
            im += c * sin(phase);
        }
        let mag = re * re + im * im;
        if mag > best {
            best = mag;
            best_at = f;
        }
    }
    best_at
}

#[cfg(test)]
mod tests {
    extern crate std;

    use helicity_dmath::fabs;

    use super::*;

    fn visible() -> Setup {
        Setup {
            lambda: 633e-9,
            separation: 1e-3,
            width: 1e-5,
            distance: 1.0,
        }
    }

    #[test]
    fn the_centre_is_the_brightest_point() {
        let s = visible();
        assert!(fabs(s.intensity(0.0) - 1.0) < 1e-15);
        assert!(s.intensity(s.fringe_spacing() / 2.0) < 1e-12);
    }

    #[test]
    fn the_fringe_spacing_is_lambda_l_over_d() {
        let s = visible();
        assert!(fabs(s.fringe_spacing() - 6.33e-4) < 1e-17);
    }

    #[test]
    fn the_fringe_spacing_is_recovered_from_counts() {
        let s = visible();
        let half = 12.0 * s.fringe_spacing();
        let mut rng = Rng::new(0xF1_11E);
        let c = counts::<400>(&s, &mut rng, 200_000, half);
        let f = recovered_spacing(&c, half, s.fringe_spacing());
        let rel = fabs(f - s.fringe_spacing()) / s.fringe_spacing();
        // The scan is 400 points over 20 per cent, so the grid alone is 5e-4; shot noise at 2×10⁵ photons is
        // smaller. 2 per cent is a gate that a broken amplitude sum fails and a correct one passes with room.
        assert!(rel < 2e-2, "recovered {} rel {:e}", f, rel);
    }

    #[test]
    fn the_envelope_zeros_the_pattern_where_the_slit_width_says() {
        // a = d/2: the envelope's first zero, at y = λL/a, lands exactly on the second-order fringe. That is a
        // prediction of the width, not of the separation, and it is the part a pure cos² model gets wrong.
        let mut s = visible();
        s.width = s.separation / 2.0;
        let zero = s.lambda * s.distance / s.width;
        assert!(fabs(zero - 2.0 * s.fringe_spacing()) < 1e-15);
        assert!(fabs(s.intensity(zero)) < 1e-20);
        assert!(s.intensity(s.fringe_spacing()) > 0.1);
    }
}
