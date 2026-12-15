//! `exp`, by reduction to `|r| ≤ ln2/2` and a fourteen-term series.
//!
//! Fourteen is measured, not guessed: the truncation error `|r|^n/n!` peaks at the interval edge, and the
//! table is the shortest one that lands at the f64 floor there.

use super::consts::{LN_2_HI, LN_2_LO, LOG2_E};
use super::ops::note_op;
use super::support::{horner, ldexp, round_to_int};

/// `exp(r)` as a power series, on `|r| ≤ ln2/2 = 0.3466`.
///
/// **Fourteen terms, and the count was measured rather than guessed.** The truncation error is
/// `|r|^n / n!`, which peaks at the interval edge, so the number of terms is a fact about the
/// interval, not a matter of taste:
///
/// ```text
///   n = 10   truncation 6.9e−12   (this was the original choice — four orders too few)
///   n = 11   truncation 2.2e−13
///   n = 12   truncation 6.3e−15
///   n = 13   truncation 1.7e−16
///   n = 14   truncation 4.1e−18   <- below the f64 evaluation floor of ~2.2e−16
/// ```
///
/// Beyond fourteen terms the measured error stops improving, because Horner's rounding in `f64`
/// dominates. Fourteen is therefore the cheapest count that reaches machine precision, and the test
/// `accuracy_against_platform` enforces 1e-15 relative so a future "optimisation" cannot quietly
/// drop back to ten.
///
/// (The original comment here claimed ten terms gave 1e-18. That was wrong, it was caught by
/// `tools/verify-math.mjs` in the dev sandbox before it reached a test, and it is recorded rather
/// than quietly corrected — see docs/DETERMINISM.md §1.4.)
const EXP_P: [f64; 14] = [
    1.0,
    1.0,
    1.0 / 2.0,
    1.0 / 6.0,
    1.0 / 24.0,
    1.0 / 120.0,
    1.0 / 720.0,
    1.0 / 5_040.0,
    1.0 / 40_320.0,
    1.0 / 362_880.0,
    1.0 / 3_628_800.0,
    1.0 / 39_916_800.0,
    1.0 / 479_001_600.0,
    1.0 / 6_227_020_800.0,
];

/// `e^x`, accurate to ~1e-15 relative across the representable range.
///
/// Reduces to `exp(k·ln2 + r)` with `|r| ≤ ln2/2`, evaluates the polynomial, then scales by `2^k`.
/// Saturates to `0.0` / `INFINITY` outside the range where those are the correct answers.
pub fn exp(x: f64) -> f64 {
    note_op();
    if x.is_nan() {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x == f64::NEG_INFINITY {
        return 0.0;
    }
    // Already saturated in f64 beyond these; clamping keeps the exponent loop short and portable.
    if x > 709.79 {
        return f64::INFINITY;
    }
    if x < -745.2 {
        return 0.0;
    }
    let k = round_to_int(x * LOG2_E);
    // Reduce against a *split* ln2. A single `k * LN_2` product rounds, and that rounding is
    // amplified by k: at x ≈ −689 (k ≈ −994) it costs ~8e-14 relative, which the cosh test caught.
    // Subtracting the two halves separately keeps the residual exact to ~1 ulp.
    let r = (x - k * LN_2_HI) - k * LN_2_LO;
    ldexp(horner(&EXP_P, r), k as i32)
}
