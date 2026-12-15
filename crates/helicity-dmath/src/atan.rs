//! `atan` and `atan2`, by reduction to `|z| ≤ tan(11.25°)`.
//!
//! Two applications of `atan(z) = atan(t) + atan((z−t)/(1+zt))`, first with `t = tan(π/8)` and then with
//! `t = tan(π/16)`, are what it takes to reach an interval where eleven terms suffice.

use super::consts::{FRAC_PI_2, PI};
use super::ops::note_op;
use super::support::{horner, sqrt};

/// `atan(z)/z = 1 − z²/3 + z⁴/5 − …` as a power series in `v = z²`, through `z²¹`.
///
/// The reduction guarantees `|z| ≤ tan(11.25°) = 0.1989`, where the first neglected term is
/// `z²³/23 ≈ 8e−18`.
const ATAN_P: [f64; 11] = [
    1.0,
    -1.0 / 3.0,
    1.0 / 5.0,
    -1.0 / 7.0,
    1.0 / 9.0,
    -1.0 / 11.0,
    1.0 / 13.0,
    -1.0 / 15.0,
    1.0 / 17.0,
    -1.0 / 19.0,
    1.0 / 21.0,
];

/// `atan` for `|x| ≤ 1`, via two half-angle reductions
/// `atan(x) = 2·atan(x / (1 + √(1+x²)))`.
///
/// Two applications map `|x| ≤ 1` (θ ≤ 45°) onto `|z| ≤ tan(11.25°)`, which is what lets eleven
/// Taylor terms reach double precision. `sqrt` is used deliberately: IEEE-754 specifies it exactly,
/// unlike the transcendentals.
#[inline]
fn atan_reduced(x: f64) -> f64 {
    let a = x / (1.0 + sqrt(1.0 + x * x));
    let b = a / (1.0 + sqrt(1.0 + a * a));
    4.0 * (b * horner(&ATAN_P, b * b))
}

/// Arc tangent, in `[−π/2, π/2]`.
pub fn atan(x: f64) -> f64 {
    note_op();
    if x.is_nan() {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return FRAC_PI_2;
    }
    if x == f64::NEG_INFINITY {
        return -FRAC_PI_2;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let a = if x < 0.0 { -x } else { x };
    if a > 1.0 {
        sign * (FRAC_PI_2 - atan_reduced(1.0 / a))
    } else {
        sign * atan_reduced(a)
    }
}

/// Two-argument arc tangent, in `[−π, π]`.
///
/// The most-used function in the trajectory code (argument of latitude, phase angles, line-of-sight
/// bearings), and the one with the most quadrant edge cases, so it is tested hardest.
pub fn atan2(y: f64, x: f64) -> f64 {
    note_op();
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 && y == 0.0 {
        // The conventional convention, matching every reference implementation: the magnitude is `π`
        // when `x` is `-0` (the point sits on the negative x-axis) and `0` when `x` is `+0`, and the
        // *sign* follows `y`. The earlier version returned an implicitly positive result, keyed off `x`,
        // which gave `+π` for `atan2(-0, -0)` where every reference gives `-π` (a real difference, not a
        // sign-of-zero one) and `+0` for `atan2(-0, +0)` where they give `-0`.
        let mag = if x.is_sign_negative() { PI } else { 0.0 };
        return if y.is_sign_negative() { -mag } else { mag };
    }
    if x > 0.0 {
        atan(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan(y / x) + PI
        } else {
            atan(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else {
        -FRAC_PI_2
    }
}
