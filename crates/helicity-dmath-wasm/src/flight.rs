//! Rust/WASM ABI for the bounded atmospheric flight-physics laws.
//!
//! Every export is a scalar adapter over `helicity-astro`; invalid inputs become NaN, not a local fallback.
//! Position and velocity are inertial km and km/s. Atmosphere and vehicle parameters use the units named by
//! their export. This boundary does not integrate time; it exposes the physics the future Rust-owned flight
//! integrator and presenter can share.

use helicity_astro::{
    atmosphere::standard_atmosphere, propulsion, vehicle::earth_vehicle_acceleration_km_s2, Vec3,
};

/// Dry-air temperature in the bounded standard atmosphere, K; NaN outside its declared domain.
#[unsafe(no_mangle)]
pub extern "C" fn earth_atmosphere_temperature_k(geometric_altitude_m: f64) -> f64 {
    standard_atmosphere(geometric_altitude_m).map_or(f64::NAN, |air| air.temperature_k)
}

/// Dry-air static pressure in the bounded standard atmosphere, Pa; NaN outside its declared domain.
#[unsafe(no_mangle)]
pub extern "C" fn earth_atmosphere_pressure_pa(geometric_altitude_m: f64) -> f64 {
    standard_atmosphere(geometric_altitude_m).map_or(f64::NAN, |air| air.pressure_pa)
}

/// Dry-air density in the bounded standard atmosphere, kg/m³; NaN outside its declared domain.
#[unsafe(no_mangle)]
pub extern "C" fn earth_atmosphere_density_kg_m3(geometric_altitude_m: f64) -> f64 {
    standard_atmosphere(geometric_altitude_m).map_or(f64::NAN, |air| air.density_kg_m3)
}

/// Standard-atmosphere speed of sound, m/s; NaN outside its declared domain.
#[unsafe(no_mangle)]
pub extern "C" fn earth_atmosphere_speed_of_sound_m_s(geometric_altitude_m: f64) -> f64 {
    standard_atmosphere(geometric_altitude_m).map_or(f64::NAN, |air| air.speed_of_sound_m_s)
}

/// Engine mass flow from thrust and specific impulse, kg/s; NaN for refused input.
#[unsafe(no_mangle)]
pub extern "C" fn engine_mass_flow_kg_s(thrust_n: f64, specific_impulse_s: f64) -> f64 {
    propulsion::mass_flow_kg_s(thrust_n, specific_impulse_s).unwrap_or(f64::NAN)
}

/// Ideal Tsiolkovsky Δv, km/s; NaN for refused mass or specific impulse.
#[unsafe(no_mangle)]
pub extern "C" fn ideal_rocket_delta_v_km_s(
    specific_impulse_s: f64,
    initial_mass_kg: f64,
    final_mass_kg: f64,
) -> f64 {
    propulsion::ideal_delta_v_km_s(specific_impulse_s, initial_mass_kg, final_mass_kg)
        .unwrap_or(f64::NAN)
}

fn earth_vehicle_acceleration(
    rx_km: f64,
    ry_km: f64,
    rz_km: f64,
    vx_km_s: f64,
    vy_km_s: f64,
    vz_km_s: f64,
    mass_kg: f64,
    thrust_n: f64,
    tx: f64,
    ty: f64,
    tz: f64,
    drag_coefficient: f64,
    reference_area_m2: f64,
) -> Option<Vec3> {
    earth_vehicle_acceleration_km_s2(
        Vec3::new(rx_km, ry_km, rz_km),
        Vec3::new(vx_km_s, vy_km_s, vz_km_s),
        mass_kg,
        thrust_n,
        Vec3::new(tx, ty, tz),
        drag_coefficient,
        reference_area_m2,
    )
}

/// X acceleration from Earth gravity, co-rotating standard-atmosphere drag and thrust, km/s².
#[unsafe(no_mangle)]
pub extern "C" fn earth_vehicle_acceleration_x_km_s2(
    rx_km: f64,
    ry_km: f64,
    rz_km: f64,
    vx_km_s: f64,
    vy_km_s: f64,
    vz_km_s: f64,
    mass_kg: f64,
    thrust_n: f64,
    tx: f64,
    ty: f64,
    tz: f64,
    drag_coefficient: f64,
    reference_area_m2: f64,
) -> f64 {
    earth_vehicle_acceleration(
        rx_km,
        ry_km,
        rz_km,
        vx_km_s,
        vy_km_s,
        vz_km_s,
        mass_kg,
        thrust_n,
        tx,
        ty,
        tz,
        drag_coefficient,
        reference_area_m2,
    )
    .map_or(f64::NAN, |a| a.x)
}

/// Y acceleration from Earth gravity, co-rotating standard-atmosphere drag and thrust, km/s².
#[unsafe(no_mangle)]
pub extern "C" fn earth_vehicle_acceleration_y_km_s2(
    rx_km: f64,
    ry_km: f64,
    rz_km: f64,
    vx_km_s: f64,
    vy_km_s: f64,
    vz_km_s: f64,
    mass_kg: f64,
    thrust_n: f64,
    tx: f64,
    ty: f64,
    tz: f64,
    drag_coefficient: f64,
    reference_area_m2: f64,
) -> f64 {
    earth_vehicle_acceleration(
        rx_km,
        ry_km,
        rz_km,
        vx_km_s,
        vy_km_s,
        vz_km_s,
        mass_kg,
        thrust_n,
        tx,
        ty,
        tz,
        drag_coefficient,
        reference_area_m2,
    )
    .map_or(f64::NAN, |a| a.y)
}

/// Z acceleration from Earth gravity, co-rotating standard-atmosphere drag and thrust, km/s².
#[unsafe(no_mangle)]
pub extern "C" fn earth_vehicle_acceleration_z_km_s2(
    rx_km: f64,
    ry_km: f64,
    rz_km: f64,
    vx_km_s: f64,
    vy_km_s: f64,
    vz_km_s: f64,
    mass_kg: f64,
    thrust_n: f64,
    tx: f64,
    ty: f64,
    tz: f64,
    drag_coefficient: f64,
    reference_area_m2: f64,
) -> f64 {
    earth_vehicle_acceleration(
        rx_km,
        ry_km,
        rz_km,
        vx_km_s,
        vy_km_s,
        vz_km_s,
        mass_kg,
        thrust_n,
        tx,
        ty,
        tz,
        drag_coefficient,
        reference_area_m2,
    )
    .map_or(f64::NAN, |a| a.z)
}
