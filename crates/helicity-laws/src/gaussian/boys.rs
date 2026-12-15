//! The Boys function `F_m(t)`, and the complementary error function it needs at large `t`.
//!
//! One special function, in one place: every integral in this module tree ends in `boys`, and the two branches
//! below meet where their error budgets cross rather than at a tuned constant.

use helicity_dmath::{exp, fabs, sqrt, PI};

/// `erfc(x)` for `x > 2`, from the continued fraction `√π e^{x²} erfc(x) = 1/(x + ½/(x + 1/(x + …)))`.
///
/// Evaluated backwards from a fixed depth rather than to a convergence test: the depth is a property of the
/// approximation, not of the argument, and at the smallest argument this is asked for (`x = √6 ≈ 2.45`) the
/// neglected tail is already below 1e−17 of the value.
fn erfc_fraction(x: f64) -> f64 {
    let mut k = x;
    let mut n = 80;
    while n >= 1 {
        k = x + (0.5 * n as f64) / k;
        n -= 1;
    }
    exp(-x * x) / (sqrt(PI) * k)
}

/// `F_m(t) = ∫₀¹ u^{2m} e^{−t u²} du`, the Boys function, for `m ≤ 6` and any `t ≥ 0`.
///
/// Two branches and the boundary is where their error budgets cross, not a tuned constant: the series
/// `Σ_k (−t)^k / (k! (2m + 2k + 1))` cancels by `e^t` and so is useless for large `t`, while the recursion
/// `F_{m+1} = [(2m+1)F_m − e^{−t}]/(2t)` is stable only while `2t > 2m+1`. At `t = 6` both hold to 1e−13.
pub fn boys(m: u32, t: f64) -> f64 {
    if t < 0.0 {
        return 0.0;
    }
    if t == 0.0 {
        return 1.0 / (2 * m + 1) as f64;
    }
    if t < 6.0 {
        let mut term = 1.0 / (2 * m + 1) as f64;
        let mut sum = term;
        let mut k = 0u32;
        while k < 80 {
            // term_{k+1} = term_k · (−t/(k+1)) · (2m + 2k + 1)/(2m + 2k + 3)
            term *= -t / (k + 1) as f64;
            term *= (2 * m + 2 * k + 1) as f64 / (2 * m + 2 * k + 3) as f64;
            sum += term;
            if fabs(term) < 1e-19 * fabs(sum) {
                break;
            }
            k += 1;
        }
        return sum;
    }
    // F₀ = ½√(π/t) erf(√t), and out here erf is 1 minus something tiny
    let x = sqrt(t);
    let mut value = 0.5 * sqrt(PI / t) * (1.0 - erfc_fraction(x));
    let mut k = 0;
    while k < m {
        value = ((2 * k + 1) as f64 * value - exp(-t)) / (2.0 * t);
        k += 1;
    }
    value
}
