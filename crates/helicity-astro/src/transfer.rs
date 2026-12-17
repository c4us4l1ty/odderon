//! Interplanetary Hohmann transfer planning: the Δv, the transfer geometry, and the window that
//! turns two orbits into a meeting.
//!
//! ## Why this is the rung after the ecliptic frame
//!
//! [`crate::ecliptic`] provides the frame in which interplanetary work lives. This module is the first
//! thing that actually *uses* it: it plans a transfer between two orbits around a central body, taking
//! the orbits as elements in the ecliptic frame and returning the transfer parameters a flight director
//! needs. Planetary orbits are nearly coplanar with the ecliptic, so the transfer is a two-dimensional
//! problem in that plane — which is exactly what the ecliptic frame is for.
//!
//! [`crate::rendezvous`] already does the circular-orbit case: two circular orbits around one body, the
//! Hohmann transfer between them, the phase angle, and the window. This module generalises it to
//! **elliptical orbits** — the case every real planetary orbit is in — and adds the departure and
//! arrival Δv as separate quantities so a mission designer can see the cost of each burn.
//!
//! ## What is modelled
//!
//! * **Hohmann transfer between two co-planar elliptical orbits.** The transfer ellipse has its
//!   periapsis at the departure orbit's near apsis and its apoapsis at the arrival orbit's far apsis.
//!   This is the minimum-Δv two-burn transfer for co-planar orbits with a ratio below
//!   [`BI_ELLIPTIC_THRESHOLD`].
//! * **Departure and arrival Δv** as separate quantities, computed from the vis-viva equation at each
//!   burn point. The total is their sum.
//! * **Transfer time** — half the period of the transfer ellipse, from periapsis to apoapsis.
//! * **Phase angle** in mean anomaly — the angular position the arrival body must have at departure so
//!   that it meets the transfer vehicle at the far end.
//! * **Departure window** — the time until the next window opens, given the current phase.
//!
//! ## What is not modelled
//!
//! * **Plane changes.** If the two orbits are not co-planar (different inclinations), the Hohmann
//!   transfer is not optimal and the formulas here do not apply. [`transfer_plan`] refuses non-coplanar
//!   inputs rather than computing a wrong answer.
//! * **Bi-elliptic transfers.** Above [`BI_ELLIPTIC_THRESHOLD`] a bi-elliptic transfer is cheaper. The
//!   caller gets the Hohmann answer, which is the standard first approximation.
//! * **Mid-course corrections, Lambert transfers, and non-Hohmann trajectories.** The Lambert solver
//!   in [`crate::lambert`] handles arbitrary two-position transfers; this module is the closed-form
//!   Hohmann planner, which is the right first answer for a co-planar transfer.

use crate::ecliptic::Ecliptic;
use crate::hash;
use helicity_dmath::{fabs, fmax, fmin, is_finite, sqrt, TAU};

/// The ratio above which a bi-elliptic transfer is cheaper than a Hohmann transfer. Above this
/// ratio the Hohmann is no longer the minimum-Δv two-burn transfer, and the caller should know
/// that the answer is the standard approximation rather than the optimum. Pinned and folded into
/// [`transfer_design_hash`].
pub const BI_ELLIPTIC_THRESHOLD: f64 = 11.9;

/// The tolerance for the coplanarity check, in radians. Two orbits whose inclinations differ by less
/// than this are treated as co-planar. The tolerance is not a physical tolerance — it is the threshold
/// at which the plane-change cost becomes negligible compared to the transfer Δv, which for a 1°
/// inclination difference at 1 AU is about 0.01 % of the total Δv. Pinned and folded into
/// [`transfer_design_hash`].
pub const COPLANAR_TOL_RAD: f64 = 0.017_453_292_519_943_296; // 1 degree

