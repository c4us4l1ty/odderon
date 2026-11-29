//! The mission cost and margin model — the other half of §12.1's economy.
//!
//! §12.1: *"Contract prices derive from Δv, mass, risk and time; costs derive from materials,
//! propellant, and labour. The player discovers orbital refuelling the way the industry did: by
//! watching the balance sheet die. Nothing is fudged to make a mission affordable."*
//!
//! [`crate::mission::contract_price`] is the first half: what a contract *pays*. This module is the
//! second half: what a mission *costs* to execute, and the **margin** between the two — the balance
//! sheet. A contract whose price does not cover its cost has a negative margin, and the player
//! watches it die. That is the discovery §12.1 wants: refuelling, a cheaper engine, or a longer
//! window is worth doing precisely because it moves the cost, and therefore the margin, the way
//! physics says.
//!
//! The cost is a pure function of the mission's physical requirements, not a difficulty knob:
//!
//! * **Propellant.** The propellant a rocket must spend to impart the mission's Δv, from the rocket
//!   equation: `Δv = Isp · g₀ · ln(m₀/m_f)`, with `m₀ = dry + propellant` and `m_f = dry`. So
//!   `propellant = dry · (exp(Δv / (Isp · g₀)) − 1)`. This is the exponential that makes high-Δv
//!   missions expensive — the same exponential the price model damps, here left undamped because it
//!   is the *actual* mass flown, not a priced proxy.
//! * **Materials.** The dry mass — the vehicle's structure — at a per-kg material cost.
//! * **Labour.** The mission window times the team size, at a per-engineer-day rate: the work takes
//!   as long as the window, and a team works on it.
//!
//! The **margin** is [`mission_margin`]: the contract price minus the total cost. It is a kernel
//! function, not a page-side subtraction, so the balance sheet the player reads is the kernel's —
//! the same rule that makes the price the kernel's. A margin is `NaN` if either input is `NaN`: a
//! refused price or a refused cost has no balance sheet.
//!
//! Every function is a pure function of its arguments: the same inputs give the same cost and the
//! same margin on every platform, every run. That determinism is what makes the margin
//! recomputable from a verified replay (§4.3 rule 4). No allocation, no hidden state, no clock —
//! the same rules every kernel module follows. The constants are pinned and folded into
//! [`economy_design_hash`], so a cost computed under a different engine, price-of-propellant, or
//! labour rate is detectable.

use odderon_dmath::{exp, is_finite};

// =============================================================================================
// The pinned constants
// =============================================================================================

/// The engine's specific impulse, seconds. A pinned, documented chemical-engine value. The
/// rocket equation's `Isp · g₀` is the exhaust velocity; it sets how much propellant a given Δv
/// costs. Folded into [`economy_design_hash`].
pub const ENGINE_ISP_S: f64 = 300.0;

/// Standard gravity, m/s². The rocket equation's `g₀`. Folded into [`economy_design_hash`].
pub const STANDARD_GRAVITY_M_S2: f64 = 9.80665;

/// The cost of propellant, in mission credits (MCU) per kg. Folded into [`economy_design_hash`].
pub const PROPELLANT_COST_PER_KG: f64 = 1.0;

/// The cost of the vehicle's dry mass (its structure), in MCU per kg. Structure is more expensive
/// per kg than propellant. Folded into [`economy_design_hash`].
pub const MATERIAL_COST_PER_KG: f64 = 20.0;

/// The labour rate, in MCU per engineer-day. Folded into [`economy_design_hash`].
pub const LABOUR_RATE_PER_DAY: f64 = 500.0;

/// The team size, in engineers. The mission's labour is `window × team` engineer-days. Folded into
/// [`economy_design_hash`].
pub const LABOUR_TEAM: f64 = 4.0;

/// The rocket equation's exhaust velocity, `Isp · g₀`, in m/s. Derived from the pinned constants;
/// not itself a free parameter.
const EXHAUST_VELOCITY_M_S: f64 = ENGINE_ISP_S * STANDARD_GRAVITY_M_S2;

/// The number of metres in a kilometre.
const M_PER_KM: f64 = 1000.0;

// =============================================================================================
// The types
// =============================================================================================

/// The cost breakdown of a mission, in mission credits (MCU).
///
/// Every field is `NaN` if any input is non-finite or non-positive — a refused mission has no
/// cost, the same rule [`crate::mission::contract_price`] follows for a refused price.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MissionCost {
    /// The propellant mass the mission must spend, in kg (the rocket equation's answer).
    pub propellant_mass_kg: f64,
    /// The propellant cost, in MCU: `propellant_mass_kg × PROPELLANT_COST_PER_KG`.
    pub propellant_cost: f64,
    /// The materials cost, in MCU: `dry_mass_kg × MATERIAL_COST_PER_KG`.
    pub materials_cost: f64,
    /// The labour cost, in MCU: `window_days × LABOUR_TEAM × LABOUR_RATE_PER_DAY`.
    pub labour_cost: f64,
    /// The total cost, in MCU: the sum of the three components.
    pub total_cost: f64,
}

