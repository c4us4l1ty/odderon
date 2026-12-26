//! Earth's surface environment: local gravity, the water phase lines against pressure, and the
//! apparent Sun.
//!
//! Everything here is a *reading* in the sense of `docs/PHYSICS.md`: one shared physical truth
//! (the Earth's figure, the phase diagram of water, the solar flux at the top of the atmosphere)
//! seen by one observer at one place and date. The formulas are closed forms with known accuracy,
//! chosen over ephemerides because their error can be stated and checked:
//!
//! * Gravity: the Somigliana formula on the WGS 84 ellipsoid, with the free-air altitude
//!   correction. Accuracy ≈ 5×10⁻⁵ m/s² against the closed-form geodesy; this is the
//!   *normal* gravity of the ellipsoid plus height, not a local anomaly measurement.
//! * Phase lines: Clausius–Clapeyron integrated with constant latent heat, anchored at the
//!   definition of the normal boiling point (373.15 K at 101 325 Pa). The anchor is exact; the
//!   slope away from it is the approximation, and `ice_melting_k` is the exact Clapeyron
//!   statement (pure ice, pure water), not an approximation of it.
//! * The Sun: Meeus's low-precision solar coordinates (±0.01° in apparent longitude, 1950–2050)
//!   and Kasten–Young air mass. Declared on purpose: a game that places a sunrise to the arcsecond
//!   has bigger problems than this module.

use helicity_dmath::{asin, clamp_unit, exp, fabs, ln, pow, sin_cos, sqrt};

/// Radians to degrees (180/π), as a constant: the host `to_degrees` is kernel-policy territory.
const RAD_TO_DEG: f64 = 57.295_779_513_082_32;

/// WGS 84 semi-major axis, m (defined ellipsoid; GRS 80/WGS 84 agree to 0.1 mm here).
pub const ELLIPSOID_A_M: f64 = 6_378_137.0;
/// WGS 84 flattening (defined).
pub const ELLIPSOID_INVERSE_FLATTENING: f64 = 298.257_223_563;

/// Latitude range the Somigliana reading is declared over, degrees. The formula is valid
/// pole-to-pole; the bound exists so that a caller passing radians gets `None`, not gravity.
pub const LATITUDE_MAX_DEG: f64 = 90.0;
/// Altitude range the free-air correction is declared over, metres. Above 10 km the free-air
/// gradient itself changes character; the reading refuses rather than extrapolating quietly.
pub const ALTITUDE_MAX_M: f64 = 10_000.0;

/// Normal gravity at geodetic latitude `latitude_deg` and altitude `height_m` above the ellipsoid,
/// m/s²: Somigliana (1982) on WGS 84 plus the free-air correction −0.3086 mGal/m.
///
/// The conventional `9.80665` (the unit `helicity-units` declares) is the value at 45° latitude,
/// sea level, to within 0.0004 m/s² — which is why the convention chose it. Returns `None` outside
/// the declared ranges or for non-finite input.
pub fn surface_gravity_ms2(latitude_deg: f64, height_m: f64) -> Option<f64> {
    if !latitude_deg.is_finite()
        || !height_m.is_finite()
        || fabs(latitude_deg) > LATITUDE_MAX_DEG
        || !(0.0..=ALTITUDE_MAX_M).contains(&height_m)
    {
        return None;
    }
    let (s, c) = sin_cos(latitude_deg.to_radians());
    let sin2 = s * s;
    let _ = c;
    let gamma_e = 9.780_325_335_9;
    let k = 0.001_931_852_652_41;
    let e2 = 0.006_694_379_990_14;
    let g = gamma_e * (1.0 + k * sin2) / sqrt(1.0 - e2 * sin2);
    Some(g - 3.086e-6 * height_m)
}

// -----------------------------------------------------------------------------------------------
// Water phase lines. The latent heats are the measured values at the normal transition points
// (IAPWS reference values, CODATA-class thermochemistry); they are constants of the *integrated*
// relation, and the integration error is what the declared ranges keep small.
// -----------------------------------------------------------------------------------------------

