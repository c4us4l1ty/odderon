//! The search: scan elevation at fixed steps, then refine the crossings it finds.
//!
//! A scan cannot do better than its step, so the step is guarded against the geometry rather than trusted; and
//! a crossing found by sampling is only as good as the sample, so each one is refined by bisection on the same
//! elevation function. What the scan cannot honestly answer — a step that could jump a pass, a window that
//! cannot contain one — is a [`PassError`], not an empty result.

use super::window::{guaranteed_scan_window_seconds, minimum_pass_seconds};
use super::{PassError, PassWindow, GUARD_SLACK};
use crate::catalogue::Body;
use crate::frames::BodyFixed;
use crate::j2::{rotate_about_axis, secular_rates};
use crate::observe::{look_at, Look, Site};
use crate::{is_positive_finite, propagate, State, Vec3};
use helicity_dmath::{fmax, sqrt};

// ---------------------------------------------------------------------------------------------
// The search
// ---------------------------------------------------------------------------------------------

/// Elevation as a function of absolute time. Holds everything the search needs so the inner loop stays
/// allocation-free.
struct Elevation<'a> {
    site: &'a Site,
    frame: &'a BodyFixed,
    state: &'a State,
    state_epoch: f64,
    mu: f64,
    /// The oblateness perturbation, or `None` when the body publishes no `J2`.
    ///
    /// `None` is not the same as "`J2 = 0`": a body whose `J2` is **not known** and a body that is
    /// genuinely spherical both produce an unperturbed schedule, but only the second one is a claim about the
    /// world. Nothing downstream branches on which it was, so the distinction is recorded here rather than
    /// propagated as a second error type.
    perturbation: Option<Perturbation>,
    evaluations: u32,
}

/// Everything the secular perturbation needs, derived once per search rather than per evaluation.
///
/// Computed up front because the alternative — asking `secular_rates` on every one of the ~1000 elevation
/// evaluations a search performs — would spend most of the search recomputing six trigonometric functions of
/// numbers that never change. The rates are constant for a given orbit under first-order secular theory, which
/// is precisely the assumption this model rests on.
#[derive(Clone, Copy)]
struct Perturbation {
    /// Regression of the ascending node, rad/s. Negative for a prograde orbit.
    raan_rate: f64,
    /// In-plane drift relative to the two-body mean motion, rad/s: `(ω̇ + Ṁ − n)`.
    in_plane_rate: f64,
    /// The orbit normal at the epoch, which the in-plane drift turns about.
    normal: Vec3,
}

/// Earth's (and any body's) spin axis in the inertial frame, which nodal regression turns about.
///
/// Regressing the node means rotating the orbit *plane* about the body's axis of symmetry — the same axis the
/// oblateness is defined about. It is **not** the orbit normal, and getting that wrong is not a sign error:
/// rotating a plane about its own normal leaves the plane unchanged, so the whole effect vanishes while
/// looking like code that implements it. The rate has the right magnitude and the node never moves.
const SPIN_AXIS: Vec3 = Vec3::new(0.0, 0.0, 1.0);

impl Perturbation {
    /// Build from the epoch state, or `None` where the rates have no answer (hyperbolic, degenerate, `J2`
    /// absent, or a state with no orbital plane).
    fn derive(state: &State, mu: f64, body: &Body) -> Option<Perturbation> {
        let j2 = body.physical.j2.known()?.value;
        let equatorial_radius = body.physical.equatorial_radius.value;
        let a = state.semi_major_axis(mu);
        let el = state.to_elements(mu);
        // `propagate` below already accepts any conic, so refusing here is about the *perturbation*, not the
        // orbit: the secular rates are a first-order averaged expansion for an ellipse, and applying them to a
        // hyperbola would be a different (and wrong) calculation rather than an approximation of this one.
        let rates = secular_rates(a, el.e, el.i, mu, j2, equatorial_radius)?;

        let h = state.r.cross(state.v);
        let h_norm = h.norm();
        if !is_positive_finite(h_norm) {
            return None;
        }
        let n = sqrt(mu / (a * a * a));
        Some(Perturbation {
            raan_rate: rates.raan,
            in_plane_rate: rates.argp + (rates.mean_anomaly - n),
            normal: Vec3::new(h.x / h_norm, h.y / h_norm, h.z / h_norm),
        })
    }

