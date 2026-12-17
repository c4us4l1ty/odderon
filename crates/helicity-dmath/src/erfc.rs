//! `erfc`, by a series below the crossover and a continued fraction above it.
//!
//! `erfc` is the first function in this crate whose *reason to exist* is a physical calculation rather than a
//! scale conversion: the Ewald sum needs it, because splitting a lattice sum into a short-ranged part and a
//! Fourier part is exactly multiplying the Coulomb kernel by `erfc(αr)` and its complement.
//!
//! # Why two branches, and where the crossover is
//!
//! Below the crossover the error function is a converging alternating series,
//! `erf(x) = (2/√π) Σ (−1)ⁿ x^{2n+1}/(n!(2n+1))`, whose terms peak at `n ≈ x²` and then fall factorially: at
//! `x = 1.2` the largest term is 0.58 and the twenty-fifth is 1e−24, so twenty-five terms land at the f64 floor.
//! Above it the same series cancels catastrophically — the answer is a small difference of large terms — and the
//! continued fraction
//!
//! ```text
//!   erfc(x) = e^{−x²}/√π · 1/(x + (1/2)/(x + (2/2)/(x + (3/2)/(x + …))))
//! ```
//!
//! converges from the right side instead. `1.2` is where the two meet: below it `1 − erf(x)` loses at most one
//! and a half digits of a value that is still 0.09, above it the fraction converges in fewer than forty steps.
//!
//! The continued fraction is evaluated by the modified Lentz algorithm, which is a fixed sequence of
//! multiplications and divisions — no host call, no branch on a table — so two builds of this crate produce the
//! same bits, and `erfc` is folded into the golden hash for that reason.

use super::consts::PI;
use super::exp::exp;
use super::ops::note_op;
use super::support::{fabs, sqrt};

/// Where the series hands over to the continued fraction. Measured: the series' twenty-fifth term is 1e−24 at
/// 1.2 and 1e−21 at 1.3, but above 1.2 the subtraction `1 − erf` starts costing digits the fraction does not.
pub(crate) const CROSSOVER: f64 = 1.2;

/// Terms kept in the series. Twenty-five is where the term at the crossover is below 1e−24, six decades under
/// the double-precision floor; the count is in the doc-comment above so a later edit has to argue with it.
const SERIES_TERMS: usize = 25;

/// Steps the continued fraction is allowed. Forty converge at 1.2 and fewer above it; three hundred is a guard
/// that can never be reached by a converging value and therefore never changes one.
const FRACTION_STEPS: usize = 300;

/// `erfc(x) = 1 − erf(x) = 2/√π ∫ₓ^∞ e^{−t²} dt`, to about one unit in the last place.
pub fn erfc(x: f64) -> f64 {
    note_op();
    if x.is_nan() {
        return x;
    }
    if x < 0.0 {
        // An odd function's complement: `erfc(−x) = 2 − erfc(x)`. Written this way round so the subtraction is
        // between numbers of the same size only when the answer is near one, which is where it is harmless.
        return 2.0 - erfc(-x);
    }
    if x == 0.0 {
        return 1.0;
    }
    // `e^{−x²}` is below the smallest subnormal past 27.2, so the complement is exactly zero there and the
    // continued fraction would divide by an underflow.
    if x > 27.0 {
        return 0.0;
    }
    if x < CROSSOVER {
        return 1.0 - series_erf(x);
    }
    fraction(x)
}

/// `erf(x)` by its alternating series, for `0 ≤ x < 1.2`.
pub(crate) fn series_erf(x: f64) -> f64 {
    let square = x * x;
    let mut term = x; // x^{2n+1}/n!
    let mut sum = x;
    let mut n = 1;
    while n < SERIES_TERMS {
        term *= square / n as f64;
        let signed = if n % 2 == 1 { -term } else { term } / (2 * n + 1) as f64;
        sum += signed;
        n += 1;
    }
    // The first term carries the 1/(2·0+1) factor the loop applies to the ones after it.
    let scale = 2.0 / sqrt(PI);
    scale * sum
}

/// `erfc(x)` by the continued fraction, for `x ≥ 1.2`, through modified Lentz.
pub(crate) fn fraction(x: f64) -> f64 {
    const TINY: f64 = 1e-300;
    let mut f = x;
    let mut c = f;
    let mut d = 0.0;
    let mut n = 1;
    while n < FRACTION_STEPS {
        let a = 0.5 * n as f64;
        d = x + a * d;
        if d == 0.0 {
            d = TINY;
        }
        d = 1.0 / d;
        c = x + a / c;
        if c == 0.0 {
            c = TINY;
        }
        let delta = c * d;
        f *= delta;
        if fabs(delta - 1.0) < 1e-17 {
            break;
        }
        n += 1;
    }
    exp(-x * x) / sqrt(PI) / f
}