/// Reference temperature of the normal boiling point, K. Exact by definition of the Celsius scale
/// at 101 325 Pa (the kelvin is defined from the triple point; 373.15 is the conventional boiling
/// point of water at one standard atmosphere).
const T_BOIL_REF_K: f64 = 373.15;
/// Reference pressure for the phase lines, Pa: one standard atmosphere, exact.
const P_REF_PA: f64 = 101_325.0;
/// Specific latent heat of vaporisation of water at 100 °C, J/kg (IAPWS; ≈ 2501 kJ/kg at 25 °C,
/// falling with temperature — the constant-L form is the declared approximation).
const L_VAP_J_KG: f64 = 2_257_000.0;
/// Specific gas constant of water vapour, J kg⁻¹ K⁻¹: R / M(H₂O), M = 18.015 28 g/mol.
const R_VAPOUR_J_KG_K: f64 = 461.5;
/// Latent heat of fusion of ice at 0 °C, J/kg (IAPWS reference value 333.5 kJ/kg).
const L_FUSION_J_KG: f64 = 333_500.0;
/// Densities of liquid water and ice at 0 °C, kg/m³ (IAPWS).
const RHO_WATER_KG_M3: f64 = 999.84;
const RHO_ICE_KG_M3: f64 = 916.7;

/// Boiling temperature of water at ambient pressure `pressure_pa`, kelvin, from the integrated
/// Clausius–Clapeyron relation with constant latent heat anchored at the normal boiling point:
///
/// `ln(p/p₀) = −(L_v/R_v)(1/T − 1/T₀)`.
///
/// Declared range 10 kPa–200 kPa (≈ 45–120 °C): within it the constant-L integration reproduces
/// the steam tables to ≲ 0.5 K; outside it the reading is `None`, because the latent heat's own
/// temperature dependence is no longer a detail.
pub fn boiling_point_k(pressure_pa: f64) -> Option<f64> {
    if !pressure_pa.is_finite() || !(10_000.0..=200_000.0).contains(&pressure_pa) {
        return None;
    }
    let ln_p = ln(pressure_pa / P_REF_PA);
    let inv_t = 1.0 / T_BOIL_REF_K - (R_VAPOUR_J_KG_K / L_VAP_J_KG) * ln_p;
    if inv_t <= 0.0 {
        return None;
    }
    Some(1.0 / inv_t)
}

/// Saturated vapour pressure of water at `temperature_k`, kelvin, inverting
/// [`boiling_point_k`]. Declared range 353.15–393.15 K (80–120 °C), within which the
/// constant-L integration tracks the steam tables to ≲ 2%. It is *not* declared at room
/// temperature, where the latent heat's own temperature dependence (2442 kJ/kg at 25 °C against
/// the 2257 used here) moves the answer by ~18% — a reading that needs room-temperature humidity
/// belongs to a psychrometric model with L(T), and this one says so instead of faking it.
pub fn saturation_vapour_pressure_pa(temperature_k: f64) -> Option<f64> {
    if !temperature_k.is_finite() || !(353.15..=393.15).contains(&temperature_k) {
        return None;
    }
    let ln_p = -(L_VAP_J_KG / R_VAPOUR_J_KG_K) * (1.0 / temperature_k - 1.0 / T_BOIL_REF_K);
    Some(P_REF_PA * exp(ln_p))
}

/// Melting temperature of pure ice under pressure `pressure_pa`, kelvin, from the exact Clapeyron
/// slope `dT/dp = T·Δv/L` with `Δv = 1/ρ_water − 1/ρ_ice < 0` — ice melts *colder* under pressure,
/// the anomaly that makes skating and regelation work. Anchored at 273.15 K at one standard
/// atmosphere (the defining scale point is the triple point; 273.15/101 325 Pa is the conventional
/// ice point to 0.01 K).
///
/// Declared range 0.1–50 MPa. The slope is nearly constant over it; the reading is the linear
/// Clapeyron statement integrated, accurate to ~0.01 K against the melting curve there.
pub fn ice_melting_k(pressure_pa: f64) -> Option<f64> {
    if !pressure_pa.is_finite() || !(100_000.0..=50_000_000.0).contains(&pressure_pa) {
        return None;
    }
    let dv = 1.0 / RHO_WATER_KG_M3 - 1.0 / RHO_ICE_KG_M3;
    let slope = 273.15 * dv / L_FUSION_J_KG;
    Some(273.15 + slope * (pressure_pa - P_REF_PA))
}

