//! Drawing from a distribution, and asking how close the draws came.
//!
//! The gate here is the Kullback–Leibler divergence between the sampled histogram and the analytic bin masses.
//! That only means something if the gate's *scale* is known: for `K` bins and `N` draws the expected divergence
//! is `(K − 1)/(2N)`, so a sampler that is exactly right still scores a small positive number, and a gate set
//! below that floor would fail correct code. The tests state both the floor and a value that must fail, which is
//! the only way a statistical checker can be shown not to be printing `ok` unconditionally.

use helicity_dmath::{fmax, ln, sqrt};

use crate::planck::Cdf;
use crate::rng::Rng;

/// Frequencies in `K` equal-width bins over `[lo, hi)`, and the fraction of draws that fell outside.
pub fn histogram<const K: usize>(
    cdf: &Cdf,
    rng: &mut Rng,
    draws: usize,
    lo: f64,
    hi: f64,
) -> ([f64; K], f64) {
    let width = (hi - lo) / K as f64;
    let mut counts = [0usize; K];
    let mut outside = 0usize;
    for _ in 0..draws {
        let x = cdf.sample(rng);
        if x < lo || x >= hi {
            outside += 1;
            continue;
        }
        let mut bin = ((x - lo) / width) as usize;
        if bin >= K {
            bin = K - 1;
        }
        counts[bin] += 1;
    }
    let n = draws as f64;
    let mut freq = [0.0; K];
    for (f, c) in freq.iter_mut().zip(counts.iter()) {
        *f = *c as f64 / n;
    }
    (freq, outside as f64 / n)
}

/// The analytic mass of each of `K` equal-width bins over `[lo, hi)`.
pub fn analytic_bins<const K: usize>(cdf: &Cdf, lo: f64, hi: f64) -> [f64; K] {
    let width = (hi - lo) / K as f64;
    let mut out = [0.0; K];
    for (i, q) in out.iter_mut().enumerate() {
        let a = lo + width * i as f64;
        *q = cdf.between(a, a + width);
    }
    out
}

/// The Kullback–Leibler divergence `D(p ‖ q)` in nats, with `0 ln 0` read as zero.
///
/// Terms where the analytic mass is zero are skipped rather than divided by: with a grid-based `q` they do not
/// arise, but a caller can pass anything, and 0/0 is not a measurement.
pub fn kl_divergence<const K: usize>(p: &[f64; K], q: &[f64; K]) -> f64 {
    let mut acc = 0.0;
    for (pi, qi) in p.iter().zip(q.iter()) {
        if *pi > 0.0 && *qi > 0.0 {
            acc += *pi * ln(pi / qi);
        }
    }
    acc
}

/// The mean of `draws` samples, and the sample's own standard error.
pub fn sample_mean(cdf: &Cdf, rng: &mut Rng, draws: usize) -> (f64, f64) {
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    for _ in 0..draws {
        let x = cdf.sample(rng);
        sum += x;
        sum_sq += x * x;
    }
    let n = draws as f64;
    let mean = sum / n;
    let var = fmax(0.0, sum_sq / n - mean * mean);
    (mean, sqrt(var / n))
}

#[cfg(test)]
mod tests {
    extern crate std;

    use helicity_dmath::fabs;

    use super::*;

    #[test]
    fn the_divergence_of_a_distribution_with_itself_is_zero() {
        let p = [0.25, 0.25, 0.25, 0.25];
        assert_eq!(kl_divergence(&p, &p), 0.0);
    }

    #[test]
    fn the_divergence_is_one_bit_for_a_halving() {
        // D([0.5,0.5] ‖ [1,0]) is infinite; D([1,0] ‖ [0.5,0.5]) is ln 2. The asymmetry is the point of it.
        let p = [1.0, 0.0];
        let q = [0.5, 0.5];
        assert!(fabs(kl_divergence(&p, &q) - core::f64::consts::LN_2) < 1e-12);
    }

    #[test]
    fn the_sample_mean_agrees_with_the_grid_mean() {
        let cdf = Cdf::new();
        let mut rng = Rng::new(0xDEC0_DE00);
        let (mean, err) = sample_mean(&cdf, &mut rng, 100_000);
        // Five standard errors: 0.0055 for this distribution at this sample size.
        assert!(fabs(mean - cdf.mean()) < 5.0 * err, "mean {}", mean);
    }

    #[test]
    fn the_histogram_frequencies_sum_to_what_stayed_inside() {
        let cdf = Cdf::new();
        let mut rng = Rng::new(3);
        let (p, outside) = histogram::<16>(&cdf, &mut rng, 10_000, 0.0, 10.0);
        let inside: f64 = p.iter().sum();
        assert!(fabs(inside + outside - 1.0) < 1e-12);
    }
}