    /// Apply the accumulated rotation to a two-body position.
    ///
    /// Two rotations about **two different axes**, in the same order as [`crate::j2::propagate_j2_secular`]:
    /// the position drifts within its orbital plane (about the orbit normal), then the plane itself turns
    /// about the body's spin axis (nodal regression).
    ///
    /// The order is not cosmetic, though it is small: rotations about different axes do not commute, and
    /// measured for 400 km / 51.6° the two orders differ by **1.27 km after a day** and 33.9 km after three.
    /// Small next to the drift this exists to fix, and free to get right, so it matches
    /// [`crate::j2::propagate_j2_secular`] exactly rather than being re-derived — that function is
    /// cross-checked against a Dormand–Prince integration of the real equations of motion, and this one is
    /// not.
    ///
    /// The axis choice matters far more than the order. Nodal regression turns the orbit **plane** about the
    /// body's spin axis; rotating about the orbit's own normal instead leaves the plane unchanged, so the
    /// entire effect disappears while the code still looks like an implementation of it. That is checked in
    /// `tests/passes.rs` by a test that fails if the node stops moving.
    fn apply(&self, r: Vec3, dt: f64) -> Vec3 {
        let in_plane = rotate_about_axis(r, self.normal, self.in_plane_rate * dt);
        rotate_about_axis(in_plane, SPIN_AXIS, self.raan_rate * dt)
    }
}

impl Elevation<'_> {
    /// Elevation in degrees at absolute time `t`, or `None` if the propagator failed.
    fn at(&mut self, t: f64) -> Option<f64> {
        let r = self.inertial_position(t)?;
        let body_fixed = self.frame.to_body_fixed(r, t)?;
        let look = look_at(self.site, body_fixed)?;
        Some(look.elevation_deg)
    }

    /// The full look at an instant, so a reported azimuth and a live look angle can never disagree.
    fn look(&mut self, t: f64) -> Option<Look> {
        let r = self.inertial_position(t)?;
        let body_fixed = self.frame.to_body_fixed(r, t)?;
        look_at(self.site, body_fixed)
    }

    /// The target's inertial position at `t`: two-body motion, then the oblateness perturbation if the body
    /// published a `J2`.
    ///
    /// Both `at` and `look` go through here, which is the property that matters — the elevation the search
    /// optimises and the azimuth it reports are the same model, so they cannot disagree by a perturbation.
    fn inertial_position(&mut self, t: f64) -> Option<Vec3> {
        self.evaluations = self.evaluations.saturating_add(1);
        let dt = t - self.state_epoch;
        let p = propagate(self.state, dt, self.mu);
        if p.unconverged || p.overflowed {
            return None;
        }
        Some(match self.perturbation {
            Some(perturbation) => perturbation.apply(p.state.r, dt),
            None => p.state.r,
        })
    }
}

/// Find the first pass above `mask_elevation_deg`, **including the oblateness**.
///
/// This is the answer a scheduler wants: the node regresses at −5.0023°/day at 400 km / 51.6°, so a station's
/// pass geometry is a different sky after a day. [`next_pass_exact_geometry`] is the same search without the
/// perturbation, for the cases where the closed-form geometry is what is being checked.
///
/// `state` is the target's inertial position and velocity at absolute time `state_epoch`; `search_from` and
/// the returned window are both absolute times (seconds past J2000), so the caller does no epoch arithmetic.
///
/// # Arguments
///
/// * `body` — the body being orbited, which supplies the radius the horizon is measured from.
/// * `site` — the observer, from `Site::from_geodetic`.
/// * `frame` — the body's rotation model, which is what makes the observer move.
/// * `mask_elevation_deg` — the minimum elevation worth calling a pass. **This number decides whether the
///   answer is useful**: for 400 km a pass lasts 652 s at the geometric horizon, 398 s at 10°, and 64 s at
///   60°. A station with a 60° mask sees a fraction of the passes that a station with a 0° mask does, which
///   is why "raise the mask" is a modelling decision and not a filter.
/// * `search_from` — where to start looking, absolute seconds past J2000.
/// * `window_s` — how far to look. Must be at least `guaranteed_scan_window_seconds`.
/// * `step_s` — the scan step. Must be at most `minimum_pass_seconds`.
///
/// Both limits are compared with a relative slack of [`GUARD_SLACK`], so passing back exactly the number one of
/// those functions returned is always accepted. That is deliberate: a caller who computes the promised window and
/// hands it in is doing precisely what the API asks, and a refusal by one part in `3e-15` would teach them to pad
/// the number instead — turning a derived bound into folklore.
///
/// # Returns
///
/// * `Ok(Some(pass))` — a pass was found.
/// * `Ok(None)` — no pass **starts** in the window, and the window was long enough for that to mean something.
/// * `Err(_)` — the question as asked cannot be answered honestly, and **no scan was performed**. That
///   ordering is deliberate: a refusal is cheap and a wrong answer is not.
///
/// The window bounds *rises*, not passes. Distinguishing "no pass in the next 90 minutes" from "no pass
/// *starting* in the next 90 minutes" is the difference between a scheduler and a guess.
#[allow(clippy::too_many_arguments)]
pub fn next_pass(
    body: &Body,
    site: &Site,
    frame: &BodyFixed,
    state: &State,
    state_epoch: f64,
    mu: f64,
    mask_elevation_deg: f64,
    search_from: f64,
    window_s: f64,
    step_s: f64,
) -> Result<Option<PassWindow>, PassError> {
    search(
        body,
        site,
        frame,
        state,
        state_epoch,
        mu,
        mask_elevation_deg,
        search_from,
        window_s,
        step_s,
        true,
    )
}

