//! The Ghost Run: one counterfactual, played back against the real flight
//!
//! `helicity_astro::ghost` is the counterfactual replay (`GAME-DESIGN-BIBLE.md` §6.3): "one
//! counterfactual, played back side by side with the real flight: only the input you changed." It is
//! nearly free because [`helicity_astro::rocket`] is already a pure function of the launch parameters
//! -- a counterfactual is that same function called with exactly one input replaced.
//!
//! The kernel owns the counterfactual semantics, so these exports are stateless accessors over it,
//! the same shape as the rocket exports above. A Ghost Run is described by the real launch parameters
//! (the same four scalars the rocket ABI takes) plus a change: which of the four inputs to replace
//! (`change_code`: 0=latitude, 1=azimuth, 2=elevation, 3=burnout velocity) and the new value in
//! kernel units (radians, or km/s for velocity). Every accessor rebuilds the counterfactual from that
//! `(real, change)` triple and returns one field of the result -- so a verifier who re-derives the
//! counterfactual from the same triple gets the same reading or delta on every platform, every run.
//!
//! The counterfactual trajectory itself is sampled through
//! [`crate::ghost::ghost_state_x`]/[`crate::ghost::ghost_state_y`]/
//! [`crate::ghost::ghost_state_z`]: each builds the counterfactual parameters and calls
//! [`helicity_astro::rocket::rocket_state_at`], so the yellow path the page draws is the kernel's own
//! trajectory under the changed input, not a curve the page invented. The readings
//! ([`ghost_cf_*`]) and the deltas ([`ghost_d_*`]) are the numbers the player reads to judge what the
//! one changed input did.
//!
//! A change whose new value makes the counterfactual degenerate -- or a `change_code` the kernel does
//! not know -- is refused: every float field crosses as `NaN` and the verdict as `3` (Refused), the
//! same convention the rocket ABI uses. A `NaN` delta means "this reading does not apply to one of the
//! two flights" -- a refusal, not a fabricated difference.

use crate::scene::launch_params;

/// Build the real parameters and a [`GhostChange`] from the ABI's six scalar arguments.
///
/// The single place the six ABI arguments become the kernel's `(real, change)` triple, so the
/// accessors below cannot describe two different counterfactuals. Returns `None` when the change
/// code is not one the kernel knows -- a future input added by an older page must not silently
/// become, say, a latitude change.
fn ghost_inputs(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> Option<(
    helicity_astro::rocket::LaunchParams,
    helicity_astro::ghost::GhostChange,
)> {
    let real = launch_params(real_lat, real_az, real_el, real_v);
    let input = helicity_astro::ghost::GhostInput::from_code(change_code as u8)?;
    let change = helicity_astro::ghost::GhostChange {
        input,
        value: change_value,
    };
    Some((real, change))
}

/// `x` of the counterfactual rocket position at time `t` seconds after launch, km.
///
/// The counterfactual rocket's position at time `t`, for the real launch under a single-input
/// change. `NaN` if the change is refused (an unknown change code, or a new value that makes the
/// counterfactual degenerate) or the trajectory has not been modelled at that time.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_state_x(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
    t: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            let cf = helicity_astro::ghost::ghost_params(&real, &change);
            helicity_astro::rocket::rocket_state_at(&cf, t).r.x
        }
        None => f64::NAN,
    }
}

/// `y` of the counterfactual rocket position at time `t` seconds after launch, km. See
/// [`crate::ghost::ghost_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn ghost_state_y(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
    t: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            let cf = helicity_astro::ghost::ghost_params(&real, &change);
            helicity_astro::rocket::rocket_state_at(&cf, t).r.y
        }
        None => f64::NAN,
    }
}

/// `z` of the counterfactual rocket position at time `t` seconds after launch, km. See
/// [`crate::ghost::ghost_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn ghost_state_z(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
    t: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            let cf = helicity_astro::ghost::ghost_params(&real, &change);
            helicity_astro::rocket::rocket_state_at(&cf, t).r.z
        }
        None => f64::NAN,
    }
}

/// The counterfactual apogee altitude, km. `NaN` if the change is refused.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_apogee_km(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change)
                .counterfactual
                .apogee_km
        }
        None => f64::NAN,
    }
}

/// The counterfactual time to apogee, seconds. `NaN` if the change is refused.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_time_to_apogee_s(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change)
                .counterfactual
                .time_to_apogee_s
        }
        None => f64::NAN,
    }
}

/// The counterfactual impact time, seconds. `NaN` if the change is refused or the counterfactual is
/// orbital (no impact).
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_impact_time_s(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change)
                .counterfactual
                .impact_time_s
        }
        None => f64::NAN,
    }
}

/// The counterfactual ground range, km. `NaN` if the change is refused or the counterfactual is
/// orbital (no impact, so no range).
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_range_km(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change)
                .counterfactual
                .range_km
        }
        None => f64::NAN,
    }
}

/// The verdict on the counterfactual flight, as a `u32`: `0`=Suborbital, `1`=Orbital, `2`=Escape,
/// `3`=Refused (an unknown change code, or a degenerate new value).
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_verdict(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> u32 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => match helicity_astro::ghost::ghost_run(&real, &change)
            .counterfactual
            .verdict
        {
            helicity_astro::rocket::RocketVerdict::Suborbital => 0,
            helicity_astro::rocket::RocketVerdict::Orbital => 1,
            helicity_astro::rocket::RocketVerdict::Escape => 2,
            helicity_astro::rocket::RocketVerdict::Refused => 3,
        },
        None => 3,
    }
}

/// The apogee delta: counterfactual apogee minus real apogee, km. `NaN` if either apogee is
/// undefined (the change is refused, or one flight is escape).
#[unsafe(no_mangle)]
pub extern "C" fn ghost_d_apogee_km(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => helicity_astro::ghost::ghost_run(&real, &change).apogee_delta_km,
        None => f64::NAN,
    }
}

/// The time-to-apogee delta: counterfactual minus real, seconds. `NaN` if either is undefined.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_d_time_to_apogee_s(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change).time_to_apogee_delta_s
        }
        None => f64::NAN,
    }
}

/// The impact-time delta: counterfactual minus real, seconds. `NaN` if either impact is undefined.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_d_impact_time_s(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => helicity_astro::ghost::ghost_run(&real, &change).impact_delta_s,
        None => f64::NAN,
    }
}

/// The range delta: counterfactual range minus real range, km. `NaN` if either range is undefined.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_d_range_km(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => helicity_astro::ghost::ghost_run(&real, &change).range_delta_km,
        None => f64::NAN,
    }
}

/// The deterministic design hash of the Ghost Run kernel's constants.
///
/// Folds in the number of launch inputs a Ghost Run can change and the number of deltas it reports,
/// so a replay bundle or Akashi entry can detect a stale Ghost Run kernel. A pure function: the same
/// kernel produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_design_hash() -> u64 {
    helicity_astro::ghost::ghost_design_hash()
}
