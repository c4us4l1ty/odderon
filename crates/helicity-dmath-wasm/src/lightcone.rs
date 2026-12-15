//! Deeper light-cone comms (Block N4: the causal structure beyond light-time)

/// The radius of the light cone after `dt_s` seconds, in km: `c * dt_s`.
///
/// The region a signal can reach from a point after time `dt_s`. `NaN` for a non-finite or
/// non-positive time.
#[unsafe(no_mangle)]
pub extern "C" fn light_cone_radius_km(dt_s: f64) -> f64 {
    helicity_astro::lightcone::light_cone_radius_km(dt_s).unwrap_or(f64::NAN)
}

/// Whether a position at distance `r_km` is within the light cone after `dt_s` seconds.
///
/// `1` if reachable (a signal sent now can arrive), `0` if not. `0` for non-finite or
/// non-positive inputs.
#[unsafe(no_mangle)]
pub extern "C" fn causal_reachable(r_km: f64, dt_s: f64) -> u32 {
    if helicity_astro::lightcone::causal_reachable(r_km, dt_s) {
        1
    } else {
        0
    }
}

/// The Euclidean magnitude of a displacement vector given its Cartesian components, in km.
/// `NaN` for non-finite components or a non-finite magnitude.
#[unsafe(no_mangle)]
pub extern "C" fn signal_distance_km(dx: f64, dy: f64, dz: f64) -> f64 {
    helicity_astro::lightcone::signal_distance_km(dx, dy, dz).unwrap_or(f64::NAN)
}

/// The relativistic Doppler factor: `f_received / f_emitted` for a source moving at
/// `v_km_s` relative to the observer, with the signal at angle `theta_rad` to the velocity
/// vector. `NaN` for non-finite inputs or a velocity at or above the speed of light.
#[unsafe(no_mangle)]
pub extern "C" fn doppler_factor(v_km_s: f64, theta_rad: f64) -> f64 {
    helicity_astro::lightcone::doppler_factor(v_km_s, theta_rad).unwrap_or(f64::NAN)
}

/// The relativistic Doppler factor computed directly from a velocity vector and a line-of-sight
/// direction vector, so the caller supplies raw geometry and the kernel owns every trigonometric
/// and relativistic step. `NaN` for non-finite components, zero magnitudes, or a speed at or above
/// the speed of light. See `doppler_factor` for the formula.
#[unsafe(no_mangle)]
pub extern "C" fn doppler_factor_from_vecs(
    vx: f64,
    vy: f64,
    vz: f64,
    lx: f64,
    ly: f64,
    lz: f64,
) -> f64 {
    helicity_astro::lightcone::doppler_factor_from_vecs(vx, vy, vz, lx, ly, lz).unwrap_or(f64::NAN)
}

/// The inverse-square attenuation: the fraction of transmitted signal power that survives at
/// distance `d_km`, relative to the reference distance `d_ref_km`. `NaN` for non-finite or
/// non-positive distances.
#[unsafe(no_mangle)]
pub extern "C" fn signal_power_ratio(d_km: f64, d_ref_km: f64) -> f64 {
    helicity_astro::lightcone::signal_power_ratio(d_km, d_ref_km).unwrap_or(f64::NAN)
}

/// The deterministic design hash of the light-cone module's constants.
///
/// Folds in the speed of light (reused from `lighttime`, not duplicated) and the inverse-square
/// exponent, so a replay bundle or an Akashi entry can detect a stale light-cone kernel.
#[unsafe(no_mangle)]
pub extern "C" fn lightcone_design_hash() -> u64 {
    helicity_astro::lightcone::lightcone_design_hash()
}