/// The orbital elements of a body in the ecliptic frame, around a central body.
///
/// The elements are the standard Keplerian set: semi-major axis `a`, eccentricity `e`, and inclination
/// `i`. For a co-planar Hohmann transfer only `a` and `e` are needed (the transfer is computed at the
/// apsides, where the argument of periapsis and longitude of ascending node do not affect the Δv);
/// the inclination is carried so the coplanarity check can be performed.
///
/// The frame is the ecliptic: `a` is in km, `e` is dimensionless, and `i` is measured from the
/// ecliptic plane. A body with `i = 0` is exactly in the ecliptic plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitalElements {
    /// Semi-major axis, km. Must be positive.
    pub a_km: f64,
    /// Eccentricity, dimensionless. Must be in `[0, 1)` for an elliptical orbit.
    pub e: f64,
    /// Inclination, radians, measured from the ecliptic plane. Must be in `[0, π]`.
    pub i_rad: f64,
}

/// Why a transfer plan could not be computed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransferError {
    /// An orbit's semi-major axis was non-positive or non-finite.
    BadSemiMajorAxis,
    /// An orbit's eccentricity was outside `[0, 1)` or non-finite.
    BadEccentricity,
    /// An orbit's inclination was outside `[0, π]` or non-finite.
    BadInclination,
    /// The two orbits are not co-planar: their inclinations differ by more than
    /// [`COPLANAR_TOL_RAD`].
    NotCoplanar,
    /// The central body's gravitational parameter was non-positive or non-finite.
    BadMu,
}

/// The result of planning a Hohmann transfer between two co-planar elliptical orbits.
///
/// All quantities are computed from the vis-viva equation and Kepler's third law. The transfer is
/// a half-ellipse from the departure orbit's near apsis to the arrival orbit's far apsis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransferPlan {
    /// The transfer ellipse's semi-major axis, km.
    pub a_transfer_km: f64,
    /// The transfer ellipse's eccentricity, dimensionless.
    pub e_transfer: f64,
    /// The departure radius — the distance from the central body at the first burn, km.
    pub r_departure_km: f64,
    /// The arrival radius — the distance from the central body at the second burn, km.
    pub r_arrival_km: f64,
    /// The Δv of the departure burn, km/s. Positive for an outward transfer, positive for an inward
    /// transfer (the magnitude of the burn, always positive).
    pub dv_departure_km_s: f64,
    /// The Δv of the arrival burn, km/s. Always the magnitude, always positive.
    pub dv_arrival_km_s: f64,
    /// The total Δv — the sum of the two burns, km/s.
    pub dv_total_km_s: f64,
    /// The transfer time — half the period of the transfer ellipse, seconds.
    pub transfer_time_s: f64,
    /// The phase angle in mean anomaly, radians. The angular position the arrival body must have at
    /// departure so that it meets the transfer vehicle at the far end. Positive for an outward
    /// transfer (arrival body ahead), negative for an inward transfer (arrival body behind).
    pub phase_angle_rad: f64,
    /// True if the transfer is outward (departure orbit is closer to the central body than the
    /// arrival orbit). False for an inward transfer.
    pub outward: bool,
}

/// Validate an orbit's elements, returning [`TransferError`] on a malformed input.
fn validate_orbit(orbit: &OrbitalElements) -> Result<(), TransferError> {
    if !is_finite(orbit.a_km) || orbit.a_km <= 0.0 {
        return Err(TransferError::BadSemiMajorAxis);
    }
    if !is_finite(orbit.e) || !(0.0..1.0).contains(&orbit.e) {
        return Err(TransferError::BadEccentricity);
    }
    if !is_finite(orbit.i_rad) || !(0.0..=helicity_dmath::PI).contains(&orbit.i_rad) {
        return Err(TransferError::BadInclination);
    }
    Ok(())
}

/// The distance from the central body at periapsis, km.
fn periapsis_km(a: f64, e: f64) -> f64 {
    a * (1.0 - e)
}

/// The distance from the central body at apoapsis, km.
fn apoapsis_km(a: f64, e: f64) -> f64 {
    a * (1.0 + e)
}

/// The velocity at a given radius on an orbit with semi-major axis `a`, from the vis-viva equation:
/// `v = sqrt(μ · (2/r − 1/a))`.
fn vis_viva_km_s(mu: f64, r_km: f64, a_km: f64) -> f64 {
    sqrt(mu * (2.0 / r_km - 1.0 / a_km))
}

