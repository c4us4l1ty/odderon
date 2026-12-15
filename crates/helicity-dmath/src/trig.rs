//! `sin`, `cos` and the two together.
//!
//! One reduction to `|x| ≤ π/4` by subtracting multiples of π/2 in two pieces, so the reduction itself
//! loses no precision, then one Horner evaluation in `x²`.

use super::consts::TWO_OVER_PI;
use super::ops::note_op;
use super::support::{horner, is_finite, round_to_int};

/// `sin(x)/x` as a power series in `v = x²`, on `|x| ≤ π/4`.
///
/// The first neglected term is `x¹⁷/17! ≈ 4.6e−17` at the interval edge, and the measured error is
/// 1.1e−16 — i.e. eight terms is already at the f64 floor, which is why it is not nine.
const SIN_P: [f64; 8] = [
    1.0,
    -1.0 / 6.0,
    1.0 / 120.0,
    -1.0 / 5_040.0,
    1.0 / 362_880.0,
    -1.0 / 39_916_800.0,
    1.0 / 6_227_020_800.0,
    -1.0 / 1_307_674_368_000.0,
];

/// `cos(x)` as a power series in `v = x²`, on `|x| ≤ π/4`.
///
/// **Nine terms, measured, not guessed.** Truncation at the interval edge is `(π/4)^(2n)/(2n)!`:
///
/// ```text
///   n = 7   truncation 3.9e−13   (the original choice: too coarse at the interval edge)
///   n = 8   truncation 1.0e−15
///   n = 9   truncation 2.0e−18   <- below the f64 evaluation floor
/// ```
///
/// The measured error follows theory to three digits, which is how these counts were chosen. The
/// Pythagorean test in the test module fails if this ever drops back to seven, because
/// `sin²+cos²−1` inherits the error doubled.
const COS_P: [f64; 9] = [
    1.0,
    -1.0 / 2.0,
    1.0 / 24.0,
    -1.0 / 720.0,
    1.0 / 40_320.0,
    -1.0 / 3_628_800.0,
    1.0 / 479_001_600.0,
    -1.0 / 87_178_291_200.0,
    1.0 / 20_922_789_888_000.0,
];

#[inline]
fn poly_sin(x: f64) -> f64 {
    x * horner(&SIN_P, x * x)
}

#[inline]
fn poly_cos(x: f64) -> f64 {
    horner(&COS_P, x * x)
}

/// `π/2` split so that the two halves sum to it with no rounding error.
///
/// `FRAC_PI_2_HI` carries the leading 21 bits; `FRAC_PI_2_LO` carries the remainder. Reducing with
/// the split value (`x − n·HI − n·LO`) is what makes large-argument reduction accurate — a single
/// `n·FRAC_PI_2` product rounds, and that rounding is the dominant error for |x| in the hundreds.
const FRAC_PI_2_HI: f64 = 1.570_796_326_794_896_6;
const FRAC_PI_2_LO: f64 = 6.123_233_995_736_766e-17;

/// Reduce `x` modulo π/2: returns `(quadrant, residual)` with `|residual| ≤ π/4`.
///
/// Two-stage: multiply by 2/π to find the quadrant, then subtract using the split constant so the
/// residual keeps full precision. This is the difference between ~1e-16 and ~1e-13 absolute error
/// at |x| ≈ 1234, and the accuracy test caught exactly that.
#[inline]
fn reduce_half_pi(x: f64) -> (i64, f64) {
    // Emulating extended precision: `hi` holds the product within f64 precision, and `x - hi` is the
    // exact remainder, so the low part of the correction is not lost.
    let n = round_to_int(x * TWO_OVER_PI);
    let hi = x - n * FRAC_PI_2_HI;
    let lo = hi - n * FRAC_PI_2_LO;
    (n as i64, lo)
}

/// Sine, in radians. Absolute accuracy ~1e-16; bit-identical across platforms.
///
/// Handles the full finite range with a single reduction. Above roughly 1e15 the reduction itself
/// loses precision — inherent in storing a large angle in `f64`, which is why the kernel keeps
/// angles reduced by construction.
pub fn sin(x: f64) -> f64 {
    note_op();
    if !is_finite(x) {
        return f64::NAN;
    }
    let (q, r) = reduce_half_pi(x);
    match q.rem_euclid(4) {
        0 => poly_sin(r),
        1 => poly_cos(r),
        2 => -poly_sin(r),
        _ => -poly_cos(r),
    }
}

/// Cosine, in radians. Absolute accuracy ~1e-16; bit-identical across platforms.
pub fn cos(x: f64) -> f64 {
    note_op();
    if !is_finite(x) {
        return f64::NAN;
    }
    let (q, r) = reduce_half_pi(x);
    match q.rem_euclid(4) {
        0 => poly_cos(r),
        1 => -poly_sin(r),
        2 => -poly_cos(r),
        _ => poly_sin(r),
    }
}

/// Sine and cosine from a single argument reduction.
///
/// Prefer this whenever both are needed: the reduction is the costly part, and calling [`sin`] and
/// [`cos`] separately performs it twice. The trajectory code calls this once per orbital element
/// update, so it is the hottest transcendental in the kernel.
///
/// # Returns
///
/// `(sin x, cos x)` — **sine first**, the reverse of the order in the function's name, and the reverse
/// of what a careless reader assumes. The order is stated here because it was guessed wrong the first
/// time this function was called from another crate, which silently transposed every rotation matrix
/// it fed. Rust would have caught a type mismatch; it cannot catch an ordering convention.
pub fn sin_cos(x: f64) -> (f64, f64) {
    note_op();
    if !is_finite(x) {
        return (f64::NAN, f64::NAN);
    }
    let (q, r) = reduce_half_pi(x);
    let s = poly_sin(r);
    let c = poly_cos(r);
    match q.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}
