//! `pow` and `ipow`: the deterministic power, in general and in the integer case.
//!
//! `pow(a, b)` is `exp(b·ln a)` with the sign and zero cases handled explicitly, because `ln` cannot see
//! them. `ipow` is exponentiation by squaring, exact in every multiply it makes.

use super::exp::exp;
use super::ln::ln;
use super::ops::note_op;

/// `a^b` for `a ≥ 0`, as `exp(b·ln a)`.
///
/// Relative error grows as `|b·ln a|·1e-16`, so very large exponents lose precision. That is stated
/// rather than hidden: the kernel uses this for mass ratios and scaling laws, never where an ulp of
/// `pow` would decide an outcome.
pub fn pow(a: f64, b: f64) -> f64 {
    note_op();
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if b == 0.0 {
        return 1.0;
    }
    if a == 0.0 {
        return if b > 0.0 { 0.0 } else { f64::INFINITY };
    }
    if a == 1.0 {
        return 1.0;
    }
    exp(b * ln(a))
}

/// `x^n` for a non-negative integer exponent, by repeated multiplication.
///
/// Exact for the small powers a basis needs and free of the host `powf`. It lives in the kernel because three
/// basis modules in `helicity-laws` had each written this same eleven-line loop: an integer power is arithmetic,
/// and arithmetic with no libm in it gets one home. It does not touch the operation counter, which exists to make
/// the *order of transcendental calls* observable and this function makes none.
pub fn ipow(x: f64, n: u32) -> f64 {
    let mut acc = 1.0;
    for _ in 0..n {
        acc *= x;
    }
    acc
}