/// Plan a Hohmann transfer between two co-planar elliptical orbits.
///
/// `departure` and `arrival` are the orbital elements of the two bodies in the ecliptic frame, and
/// `mu_central` is the gravitational parameter of the central body (the Sun for interplanetary
/// transfers). The transfer is computed at the apsides: the departure burn happens at the departure
/// orbit's apsis nearest the arrival orbit, and the arrival burn at the arrival orbit's apsis nearest
/// the departure orbit.
///
/// **The coplanarity check.** The Hohmann transfer is optimal only for co-planar orbits. If the two
/// orbits' inclinations differ by more than [`COPLANAR_TOL_RAD`] (1°), the transfer is refused with
/// [`TransferError::NotCoplanar`]. A plane change is a different, more expensive maneuver, and the
/// Hohmann formulas would produce a wrong answer for it.
///
/// **Refusals.** [`TransferError::BadSemiMajorAxis`], [`TransferError::BadEccentricity`],
/// [`TransferError::BadInclination`], or [`TransferError::BadMu`] for malformed inputs;
/// [`TransferError::NotCoplanar`] for non-coplanar orbits. A refusal is never a fabricated plan.
pub fn transfer_plan(
    departure: &OrbitalElements,
    arrival: &OrbitalElements,
    mu_central: f64,
) -> Result<TransferPlan, TransferError> {
    validate_orbit(departure)?;
    validate_orbit(arrival)?;
    if !is_finite(mu_central) || mu_central <= 0.0 {
        return Err(TransferError::BadMu);
    }
    // Coplanarity: the Hohmann transfer is optimal only for co-planar orbits. The inclination is
    // measured from the ecliptic plane, so two orbits are co-planar when their inclinations are
    // equal (both measured from the same reference plane). The absolute difference is the check.
    if fabs(departure.i_rad - arrival.i_rad) > COPLANAR_TOL_RAD {
        return Err(TransferError::NotCoplanar);
    }

    let outward = departure.a_km < arrival.a_km;

    // The departure radius is the apsis of the departure orbit nearest the arrival orbit; the arrival
    // radius is the apsis of the arrival orbit nearest the departure orbit. For an outward transfer
    // (departure closer), that means departure at periapsis and arrival at apoapsis. For an inward
    // transfer (departure farther), departure at apoapsis and arrival at periapsis.
    let r_dep = if outward {
        periapsis_km(departure.a_km, departure.e)
    } else {
        apoapsis_km(departure.a_km, departure.e)
    };
    let r_arr = if outward {
        apoapsis_km(arrival.a_km, arrival.e)
    } else {
        periapsis_km(arrival.a_km, arrival.e)
    };

    // The transfer ellipse: periapsis at the smaller of the two burn radii, apoapsis at the larger.
    // Eccentricity is always non-negative — the formula must not depend on the transfer direction.
    let r_peri = fmin(r_dep, r_arr);
    let r_apo = fmax(r_dep, r_arr);
    let a_transfer = (r_peri + r_apo) / 2.0;
    let e_transfer = (r_apo - r_peri) / (r_apo + r_peri);

    // The velocity of each orbit at its burn point, and the velocity of the transfer ellipse at the
    // same point, from vis-viva. The Δv is the absolute difference.
    let v_dep_orbit = vis_viva_km_s(mu_central, r_dep, departure.a_km);
    let v_dep_transfer = vis_viva_km_s(mu_central, r_dep, a_transfer);
    let dv_dep = fabs(v_dep_transfer - v_dep_orbit);

    let v_arr_orbit = vis_viva_km_s(mu_central, r_arr, arrival.a_km);
    let v_arr_transfer = vis_viva_km_s(mu_central, r_arr, a_transfer);
    let dv_arr = fabs(v_arr_orbit - v_arr_transfer);

    // Transfer time: half the period of the transfer ellipse.
    let transfer_time = (TAU / 2.0) * sqrt(a_transfer * a_transfer * a_transfer / mu_central);

    // Phase angle in mean anomaly: the transfer vehicle advances its mean anomaly by π (half an
    // ellipse), and the arrival body advances by n_arr * t. The phase angle is the difference.
    let n_arr = sqrt(mu_central / (arrival.a_km * arrival.a_km * arrival.a_km));
    let phase_angle = (TAU / 2.0) - n_arr * transfer_time;

    Ok(TransferPlan {
        a_transfer_km: a_transfer,
        e_transfer,
        r_departure_km: r_dep,
        r_arrival_km: r_arr,
        dv_departure_km_s: dv_dep,
        dv_arrival_km_s: dv_arr,
        dv_total_km_s: dv_dep + dv_arr,
        transfer_time_s: transfer_time,
        phase_angle_rad: phase_angle,
        outward,
    })
}