/// The same search **without** the oblateness — two-body geometry, exactly as this module was before `J2`.
///
/// This exists because the two questions are both legitimate and have different answers. "When is the next
/// pass?" wants the perturbation. "Does the pass duration match `2θ/(n − ω)`?" is a question about closed-form
/// *geometry*, and the closed form has no `J2` in it — measuring a perturbed search against it would be
/// comparing two models rather than validating one.
///
/// Measured difference between the two, for a 400 km equatorial orbit: passes repeat every **5936.2388 s**
/// under two-body and **5918.0468 s** with the oblateness, an 18.19 s change in the beat. That is not a
/// rounding difference, which is why the distinction had to become explicit rather than being absorbed into one
/// function.
#[allow(clippy::too_many_arguments)]
pub fn next_pass_exact_geometry(
    body: &Body,
    site: &Site,
    frame: &BodyFixed,
    state: &State,
    state_epoch: f64,
    mu: f64,
    mask_elevation_deg: f64,
    search_from: f64,
    window_s: f64,
    step_s: f64,
) -> Result<Option<PassWindow>, PassError> {
    search(
        body,
        site,
        frame,
        state,
        state_epoch,
        mu,
        mask_elevation_deg,
        search_from,
        window_s,
        step_s,
        false,
    )
}

/// The search itself. `with_perturbation` picks the model; everything else is shared.
///
/// One function with a flag rather than two functions with a copied body, because a second copy of a search
/// that took three rounds of validation is a second thing to drift.
#[allow(clippy::too_many_arguments)]
fn search(
    body: &Body,
    site: &Site,
    frame: &BodyFixed,
    state: &State,
    state_epoch: f64,
    mu: f64,
    mask_elevation_deg: f64,
    search_from: f64,
    window_s: f64,
    step_s: f64,
    with_perturbation: bool,
) -> Result<Option<PassWindow>, PassError> {
    if !state_epoch.is_finite() || !search_from.is_finite() {
        return Err(PassError::BadInput);
    }
    if !is_positive_finite(window_s) || !is_positive_finite(step_s) || !is_positive_finite(mu) {
        return Err(PassError::BadInput);
    }
    if !mask_elevation_deg.is_finite() {
        return Err(PassError::BadInput);
    }

    // The orbit, from the state the caller gave. Elements rather than a stored `a`, so a state produced by a
    // manoeuvre works without the caller having to reason about it.
    let a = state.semi_major_axis(mu);
    let el = state.to_elements(mu);
    if !is_positive_finite(a) || !(0.0..1.0).contains(&el.e) {
        return Err(PassError::NotAnEllipticalOrbit);
    }
    let body_rate = frame.rate.value;
    if !body_rate.is_finite() {
        return Err(PassError::RotationUnavailable);
    }
    if !is_positive_finite(body.physical.equatorial_radius.value) {
        return Err(PassError::BadInput);
    }
    let body_radius = body.physical.equatorial_radius.value;

    // Both guards are evaluated before a single propagation happens. If either bound cannot be computed the
    // question is ill-posed and the caller is told, rather than being handed a scan that might have worked.
    let least_window = guaranteed_scan_window_seconds(a, el.e, mu, body_rate)
        .ok_or(PassError::GeometryNeverRepeats)?;
    // `GUARD_SLACK` rather than an exact comparison; see the constant for the measurement that forced it.
    if window_s < least_window * (1.0 - GUARD_SLACK) {
        return Err(PassError::WindowTooShort {
            least_window_s: least_window,
            given_s: window_s,
        });
    }

    // Circular-equivalent radius makes the bound slightly pessimistic for an eccentric orbit — the safe
    // direction, since it shortens the permitted step.
    let greatest_step =
        minimum_pass_seconds(body_radius, a, mask_elevation_deg, a, el.e, mu, body_rate)
            .ok_or(PassError::BadInput)?;
    if step_s > greatest_step * (1.0 + GUARD_SLACK) {
        return Err(PassError::StepTooCoarse {
            greatest_step_s: greatest_step,
            given_s: step_s,
        });
    }

    let mut f = Elevation {
        site,
        frame,
        state,
        state_epoch,
        mu,
        perturbation: if with_perturbation {
            Perturbation::derive(state, mu, body)
        } else {
            None
        },
        evaluations: 0,
    };

    // Sample until the first grid point at or above the mask.
    let mut t_prev = search_from;
    let mut e_prev = f.at(t_prev).ok_or(PassError::RotationUnavailable)?;
    let mut bracket = None;
    let mut t = search_from;
    while t < search_from + window_s {
        t += step_s;
        let e = f.at(t).ok_or(PassError::RotationUnavailable)?;
        if e_prev < mask_elevation_deg && e >= mask_elevation_deg {
            bracket = Some((t_prev, t));
            break;
        }
        t_prev = t;
        e_prev = e;
    }

    let (mut lo, mut hi) = match bracket {
        Some(b) => b,
        None => return Ok(None),
    };

    // Rise: close the bracket on the crossing, rising through the mask.
    //
    // 64 halvings of a bracket no longer than `step_s` (which the guard has already bounded by the shortest
    // possible pass) puts the answer far below the resolution of the arithmetic — 2^-64 of 64 s is 3e-18 s. The
    // count is fixed rather than convergence-tested on purpose: a deterministic iteration count cannot make a
    // result depend on the sign of a rounding decision, which is the rule the whole kernel is built on.
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if f.at(mid).ok_or(PassError::RotationUnavailable)? >= mask_elevation_deg {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let rise = 0.5 * (lo + hi);

    // Set: step forward from the last grid point known to be above the mask. Safe for the same reason the
    // whole scan is — the pass is at least as long as the permitted step.
    //
    // The upper limit is exact rather than a fudge: the visibility window is at most half the sky, so the
    // central angle is `θ ≤ π`, so the duration is at most `2π/(n_min − ω)`, which is precisely
    // `least_window`. Anything still up after that has not been passed over; it has been parked above.
    let mut t_above = hi;
    // `loop` with a `break` value rather than a pre-initialised `Option`: the initialiser would be a value that
    // is written and never read, which `unused_assignments` correctly refuses, and the `Option` dance would then
    // need an unreachable arm that a reader has to verify by hand. Here the loop assigns exactly once.
    let (mut slo, mut shi) = loop {
        let next = t_above + step_s;
        if next > rise + least_window {
            return Err(PassError::PassNeverCloses);
        }
        let e = f.at(next).ok_or(PassError::RotationUnavailable)?;
        if e < mask_elevation_deg {
            break (t_above, next);
        }
        t_above = next;
    };
    for _ in 0..64 {
        let mid = 0.5 * (slo + shi);
        if f.at(mid).ok_or(PassError::RotationUnavailable)? >= mask_elevation_deg {
            slo = mid;
        } else {
            shi = mid;
        }
    }
    let set = 0.5 * (slo + shi);

    // Culmination by golden-section maximisation — deliberately *not* the best sample, because the maximum is
    // almost never on the grid and reporting a sample's time as the culmination is a wrong answer that looks
    // like precision.
    let inv_phi = 0.618_033_988_749_895;
    let mut a_lo = rise;
    let mut a_hi = set;
    let mut c = a_hi - inv_phi * (a_hi - a_lo);
    let mut d = a_lo + inv_phi * (a_hi - a_lo);
    let mut fc = f.at(c).ok_or(PassError::RotationUnavailable)?;
    let mut fd = f.at(d).ok_or(PassError::RotationUnavailable)?;
    for _ in 0..64 {
        if fc > fd {
            a_hi = d;
            d = c;
            fd = fc;
            c = a_hi - inv_phi * (a_hi - a_lo);
            fc = f.at(c).ok_or(PassError::RotationUnavailable)?;
        } else {
            a_lo = c;
            c = d;
            fc = fd;
            d = a_lo + inv_phi * (a_hi - a_lo);
            fd = f.at(d).ok_or(PassError::RotationUnavailable)?;
        }
    }
    let culmination = 0.5 * (a_lo + a_hi);

    // The reported angles come from `look_at` itself, so a pass window and a live look angle can never
    // disagree about the same instant.
    let at_rise = f.look(rise).ok_or(PassError::RotationUnavailable)?;
    let at_set = f.look(set).ok_or(PassError::RotationUnavailable)?;
    let at_culm = f.look(culmination).ok_or(PassError::RotationUnavailable)?;

    Ok(Some(PassWindow {
        rise,
        set,
        culmination,
        max_elevation_deg: fmax(
            at_culm.elevation_deg,
            fmax(at_rise.elevation_deg, at_set.elevation_deg),
        ),
        rise_azimuth_deg: at_rise.azimuth_deg,
        set_azimuth_deg: at_set.azimuth_deg,
        min_range_km: at_culm.range_km,
        elevations_evaluated: f.evaluations,
    }))
}
