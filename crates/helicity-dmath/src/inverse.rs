//! The inverse trig functions, and the clamp that keeps them in their domain.
//!
//! `acos` and `asin` are written through `atan2` rather than through a series of their own: the identity
//! `acos(x) = atan2(√(1−x²), x)` is exact in the domain and needs no table.

use super::atan::atan2;
use super::ops::note_op;
use super::support::sqrt;

/// Clamp to `[-1, 1]`, the domain of [`acos`] and [`asin`].
///
/// Exists because rounding in a dot product of unit vectors routinely yields `1.0000000000000002`, and
/// `acos` of that is NaN. A simulator that produces NaN because two unit vectors were *too* parallel is
/// a simulator with a bug, so the clamp is part of the API rather than the caller's problem.
#[inline]
pub fn clamp_unit(x: f64) -> f64 {
    // `f64::clamp` lives in `core` and is implemented with comparisons alone, so it is available
    // without libm and is bit-exact on every target. It also propagates NaN, which is what we want:
    // a NaN input is a bug upstream and must not be silently turned into 1.0.
    x.clamp(-1.0, 1.0)
}

/// Arc cosine, in `[0, π]`.
///
/// Computed as `atan2(√((1−x)(1+x)), x)`: it reuses [`atan2`] and [`sqrt`], so it is exactly as
/// deterministic as they are, and writing `1 − x²` as `(1−x)(1+x)` keeps precision for `|x|` near 1.
/// The argument is clamped to the domain (see [`clamp_unit`]).
pub fn acos(x: f64) -> f64 {
    note_op();
    if x.is_nan() {
        return f64::NAN;
    }
    let x = clamp_unit(x);
    atan2(sqrt((1.0 - x) * (1.0 + x)), x)
}

/// Arc sine, in `[−π/2, π/2]`, as `atan2(x, √((1−x)(1+x)))`.
pub fn asin(x: f64) -> f64 {
    note_op();
    if x.is_nan() {
        return f64::NAN;
    }
    let x = clamp_unit(x);
    atan2(x, sqrt((1.0 - x) * (1.0 + x)))
}