/// Saturated vapour pressure of water at `temperature_k`, kelvin, from the Magnus formula over
/// liquid water (Alduchov & Eskridge 1996 fit):
/// `p_sat = 610.94 · exp(17.625·t / (243.04 + t))` Pa, `t` in °C.
///
/// This is the room-temperature humidity ceiling — the question the integrated-Clapeyron reading
/// above refuses, because at 25 °C its constant latent heat is 18% wrong. The two readings are
/// complementary declared ranges: Magnus −20 °C to +50 °C (253.15–323.15 K) to ≲0.5% against the
/// steam tables; Clapeyron 80–120 °C. Neither pretends to the other's territory. Below 0 °C this
/// is the supercooled-water branch (the frost-point branch over ice differs and is not claimed).
pub fn humidity_saturation_pressure_pa(temperature_k: f64) -> Option<f64> {
    if !temperature_k.is_finite() || !(253.15..=323.15).contains(&temperature_k) {
        return None;
    }
    let t_c = temperature_k - 273.15;
    Some(610.94 * exp(17.625 * t_c / (243.04 + t_c)))
}

/// Relative humidity at `temperature_k` for a given water-vapour partial pressure, Pa:
/// `p_vapour / p_sat(T)`. Values above 1 are returned as-is: supersaturation is a physical
/// reading (clean air does it briefly; cloud chambers do it on purpose), not an error to clamp.
pub fn relative_humidity(vapour_pressure_pa: f64, temperature_k: f64) -> Option<f64> {
    if !vapour_pressure_pa.is_finite() || vapour_pressure_pa < 0.0 {
        return None;
    }
    Some(vapour_pressure_pa / humidity_saturation_pressure_pa(temperature_k)?)
}

/// Dew point, kelvin, for air at `temperature_k` and `relative_humidity` in (0, 1], by inverting
/// the Magnus formula: with `α = ln(RH) + a·t/(b+t)`, `T_d = b·α/(a−α)` in °C.
///
/// Declared for the Magnus input range above. Very dry air returns a dew point below that range;
/// the formula extrapolates there and the reading says so rather than refusing a computable
/// number — but it is an extrapolation, and condensation/frost physics below −20 °C belongs to
/// the ice branch this module does not claim.
pub fn dew_point_k(temperature_k: f64, relative_humidity: f64) -> Option<f64> {
    if !temperature_k.is_finite()
        || !(253.15..=323.15).contains(&temperature_k)
        || !relative_humidity.is_finite()
        || relative_humidity <= 0.0
        || relative_humidity > 1.0
    {
        return None;
    }
    let t_c = temperature_k - 273.15;
    let alpha = ln(relative_humidity) + 17.625 * t_c / (243.04 + t_c);
    let td_c = 243.04 * alpha / (17.625 - alpha);
    Some(td_c + 273.15)
}

// -----------------------------------------------------------------------------------------------
// The Sun as seen from a place: direction, air mass, and flux at the ground.
// -----------------------------------------------------------------------------------------------

/// Days since the J2000.0 epoch (2000 Jan 1, 12:00 TT), the argument Meeus's low-precision
/// solar formulae take. Fractional part is the time of day.
pub const DAYS_SINCE_J2000_MIN: f64 = -1_460.0;
/// Declared range of days since J2000.0 for the low-precision Sun: 1950′–2050′.
pub const DAYS_SINCE_J2000_RANGE: (f64, f64) = (-18_262.0, 18_262.0);

/// Wrap an angle in degrees into [0, 360). `%` because float `rem_euclid` is a std method and
/// this crate is `no_std`; the semantics wanted here are the same.
fn wrap_degrees(x: f64) -> f64 {
    let r = x % 360.0;
    if r < 0.0 {
        r + 360.0
    } else {
        r + 0.0 // normalises -0.0
    }
}

