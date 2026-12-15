//! Hyperbolic sine and cosine, the two functions a hyperbolic orbit needs.
//!
//! The universal-variable Kepler solver uses these instead of `sin`/`cos` when `e > 1`. They are written as
//! combinations of `exp` rather than as series of their own: one implementation of `e^x`, not four.

use super::exp::exp;
use super::ops::note_op;
use super::support::{fabs, horner};

/// Hyperbolic cosine, `(eˣ + e⁻ˣ)/2`.
///
/// Needed by the universal-variable Kepler solver for hyperbolic orbits (`e > 1`), where the Stumpff
/// functions use `cosh`/`sinh` rather than `cos`/`sin`.
///
/// Built from [`exp`] rather than from a host call, so it inherits the determinism guarantee. The
/// naive form loses precision for small `x` because `eˣ` and `e⁻ˣ` are both near 1 and cancel in the
/// subtraction; `expm1` does not exist in `core`, so the small-argument branch uses the series
/// directly — accurate exactly where the cancellation would bite.
pub fn cosh(x: f64) -> f64 {
    note_op();
    if x.is_nan() {
        return f64::NAN;
    }
    let a = fabs(x);
    if a < 0.5 {
        // 1 + x²/2! + x⁴/4! + …: at |x| = 0.5 the first neglected term is ~2e-6 of 1, the next
        // ~1e-10, so six terms reach f64 resolution well inside this branch.
        let v = x * x;
        return 1.0
            + v * horner(
                &[
                    1.0 / 2.0,
                    1.0 / 24.0,
                    1.0 / 720.0,
                    1.0 / 40_320.0,
                    1.0 / 3_628_800.0,
                    1.0 / 479_001_600.0,
                ],
                v,
            );
    }
    let e = exp(a);
    0.5 * (e + 1.0 / e)
}

/// Hyperbolic sine, `(eˣ − e⁻ˣ)/2`.
///
/// Same reasoning as [`cosh`]: built from [`exp`], with a series branch near zero where the
/// subtraction of two near-equal values would otherwise destroy the result. `sinh` is odd, which the
/// tests check bitwise.
pub fn sinh(x: f64) -> f64 {
    note_op();
    if x.is_nan() {
        return f64::NAN;
    }
    let a = fabs(x);
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    if a < 0.5 {
        // x·(1 + x²/3! + x⁴/5! + …)
        let v = a * a;
        let series = a
            * (1.0
                + v * horner(
                    &[
                        1.0 / 6.0,
                        1.0 / 120.0,
                        1.0 / 5_040.0,
                        1.0 / 362_880.0,
                        1.0 / 39_916_800.0,
                        1.0 / 6_227_020_800.0,
                    ],
                    v,
                ));
        return sign * series;
    }
    let e = exp(a);
    sign * 0.5 * (e - 1.0 / e)
}
