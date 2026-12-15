//! The mission cost and margin model (Block 15: the other half of §12.1's economy)
//!
//! `helicity_astro::economy` is the cost half of §12.1: what a mission costs to execute (materials,
//! propellant from the rocket equation, and labour) and the margin between that cost and the
//! contract price. [`helicity_astro::mission::contract_price`] is what a contract pays; this is what
//! it costs, and the balance sheet is the difference. These exports are the ABI the page calls:
//!
//! * `mission_cost` reads the mission's Δv (km/s), dry mass (kg) and window (days), computes the
//! cost breakdown, and writes 5 f64 to `out_off`:
//! `[propellant_mass_kg, propellant_cost, materials_cost, labour_cost, total_cost]`.
//! Returns 5 on success, 0 if any input is non-finite or non-positive, or the Δv overflows the
//! rocket equation (a refusal — the page must treat 0 as "no cost," not read a partial result).
//! * `mission_margin` returns the margin `price − total_cost`, or NaN if either is non-finite.
//! * `economy_design_hash` pins the economy constants.
//!
//! Block 16 extends the economy into §12.2 — the company that accumulates those margins. The
//! company exports are:
//!
//! * `company_balance` reads `n` margins from linear memory at `margins_off`, sums them, and writes
//! the running balance to `out_off[0]`. Returns 1 on success, 0 if `n` exceeds the cap or a margin
//! is non-finite or the sum overflows (a refusal — the page must treat 0 as "no balance").
//! * `company_state` writes the company's `path` code (u32) and `bankrupt` flag (u32) to `out_off`
//! and `out_off + 4`. Returns 2 on success, 0 if the balance is non-finite (a refusal).
//! * `company_design_hash` pins the company model's debt tiers and margin cap.
//!
//! Block 17 extends the layer into §13 — the two visors and the adaptive help. The visor exports
//! are:
//!
//! * `visor_mode` takes the visor position (`0` = down, `1` = up) and returns what it shows (`0` =
//! annotated, `1` = raw). Same physics either way. Returns 2 on refusal (an invalid code).
//! * `help_state` reads `n` mission outcomes (`u8`: `1` = met, `0` = missed) from linear memory at
//! `outcomes_off`, folds the trailing run of identical failures, and writes the `HelpState` to
//! `out_off` as 3 u32: `[stuck, kind, streak]`. Returns 3 on success, 0 if `n` exceeds the cap.
//! * `visor_design_hash` pins the visor and help constants (the stuck and escalation thresholds).
//!
//! Block 18 extends the layer into §11.1 — the city is the quest board. The contract generation
//! exports are:
//!
//! * `contract_generate` takes a `seed` (u64) and the company's path code (u32: `0` = rocket
//! company, `1` = backyard shed, `2` = freelancer, `3` = pirate — Block 16's economic state),
//! generates a contract deterministically, and writes it to `out_off` as 5 f64 followed by a
//! u32 channel code: `[dv_km_s, mass_kg, risk, window_days, price_mcu]` then `channel`. Returns
//! 6 on success, 0 on refusal (an invalid path code or a non-finite price — the page treats 0 as
//! "no contract").
//! * `city_design_hash` pins the city/contract model's constants (the reference centres, range
//! half-widths, path modulation multipliers, and channel thresholds).
//!
//! Block 19 extends the layer into §10 — awe budgeting. The awe exports are:
//!
//! * `awe_verdict` takes the session's awe state — the designed events spent in the current act
//! (u32), whether the player is in the room (u32: 1 = present), whether the sky is visible
//! (u32: 1 = present), and the room's return count (u32) — and writes the `AweVerdict` to
//! `out_off` as contrast (f64), permits_designed (u32), designed_spent (u32), overview_earned
//! (u32), awe_value (f64). Returns 5 on success, 0 on refusal.
//! * `awe_design_hash` pins the awe model's constants (the designed-per-act cap, the contrast
//! values, the overview threshold, and the found multiplier).
//!
//! Block 20 extends the layer into the playable session (§3.2, §3.3, §8). The session exports are:
//!
//! * `session_arc` takes the missions flown (u32), how many met their prediction (u32), and
//! whether the epistemic peak has fired (u32: 1 = fired), and writes the `SessionArc` to
//! `out_off` as: phase (u32), missions (u32), met (u32), ends_session (u32) -- four u32
//! fields. Returns 4 on success, 0 on refusal.
//! * `session_design_hash` pins the arc's constants (the arc-complete mission count and the four
//! phase codes).

/// The number of f64 fields written by [`crate::economy::mission_cost`]: the propellant mass, the three cost
/// components, and the total.
const ECONOMY_COST_FLOATS: usize = 5;

/// The mission cost of executing a mission, §12.1.
///
/// Reads the mission's Δv (km/s), dry mass (kg) and window (days), computes the rocket-equation
/// propellant and the materials and labour costs, and writes 5 f64 to `out_off`:
/// `[propellant_mass_kg, propellant_cost, materials_cost, labour_cost, total_cost]`. Returns 5 on
/// success, 0 if any input is non-finite or non-positive or the Δv overflows (a refusal).
#[unsafe(no_mangle)]
pub extern "C" fn mission_cost(
    dv_km_s: f64,
    dry_mass_kg: f64,
    window_days: f64,
    out_off: u32,
) -> u32 {
    let c = helicity_astro::economy::mission_cost(dv_km_s, dry_mass_kg, window_days);
    // A refusal is a refusal: the kernel returns NaN in the total, and the ABI reports 0.
    if c.total_cost.is_nan() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to ECONOMY_COST_FLOATS f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, ECONOMY_COST_FLOATS) };
    out[0] = c.propellant_mass_kg;
    out[1] = c.propellant_cost;
    out[2] = c.materials_cost;
    out[3] = c.labour_cost;
    out[4] = c.total_cost;
    ECONOMY_COST_FLOATS as u32
}

/// The margin of a mission: the contract price minus the total cost, §12.1.
///
/// Returns the margin, or NaN if either input is non-finite (a refusal — the page must treat NaN
/// as "no margin," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn mission_margin(price_mcu: f64, total_cost_mcu: f64) -> f64 {
    helicity_astro::economy::mission_margin(price_mcu, total_cost_mcu)
}

/// The design hash of the economy constants: the engine `Isp`, standard gravity, the propellant and
/// material costs, and the labour rate and team.
#[unsafe(no_mangle)]
pub extern "C" fn economy_design_hash() -> u64 {
    helicity_astro::economy::economy_design_hash()
}
