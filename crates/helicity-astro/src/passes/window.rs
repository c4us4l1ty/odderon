//! The two bounds: how short a pass can be, and how long a caller might wait for one.
//!
//! Both are closed forms derived from the orbit alone, and both are deliberately pessimistic: a step must be
//! no longer than the *shortest* pass, and a window no shorter than the *slowest* repeat. A generous bound
//! tells a caller a step is fine when it is not, which is the failure the guards exist to prevent.

use crate::is_positive_finite;
use helicity_dmath::{acos, cos, fabs, fmax, sqrt, TAU};

// ---------------------------------------------------------------------------------------------
// The two bounds
// ---------------------------------------------------------------------------------------------

/// The central angle between observer and sub-target at which the target appears at elevation `mask`.
///
/// ```text
/// θ = acos( (R/r) cos ε ) − ε
/// ```
///
/// At `ε = 0` this reduces to `acos(R/r)`, the tangent angle. At a higher mask it shrinks, because a target
/// must stand higher in the sky to clear a steeper elevation: 12.075° at a 10° mask, 1.934° at 60°, 0.596° at
/// 80° — for 400 km.
///
/// Returns `None` when the geometry has no solution: a target inside the body has no horizon to clear.
pub fn central_half_angle(
    body_radius: f64,
    target_radius: f64,
    mask_elevation_deg: f64,
) -> Option<f64> {
    if !is_positive_finite(body_radius) || !is_positive_finite(target_radius) {
        return None;
    }
    if !(-90.0..=90.0).contains(&mask_elevation_deg) {
        return None;
    }
    if target_radius <= body_radius {
        return None;
    }
    let eps = mask_elevation_deg * core::f64::consts::PI / 180.0;
    // `acos` clamps its own domain, so a mask above the highest elevation this radius can reach yields
    // exactly 0 here rather than NaN. That is the right answer — the pass is instantaneous — and it also
    // makes every step "too coarse" downstream, which tells the caller something true instead of handing
    // them a zero-length window a scan would skip.
    let theta = acos((body_radius / target_radius) * cos(eps)) - eps;
    Some(fmax(theta, 0.0))
}

/// The target's angular rate at apoapsis and periapsis, rad/s: `n(1 ∓ e)²/(1−e²)^{3/2}`.
///
/// The two ends of the range the true-anomaly rate sweeps through each orbit. For a circular orbit both equal
/// `n`.
fn rate_bounds(a: f64, e: f64, mu: f64) -> Option<(f64, f64)> {
    if !is_positive_finite(a) || !is_positive_finite(mu) || !(0.0..1.0).contains(&e) {
        return None;
    }
    let n = sqrt(mu / (a * a * a));
    let one_minus = 1.0 - e * e;
    let denom = one_minus * sqrt(one_minus);
    let slow = n * (1.0 - e) * (1.0 - e) / denom;
    let fast = n * (1.0 + e) * (1.0 + e) / denom;
    if !is_positive_finite(slow) || !is_positive_finite(fast) {
        return None;
    }
    Some((slow, fast))
}

/// Shortest pass this geometry can produce, seconds.
///
/// `2θ / (n_max − ω)`: the angular width of the visibility window divided by the fastest relative rate the
/// orbit ever has. Deliberately the *shortest*, because a generous bound tells the caller a step is fine when
/// it is not — the exact failure this module exists to prevent.
///
/// Returns `None` when the relative rate is zero (geostationary: the geometry never changes, so no pass has a
/// duration) or when any input is unusable.
pub fn minimum_pass_seconds(
    body_radius: f64,
    target_radius: f64,
    mask_elevation_deg: f64,
    a: f64,
    e: f64,
    mu: f64,
    body_rotation_rate: f64,
) -> Option<f64> {
    let theta = central_half_angle(body_radius, target_radius, mask_elevation_deg)?;
    let (_, fast) = rate_bounds(a, e, mu)?;
    if !body_rotation_rate.is_finite() {
        return None;
    }
    let relative = fast - body_rotation_rate;
    if !is_positive_finite(relative) {
        return None;
    }
    Some(2.0 * theta / relative)
}

/// The longest a caller ever has to wait for the relative geometry to return, seconds: one synodic period.
///
/// Uses the **slowest** angular rate the orbit has, so the window is an upper bound rather than an optimistic
/// guess. Returns `None` for a geostationary target, where the relative geometry never changes and no finite
/// window can be guaranteed — a genuinely different answer from "very long", and one the caller must handle.
pub fn guaranteed_scan_window_seconds(
    a: f64,
    e: f64,
    mu: f64,
    body_rotation_rate: f64,
) -> Option<f64> {
    let (slow, _) = rate_bounds(a, e, mu)?;
    if !body_rotation_rate.is_finite() {
        return None;
    }
    let relative = fabs(slow - body_rotation_rate);
    if !is_positive_finite(relative) {
        return None;
    }
    Some(TAU / relative)
}