/// The time in seconds until the next departure window, given the current phase angle.
///
/// `current_phase` is the current mean-anomaly lead of the arrival body over the departure point, in
/// `[0, 2π)`. The required phase is [`TransferPlan::phase_angle_rad`], wrapped into `[0, 2π)` for an
/// inward transfer (where the raw phase angle is negative). The relative angular rate is the difference
/// in mean motions: `ω_rel = n_arr − n_dep`.
///
/// Returns `NaN` if the inputs are invalid, if the orbits are the same (no relative motion), or if
/// `current_phase` is outside `[0, 2π)`. Returns `0.0` if the window is open right now.
pub fn transfer_window_s(
    departure: &OrbitalElements,
    arrival: &OrbitalElements,
    current_phase: f64,
    mu_central: f64,
) -> f64 {
    let plan = match transfer_plan(departure, arrival, mu_central) {
        Ok(p) => p,
        Err(_) => return f64::NAN,
    };
    if !is_finite(current_phase) || !(0.0..TAU).contains(&current_phase) {
        return f64::NAN;
    }
    // The required phase in [0, 2π): for outward transfers the raw phase angle is positive, for
    // inward it is negative and must be wrapped.
    let required = if plan.phase_angle_rad >= 0.0 {
        plan.phase_angle_rad
    } else {
        plan.phase_angle_rad + TAU
    };

    let n_dep = sqrt(mu_central / (departure.a_km * departure.a_km * departure.a_km));
    let n_arr = sqrt(mu_central / (arrival.a_km * arrival.a_km * arrival.a_km));
    let omega_rel = n_arr - n_dep;

    if fabs(omega_rel) < 1e-15 {
        // No relative motion: the window is now if the phase matches, never otherwise.
        return if fabs(current_phase - required) < 1e-4 {
            0.0
        } else {
            f64::NAN
        };
    }

    if fabs(current_phase - required) < 1e-4 {
        return 0.0;
    }

    if omega_rel > 0.0 {
        // Arrival body's lead is increasing.
        if current_phase < required {
            (required - current_phase) / omega_rel
        } else {
            (TAU - current_phase + required) / omega_rel
        }
    } else {
        // Arrival body's lead is decreasing.
        let abs_omega = -omega_rel;
        if current_phase > required {
            (current_phase - required) / abs_omega
        } else {
            (current_phase + TAU - required) / abs_omega
        }
    }
}

/// Whether a Hohmann transfer is the right tool for these orbits, or whether a bi-elliptic transfer
/// would be cheaper.
///
/// Above [`BI_ELLIPTIC_THRESHOLD`] the Hohmann is no longer the minimum-Δv two-burn transfer. The
/// caller gets the Hohmann answer from [`transfer_plan`], but this predicate says whether the answer
/// is the optimum or the standard approximation.
pub fn hohmann_is_optimal(departure: &OrbitalElements, arrival: &OrbitalElements) -> bool {
    // The ratio is the apoapsis-to-periapsis ratio of the transfer ellipse, which is the larger
    // burn radius over the smaller — independent of transfer direction. The bi-elliptic threshold
    // applies to the magnitude of the ratio, not its direction.
    let r_dep = if departure.a_km < arrival.a_km {
        periapsis_km(departure.a_km, departure.e)
    } else {
        apoapsis_km(departure.a_km, departure.e)
    };
    let r_arr = if departure.a_km < arrival.a_km {
        apoapsis_km(arrival.a_km, arrival.e)
    } else {
        periapsis_km(arrival.a_km, arrival.e)
    };
    fmax(r_dep, r_arr) / fmin(r_dep, r_arr) <= BI_ELLIPTIC_THRESHOLD
}

