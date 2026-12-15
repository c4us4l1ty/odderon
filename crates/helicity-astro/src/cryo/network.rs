//! The network, the simulation, and the failure it reports.
//!
//! One lumped flow path — tank, line, pump, test article — integrated forward from `t = 0` until the pump
//! inlet vapour fraction crosses the cavitation threshold, or until the window closes. [`CryoNetwork`] holds
//! only what varies between pads; the cryogen is module constants. The failure is a named [`Failure`] rather
//! than a boolean because "the test article died" and "the pump cavitated" are the same event at two levels,
//! and the debrief wants the cause.

use super::{
    chilldown_residual_heat,
    flash_fraction,
    subcooling_margin_j_per_kg,
    vapour_pressure_kpa,
    ChillPlan,
    ATMOSPHERE_KPA,
    CAVITATION_THRESHOLD,
    LOX_LATENT_HEAT,
    LOX_NBP_K,
};
use helicity_dmath::{fmin, is_finite};

/// The failure a pad cryo load can produce. Named, not a boolean, because "the test article died" and
/// "the pump cavitated" are the same event at two levels of description and the bible wants the cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The pump inlet saw a two-phase mixture above [`CAVITATION_THRESHOLD`] and lost prime. The test
    /// article downstream received no flow and failed on the stand.
    Cavitation,
}

/// The outcome of a cryo load: the tank state at the end of the run, the pump inlet vapour fraction that
/// decided it, and the failure (if any) at the instant it first occurred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunOutcome {
    /// Liquid cryogen in the tank at the end of the run, kg.
    pub liquid_kg: f64,
    /// Tank pressure at the end of the run, kPa.
    pub pressure_kpa: f64,
    /// Tank temperature at the end of the run, K.
    pub temperature_k: f64,
    /// The pump inlet vapour fraction at the end of the run, dimensionless 0–1. The quantity the cavitation
    /// predicate reads; carried on the outcome so a run that *did not* fail still shows how close it came.
    pub pump_inlet_vapour_fraction: f64,
    /// The failure, and the simulated time at which it first occurred. `None` means the load ran to the end
    /// of the window without cavitating.
    pub failure: Option<(Failure, f64)>,
}

/// A failed cryo load, kept as a record: the input log that produced it and the state it failed into.
///
/// This is the **wreck**, and the bible's rule is that it is always examinable -- never cut to black on
/// failure. A wreck is not a boolean: it carries the checklist that was run (`chill_s`, `bleeds`, the fill
/// rate and the window) alongside the failure, so a reader can look at *why* it failed and re-simulate the
/// same input log to confirm it fails the same way. That is what makes it a record rather than a verdict.
///
/// A `Wreck` exists only for a run that actually failed (cavitated). A run that ran clean has no wreck --
/// there is nothing to examine, and inventing one would be the same lie as a temperature for a missing
/// kernel. `CryoNetwork::wreck` returns `None` for a clean run and for a refused one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wreck {
    /// The input log: the chill time the checklist specified, s.
    pub chill_s: f64,
    /// The input log: the purge cycles the checklist specified.
    pub bleeds: u32,
    /// The input log: the fill rate, kg/s.
    pub fill_rate_kg_per_s: f64,
    /// The input log: the fill window, simulated seconds.
    pub window_s: f64,
    /// The simulated time at which the pump first cavitated, s.
    pub failure_time_s: f64,
    /// The pump inlet vapour fraction that decided it, dimensionless 0–1.
    pub inlet_vapour_fraction: f64,
    /// The residual heat left in the line after the chilldown, J/kg. The cause, carried on the wreck.
    pub residual_heat_j_per_kg: f64,
}

// =============================================================================================
// The network and its simulation
// =============================================================================================

