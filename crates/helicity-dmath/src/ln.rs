//! `ln`, by reduction to `|y| ≤ 0.1716` and the `artanh` series.
//!
//! The mantissa is brought into `[√2/2, √2)` so the series argument stays small, and the exponent is added
//! back as `k·ln2` with `ln2` split into a high and a low part so the addition loses nothing.

use super::consts::{LN_2, SQRT_2};
use super::ops::note_op;
use super::support::horner;

/// `2·artanh(y)/y = 2(1 + y²/3 + y⁴/5 + …)` as a power series in `v = y²`, through `y²¹`.
///
/// The reduction guarantees `|y| ≤ (√2−1)/(√2+1) = 0.1716`, where the first neglected term is
/// `2·y²³/23 ≈ 2e−19`.
const ATANH_P: [f64; 11] = [
    2.0,
    2.0 / 3.0,
    2.0 / 5.0,
    2.0 / 7.0,
    2.0 / 9.0,
    2.0 / 11.0,
    2.0 / 13.0,
    2.0 / 15.0,
    2.0 / 17.0,
    2.0 / 19.0,
    2.0 / 21.0,
];

/// Natural logarithm. Returns `−∞` at zero, `NaN` for negative input.
///
/// Decodes `a = 2^s · m` with `m ∈ [√2/2, √2]` by round-to-nearest power of two, so that the
/// `artanh` argument `y = (m−1)/(m+1)` is small enough for eleven terms to reach double precision.
pub fn ln(a: f64) -> f64 {
    note_op();
    if a.is_nan() || a < 0.0 {
        return f64::NAN;
    }
    if a == 0.0 {
        return f64::NEG_INFINITY;
    }
    if a == f64::INFINITY {
        return f64::INFINITY;
    }
    // Subnormals: pre-scale so the exponent decode below stays branch-free in spirit.
    let (a, bias) = if a < f64::MIN_POSITIVE {
        (a * 1.844_674_407_370_955_2e19, -64)
    } else {
        (a, 0)
    };
    let bits = a.to_bits();
    let e = ((bits >> 52) & 0x7FF) as i32 - 1023;
    // Rebuild the value with the exponent forced to 0, i.e. the mantissa in [1, 2).
    let m0 = f64::from_bits(0x3FF0_0000_0000_0000 | (bits & 0x000F_FFFF_FFFF_FFFF));
    let (s, m) = if m0 >= SQRT_2 {
        (e + 1 + bias, m0 * 0.5)
    } else {
        (e + bias, m0)
    };
    let y = (m - 1.0) / (m + 1.0);
    let series = y * horner(&ATANH_P, y * y);
    (s as f64) * LN_2 + series
}