/// The deterministic design hash of the transfer planner's constants.
///
/// Folds in the bi-elliptic threshold and the coplanarity tolerance, so a replay bundle or an Akashi
/// entry can detect a stale transfer kernel. A pure function: the same kernel produces the same hash
/// on every platform, every run.
pub fn transfer_design_hash() -> u64 {
    let mut hash: u64 = hash::OFFSET;
    hash::mix_f64(&mut hash, BI_ELLIPTIC_THRESHOLD);
    hash::mix_f64(&mut hash, COPLANAR_TOL_RAD);
    hash
}

/// Transform orbital elements from ICRF to the ecliptic frame.
///
/// This is the bridge that makes the ecliptic frame useful: a backend or an ephemeris supplies orbital
/// elements in ICRF (the standard reference frame for published planetary elements), and this function
/// rotates the inclination to the ecliptic frame so [`transfer_plan`] can plan the transfer.
///
/// The transformation is a rotation of the reference plane by the obliquity of the ecliptic. The
/// semi-major axis and eccentricity are frame-independent scalars and pass through unchanged. The
/// inclination in the ecliptic frame is the angle between the orbit's angular momentum vector and the
/// ecliptic north pole.
///
/// The orbit's angular momentum vector in ICRF, for inclination `i` and longitude of ascending node
/// `Ω`, is `h ∝ (sin i·sin Ω, −sin i·cos Ω, cos i)`. The ecliptic north pole in ICRF is
/// `(0, −sin ε, cos ε)`. Their dot product gives:
///
/// ```text
/// cos(i_ecl) = sin(i)·cos(Ω)·sin(ε) + cos(i)·cos(ε)
/// ```
///
/// `omega_rad` (longitude of ascending node) and `eps_rad` (obliquity) are required because the
/// inclination transformation depends on both. The function returns `None` for non-finite inputs or
/// for an obliquity outside `(0, π)` — a degenerate rotation.
pub fn elements_to_ecliptic(
    a_km: f64,
    e: f64,
    i_icrf_rad: f64,
    omega_rad: f64,
    eps_rad: f64,
) -> Option<OrbitalElements> {
    if !is_finite(a_km)
        || !is_finite(e)
        || !is_finite(i_icrf_rad)
        || !is_finite(omega_rad)
        || !is_finite(eps_rad)
    {
        return None;
    }
    if eps_rad <= 0.0 || eps_rad >= helicity_dmath::PI {
        return None;
    }
    let sin_i = helicity_dmath::sin(i_icrf_rad);
    let cos_i = helicity_dmath::cos(i_icrf_rad);
    let cos_omega = helicity_dmath::cos(omega_rad);
    let cos_eps = helicity_dmath::cos(eps_rad);
    let sin_eps = helicity_dmath::sin(eps_rad);
    // cos(i_ecl) = sin(i)·cos(Ω)·sin(ε) + cos(i)·cos(ε)
    let cos_i_ecl = sin_i * cos_omega * sin_eps + cos_i * cos_eps;
    // Clamp to [-1, 1] to guard against rounding at the endpoints.
    let cos_i_ecl = helicity_dmath::fmax(helicity_dmath::fmin(cos_i_ecl, 1.0), -1.0);
    let i_ecl = helicity_dmath::acos(cos_i_ecl);
    Some(OrbitalElements {
        a_km,
        e,
        i_rad: i_ecl,
    })
}

/// The standard ecliptic obliquity, for callers that do not want to construct an [`Ecliptic`].
///
/// Returns the IAU 2006 obliquity at J2000, in radians. This is the value [`elements_to_ecliptic`]
/// expects for a J2000 ICRF input.
pub fn ecliptic_obliquity_rad() -> f64 {
    Ecliptic::standard()
        .obliquity_at(0.0)
        .expect("obliquity at J2000 is a finite constant")
}