/// Apparent ecliptic longitude of the Sun, degrees in [0, 360), and its declination, degrees.
/// Meeus, *Astronomical Algorithms*, ch. 25, low-precision form (accuracy 0.01° in longitude).
/// Returns `None` outside the declared range.
pub fn sun_longitude_declination_deg(days_since_j2000: f64) -> Option<(f64, f64)> {
    if !days_since_j2000.is_finite()
        || days_since_j2000 < DAYS_SINCE_J2000_RANGE.0
        || days_since_j2000 > DAYS_SINCE_J2000_RANGE.1
    {
        return None;
    }
    let d = days_since_j2000;
    let l0 = wrap_degrees(280.460 + 0.985_647_4 * d);
    let m = wrap_degrees(357.528 + 0.985_600_3 * d).to_radians();
    let (sin_m, _) = sin_cos(m);
    let (_, cos_m) = sin_cos(m);
    let lambda = wrap_degrees(l0 + 1.915 * sin_m + 0.020 * (2.0 * sin_m * cos_m));
    let epsilon = (23.439 - 0.000_000_4 * d).to_radians();
    let (sin_l, _) = sin_cos(lambda.to_radians());
    let (sin_e, _) = sin_cos(epsilon);
    let decl = asin(sin_e * sin_l) * RAD_TO_DEG;
    Some((lambda, decl))
}

/// Greenwich mean sidereal time at `days_since_j2000`, degrees in [0, 360). The linear term is the
/// rotation of the Earth under the stars; the equation of the equinoxes (nutation) is omitted,
/// worth ≲ 0.005° — stated here so nobody mistakes this for GAST.
pub fn gmst_deg(days_since_j2000: f64) -> Option<f64> {
    if !days_since_j2000.is_finite()
        || days_since_j2000 < DAYS_SINCE_J2000_RANGE.0
        || days_since_j2000 > DAYS_SINCE_J2000_RANGE.1
    {
        return None;
    }
    let d = days_since_j2000;
    Some(wrap_degrees(280.460_618_37 + 360.985_647_366_29 * d))
}

/// Altitude of the Sun for an observer at latitude `latitude_deg`, at the moment when the
/// Greenwich hour angle of the Sun is `hour_angle_deg` (0 at upper culmination). Pure direction
/// geometry: `sin a = sin φ sin δ + cos φ cos δ cos H`.
pub fn sun_altitude_deg(latitude_deg: f64, declination_deg: f64, hour_angle_deg: f64) -> f64 {
    let phi = latitude_deg.to_radians();
    let dec = declination_deg.to_radians();
    let h = hour_angle_deg.to_radians();
    let (sin_phi, cos_phi) = sin_cos(phi);
    let (sin_dec, cos_dec) = sin_cos(dec);
    let (sin_h, cos_h) = sin_cos(h);
    let _ = sin_h;
    let sin_alt = sin_phi * sin_dec + cos_phi * cos_dec * cos_h;
    asin(clamp_unit(sin_alt)) * RAD_TO_DEG
}

/// Kasten & Young (1989) relative air mass at apparent zenith angle `zenith_deg`:
/// `AM = 1 / (cos z + 0.50572 (96.07995 − z)^−1.6364)`.
/// Declared for `z ≤ 90°`; above the horizon the formula still returns the conventional
/// horizon air mass ≈ 38, which is the right refusal-adjacent behaviour for a display quantity.
pub fn air_mass(zenith_deg: f64) -> Option<f64> {
    if !zenith_deg.is_finite() || !(0.0..=90.0).contains(&zenith_deg) {
        return None;
    }
    let (sin_z, cos_z) = sin_cos(zenith_deg.to_radians());
    let _ = sin_z;
    let term = 0.505_72 * pow(96.079_95 - zenith_deg, -1.636_4);
    let denom = cos_z + term;
    if denom <= 0.0 {
        return None;
    }
    Some(1.0 / denom)
}

