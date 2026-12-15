//! A one-dimensional cryogenic fluid network, and the failure it makes reproducible.
//!
//! ## Why this is in the astrodynamics crate
//!
//! It is not. It is here for exactly the reason [`thermal`] is: `helicity-astro` is the only crate in the
//! workspace that is `#![no_std]`, `#![forbid(unsafe_code)]` and gated by the same kernel rules, and a
//! second crate would mean a second copy of those rules to keep in step. When the pad model outgrows this
//! file it moves to `helicity-pad` and this module becomes a re-export; the algorithms below do not depend on
//! where they live.
//!
//! ## The claim this exists to make testable
//!
//! `GAME-DESIGN-BIBLE.md` §17 and the P1 row of `docs/BUILD-PLAN.md` §5: the player's first cryo load is
//! **under-specified on purpose**. It froths, the pump cavitates, and the test article dies cheaply on the
//! stand — a *productive failure* that the debrief then explains. The gate to leave P1 is *a reproducible
//! failure from the input log*: the same checklist, run twice, must fail the same way.
//!
//! That is a falsifiable statement about a coupled system, and this module is the smallest thing that can
//! falsify it. It is a **pure function of the input log and `t`** — no clock, no global state, no allocator —
//! so seeking, replay and reload all agree, exactly as [`thermal::room_temperature_from_k`] does for the
//! room. The failure is a function of the log, not of when you happen to run it.
//!
//! ## The network
//!
//! A 1-D lumped flow path, the same shape as the room's single zone: **tank → line → pump → test article**.
//!
//! 1. [`ChillPlan`] — what the player's clipboard specifies *before* fill: how long the line was chilled
//!    (`chill_s`) and how many purge/bleed cycles were run (`bleeds`). This is the input log's chilldown
//!    step, and it is where the bible's "one item that is wrong" lives: under-specified chill leaves heat in
//!    the line.
//! 2. [`chilldown_residual_heat`] — the heat per kilogram still in the line after that chilldown. Lower is
//!    better chilled. This is the single number the whole failure turns on.
//! 3. [`flash_fraction`] — when cryogen enters a line carrying that residual heat, the energy balance decides
//!    how much of it flashes to vapour before it reaches the pump.
//! 4. [`Cavitation`] — the pump requires subcooled liquid at its inlet. A two-phase mixture above a threshold
//!    vapour fraction makes it lose prime: the pump **cavitates**, and the test article downstream dies.
//!
//! ## What is modelled, and what is not
//!
//! * **The cryogen is LOX** (liquid oxygen), the bible's "cryo load". Its saturation curve is
//!   [`vapour_pressure_kpa`], a Clausius–Clapeyron form anchored at the normal boiling point. That is a
//!   *constant-latent-heat* correlation: honest over the ~90–120 K band a pad load lives in, and an
//!   approximation everywhere else. It is marked `Assumed`, not `Defined`, for that reason.
//! * **The line is one lumped thermal mass**, not a distributed pipe. A real line has a temperature profile;
//!   this one has a single residual-heat number per kilogram. It is the smallest thing that carries the
//!   chilldown → flash → cavitation chain, which is the claim being tested.
//! * **No two-phase flow dynamics.** The flash is an instantaneous energy balance at fill, not a drifting
//!   void-fraction model. A real pump's NPSH margin is a function of flow and geometry; here it is a
//!   threshold on the inlet vapour fraction. Both are modelling choices, and both are stated as such rather
//!   than dressed as a pump curve.
//! * **Refrigerant properties are out of scope**, exactly as §3.2 of `docs/CREDIBILITY.md` keeps them out for
//!   the thermal module. No equation of state, no REFPROP.
//!
//! ## The failure, stated as a predicate
//!
//! The whole point of the module is that the failure is **reproducible from the input log**. `simulate`
//! integrates the fill forward from `t = 0` and reports the first instant the pump inlet vapour fraction
//! crosses [`Cavitation::threshold`] — or `None` if it never does. The same [`ChillPlan`] and fill rate
//! return the same instant on every run, on every platform, which is what makes it a gate rather than a
//! story.

mod chilldown;
mod cryogen;
mod network;
mod story;

pub use chilldown::{chilldown_residual_heat, flash_fraction, subcooling_margin_j_per_kg, ChillPlan};
pub use cryogen::{
    vapour_pressure_kpa,
    ATMOSPHERE_KPA,
    BLEED_FRACTION,
    CAVITATION_THRESHOLD,
    CHILL_TAU_S,
    LINE_CHILL_FLOOR_K,
    LINE_INITIAL_TEMP_K,
    LOX_CP,
    LOX_GAS_CONSTANT,
    LOX_LATENT_HEAT,
    LOX_NBP_K,
    REFERENCE_FILL_RATE,
};
pub use network::{CryoNetwork, Failure, RunOutcome, Wreck};
pub use story::{
    akashi_entry,
    attribution,
    design_hash,
    ghost_twin,
    AkashiEntry,
    Attribution,
    AttributionResult,
    GhostTwin,
    Mark,
    MarkGauge,
};