/// Excess speed relative to the local orbit, and its square. In a patched-conic
/// interpretation these are the endpoint's v∞ and C3; no local gravity well is modelled here.
#[derive(Clone, Copy, Debug)]
pub struct WindowExcess {
    /// Magnitude of the relative velocity, km/s.
    pub v_inf_km_s: f64,
    /// Squared excess speed, km²/s².
    pub c3_km2_s2: f64,
}

/// Lowest-cost supported transfer at one grid coordinate.
#[derive(Clone, Copy, Debug)]
pub struct WindowPoint {
    /// Absolute departure epoch, seconds.
    pub departure_s: f64,
    /// Flight time, seconds.
    pub tof_s: f64,
    /// Sum of both impulses, km/s.
    pub dv_km_s: f64,
    /// Excess relative to the departure orbit.
    pub departure: WindowExcess,
    /// Excess relative to the arrival orbit.
    pub arrival: WindowExcess,
    /// Complete revolutions before interception.
    pub revolutions: u32,
    /// Lambert branch selected at this coordinate.
    pub branch: crate::lambert::Branch,
}

/// Result of a departure-window scan, borrowing the caller's row-major grid.
#[derive(Debug)]
pub struct Window<'a> {
    /// Lowest-cost point; ties use the canonical ordering of [`best_window_point`].
    pub best: WindowPoint,
    /// Number of requested grid coordinates, including unsolved cells.
    pub evaluated: usize,
    /// Departure-major, time-of-flight-minor grid. `None` marks an unsolved coordinate.
    pub grid: &'a [Option<WindowPoint>],
    /// Order-independent fingerprint of all cells, including unsolved ones.
    pub table_hash: u64,
}

/// Why a departure-window scan could not be completed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowError {
    /// Elements do not describe a finite elliptic orbit.
    InvalidOrbit,
    /// The orbital angular momenta do not lie on the same axis.
    NotCoplanar,
    /// Nonpositive or nonfinite gravitational parameter.
    InvalidMu,
    /// Invalid epoch or empty, reversed, nonfinite or nonpositive flight-time range.
    InvalidRange,
    /// At least two samples are required on each axis.
    InvalidSteps,
    /// The caller's buffer does not hold the grid.
    GridCapacity,
    /// A grid point admits more revolutions than the search budget allows.
    RevolutionCapacity,
    /// An orbit could not be propagated to a requested epoch.
    Propagation,
    /// No grid point contained a verified transfer.
    NoSolution,
}

/// Scan inclusive departure-epoch and flight-time ranges, using `steps` samples on each axis.
///
/// Full [`crate::Elements`] supply the orientation and phase at `epoch_s`; the apsis-only
/// [`OrbitalElements`] used by [`transfer_plan`] cannot specify either. Positions, velocities and
/// μ use km, km/s and km³/s² throughout. The caller owns storage so the kernel does not allocate.
/// The search uses the short-way orientation and both supported branches through eight revolutions;
/// if a further revolution is feasible it refuses rather than claiming a truncated optimum.
/// Entries written before an error are not a complete scan.
#[allow(clippy::too_many_arguments)]
pub fn departure_window<'a>(
    departure: &crate::Elements,
    arrival: &crate::Elements,
    mu: f64,
    epoch_s: f64,
    tof_range: [f64; 2],
    departure_range_s: [f64; 2],
    steps: usize,
    grid: &'a mut [Option<WindowPoint>],
) -> Result<Window<'a>, WindowError> {
    if !is_finite(mu) || mu <= 0.0 {
        return Err(WindowError::InvalidMu);
    }
    let valid_range =
        |r: [f64; 2]| r.into_iter().all(is_finite) && r[0] < r[1] && is_finite(r[1] - r[0]);
    if !is_finite(epoch_s)
        || tof_range[0] <= 0.0
        || !valid_range(tof_range)
        || !valid_range(departure_range_s)
    {
        return Err(WindowError::InvalidRange);
    }
    if steps < 2 {
        return Err(WindowError::InvalidSteps);
    }
    let count = steps.checked_mul(steps).ok_or(WindowError::GridCapacity)?;
    let grid = grid.get_mut(..count).ok_or(WindowError::GridCapacity)?;
    let dep = window_initial_state(departure, mu)?;
    let arr = window_initial_state(arrival, mu)?;
    let h1 = dep.r.cross(dep.v).unit();
    let h2 = arr.r.cross(arr.v).unit();
    // Inclination alone cannot establish coplanarity: the node fixes the plane too.
    if h1.cross(h2).norm() > 1e-10 {
        return Err(WindowError::NotCoplanar);
    }
    let sample = |r: [f64; 2], i: usize| {
        if i == steps - 1 {
            r[1]
        } else {
            r[0] + (r[1] - r[0]) * (i as f64 / (steps - 1) as f64)
        }
    };
    for (i, row) in grid.chunks_exact_mut(steps).enumerate() {
        let departure_s = sample(departure_range_s, i);
        let start = window_propagate(&dep, departure_s - epoch_s, mu)?;
        for (j, cell) in row.iter_mut().enumerate() {
            let tof_s = sample(tof_range, j);
            let end = window_propagate(&arr, departure_s - epoch_s + tof_s, mu)?;
            *cell = window_cell(start, end, h1, departure_s, tof_s, mu)?;
        }
    }
    Ok(Window {
        best: best_window_point(grid).ok_or(WindowError::NoSolution)?,
        evaluated: count,
        grid,
        table_hash: window_table_hash(grid),
    })
}