/// The configuration of a pad cryo load: the cryogen properties are module constants, so this holds only
/// the two things that vary from site to site and run to run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CryoNetwork {
    /// The tank's ullage pressure at the start of fill, kPa. The head the pump draws against.
    pub initial_pressure_kpa: f64,
    /// The temperature the tank and its contents start at, K.
    pub initial_temperature_k: f64,
}

impl CryoNetwork {
    /// The reference pad network: a tank at one atmosphere of ullage, contents at the cryogen's own
    /// subcooled temperature near the NBP.
    pub fn reference() -> CryoNetwork {
        CryoNetwork {
            initial_pressure_kpa: ATMOSPHERE_KPA,
            initial_temperature_k: LOX_NBP_K - 5.0,
        }
    }

    /// The step, in seconds, this simulation integrates at.
    ///
    /// Fixed rather than adaptive, for the same reason the room's trajectory uses a fixed step: the input
    /// log is a sequence of setpoint changes, and a fixed step makes the failure time a function of the
    /// log alone. An adaptive step would make "the same log, twice" two different answers.
    pub const STEP_S: f64 = 0.5;

    /// Integrate a cryo load forward `elapsed_s` seconds and report what happened.
    ///
    /// **A pure function of the input log and `t`.** No clock, no global state: the same [`ChillPlan`],
    /// the same fill rate and the same `elapsed_s` return the same [`RunOutcome`] on every platform, which
    /// is what makes the failure reproducible and what the determinism gate checks.
    ///
    /// The fill is a simple mass balance: liquid enters at `fill_rate_kg_per_s`. Each kilogram carries the
    /// line's [`chilldown_residual_heat`] into the tank; the energy balance decides how much of the incoming
    /// cryogen flashes, and the pump inlet vapour fraction is what the cavitation predicate reads. The
    /// tank's temperature drifts toward saturation as the flashed vapour and the residual heat are absorbed.
    ///
    /// A non-finite fill rate or elapsed time is refused: the run is not a run, and a number returned for it
    /// would be the same lie as a temperature for a missing kernel.
    pub fn simulate(
        &self,
        plan: &ChillPlan,
        fill_rate_kg_per_s: f64,
        elapsed_s: f64,
    ) -> Option<RunOutcome> {
        if !is_finite(fill_rate_kg_per_s) || fill_rate_kg_per_s < 0.0 {
            return None;
        }
        if !is_finite(elapsed_s) || elapsed_s < 0.0 {
            return None;
        }

        let q_res = chilldown_residual_heat(plan)?;

        // The subcooling margin the incoming liquid starts with, at the tank's initial state. This is the
        // energy the liquid can absorb before it flashes; the line's residual heat is spent against it.
        let margin =
            subcooling_margin_j_per_kg(self.initial_temperature_k, self.initial_pressure_kpa)?;
        let flash = flash_fraction(q_res, margin)?;

        // The tank's temperature rises as the line's heat and the flashed vapour are absorbed. A simple
        // lumped balance: the incoming liquid carries `q_res` J/kg, of which the part above the margin
        // flashes (removing latent heat, which cools the remainder). The net heat deposited per kg is the
        // residual heat minus the latent heat carried away by the flashed fraction.
        let net_heat_per_kg = q_res - flash * LOX_LATENT_HEAT.value;

        // Integrate the mass and temperature with explicit Euler at a fixed step. The temperature responds
        // with the tank's thermal mass; the mass is a pure accumulation. The step is small enough that the
        // temperature balance is stable over the window a pad load runs in (the same discipline the room's
        // `max_stable_step` enforces, fixed here for determinism).
        let mut liquid_kg = 0.0;
        let mut temperature_k = self.initial_temperature_k;
        // The tank's thermal mass, J/K: a small pad tank of LOX. Modelled, not measured — but it only sets
        // the *rate* at which the temperature moves, not whether the failure occurs, which is decided by the
        // inlet vapour fraction at fill time.
        let thermal_mass = 50_000.0;
        let mut failure: Option<(Failure, f64)> = None;

        let mut t = 0.0;
        while t < elapsed_s {
            let dt = fmin(CryoNetwork::STEP_S, elapsed_s - t);
            let d_mass = fill_rate_kg_per_s * dt;

            // The inlet vapour fraction for this step is the flash the incoming cryogen undergoes entering
            // the line. It is the quantity the pump reads, and it is a function of the plan, not of `t`.
            let inlet_vapour_fraction = flash;

            // Cavitation: the pump loses prime the moment it draws a two-phase mixture whose inlet vapour
            // fraction crosses the threshold. **Only when it is actually drawing** - a zero fill rate means
            // the pump is not running, so there is no two-phase mixture at its inlet and nothing to cavitate.
            // Gating on flow is not a detail: without it the model reports cavitation from a cold, empty
            // line, which is the failure state rather than a run. The first crossing is the failure time;
            // later crossings are the same event.
            if d_mass > 0.0
                && failure.is_none()
                && inlet_vapour_fraction > CAVITATION_THRESHOLD.value
            {
                failure = Some((Failure::Cavitation, t));
            }

            liquid_kg += d_mass;
            if liquid_kg > 0.0 {
                temperature_k += net_heat_per_kg * d_mass / thermal_mass;
            }
            t += dt;
        }

        // The tank pressure follows the saturation curve at the tank temperature, plus the ullage head. A
        // non-finite pressure is refused rather than carried forward as a number.
        //
        // Written as `?` rather than a match: clippy 1.85's `question_mark` lint objects to the long
        // form, CI pins 1.83, and 1.83.0 is not on the sandbox registry (§2.1). Neither form is wrong;
        // `?` is the one both toolchains agree on.
        let pressure_kpa = vapour_pressure_kpa(temperature_k)?;

        Some(RunOutcome {
            liquid_kg,
            pressure_kpa,
            temperature_k,
            pump_inlet_vapour_fraction: flash,
            failure,
        })
    }

