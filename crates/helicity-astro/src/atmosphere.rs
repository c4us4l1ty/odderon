//! The lower and middle atmosphere used by launch and flight physics.
//!
//! This is the 1976 U.S. Standard Atmosphere geopotential-layer model for dry air, evaluated with
//! the kernel's deterministic math. It is valid from the reference surface through 84.852 km
//! geopotential altitude (about 86 km geometric altitude). Outside that declared range the model
//! returns `None`; it does not silently extrapolate a convenient density into the thermosphere.
//!
//! All public inputs and outputs are SI. Astrodynamics state vectors elsewhere in this crate use
//! km and km/s; conversion belongs at the force boundary, not in this atmosphere model.

use helicity_dmath::{exp, is_finite, pow, sqrt};

/// Specific gas constant for dry air, J kg⁻¹ K⁻¹, from the 1976 standard atmosphere.
pub const DRY_AIR_GAS_CONSTANT_J_KG_K: f64 = 287.052_87;
/// Standard gravity, m s⁻², used by the hydrostatic atmosphere equations.
pub const STANDARD_GRAVITY_M_S2: f64 = 9.806_65;
/// Ratio of specific heats for calorically perfect dry air in the speed-of-sound reading.
pub const DRY_AIR_GAMMA: f64 = 1.4;
/// Reference geopotential radius used by the standard-atmosphere height conversion, metres.
pub const GEOPOTENTIAL_EARTH_RADIUS_M: f64 = 6_356_766.0;
/// Top of the tabulated standard-atmosphere layers, geopotential metres.
pub const MAX_GEOPOTENTIAL_ALTITUDE_M: f64 = 84_852.0;

const SEA_LEVEL_TEMPERATURE_K: f64 = 288.15;
const SEA_LEVEL_PRESSURE_PA: f64 = 101_325.0;
const LAYER_BASES_M: [f64; 8] = [
    0.0, 11_000.0, 20_000.0, 32_000.0, 47_000.0, 51_000.0, 71_000.0, 84_852.0,
];
const LAPSE_RATES_K_M: [f64; 7] = [-0.0065, 0.0, 0.001, 0.0028, 0.0, -0.0028, -0.002];

/// Thermodynamic readings at a geometric altitude in the standard atmosphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphericState {
    /// Geometric altitude above the reference surface, metres.
    pub geometric_altitude_m: f64,
    /// Geopotential altitude used by the layer model, metres.
    pub geopotential_altitude_m: f64,
    /// Dry-air temperature, kelvin.
    pub temperature_k: f64,
    /// Static pressure, pascals.
    pub pressure_pa: f64,
    /// Mass density, kg m⁻³.
    pub density_kg_m3: f64,
    /// Speed of sound for calorically perfect dry air, m s⁻¹.
    pub speed_of_sound_m_s: f64,
}

/// Convert geometric altitude to geopotential altitude under the 1976 reference-radius convention.
///
/// Returns `None` for negative or non-finite altitude and for altitudes beyond the tabulated model.
pub fn geopotential_altitude_m(geometric_altitude_m: f64) -> Option<f64> {
    if !is_finite(geometric_altitude_m) || geometric_altitude_m < 0.0 {
        return None;
    }
    let h = GEOPOTENTIAL_EARTH_RADIUS_M * geometric_altitude_m
        / (GEOPOTENTIAL_EARTH_RADIUS_M + geometric_altitude_m);
    if !is_finite(h) || h > MAX_GEOPOTENTIAL_ALTITUDE_M + 1e-9 {
        return None;
    }
    Some(if h > MAX_GEOPOTENTIAL_ALTITUDE_M {
        MAX_GEOPOTENTIAL_ALTITUDE_M
    } else {
        h
    })
}

