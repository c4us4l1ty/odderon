//! The fill: what the chilldown leaves in the line, and how much of it flashes.
//!
//! [`ChillPlan`] is the clipboard's chill step — how long the line was chilled, how many purge/bleed cycles
//! ran. [`chilldown_residual_heat`] turns that into the heat per kilogram still in the line, which is the
//! number the whole failure turns on, and [`flash_fraction`] is the energy balance that decides how much
//! cryogen becomes vapour on meeting it. Lower residual heat is a better-chilled line; nothing here decides
//! whether that is enough — that is the network's job.

use super::{
    ATMOSPHERE_KPA,
    BLEED_FRACTION,
    CHILL_TAU_S,
    LINE_CHILL_FLOOR_K,
    LINE_INITIAL_TEMP_K,
    LOX_CP,
    LOX_GAS_CONSTANT,
    LOX_LATENT_HEAT,
    LOX_NBP_K,
};
use crate::is_positive_finite;
use helicity_dmath::{exp, is_finite, ln};

/// What the player's clipboard specifies for the chilldown, before any cryogen is filled.
///
/// This is the input-log step the bible's "one item that is wrong" lives in. A correct plan chills the line
/// long enough and bleeds it enough times; the *wrong* checklist item under-specifies one of them, and the
/// failure that follows is a consequence of the plan, not of when the run happens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChillPlan {
    /// Seconds the line was chilled (gas run through it to cool it toward [`LINE_CHILL_FLOOR_K`]).
    pub chill_s: f64,
    /// Number of purge/bleed cycles run before fill.
    pub bleeds: u32,
}

impl ChillPlan {
    /// The bible's *under-specified* first load: a short chill and no bleeds. This is the plan with the
    /// wrong checklist item — the one that is supposed to froth, cavitate and kill the test article.
    ///
    /// Deliberately a named constructor rather than a literal at the call site, so the "wrong" plan is one
    /// obvious value the tests can point at, the way [`thermal::Zone::curtain_closed`] names the closed
    /// room.
    pub fn underspecified() -> ChillPlan {
        ChillPlan {
            chill_s: 5.0,
            bleeds: 0,
        }
    }

    /// A correctly specified chill: enough time for the line to approach its floor, and bleeds to carry the
    /// residual heat out. The plan that is supposed to *survive*.
    pub fn specified() -> ChillPlan {
        ChillPlan {
            chill_s: 300.0,
            bleeds: 3,
        }
    }
}

/// The residual heat per kilogram still in the line after a chilldown, J/kg.
///
/// Two mechanisms, both in the input log:
///
/// * **Time.** The line cools exponentially toward [`LINE_CHILL_FLOOR_K`] with time constant
///   [`CHILL_TAU_S`]. The residual *above the floor* falls as `exp(-chill_s / tau)`.
/// * **Bleeds.** Each purge cycle removes [`BLEED_FRACTION`] of whatever heat remains, so `bleeds` cycles
///   multiply the residual by `(1 - fraction)^bleeds`.
///
/// The two are multiplied because they remove the same heat by different means, and neither substitutes for
/// the other: a long chill with no bleeds still leaves the heat the gas carried in, and many bleeds with no
/// chill time still leave a line that never got cold. **A non-finite chill time is refused** (`None`), the
/// same rule the room's trajectory applies to a non-finite start: a plan that is not a plan is not a chill
/// down, and returning a number for it would be the same lie as a temperature for a missing kernel.
pub fn chilldown_residual_heat(plan: &ChillPlan) -> Option<f64> {
    if !is_finite(plan.chill_s) || plan.chill_s < 0.0 {
        return None;
    }
    // Heat above the floor at the start: the line is at LINE_INITIAL_TEMP_K and chills toward the floor.
    let initial_above_floor = LOX_CP.value * (LINE_INITIAL_TEMP_K.value - LINE_CHILL_FLOOR_K.value);
    let time_factor = exp(-plan.chill_s / CHILL_TAU_S.value);
    // Each bleed multiplies the residual by `(1 - fraction)`, so `bleeds` cycles give `(1-f)^bleeds`.
    // Written as `exp(ln(1-f) * bleeds)` rather than `powi` because `f64::powi` is a `std` method and this
    // crate is `no_std`; the two agree bit-for-bit for an integer exponent, and the `ln` of the base is
    // exact for the fixed fraction this model uses.
    let bleed_factor = exp(ln(1.0 - BLEED_FRACTION.value) * (plan.bleeds as f64));
    let residual = initial_above_floor * time_factor * bleed_factor;
    if is_finite(residual) {
        Some(residual)
    } else {
        None
    }
}