    /// The **wreck** of a cryo load: the record of a run that failed, carrying the input log that produced
    /// it and the state it failed into. `None` for a run that ran clean or was refused -- there is no wreck
    /// to examine in either case, and returning one would be inventing a failure.
    ///
    /// A pure function of the input log, exactly like [`simulate`]: the same checklist returns the same
    /// wreck (or `None`), so a wreck is reproducible from its input log rather than a story about when it
    /// was recorded. This is the property the P1 gate rests on, and the reason the wreck is examinable at
    /// all -- a reader can take the `chill_s`, `bleeds`, `fill_rate_kg_per_s` and `window_s` on the wreck
    /// and re-run them to confirm the failure.
    pub fn wreck(&self, plan: &ChillPlan, fill_rate_kg_per_s: f64, window_s: f64) -> Option<Wreck> {
        let outcome = self.simulate(plan, fill_rate_kg_per_s, window_s)?;
        let (_, failure_time_s) = outcome.failure?; // `None` here means the run did not fail: no wreck.
        let q_res = chilldown_residual_heat(plan)?;
        Some(Wreck {
            chill_s: plan.chill_s,
            bleeds: plan.bleeds,
            fill_rate_kg_per_s,
            window_s,
            failure_time_s,
            inlet_vapour_fraction: outcome.pump_inlet_vapour_fraction,
            residual_heat_j_per_kg: q_res,
        })
    }

    /// Does this input log produce a wreck? The predicate the page uses to decide whether a fill leaves
    /// something on the stand to examine.
    ///
    /// A pure function of the input log, so the same checklist answers the same way every run. A refused
    /// run (a non-finite input) is not a wreck -- it is a run that never happened, and answering `true` for
    /// it would be the same lie as a temperature for a missing kernel.
    pub fn is_wreck(&self, plan: &ChillPlan, fill_rate_kg_per_s: f64, window_s: f64) -> bool {
        self.wreck(plan, fill_rate_kg_per_s, window_s).is_some()
    }
}
