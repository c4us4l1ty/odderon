//! Aerodynamic force laws for vehicles moving through a rotating atmosphere.
//!
//! This module keeps the frame and unit boundary explicit: orbital states are geocentric inertial km and
//! km/s, atmospheric density is kg/m³, geometry is m², and mass is kg. The returned acceleration is km/s².
//! It does not invent a drag coefficient or a wind field; both remain caller-owned physical inputs.

use helicity_dmath::is_finite;

use crate::{atmosphere::standard_atmosphere, radius, Vec3};

/// Earth's sidereal spin rate, rad/s, IAU nominal value.
pub const EARTH_ROTATION_RAD_S: f64 = 7.292_115_0e-5;

/// Velocity of a co-rotating atmosphere at an inertial position, in km/s.
///
/// The atmosphere is taken to be stationary in the body-fixed frame. At position `r`, its inertial velocity is
/// `ω × r`. This supplies the atmosphere's bulk rotation only: winds and local weather are not represented.
/// Returns `None` for non-finite inputs.
pub fn co_rotating_atmosphere_velocity_km_s(
    position_km: Vec3,
    rotation_rate_rad_s: f64,
) -> Option<Vec3> {
    if !is_finite(position_km.x)
        || !is_finite(position_km.y)
        || !is_finite(position_km.z)
        || !is_finite(rotation_rate_rad_s)
    {
        return None;
    }
    let omega = Vec3::new(0.0, 0.0, rotation_rate_rad_s);
    Some(omega.cross(position_km))
}

/// Geometric altitude from an inertial geocentric position, metres.
///
/// The spherical reference radius is the same one used by the central Earth force. A 1 μm tolerance
/// absorbs roundoff when an exact surface vector is recovered through a norm; states genuinely below the
/// surface are refused.
pub(crate) fn earth_geometric_altitude_m(position_km: Vec3) -> Option<f64> {
    if !is_finite(position_km.x) || !is_finite(position_km.y) || !is_finite(position_km.z) {
        return None;
    }
    let altitude_m = (position_km.norm() - radius::EARTH) * 1000.0;
    if !is_finite(altitude_m) || altitude_m < -1e-6 {
        return None;
    }
    Some(if altitude_m < 0.0 { 0.0 } else { altitude_m })
}

/// Aerodynamic drag acceleration in km/s² at an inertial Earth state.
///
/// Altitude is computed from the spherical reference radius used by this crate. The atmosphere
/// co-rotates at [`EARTH_ROTATION_RAD_S`]; its density is sampled from [`crate::atmosphere::standard_atmosphere`].
/// The result is refused below the reference surface or above the atmosphere table's declared upper
/// boundary. The model does not silently switch to vacuum outside that boundary.
pub fn earth_atmospheric_drag_km_s2(
    position_km: Vec3,
    inertial_velocity_km_s: Vec3,
    drag_coefficient: f64,
    reference_area_m2: f64,
    mass_kg: f64,
) -> Option<Vec3> {
    if !is_finite(position_km.x)
        || !is_finite(position_km.y)
        || !is_finite(position_km.z)
        || !is_finite(inertial_velocity_km_s.x)
        || !is_finite(inertial_velocity_km_s.y)
        || !is_finite(inertial_velocity_km_s.z)
    {
        return None;
    }
    let altitude_m = earth_geometric_altitude_m(position_km)?;
    let atmosphere = standard_atmosphere(altitude_m)?;
    let air_velocity = co_rotating_atmosphere_velocity_km_s(position_km, EARTH_ROTATION_RAD_S)?;
    drag_acceleration_km_s2(
        inertial_velocity_km_s - air_velocity,
        atmosphere.density_kg_m3,
        drag_coefficient,
        reference_area_m2,
        mass_kg,
    )
}