// =============================================================================================
// The flash: cryogen meeting a warm line
// =============================================================================================

/// The mass fraction of incoming cryogen that flashes to vapour when it absorbs `q_res` J/kg from the line,
/// dimensionless 0–1.
///
/// The energy balance, stated as one line: the line gives the cryogen `q_res` J/kg. The liquid can absorb
/// [`subcooling_margin_j_per_kg`] J/kg of heat while staying liquid (the subcooling below saturation).
/// Anything past that goes into vaporisation, and the fraction vaporised is the excess divided by the latent
/// heat. Clamped to `[0, 1]`: a line can flash *all* of the cryogen, never more.
///
/// A non-finite or negative `q_res` returns `0.0` **only** when it is also not a real heat load — but the
/// honest refusal is the same as everywhere else: a non-finite residual heat is not a chilldown, so this
/// returns `None` and the caller decides. A *negative* residual heat is physically meaningless (the line
/// cannot give the cryogen less than nothing), and is refused the same way.
pub fn flash_fraction(q_res_j_per_kg: f64, subcooling_margin_j_per_kg: f64) -> Option<f64> {
    if !is_finite(q_res_j_per_kg) || !is_finite(subcooling_margin_j_per_kg) {
        return None;
    }
    if q_res_j_per_kg < 0.0 || subcooling_margin_j_per_kg < 0.0 {
        return None;
    }
    let excess = q_res_j_per_kg - subcooling_margin_j_per_kg;
    if excess <= 0.0 {
        return Some(0.0);
    }
    let f = excess / LOX_LATENT_HEAT.value;
    Some(if f > 1.0 { 1.0 } else { f })
}

/// The enthalpy margin, J/kg, that keeps liquid LOX liquid: the heat it can take before flashing, given the
/// subcooling between the tank temperature and the saturation temperature at the tank pressure.
///
/// `c_p * (T_sat(P_tank) - T_tank)`. The saturation temperature at the tank pressure is found by inverting
/// the Clausius–Clapeyron form — `ln(P/P0) = -(L/R)(1/T - 1/T0)`, so `1/T = 1/T0 - (R/L)·ln(P/P0)` — which
/// is exact for the same curve [`vapour_pressure_kpa`] uses, so the two agree rather than being two
/// independent approximations of the same physics.
///
/// A non-finite or non-positive subcooling returns `None`, because a negative subcooling is not a margin —
/// it is a line already past saturation, which is the failure state itself rather than a number to carry
/// forward.
pub fn subcooling_margin_j_per_kg(tank_temp_k: f64, tank_pressure_kpa: f64) -> Option<f64> {
    if !is_positive_finite(tank_pressure_kpa) {
        return None;
    }
    // Invert the saturation curve for T at the tank pressure: 1/T = 1/T0 - (R/L)·ln(P/P0).
    let ln_ratio = ln(tank_pressure_kpa / ATMOSPHERE_KPA);
    let inv_t_sat = 1.0 / LOX_NBP_K - (LOX_GAS_CONSTANT / LOX_LATENT_HEAT.value) * ln_ratio;
    if !is_finite(inv_t_sat) || inv_t_sat <= 0.0 {
        return None;
    }
    let t_sat = 1.0 / inv_t_sat;
    let margin_k = t_sat - tank_temp_k;
    if !is_finite(margin_k) || margin_k <= 0.0 {
        return None;
    }
    Some(LOX_CP.value * margin_k)
}
