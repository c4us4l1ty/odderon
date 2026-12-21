//! Instantaneous Earth-vehicle force model for launch and atmospheric flight.
//!
//! The acceleration is the sum of the Earth's measured J2–J4 zonal gravity field, aerodynamic drag relative
//! to a co-rotating standard atmosphere, and an explicitly supplied thrust vector. It is a force model, not a
//! trajectory integrator: no attitude dynamics, winds, staging, or engine transient is implied. The atmosphere
//! declares its altitude domain and this function propagates that refusal rather than inventing an upper-air
//! density.

use helicity_dmath::is_finite;

use crate::{
    aerodynamics::earth_atmospheric_drag_km_s2, integrate::accel_zonal, j2, mu,
    propulsion::thrust_acceleration_km_s2, radius, Vec3,
};

/// Total Earth-vehicle acceleration, in km/s², at one inertial state.
///
/// Position and velocity use the kernel's geocentric inertial km and km/s. Vehicle mass, thrust, drag area,
/// and density inputs follow the SI conventions at their force-law boundaries. Drag is computed against
/// Earth's co-rotating 1976 standard atmosphere. Returns `None` for invalid vehicle inputs, a degenerate
/// position, or an altitude outside the atmosphere model's declared domain.
pub fn earth_vehicle_acceleration_km_s2(
    position_km: Vec3,
    inertial_velocity_km_s: Vec3,
    vehicle_mass_kg: f64,
    thrust_n: f64,
    thrust_direction: Vec3,
    drag_coefficient: f64,
    reference_area_m2: f64,
) -> Option<Vec3> {
    let position_norm = position_km.norm();
    if !is_finite(position_norm)
        || position_norm <= 0.0
        || !is_finite(inertial_velocity_km_s.x)
        || !is_finite(inertial_velocity_km_s.y)
        || !is_finite(inertial_velocity_km_s.z)
        || !is_finite(vehicle_mass_kg)
        || vehicle_mass_kg <= 0.0
    {
        return None;
    }

    let gravity = accel_zonal(
        position_km,
        mu::EARTH,
        j2::EARTH_J2,
        j2::EARTH_J3,
        j2::EARTH_J4,
        radius::EARTH,
    );
    let drag = earth_atmospheric_drag_km_s2(
        position_km,
        inertial_velocity_km_s,
        drag_coefficient,
        reference_area_m2,
        vehicle_mass_kg,
    )?;
    let thrust = thrust_acceleration_km_s2(thrust_n, thrust_direction, vehicle_mass_kg)?;
    let total = gravity + drag + thrust;
    if is_finite(total.x) && is_finite(total.y) && is_finite(total.z) {
        Some(total)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::earth_vehicle_acceleration_km_s2;
    use crate::{
        aerodynamics::{co_rotating_atmosphere_velocity_km_s, EARTH_ROTATION_RAD_S},
        radius, Vec3,
    };

    fn near(actual: f64, expected: f64, tolerance: f64) -> bool {
        let difference = actual - expected;
        difference >= -tolerance && difference <= tolerance
    }

    #[test]
    fn force_model_combines_zonal_gravity_drag_and_thrust_in_one_frame() {
        let position = Vec3::new(radius::EARTH, 0.0, 0.0);
        let air_velocity = co_rotating_atmosphere_velocity_km_s(position, EARTH_ROTATION_RAD_S)
            .expect("Earth air velocity");
        let coast = earth_vehicle_acceleration_km_s2(
            position,
            air_velocity,
            100.0,
            0.0,
            Vec3::ZERO,
            1.0,
            1.0,
        )
        .expect("valid co-rotating reference state");
        let powered = earth_vehicle_acceleration_km_s2(
            position,
            air_velocity,
            100.0,
            1_000.0,
            Vec3::new(0.0, 0.0, 4.0),
            1.0,
            1.0,
        )
        .expect("valid powered state");

        // At the equator gravity points inward; the thrust adds 0.01 km/s² along +z.
        assert!(coast.x < 0.0);
        assert!(near(powered.x, coast.x, 1e-15));
        assert!(near(powered.y, coast.y, 1e-15));
        assert!(near(powered.z - coast.z, 0.01, 1e-12));
    }

    #[test]
    fn model_refuses_altitude_outside_its_atmosphere_domain() {
        let above_atmosphere = Vec3::new(radius::EARTH + 100.0, 0.0, 0.0);
        assert!(earth_vehicle_acceleration_km_s2(
            above_atmosphere,
            Vec3::ZERO,
            100.0,
            0.0,
            Vec3::ZERO,
            1.0,
            1.0,
        )
        .is_none());
    }
}
