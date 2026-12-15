//! The pad: a cryogenic fluid network and its reproducible failure
//!
//! `helicity_astro::cryo` is a pure function of the input log and `t`, so these exports are stateless
//! accessors over it -- the same shape as the room exports above. A refusal (a non-finite plan, fill rate
//! or elapsed time) crosses the ABI as `NaN`, which the page reads as "no reading" rather than as a number,
//! the same convention the room's trajectory uses for a missing kernel.
//!
//! The one export that carries the P1 gate is [`crate::cryo::pad_failure_time`]: the simulated time at which the pump
//! first cavitates, or -1.0 if the load runs clean. Same inputs, same answer, on every platform -- which is
//! what makes the phase's "reproducible failure from the input log" checkable from outside Rust.

/// Vapour (saturation) pressure of LOX at `t_k`, kPa. `NaN` for a non-finite or non-positive temperature.
#[unsafe(no_mangle)]
pub extern "C" fn pad_vapour_pressure_kpa(t_k: f64) -> f64 {
    helicity_astro::cryo::vapour_pressure_kpa(t_k).unwrap_or(f64::NAN)
}

/// Residual heat per kilogram left in the line after a chilldown, J/kg. `NaN` for a non-finite plan.
#[unsafe(no_mangle)]
pub extern "C" fn pad_chilldown_residual_heat(chill_s: f64, bleeds: u32) -> f64 {
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    helicity_astro::cryo::chilldown_residual_heat(&plan).unwrap_or(f64::NAN)
}

/// The mass fraction of incoming cryogen that flashes to vapour, 0..1. `NaN` for a non-finite input.
#[unsafe(no_mangle)]
pub extern "C" fn pad_flash_fraction(q_res: f64, margin: f64) -> f64 {
    helicity_astro::cryo::flash_fraction(q_res, margin).unwrap_or(f64::NAN)
}

/// The simulated time at which the pump first cavitates, or **-1.0** if the load runs clean to the end of
/// the window, or `NaN` if the run is refused (a non-finite plan, fill rate or elapsed time).
///
/// This is the P1 gate export. The bible's productive failure -- an under-specified chilldown froths, the
/// pump cavitates, the test article dies -- is a function of the input log, and this returns the instant it
/// happens. The same `(chill_s, bleeds, fill_rate, elapsed_s)` returns the same value on every platform.
#[unsafe(no_mangle)]
pub extern "C" fn pad_failure_time(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    elapsed_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    match net.simulate(&plan, fill_rate, elapsed_s) {
        Some(out) => match out.failure {
            Some((_, t)) => t,
            None => -1.0,
        },
        None => f64::NAN,
    }
}

/// The pump inlet vapour fraction at the end of the run, 0..1. `NaN` if the run is refused.
///
/// Carried because a run that *did not* fail still shows how close it came, and "how close" is the quantity
/// the cavitation predicate reads.
#[unsafe(no_mangle)]
pub extern "C" fn pad_inlet_vapour_fraction(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    elapsed_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    net.simulate(&plan, fill_rate, elapsed_s)
        .map(|o| o.pump_inlet_vapour_fraction)
        .unwrap_or(f64::NAN)
}

/// Liquid cryogen in the tank at the end of the run, kg. `NaN` if the run is refused.
#[unsafe(no_mangle)]
pub extern "C" fn pad_liquid_kg(chill_s: f64, bleeds: u32, fill_rate: f64, elapsed_s: f64) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    net.simulate(&plan, fill_rate, elapsed_s)
        .map(|o| o.liquid_kg)
        .unwrap_or(f64::NAN)
}

/// Tank pressure at the end of the run, kPa. `NaN` if the run is refused.
#[unsafe(no_mangle)]
pub extern "C" fn pad_pressure_kpa(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    elapsed_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    net.simulate(&plan, fill_rate, elapsed_s)
        .map(|o| o.pressure_kpa)
        .unwrap_or(f64::NAN)
}