/// Rayleigh optical depth of the whole atmosphere at wavelength `wavelength_um` (µm), from the
/// Bucholtz (1995) polynomial fit for the standard atmosphere:
/// `τ = 0.008569 λ⁻⁴ (1 + 0.0113 λ⁻² + 0.00013 λ⁻⁴)`.
///
/// This is the *molecular* scattering only. Aerosols, ozone and water vapour are weather, and a
/// declared clear-sky model adds them as named terms at the call site — never as silence here.
pub fn rayleigh_optical_depth(wavelength_um: f64) -> Option<f64> {
    if !wavelength_um.is_finite() || !(0.2..=2.0).contains(&wavelength_um) {
        return None;
    }
    let inv2 = 1.0 / (wavelength_um * wavelength_um);
    let inv4 = inv2 * inv2;
    Some(0.008_569 * inv4 * (1.0 + 0.011_3 * inv2 + 0.000_13 * inv4))
}

/// Direct-beam clear-sky irradiance on a plane normal to the Sun, W/m², at zenith angle
/// `zenith_deg`, for the given extraterrestrial irradiance (e.g. [`solar_irradiance_1au_w_m2`]
/// times the Earth–Sun distance correction). Beer–Lambert through the Rayleigh atmosphere with
/// an aerosol optical depth the caller names: `τ_aer` is an *assumption with a name*, typically
/// 0.1–0.3 for clear continental air, and 0 returns the molecular upper bound, labelled by the
/// absence of the term rather than hidden inside a fudge.
///
/// Returns `None` above the horizon (zenith > 90°) where the direct beam is not a beam.
pub fn clear_sky_direct_irradiance_w_m2(
    extraterrestrial_w_m2: f64,
    zenith_deg: f64,
    aerosol_optical_depth: f64,
) -> Option<f64> {
    if !extraterrestrial_w_m2.is_finite()
        || extraterrestrial_w_m2 < 0.0
        || !aerosol_optical_depth.is_finite()
        || aerosol_optical_depth < 0.0
    {
        return None;
    }
    let am = air_mass(zenith_deg)?;
    let tau_r = rayleigh_optical_depth(0.55)?;
    let tau = am * (tau_r + aerosol_optical_depth);
    Some(extraterrestrial_w_m2 * exp(-tau))
}

/// Solar irradiance at 1 AU, W/m², from the IAU nominal luminosity:
/// `S = L☉ / (4π (1 AU)²)` = 1361.2 W/m². The measured total solar irradiance (TIM/SORCE:
/// 1360.8 ± 0.5 W/m² at solar minimum) is a different number measuring a variable star; both are
/// kept, named, so the difference is visible instead of averaged away.
pub fn solar_irradiance_1au_w_m2() -> f64 {
    // IAU 2015 nominal luminosity and the exact AU, as recorded in `helicity-units::constants`;
    // this crate does not depend on that one, so the defined values are carried here with their
    // definitions named, the same way `atmosphere` carries standard gravity.
    const L_SUN_NOMINAL_W: f64 = 3.828e26;
    const AU_M: f64 = 149_597_870_700.0;
    L_SUN_NOMINAL_W / (4.0 * core::f64::consts::PI * AU_M * AU_M)
}