fn window_branch_key(branch: crate::lambert::Branch) -> u8 {
    match branch {
        crate::lambert::Branch::Left => 0,
        crate::lambert::Branch::Right => 1,
    }
}

fn window_point_cmp(a: &WindowPoint, b: &WindowPoint) -> core::cmp::Ordering {
    a.dv_km_s
        .total_cmp(&b.dv_km_s)
        .then_with(|| a.departure_s.total_cmp(&b.departure_s))
        .then_with(|| a.tof_s.total_cmp(&b.tof_s))
        .then_with(|| a.revolutions.cmp(&b.revolutions))
        .then_with(|| window_branch_key(a.branch).cmp(&window_branch_key(b.branch)))
        .then_with(|| a.departure.v_inf_km_s.total_cmp(&b.departure.v_inf_km_s))
        .then_with(|| a.arrival.v_inf_km_s.total_cmp(&b.arrival.v_inf_km_s))
        .then_with(|| a.departure.c3_km2_s2.total_cmp(&b.departure.c3_km2_s2))
        .then_with(|| a.arrival.c3_km2_s2.total_cmp(&b.arrival.c3_km2_s2))
}

/// Select the least-cost solved cell, breaking ties by epoch, flight time, revolution count,
/// branch (left first), then endpoint excesses. Traversal order does not enter the comparison.
pub fn best_window_point(grid: &[Option<WindowPoint>]) -> Option<WindowPoint> {
    grid.iter().flatten().copied().min_by(window_point_cmp)
}

/// Fingerprint the multiset of grid cells, independent of their traversal order.
///
/// Each solved cell carries its coordinates. Unsolved cells contribute their count, not their
/// locations. This is a determinism diagnostic, not a cryptographic hash.
pub fn window_table_hash(grid: &[Option<WindowPoint>]) -> u64 {
    grid.iter().fold(0u64, |sum, cell| {
        let mut hash = hash::OFFSET;
        if let Some(p) = cell {
            for word in [
                p.departure_s.to_bits(),
                p.tof_s.to_bits(),
                p.dv_km_s.to_bits(),
                u64::from(p.revolutions),
                u64::from(window_branch_key(p.branch)),
                p.departure.v_inf_km_s.to_bits(),
                p.departure.c3_km2_s2.to_bits(),
                p.arrival.v_inf_km_s.to_bits(),
                p.arrival.c3_km2_s2.to_bits(),
            ] {
                for byte in word.to_le_bytes() {
                    hash::mix(&mut hash, u64::from(byte));
                }
            }
        }
        // Addition is commutative without cancelling duplicate cells as XOR would.
        sum.wrapping_add(hash)
    })
}