/// Sample the 1976 standard atmosphere at geometric altitude in metres.
///
/// The pressure profile is integrated hydrostatically within each layer. Non-isothermal layers use
/// `p/p_b = (T/T_b)^(-g₀/(R L))`; isothermal layers use `p/p_b = exp(-g₀ ΔH/(R T_b))`.
/// Density follows the ideal-gas law `ρ = p/(R T)`. No weather, humidity, latitude, solar activity,
/// or local terrain is modelled; this is a declared standard reference atmosphere, not today's weather.
pub fn standard_atmosphere(geometric_altitude_m: f64) -> Option<AtmosphericState> {
    let h = geopotential_altitude_m(geometric_altitude_m)?;

    let mut layer = 0usize;
    while layer + 1 < LAYER_BASES_M.len() && h > LAYER_BASES_M[layer + 1] {
        layer += 1;
    }
    if layer >= LAPSE_RATES_K_M.len() {
        return None;
    }

    let mut base_temperature = SEA_LEVEL_TEMPERATURE_K;
    let mut base_pressure = SEA_LEVEL_PRESSURE_PA;
    let mut i = 0usize;
    while i < layer {
        let layer_height = LAYER_BASES_M[i + 1] - LAYER_BASES_M[i];
        let lapse = LAPSE_RATES_K_M[i];
        let top_temperature = base_temperature + lapse * layer_height;
        base_pressure = pressure_at_layer_height(
            base_pressure,
            base_temperature,
            top_temperature,
            layer_height,
            lapse,
        );
        base_temperature = top_temperature;
        i += 1;
    }

    let delta_h = h - LAYER_BASES_M[layer];
    let lapse = LAPSE_RATES_K_M[layer];
    let temperature = base_temperature + lapse * delta_h;
    let pressure =
        pressure_at_layer_height(base_pressure, base_temperature, temperature, delta_h, lapse);
    let density = pressure / (DRY_AIR_GAS_CONSTANT_J_KG_K * temperature);
    let sound_speed = sqrt(DRY_AIR_GAMMA * DRY_AIR_GAS_CONSTANT_J_KG_K * temperature);

    if !is_finite(temperature)
        || !is_finite(pressure)
        || !is_finite(density)
        || !is_finite(sound_speed)
        || temperature <= 0.0
        || pressure <= 0.0
        || density <= 0.0
        || sound_speed <= 0.0
    {
        return None;
    }

    Some(AtmosphericState {
        geometric_altitude_m,
        geopotential_altitude_m: h,
        temperature_k: temperature,
        pressure_pa: pressure,
        density_kg_m3: density,
        speed_of_sound_m_s: sound_speed,
    })
}

fn pressure_at_layer_height(
    base_pressure_pa: f64,
    base_temperature_k: f64,
    temperature_k: f64,
    delta_geopotential_m: f64,
    lapse_rate_k_m: f64,
) -> f64 {
    if lapse_rate_k_m == 0.0 {
        base_pressure_pa
            * exp(-STANDARD_GRAVITY_M_S2 * delta_geopotential_m
                / (DRY_AIR_GAS_CONSTANT_J_KG_K * base_temperature_k))
    } else {
        base_pressure_pa
            * pow(
                temperature_k / base_temperature_k,
                -STANDARD_GRAVITY_M_S2 / (DRY_AIR_GAS_CONSTANT_J_KG_K * lapse_rate_k_m),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        geopotential_altitude_m, standard_atmosphere, GEOPOTENTIAL_EARTH_RADIUS_M,
        MAX_GEOPOTENTIAL_ALTITUDE_M,
    };

    fn near(actual: f64, expected: f64, tolerance: f64) -> bool {
        let difference = actual - expected;
        difference >= -tolerance && difference <= tolerance
    }

    fn geometric_from_geopotential(geopotential_m: f64) -> f64 {
        GEOPOTENTIAL_EARTH_RADIUS_M * geopotential_m
            / (GEOPOTENTIAL_EARTH_RADIUS_M - geopotential_m)
    }

    #[test]
    fn sea_level_matches_standard_reference() {
        let air = standard_atmosphere(0.0).expect("sea-level atmosphere");
        assert!(near(air.temperature_k, 288.15, 1e-10));
        assert!(near(air.pressure_pa, 101_325.0, 1e-8));
        assert!(near(air.density_kg_m3, 1.225_000_018, 2e-8));
        assert!(near(air.speed_of_sound_m_s, 340.294, 0.002));
    }

    #[test]
    fn published_tropopause_and_stratopause_values_are_reproduced() {
        let at_11_km =
            standard_atmosphere(geometric_from_geopotential(11_000.0)).expect("tropopause");
        assert!(near(at_11_km.temperature_k, 216.65, 1e-9));
        assert!(near(at_11_km.pressure_pa, 22_632.06, 0.02));
        assert!(near(at_11_km.density_kg_m3, 0.363_917_6, 2e-6));

        let at_20_km = standard_atmosphere(geometric_from_geopotential(20_000.0))
            .expect("stratosphere boundary");
        assert!(near(at_20_km.temperature_k, 216.65, 1e-8));
        assert!(near(at_20_km.pressure_pa, 5_474.89, 0.03));
    }

    #[test]
    fn geometric_height_conversion_is_bounded_and_round_trips_layer_top() {
        let geometric_top = GEOPOTENTIAL_EARTH_RADIUS_M * MAX_GEOPOTENTIAL_ALTITUDE_M
            / (GEOPOTENTIAL_EARTH_RADIUS_M - MAX_GEOPOTENTIAL_ALTITUDE_M);
        let geopotential = geopotential_altitude_m(geometric_top).expect("top layer");
        assert!(near(geopotential, MAX_GEOPOTENTIAL_ALTITUDE_M, 1e-8));
        assert!(standard_atmosphere(geometric_top).is_some());
        assert!(standard_atmosphere(geometric_top + 1.0).is_none());
        assert!(geopotential_altitude_m(-1.0).is_none());
        assert!(geopotential_altitude_m(f64::NAN).is_none());
    }
}