/// Measured total solar irradiance at solar minimum, W/m² (Kopp & Lean 2011, TIM/SORCE),
/// for callers modelling the actual Sun rather than the nominal one.
pub const TSI_MEASURED_W_M2: f64 = 1360.8;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) -> bool {
        fabs(a - b) <= tol
    }

    #[test]
    fn gravity_at_45_degrees_is_the_conventional_value() {
        // Why 9.80665 was chosen in 1901: it is normal gravity at 45° latitude, sea level.
        let g45 = surface_gravity_ms2(45.0, 0.0).expect("45 deg");
        assert!(near(g45, 9.806_65, 0.001), "g(45) = {g45}");
        let g0 = surface_gravity_ms2(0.0, 0.0).expect("equator");
        assert!(near(g0, 9.780_325_335_9, 1e-9));
        let gp = surface_gravity_ms2(90.0, 0.0).expect("pole");
        assert!(near(gp, 9.832_184_937_8, 1e-9), "g(pole) = {gp}");
        // Free-air correction: 3.086e-6 per metre.
        let g_alt = surface_gravity_ms2(45.0, 1_000.0).expect("45 deg 1km");
        assert!(near(g45 - g_alt, 0.003_086, 1e-9));
        assert!(surface_gravity_ms2(91.0, 0.0).is_none());
        assert!(surface_gravity_ms2(0.0, -1.0).is_none());
        assert!(surface_gravity_ms2(0.0, 20_000.0).is_none());
    }

    #[test]
    fn boiling_point_anchors_and_slopes() {
        // The anchor is exact by construction.
        let at_std = boiling_point_k(STANDARD_ATMOSPHERE_PA_FOR_TEST).expect("1 atm");
        assert!(near(at_std, 373.15, 1e-9));
        // Steam tables: at 70.1 kPa water boils at 90 °C (the steam table value is 89.95 °C;
        // constant-L Clapeyron lands at 89.8 — within half a kelvin, which is the declared claim).
        let at_70 = boiling_point_k(70_100.0).expect("70 kPa");
        assert!(near(at_70, 363.15, 0.6), "T_boil(70.1kPa) = {at_70}");
        // At 50 kPa the tables say 81.33 °C.
        let at_50 = boiling_point_k(50_000.0).expect("50 kPa");
        assert!(near(at_50, 354.48, 0.6), "T_boil(50kPa) = {at_50}");
        assert!(boiling_point_k(5_000.0).is_none());
        // Saturation pressure inverts the boiling point.
        let p = saturation_vapour_pressure_pa(373.15).expect("100C");
        assert!(near(p, STANDARD_ATMOSPHERE_PA_FOR_TEST, 1e-6));
        // Steam tables: p_sat(80 °C) = 47.39 kPa; the constant-L reading lands ~1.7% high.
        let p80 = saturation_vapour_pressure_pa(353.15).expect("80C");
        assert!(near(p80, 47_390.0, 1_200.0), "p_sat(80C) = {p80}");
        assert!(saturation_vapour_pressure_pa(298.15).is_none()); // outside declared range
    }

    const STANDARD_ATMOSPHERE_PA_FOR_TEST: f64 = 101_325.0;

    #[test]
    fn magnus_saturation_and_dew_point_match_the_tables() {
        // Steam-table values; the Magnus fit tracks them to ≲0.3% in the declared range.
        let p0 = humidity_saturation_pressure_pa(273.15).expect("0C");
        assert!(near(p0, 611.2, 3.0), "p_sat(0C) = {p0}");
        let p25 = humidity_saturation_pressure_pa(298.15).expect("25C");
        assert!(near(p25, 3_169.9, 16.0), "p_sat(25C) = {p25}");
        let p30 = humidity_saturation_pressure_pa(303.15).expect("30C");
        assert!(near(p30, 4_246.5, 21.0), "p_sat(30C) = {p30}");
        assert!(humidity_saturation_pressure_pa(350.0).is_none());
        assert!(humidity_saturation_pressure_pa(240.0).is_none());
        // Relative humidity of saturated air is 1 by construction; supersaturation reads >1.
        assert!(near(
            relative_humidity(p25, 298.15).expect("rh"),
            1.0,
            1e-12
        ));
        assert!(relative_humidity(p25 * 1.2, 298.15).expect("rh") > 1.0);
        // Dew points against the standard psychrometric values.
        let td = dew_point_k(298.15, 0.5).expect("dew 25/50");
        assert!(near(td, 287.0, 0.4), "Tdew(25C,50%) = {td}"); // 13.9 °C
        let td2 = dew_point_k(293.15, 0.65).expect("dew 20/65");
        assert!(near(td2, 286.4, 0.4), "Tdew(20C,65%) = {td2}"); // 13.2 °C
                                                                 // Saturated air: dew point is the temperature itself.
        assert!(near(
            dew_point_k(298.15, 1.0).expect("dew sat"),
            298.15,
            1e-9
        ));
        assert!(dew_point_k(298.15, 0.0).is_none());
        assert!(dew_point_k(298.15, 1.5).is_none());
    }

    #[test]
    fn ice_melts_colder_under_pressure() {
        let t0 = ice_melting_k(STANDARD_ATMOSPHERE_PA_FOR_TEST).expect("1 atm");
        assert!(near(t0, 273.15, 1e-9));
        // The Clapeyron slope: −7.43e-8 K/Pa, i.e. about −0.0074 K per atmosphere.
        let t10mpa = ice_melting_k(10_000_000.0).expect("10 MPa");
        assert!(
            near(t10mpa, 273.15 - 0.735, 0.05),
            "T_melt(10MPa) = {t10mpa}"
        );
        assert!(ice_melting_k(50_000.0).is_none());
    }

    #[test]
    fn gravity_and_somigliana_known_values() {
        // Canonical WGS 84 normal gravity values.
        assert!(near(
            surface_gravity_ms2(0.0, 0.0).unwrap(),
            9.780_325,
            1e-6
        ));
        assert!(near(
            surface_gravity_ms2(45.0, 0.0).unwrap(),
            9.806_198,
            1e-5
        ));
    }

    #[test]
    fn sun_declination_matches_the_solstices_and_equinox() {
        // 2024-06-20 12:00 UTC is d = 8937.0 since J2000.0; declination peaks at +23.44°.
        let (_, dec) = sun_longitude_declination_deg(8_937.0).expect("2024 solstice");
        assert!(near(dec, 23.435, 0.02), "dec = {dec}");
        let (_, dec_w) = sun_longitude_declination_deg(9_121.0).expect("2024 Dec solstice");
        assert!(near(dec_w, -23.435, 0.02), "dec_w = {dec_w}");
        // 2000-03-20 07:35 UTC equinox: d = 78.816, declination crosses zero.
        let (_, dec_eq) = sun_longitude_declination_deg(78.816).expect("equinox");
        assert!(near(dec_eq, 0.0, 0.05), "dec_eq = {dec_eq}");
        assert!(sun_longitude_declination_deg(100_000.0).is_none());
        assert!(sun_longitude_declination_deg(f64::NAN).is_none());
    }

    #[test]
    fn gmst_at_j2000_is_the_reference_value() {
        let g = gmst_deg(0.0).expect("J2000");
        assert!(near(g, 280.460_618_37, 1e-8), "gmst = {g}");
        let g1 = gmst_deg(1.0).expect("one day later");
        assert!(near(g1, 280.460_618_37 + 360.985_647_366_29 - 360.0, 1e-8));
    }

    #[test]
    fn air_mass_and_rayleigh_known_values() {
        assert!(near(air_mass(0.0).expect("zenith"), 1.0, 0.002));
        assert!(near(air_mass(60.0).expect("AM60"), 1.994, 0.01));
        assert!(near(air_mass(90.0).expect("AM90"), 37.92, 0.2));
        assert!(air_mass(91.0).is_none());
        // Bucholtz 1995 polynomial at 550 nm.
        assert!(near(
            rayleigh_optical_depth(0.55).expect("550nm"),
            0.0973,
            0.0005
        ));
        assert!(rayleigh_optical_depth(0.1).is_none());
    }

    #[test]
    fn sun_altitude_noon_at_equator_equinox() {
        // Equator, equinox, culmination: the sun passes overhead (altitude 90°).
        let alt = sun_altitude_deg(0.0, 0.0, 0.0);
        assert!(near(alt, 90.0, 1e-9), "alt = {alt}");
        // North pole at summer solstice: sun circles at +23.44°.
        let alt_p = sun_altitude_deg(90.0, 23.44, 90.0);
        assert!(near(alt_p, 23.44, 1e-6));
    }

    #[test]
    fn solar_constant_from_nominal_luminosity() {
        let s = solar_irradiance_1au_w_m2();
        assert!(near(s, 1361.2, 0.5), "S = {s}"); // 1361.17
        assert!(near(TSI_MEASURED_W_M2, 1360.8, 0.0));
    }

    #[test]
    fn electrometer_readings_are_consistent() {
        // The inverse-square and Beer–Lambert readings agree on the same sky:
        // direct irradiance at zenith from 1361.2 with pure Rayleigh extinction is
        // 1361.2 * exp(-0.0973) ≈ 1235 W/m².
        let i0 = clear_sky_direct_irradiance_w_m2(solar_irradiance_1au_w_m2(), 0.0, 0.0)
            .expect("zenith clear");
        assert!(near(i0, 1_235.0, 8.0), "I = {i0}");
        assert!(clear_sky_direct_irradiance_w_m2(1_361.2, 95.0, 0.1).is_none());
    }
}