impl MissionCost {
    /// A refused cost: every field is `NaN`. A mission with a poisoned input has no cost.
    fn refused() -> Self {
        Self {
            propellant_mass_kg: f64::NAN,
            propellant_cost: f64::NAN,
            materials_cost: f64::NAN,
            labour_cost: f64::NAN,
            total_cost: f64::NAN,
        }
    }
}

// =============================================================================================
// The cost model
// =============================================================================================

/// The cost of executing a mission, in mission credits (MCU), per §12.1.
///
/// A pure function of the mission's physical requirements:
///
/// ```text
/// propellant_mass = dry_mass · (exp(Δv_m_s / (Isp · g₀)) − 1)
/// propellant_cost = propellant_mass · PROPELLANT_COST_PER_KG
/// materials_cost  = dry_mass · MATERIAL_COST_PER_KG
/// labour_cost     = window_days · LABOUR_TEAM · LABOUR_RATE_PER_DAY
/// total_cost      = propellant_cost + materials_cost + labour_cost
/// ```
///
/// `dv_km_s` is the mission's Δv budget, km/s. `dry_mass_kg` is the vehicle's dry mass, kg.
/// `window_days` is the mission window, days.
///
/// `NaN` in every field (a refusal) if any input is non-finite, if `dv_km_s`, `dry_mass_kg`, or
/// `window_days` is non-positive, or if the Δv is so large the rocket equation overflows — a
/// mission that cannot be flown has no cost, and the page must treat the refusal as "no cost," not
/// read a partial result.
pub fn mission_cost(dv_km_s: f64, dry_mass_kg: f64, window_days: f64) -> MissionCost {
    if !is_finite(dv_km_s)
        || !is_finite(dry_mass_kg)
        || !is_finite(window_days)
        || dv_km_s <= 0.0
        || dry_mass_kg <= 0.0
        || window_days <= 0.0
    {
        return MissionCost::refused();
    }
    // The rocket equation: propellant = dry · (exp(Δv / exhaust_velocity) − 1). Δv in m/s.
    let dv_m_s = dv_km_s * M_PER_KM;
    let ratio = dv_m_s / EXHAUST_VELOCITY_M_S;
    // exp overflows to infinity for a huge Δv; that is a refusal, not an infinite cost.
    if !is_finite(ratio) {
        return MissionCost::refused();
    }
    let propellant_mass_kg = dry_mass_kg * (exp(ratio) - 1.0);
    if !is_finite(propellant_mass_kg) {
        return MissionCost::refused();
    }
    let propellant_cost = propellant_mass_kg * PROPELLANT_COST_PER_KG;
    let materials_cost = dry_mass_kg * MATERIAL_COST_PER_KG;
    let labour_cost = window_days * LABOUR_TEAM * LABOUR_RATE_PER_DAY;
    let total_cost = propellant_cost + materials_cost + labour_cost;
    MissionCost {
        propellant_mass_kg,
        propellant_cost,
        materials_cost,
        labour_cost,
        total_cost,
    }
}

/// The margin of a mission, in mission credits (MCU): the contract price minus the total cost.
///
/// This is the balance sheet §12.1 describes. A positive margin is a profitable mission; a
/// negative margin is a loss — the case where the player discovers, by watching the number go
/// negative, that the mission is not affordable as designed.
///
/// `NaN` (a refusal) if either input is non-finite: a refused price or a refused cost has no
/// balance sheet, and the page must treat the refusal as "no margin," not read a partial result.
pub fn mission_margin(price_mcu: f64, total_cost_mcu: f64) -> f64 {
    if !is_finite(price_mcu) || !is_finite(total_cost_mcu) {
        return f64::NAN;
    }
    price_mcu - total_cost_mcu
}

/// The design hash of the economy constants: the engine `Isp`, standard gravity, the propellant and
/// material costs, and the labour rate and team. Mixed so a cost or margin computed under a
/// different engine or price-of-propellant is detectable. FNV-1a, the project's standard.
pub fn economy_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fn mix(hash: &mut u64, v: u64) {
        *hash ^= v;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    // Fold the integer-valued constants directly and the fractional ones through their bits, so a
    // change to any of them changes the hash.
    mix(&mut hash, ENGINE_ISP_S.to_bits());
    mix(&mut hash, STANDARD_GRAVITY_M_S2.to_bits());
    mix(&mut hash, PROPELLANT_COST_PER_KG.to_bits());
    mix(&mut hash, MATERIAL_COST_PER_KG.to_bits());
    mix(&mut hash, LABOUR_RATE_PER_DAY.to_bits());
    mix(&mut hash, LABOUR_TEAM.to_bits());
    hash
}