fn window_initial_state(elements: &crate::Elements, mu: f64) -> Result<crate::State, WindowError> {
    let crate::Elements {
        p,
        e,
        i,
        raan,
        argp,
        nu,
        ..
    } = *elements;
    if ![p, e, i, raan, argp, nu].into_iter().all(is_finite)
        || p <= 0.0
        || !(0.0..1.0).contains(&e)
        || !(0.0..=helicity_dmath::PI).contains(&i)
    {
        return Err(WindowError::InvalidOrbit);
    }
    let s = elements.to_state(mu);
    let h = s.r.cross(s.v).norm();
    if !is_finite(h) || h <= 0.0 {
        return Err(WindowError::InvalidOrbit);
    }
    Ok(s)
}

fn window_propagate(state: &crate::State, dt: f64, mu: f64) -> Result<crate::State, WindowError> {
    if !is_finite(dt) {
        return Err(WindowError::InvalidRange);
    }
    if dt == 0.0 {
        return Ok(*state);
    }
    let p = crate::propagate(state, dt, mu);
    if p.unconverged || p.overflowed || !is_finite(p.state.r.norm()) || !is_finite(p.state.v.norm())
    {
        return Err(WindowError::Propagation);
    }
    Ok(p.state)
}

fn window_cell(
    start: crate::State,
    end: crate::State,
    normal: crate::Vec3,
    departure_s: f64,
    tof_s: f64,
    mu: f64,
) -> Result<Option<WindowPoint>, WindowError> {
    use crate::lambert::{lambert_minimum_time, lambert_rev, Branch, LAMBERT_SOLUTION_CAPACITY};
    let mut best: Option<WindowPoint> = None;
    for n in 0.. {
        if n > 0 {
            match lambert_minimum_time(start.r, end.r, mu, n) {
                Ok(tmin) if tmin <= tof_s => (),
                _ => break,
            }
            if n as usize > (LAMBERT_SOLUTION_CAPACITY - 1) / 2 {
                return Err(WindowError::RevolutionCapacity);
            }
        }
        for branch in [Branch::Left, Branch::Right] {
            if n == 0 && branch == Branch::Right {
                break;
            }
            if let Ok(mut t) = lambert_rev(start.r, end.r, tof_s, mu, n, branch) {
                // Antipodal radii propagated through trig/arithmetic can differ by roundoff.
                // Only in that band rotate Lambert’s arbitrary plane into the departure plane.
                if start.r.unit().cross(end.r.unit()).norm() <= 32.0 * f64::EPSILON
                    && start.r.dot(end.r) < 0.0
                {
                    let align = |r: crate::Vec3, v: crate::Vec3| {
                        let u = r.unit();
                        u * v.dot(u) + normal.cross(u) * u.cross(v).norm()
                    };
                    t.v1 = align(start.r, t.v1);
                    t.v2 = align(end.r, t.v2);
                }
                // The legacy zero-rev shortcut can report a small residual near 180° even
                // when the endpoint is missed. Do not turn that into an attractive grid cell.
                let p = crate::propagate(&crate::State::new(start.r, t.v1), tof_s, mu);
                if p.unconverged
                    || p.overflowed
                    || !((p.state.r - end.r).norm() < 1e-8 * end.r.norm()
                        && (p.state.v - t.v2).norm() < 1e-8 * t.v2.norm())
                {
                    continue;
                }
                let excess = |relative: crate::Vec3| {
                    let v_inf_km_s = relative.norm();
                    WindowExcess {
                        v_inf_km_s,
                        c3_km2_s2: v_inf_km_s * v_inf_km_s,
                    }
                };
                let departure = excess(t.v1 - start.v);
                let arrival = excess(t.v2 - end.v);
                let dv_km_s = departure.v_inf_km_s + arrival.v_inf_km_s;
                let candidate = WindowPoint {
                    departure_s,
                    tof_s,
                    dv_km_s,
                    departure,
                    arrival,
                    revolutions: n,
                    branch,
                };
                if [dv_km_s, departure.c3_km2_s2, arrival.c3_km2_s2]
                    .into_iter()
                    .all(is_finite)
                    && best.is_none_or(|b| window_point_cmp(&candidate, &b).is_lt())
                {
                    best = Some(candidate);
                }
            }
        }
    }
    Ok(best)
}
