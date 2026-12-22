//! Ideal rocket-engine relations used by vehicle and ascent physics.
//!
//! These are force and mass-flow laws, not an authored thrust curve. Real engines still need measured or
//! assumed thrust and specific impulse inputs; this module refuses to supply a convenient default.

use helicity_dmath::{is_finite, ln};

use crate::{atmosphere::STANDARD_GRAVITY_M_S2, Vec3};

/// Propellant mass flow for steady thrust and specific impulse, kg/s.
///
/// `ṁ = F / (Isp g₀)`. Zero thrust is valid and returns zero flow. Invalid or negative inputs are refused.
pub fn mass_flow_kg_s(thrust_n: f64, specific_impulse_s: f64) -> Option<f64> {
    if !is_finite(thrust_n)
        || !is_finite(specific_impulse_s)
        || thrust_n < 0.0
        || specific_impulse_s <= 0.0
    {
        return None;
    }
    Some(thrust_n / (specific_impulse_s * STANDARD_GRAVITY_M_S2))
}

/// Ideal burn duration for a specified propellant load, seconds.
pub fn burn_duration_s(
    propellant_mass_kg: f64,
    thrust_n: f64,
    specific_impulse_s: f64,
) -> Option<f64> {
    if !is_finite(propellant_mass_kg) || propellant_mass_kg < 0.0 {
        return None;
    }
    if propellant_mass_kg == 0.0 {
        return Some(0.0);
    }
    let flow = mass_flow_kg_s(thrust_n, specific_impulse_s)?;
    if flow <= 0.0 {
        return None;
    }
    Some(propellant_mass_kg / flow)
}

/// Ideal, constant-specific-impulse rocket-equation Δv in km/s.
///
/// `Δv = Isp g₀ ln(m_initial / m_final)`. This is the ideal velocity increment only: it does not
/// include gravity loss, aerodynamic drag, steering loss, or finite-burn trajectory geometry.
pub fn ideal_delta_v_km_s(
    specific_impulse_s: f64,
    initial_mass_kg: f64,
    final_mass_kg: f64,
) -> Option<f64> {
    if !is_finite(specific_impulse_s)
        || !is_finite(initial_mass_kg)
        || !is_finite(final_mass_kg)
        || specific_impulse_s <= 0.0
        || final_mass_kg <= 0.0
        || initial_mass_kg <= final_mass_kg
    {
        return None;
    }
    let delta_v =
        specific_impulse_s * STANDARD_GRAVITY_M_S2 * ln(initial_mass_kg / final_mass_kg) / 1000.0;
    if is_finite(delta_v) && delta_v > 0.0 {
        Some(delta_v)
    } else {
        None
    }
}

/// Acceleration imparted by a thrust vector, in km/s².
///
/// The direction is normalized here: its magnitude is not allowed to multiply the engine's thrust.
/// A zero direction is refused when thrust is positive; zero thrust yields zero acceleration regardless
/// of direction.
pub fn thrust_acceleration_km_s2(
    thrust_n: f64,
    thrust_direction: Vec3,
    vehicle_mass_kg: f64,
) -> Option<Vec3> {
    if !is_finite(thrust_n)
        || !is_finite(vehicle_mass_kg)
        || !is_finite(thrust_direction.x)
        || !is_finite(thrust_direction.y)
        || !is_finite(thrust_direction.z)
        || thrust_n < 0.0
        || vehicle_mass_kg <= 0.0
    {
        return None;
    }
    if thrust_n == 0.0 {
        return Some(Vec3::ZERO);
    }
    let direction_norm = thrust_direction.norm();
    if !is_finite(direction_norm) || direction_norm == 0.0 {
        return None;
    }
    let acceleration_km_s2 = thrust_n / vehicle_mass_kg / 1000.0;
    let acceleration = thrust_direction * (acceleration_km_s2 / direction_norm);
    if is_finite(acceleration.x) && is_finite(acceleration.y) && is_finite(acceleration.z) {
        Some(acceleration)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{burn_duration_s, ideal_delta_v_km_s, mass_flow_kg_s, thrust_acceleration_km_s2};
    use crate::Vec3;

    fn near(actual: f64, expected: f64, tolerance: f64) -> bool {
        let difference = actual - expected;
        difference >= -tolerance && difference <= tolerance
    }

    #[test]
    fn engine_mass_flow_and_burn_duration_follow_specific_impulse_definition() {
        let flow = mass_flow_kg_s(1_000.0, 300.0).expect("positive engine");
        assert!(near(flow, 0.339_905_404_3, 1e-10));
        let duration = burn_duration_s(50.0, 1_000.0, 300.0).expect("finite propellant load");
        assert!(near(duration, 50.0 / flow, 1e-10));
        assert_eq!(burn_duration_s(0.0, 1_000.0, 300.0), Some(0.0));
    }

    #[test]
    fn ideal_rocket_equation_matches_mass_ratio_solution() {
        let delta_v = ideal_delta_v_km_s(300.0, 100.0, 50.0).expect("positive mass ratio");
        assert!(near(delta_v, 2.039_235_54, 1e-8));
    }

    #[test]
    fn thrust_acceleration_normalizes_direction_and_converts_to_km_per_second_squared() {
        let acceleration = thrust_acceleration_km_s2(1_000.0, Vec3::new(0.0, 3.0, 4.0), 100.0)
            .expect("valid engine and direction");
        assert!(near(acceleration.x, 0.0, 1e-15));
        assert!(near(acceleration.y, 0.006, 1e-12));
        assert!(near(acceleration.z, 0.008, 1e-12));
        assert!(near(acceleration.norm(), 0.01, 1e-12));
        assert_eq!(
            thrust_acceleration_km_s2(0.0, Vec3::ZERO, 100.0),
            Some(Vec3::ZERO)
        );
        assert!(thrust_acceleration_km_s2(1.0, Vec3::ZERO, 100.0).is_none());
    }

    #[test]
    fn impossible_engine_inputs_are_refused() {
        assert!(mass_flow_kg_s(-1.0, 300.0).is_none());
        assert!(burn_duration_s(10.0, 0.0, 300.0).is_none());
        assert!(ideal_delta_v_km_s(300.0, 10.0, 10.0).is_none());
        assert!(ideal_delta_v_km_s(300.0, 10.0, 0.0).is_none());
    }
}