/// Aerodynamic drag acceleration in km/s² from velocity relative to the local air mass.
///
/// Implements `a = -(ρ Cᴅ A / (2m)) |v_rel| v_rel`, with the velocity converted to m/s for the SI
/// force law and the resulting acceleration converted back to km/s². A zero relative speed, zero density,
/// zero drag coefficient, or zero reference area yields exactly zero acceleration. Invalid physical inputs
/// return `None`, rather than a NaN acceleration that could be mistaken for a solved trajectory.
pub fn drag_acceleration_km_s2(
    relative_velocity_km_s: Vec3,
    density_kg_m3: f64,
    drag_coefficient: f64,
    reference_area_m2: f64,
    mass_kg: f64,
) -> Option<Vec3> {
    if !is_finite(relative_velocity_km_s.x)
        || !is_finite(relative_velocity_km_s.y)
        || !is_finite(relative_velocity_km_s.z)
        || !is_finite(density_kg_m3)
        || !is_finite(drag_coefficient)
        || !is_finite(reference_area_m2)
        || !is_finite(mass_kg)
        || density_kg_m3 < 0.0
        || drag_coefficient < 0.0
        || reference_area_m2 < 0.0
        || mass_kg <= 0.0
    {
        return None;
    }

    let speed_km_s = relative_velocity_km_s.norm();
    if !is_finite(speed_km_s) {
        return None;
    }
    if speed_km_s == 0.0
        || density_kg_m3 == 0.0
        || drag_coefficient == 0.0
        || reference_area_m2 == 0.0
    {
        return Some(Vec3::ZERO);
    }

    let speed_m_s = speed_km_s * 1000.0;
    let acceleration_m_s2 =
        0.5 * density_kg_m3 * drag_coefficient * reference_area_m2 * speed_m_s * speed_m_s
            / mass_kg;
    let scale_km_s2_per_km_s = -acceleration_m_s2 * 0.001 / speed_km_s;
    let acceleration = relative_velocity_km_s * scale_km_s2_per_km_s;
    if is_finite(acceleration.x) && is_finite(acceleration.y) && is_finite(acceleration.z) {
        Some(acceleration)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        co_rotating_atmosphere_velocity_km_s, drag_acceleration_km_s2,
        earth_atmospheric_drag_km_s2, EARTH_ROTATION_RAD_S,
    };
    use crate::{radius, Vec3};

    fn near(actual: f64, expected: f64, tolerance: f64) -> bool {
        let difference = actual - expected;
        difference >= -tolerance && difference <= tolerance
    }

    #[test]
    fn equatorial_air_rotates_eastward_at_the_earth_rate() {
        let air = co_rotating_atmosphere_velocity_km_s(
            Vec3::new(radius::EARTH, 0.0, 0.0),
            EARTH_ROTATION_RAD_S,
        )
        .expect("finite body rotation");
        assert!(near(air.x, 0.0, 1e-15));
        assert!(near(air.y, 0.465_101_1, 2e-7));
        assert!(near(air.z, 0.0, 1e-15));
    }

    #[test]
    fn drag_opposes_air_relative_velocity_with_si_to_kernel_unit_conversion() {
        // At sea level, 100 m/s, rho=1.225 kg/m³, Cd=1, A=1 m², m=100 kg:
        // |a| = 0.5*rho*Cd*A/m*v² = 61.25 m/s² = 0.06125 km/s².
        let drag = drag_acceleration_km_s2(Vec3::new(0.1, 0.0, 0.0), 1.225, 1.0, 1.0, 100.0)
            .expect("valid drag law");
        assert!(near(drag.x, -0.061_25, 1e-12));
        assert!(near(drag.y, 0.0, 1e-15));
        assert!(near(drag.z, 0.0, 1e-15));
        assert!(drag.x < 0.0);
    }

    #[test]
    fn vacuum_and_zero_air_speed_have_zero_drag() {
        assert_eq!(
            drag_acceleration_km_s2(Vec3::new(7.0, -2.0, 1.0), 0.0, 0.5, 2.0, 30.0),
            Some(Vec3::ZERO)
        );
        assert_eq!(
            drag_acceleration_km_s2(Vec3::ZERO, 1.225, 0.5, 2.0, 30.0),
            Some(Vec3::ZERO)
        );
    }

    #[test]
    fn earth_drag_uses_air_relative_velocity_and_refuses_outside_atmosphere_table() {
        let position = Vec3::new(radius::EARTH, 0.0, 0.0);
        let air_velocity = co_rotating_atmosphere_velocity_km_s(position, EARTH_ROTATION_RAD_S)
            .expect("Earth air velocity");
        assert_eq!(
            earth_atmospheric_drag_km_s2(position, air_velocity, 1.0, 1.0, 100.0),
            Some(Vec3::ZERO)
        );

        let drag_on_stationary_inertial_state =
            earth_atmospheric_drag_km_s2(position, Vec3::ZERO, 1.0, 1.0, 100.0)
                .expect("sea-level drag");
        assert!(drag_on_stationary_inertial_state.y > 0.0);

        let above_model = Vec3::new(radius::EARTH + 100.0, 0.0, 0.0);
        assert!(earth_atmospheric_drag_km_s2(above_model, Vec3::ZERO, 1.0, 1.0, 100.0).is_none());
    }

    #[test]
    fn invalid_vehicle_or_air_inputs_are_refused() {
        assert!(drag_acceleration_km_s2(Vec3::ZERO, -1.0, 1.0, 1.0, 1.0).is_none());
        assert!(drag_acceleration_km_s2(Vec3::ZERO, 1.0, 1.0, 1.0, 0.0).is_none());
        assert!(
            drag_acceleration_km_s2(Vec3::new(f64::NAN, 0.0, 0.0), 1.0, 1.0, 1.0, 1.0).is_none()
        );
        assert!(co_rotating_atmosphere_velocity_km_s(Vec3::ZERO, f64::INFINITY).is_none());
    }
}