/// Tank temperature at the end of the run, K. `NaN` if the run is refused.
#[unsafe(no_mangle)]
pub extern "C" fn pad_temperature_k(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    elapsed_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    net.simulate(&plan, fill_rate, elapsed_s)
        .map(|o| o.temperature_k)
        .unwrap_or(f64::NAN)
}

/// Non-zero if this input log produces a **wreck** -- a failed cryo load, kept as a record on the stand.
///
/// The wreck is the bible's "the wreckage is always examinable": a failed run leaves a record (the input
/// log and the state it failed into) rather than being cut away. This is the predicate the page uses to
/// decide whether a fill leaves something to examine. `u32` rather than `bool` because `bool` is not a
/// C-ABI type; a refused run (a non-finite input) is NOT a wreck, so it returns 0 rather than recording a
/// failure that was never reached.
#[unsafe(no_mangle)]
pub extern "C" fn pad_is_wreck(chill_s: f64, bleeds: u32, fill_rate: f64, window_s: f64) -> u32 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    u32::from(net.is_wreck(&plan, fill_rate, window_s))
}

/// The kernel's actual inlet vapour fraction for a grease-pencil mark's plan.
///
/// `expected` is the value the player marked; the actual is computed from the same plan, so the
/// divergence is a function of the mark and the plan, not of when the run happens. `NaN` if the
/// expected value is non-finite or the plan is refused.
#[unsafe(no_mangle)]
pub extern "C" fn pad_ghost_twin_actual(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    helicity_astro::cryo::ghost_twin(&mark, &net, fill_rate, window_s)
        .map(|g| g.actual)
        .unwrap_or(f64::NAN)
}

/// The ghost twin's divergence δ = actual - expected, for a grease-pencil mark.
///
/// `NaN` if the ghost twin could not be computed (a non-finite expected value or a refused plan).
#[unsafe(no_mangle)]
pub extern "C" fn pad_ghost_twin_divergence(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    helicity_astro::cryo::ghost_twin(&mark, &net, fill_rate, window_s)
        .map(|g| g.divergence)
        .unwrap_or(f64::NAN)
}

/// The one-arrow attribution verdict for a grease-pencil mark.
///
/// 0 = none (no divergence, or the flash is clamped at a rail), 1 = chill time, 2 = bleeds. The
/// arrow names the plan input that most contributes to the divergence between the mark and the
/// actual reading.
#[unsafe(no_mangle)]
pub extern "C" fn pad_attribution_which(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> u32 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    match helicity_astro::cryo::attribution(&mark, &net, fill_rate, window_s).which {
        helicity_astro::cryo::Attribution::None => 0,
        helicity_astro::cryo::Attribution::ChillTime => 1,
        helicity_astro::cryo::Attribution::Bleeds => 2,
    }
}

/// |∂actual/∂chill_s|, the sensitivity of the actual reading to chill time, for a grease-pencil mark.
///
/// `NaN` if the attribution could not be computed.
#[unsafe(no_mangle)]
pub extern "C" fn pad_attribution_sensitivity_chill(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    helicity_astro::cryo::attribution(&mark, &net, fill_rate, window_s).sensitivity_chill
}

/// |∂actual/∂bleeds|, the sensitivity of the actual reading to purge cycles, for a grease-pencil mark.
///
/// `NaN` if the attribution could not be computed.
#[unsafe(no_mangle)]
pub extern "C" fn pad_attribution_sensitivity_bleeds(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    helicity_astro::cryo::attribution(&mark, &net, fill_rate, window_s).sensitivity_bleeds
}

/// The deterministic design hash of the pad kernel's constants.
///
/// An Akashi entry is stamped with this so a reader can tell which kernel version produced it. It is
/// a pure function: the same kernel produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn pad_design_hash() -> u64 {
    helicity_astro::cryo::design_hash()
}
