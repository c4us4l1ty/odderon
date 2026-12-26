//! # `helicity-astro` — the two-body kernel
//!
//! Propagation that never runs a loop unless something is thrusting. The universe is a *function of
//! time* (`VISION.md` §5.1): to find where a coasting spacecraft is at time `t`, the kernel evaluates a
//! closed form. Mars does not move at 60 Hz, and neither does anything else.
//!
//! ## What is here
//!
//! * [`Vec3`] — positions and velocities in a local frame (`f64`, kilometres and kilometres/second).
//! * [`State`] — a state vector `(r, v)` at an epoch.
//! * [`Elements`] — classical orbital elements, the form in which a coasting orbit is *stored*.
//! * [`propagate`] — the universal-variable Kepler propagator: one closed form that handles circular,
//!   elliptic, parabolic and hyperbolic orbits without branching on eccentricity.
//!
//! [`Vec3`] lives in `vec3.rs` and the orbits in `orbit.rs`; both are re-exported here, so
//! `helicity_astro::Vec3` and `helicity_astro::orbit::Vec3` name the same type. This file is the map,
//! the state vector, and the one angle wrap — the things every other module is written against.
//!
//! ## Units, chosen once and stated everywhere
//!
//! * length **km**, time **s**, so `mu` is **km³/s²**.
//! * angles in **radians** internally; degrees only at a display boundary.
//! * epochs are **µs since J2000 TDB** as `i64`, per `VISION.md` §5.2 — enough for ±292,000 years.
//!   This crate does not interpret epochs; it propagates by a `dt` in seconds, so it cannot get time
//!   systems wrong by accident. That is deliberate: leap seconds belong to exactly one module, later.
//!
//! ## Why universal variables
//!
//! The classical formulation needs a different solver per conic type (Kepler's equation for ellipses,
//! Barker's for parabolas, hyperbolic Kepler for hyperbolas), and the boundaries between them are
//! where propagators break. Universal variables replace all three with one equation in one variable,
//! which is why `e = 0`, `e = 1` and `e = 1 + ε` need no special cases. The catalogue is full of
//! near-parabolic comets and near-circular satellite orbits, i.e. exactly the two regimes that punish
//! the classical approach.
//!
//! ## Accuracy
//!
//! Measured, not asserted. `tests/validation.rs` compares against analytic invariants (energy,
//! angular momentum, period) and against published test vectors; the tolerance is written before the
//! test. The propagator is Newton's method on the universal Kepler equation, so it converges
//! quadratically — typically to machine precision in 3–6 iterations.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

// ---------------------------------------------------------------------------------------------
// domain predicates
// ---------------------------------------------------------------------------------------------
//
// These exist because `!(x > 0.0)` is the *correct* test wherever a NaN must be rejected rather than
// propagated, and it reads badly enough that both clippy and a human reviewer are right to object.
// Naming the intent resolves it: `positive(NaN)` is false, so a NaN radius takes the degenerate path
// and is reported, instead of flowing onward looking like a valid state.

/// True only for a real, strictly positive number. NaN is not.
#[inline]
fn positive(x: f64) -> bool {
    x > 0.0
}

/// True only for a value that is strictly positive, finite and not NaN.
///
/// Written as its own function because the guard is the whole point: `x > 0.0` is *false* for NaN, which
/// is the behaviour required at every call site, and `clippy::neg_cmp_op_on_partial_ord` objects to the
/// negation on the grounds that the intent is unclear. Naming it makes the intent plain and satisfies the
/// lint without an `#[allow]`, which would also have silenced the *next* negated comparison in the crate.
#[inline]
pub(crate) fn is_positive_finite(x: f64) -> bool {
    x > 0.0 && x.is_finite()
}

/// The one FNV-1a step every design hash in this crate folds through.
///
/// Private: a design hash is a module's own recomputable identity, and the mixer is how they are all built — not
/// something a caller should reach for.
mod hash;

/// The bounded 1976 standard atmosphere, with thermodynamic state and density from geopotential layers.
pub mod atmosphere;

/// Earth's surface environment: latitude/altitude gravity, the Clapeyron phase lines, and the
/// Sun's apparent direction and irradiance for a place and a date.
///
/// Low-precision on purpose, and honest about it: every reading names its model and its error scale,
/// and the formulas are the closed forms (Somigliana, Buys–Ballot, Kasten–Young, Cooper's
/// declination) whose accuracy is known rather than hoped. Outside the declared ranges these return
/// `None`.
pub mod surface_env;

/// Aerodynamic force laws with an explicit inertial/body-fixed velocity boundary.
pub mod aerodynamics;

/// Ideal propulsion laws: mass flow, thrust acceleration and the rocket equation.
pub mod propulsion;

/// Combined Earth-vehicle acceleration from gravity, atmosphere and an authored thrust vector.
pub mod vehicle;

/// Fixed-step translational integration for a single-engine vehicle inside the bounded atmosphere.
pub mod flight;

/// Pass prediction: when the target rises above the observer's mask, how long it stays up, and when it peaks.
pub mod passes;

/// The `Survey` seam: how a star catalogue enters the game without being compiled into it.
///
/// A trait, not a table. The kernel cannot hold a backend — no allocator, no `unsafe` — so gated data
/// cannot ship inside the binary even by accident. See the module docs for why that is a structural
/// guarantee rather than a rule someone has to remember.
pub mod survey;

/// Time systems: UTC, TAI, TT and TDB, with a leap-second table whose range is declared rather than assumed.
///
/// Kept apart from everything else on purpose. The rest of the kernel takes a `dt` and never asks what time it
/// is, which is why it cannot get a date wrong; this is the one module that owns dates, and it refuses the ones
/// it cannot convert rather than estimating them.
pub mod time;

/// Ground stations and look angles: elevation, azimuth, range, and the geometric horizon.
pub mod observe;

/// Body-fixed frames: the rotation that turns an inertial position into a place on the surface.
pub mod frames;

/// The body catalogue: opaque-body constants, each carrying its provenance.
pub mod catalogue;

/// Provenance as a type: a physical quantity that cannot be separated from where it came from.
pub mod provenance;

/// A high-precision J2 numerical integrator, used only as the reference the secular theory is checked
/// against. Never called from a frame.
pub mod integrate;

/// J2 secular drift — the oblateness perturbation that makes an orbit a schedule rather than an
/// ellipse. See [`j2::secular_rates`] and [`j2::propagate_j2_secular`].
pub mod j2;

/// A lumped thermal network and a vapour-compression heat pump: the Day-1 room, which is the same
/// solver a habitat runs. See [`thermal::Zone`] and [`thermal::VapourCompression`].
///
/// Not astrodynamics. It lives here because this is the crate that already carries `no_std`,
/// `forbid(unsafe_code)` and the kernel's licence gate, and a second crate would mean a second copy of
/// those rules to keep in step.
pub mod thermal;

/// A one-dimensional cryogenic fluid network and the failure it makes reproducible: the P1 pad, where an
/// under-specified chilldown leaves enough heat in the line that the pump cavitates. See [`cryo::ChillPlan`]
/// and [`cryo::CryoNetwork::simulate`].
///
/// Not astrodynamics, for the same reason [`thermal`] is here. It is a pure function of the input log and
/// `t`, so the failure it produces is reproducible rather than a story about when the run happened.
pub mod cryo;

/// The clipboard: the checklist the player works from, with one deliberately wrong item, and the
/// static fire that is its peak event.
///
/// Not astrodynamics, for the same reason [`cryo`] and [`thermal`] are here: it is a pure function
/// of the input log and `t`, so the checklist's failure is reproducible and the static fire's
/// readings are the same every run. See [`clipboard::Checklist`] and [`clipboard::StaticFire`].
pub mod clipboard;

/// The sounding rocket: a suborbital trajectory from a surface launch.
///
/// Not astrodynamics in the orbital sense, for the same reason [`cryo`] and [`thermal`] are here:
/// `helicity-astro` is the only `no_std` crate in the workspace, gated by the same kernel rules,
/// and the rocket is Kepler mechanics — the same [`propagate`] that flies the orbital body — plus
/// the surface-relative readings that turn an orbit into a flight. See [`rocket::rocket_flight`].
pub mod rocket;

/// The Ghost Run: one counterfactual, played back against the real flight.
///
/// Not a separate model of the rocket, for the same reason [`rocket`] is here: the counterfactual is
/// the *same* rocket trajectory function called with exactly one launch input changed. This module
/// owns the "only the input you changed" semantics (which input, the counterfactual parameters, and
/// the per-reading deltas) so the page never computes a counterfactual locally. See [`ghost::ghost_run`],
/// [`ghost::GhostChange`], [`ghost::GhostRun`].
pub mod ghost;

/// The mission economy and the Esse calibration score.
///
/// Not astrodynamics in the orbital sense, for the same reason [`cryo`], [`thermal`], [`rocket`] and
/// [`lighttime`] are here: `helicity-astro` is the only `no_std` crate in the workspace, gated by the
/// same kernel rules, and the mission economy is a pure function of the work a contract asks for
/// (§12.1) while the Esse score is a proper scoring rule over a committed prediction (§4.3). The
/// achieved Δv is read through [`rocket::rocket_flight`], so the score is a function of the same
/// physics the flight is. See [`mission::contract_price`], [`mission::log_score`],
/// [`mission::crps`].
pub mod mission;

/// The Esse career ledger — the calibration rating aggregated across a career.
///
/// Not astrodynamics, for the same reason [`mission`], [`cryo`], [`thermal`] and [`rocket`] are here:
/// `helicity-astro` is the only `no_std` crate in the workspace, gated by the same kernel rules, and
/// the `E_cal` rating is a pure function of a career's scored predictions (§4.3). [`mission`] scores
/// a *single* prediction with a proper rule; this module aggregates a *sequence* of them into the
/// reliability curve §4.3 demands — "aggregated into a reliability curve, **not an average**" — with
/// N, a 95% interval, and the §2.2(a) competence-mirror bias. See [`essence::essence_cal`].
pub mod essence;

/// The Epistemic Peak and the Golden Hour — the session-ending ritual (`GAME-DESIGN-BIBLE.md` §9.5).
///
/// Not astrodynamics, for the same reason [`mission`], [`essence`], [`cryo`], [`thermal`] and
/// [`rocket`] are here: `helicity-astro` is the only `no_std` crate in the workspace, gated by the
/// same kernel rules, and the peak score is a pure function of a session's scored missions — the
/// predicted-vs-actual pairs, the player's stated uncertainty, the stakes, and the divergence class.
/// [`mission`] scores a single prediction and [`essence`] aggregates a career into `E_cal`; this
/// module detects the session's best moment and returns the golden-hour lighting parameter that
/// fires the ending choreography. See [`epistemic::epistemic_peak`] and [`epistemic::EpistemicPeak`].
pub mod epistemic;

/// Eidos — the lens (§4.5). The analytic sensitivity of the economy to each of its inputs.
pub mod eidos;
/// The Ending Ritual — the diegetic exit (`GAME-DESIGN-BIBLE.md` §9.2).
///
/// Not astrodynamics, for the same reason [`mission`], [`essence`], [`epistemic`], [`cryo`],
/// [`thermal`] and [`rocket`] are here: `helicity-astro` is the only `no_std` crate in the workspace,
/// gated by the same kernel rules, and the ending is a pure function of a session's records — the
/// open loops and the scored missions. [`epistemic`] detects the session's peak and fires the
/// golden hour; this module computes the diegetic exit that follows: which single open loop to
/// show, the exit type (climb, walk, or curtain), and the session summary. See
/// [`ending::ending_state`] and [`ending::EndingState`].
pub mod ending;
/// E_par — the Pareto rating (§4.3). The hypervolume improvement a set of contracts contributes to
/// the global front.
pub mod pareto;

/// The Proof-of-Flight verifier (CREDIBILITY.md §5, §4.3 rule 4): the replay bundle and the
/// verifier that makes every rating recomputable.
///
/// Not astrodynamics, for the same reason [`mission`], [`essence`], [`cryo`] and [`pareto`] are
/// here: `helicity-astro` is the only `no_std` crate in the workspace, gated by the same kernel
/// rules, and a replay hash is a pure function of the simulation state — which is what makes the
/// §4.3 rule 4 promise ("Anyone can download the input log and re-simulate") a kernel property
/// rather than a page one. See [`proof::replay_verify`].
pub mod proof;

/// The mission cost and margin model — the other half of §12.1's economy.
///
/// [`mission::contract_price`] is what a contract pays; this module is what a mission costs to
/// execute (materials, propellant, labour, from the rocket equation) and the margin between the
/// two. The balance sheet is a kernel function, not a page-side subtraction, so the economy is
/// physics rather than a difficulty knob (§12.1). See [`economy::mission_cost`].
pub mod economy;

/// The company balance sheet and the bankruptcy ending (§12.2).
///
/// [`economy::mission_margin`] is the per-mission balance sheet; this module is the *company* that
/// accumulates those margins into a running balance, derives the bankruptcy a negative balance is,
/// and picks the recovery path — the backyard shed, the freelancer, the pirate. The balance is a
/// kernel fold of the missions' margins and the path is a function of the balance, so the company
/// state is recomputable from the verified replay and the recovery cannot be a page-side choice.
/// Knowledge and the Akashi survive bankruptcy by construction: the path is derived from the
/// balance, not from resetting the record. See [`company::company_balance`].
pub mod company;

/// The two visors and the adaptive help (§13.1, §13.2).
///
/// §13.1's *"visor down (annotated, Eidos, cause-and-effect language) and visor up (raw
/// instruments, ranked)"* and §13.2's *"when the player is stuck (repeated identical failure),
/// help arrives as a person"* are both kernel rules, not page-side presentation. The visor
/// *position* is a player input — a physical object flipped — but **what each visor shows** is
/// [`visor::visor_mode`]: annotated (the Eidos lens, progressive disclosure) or raw (instruments
/// ranked). **Same physics either way** — the visor changes the lens, never the model. The
/// adaptive help is [`visor::help_state`]: the kernel folds the missions' outcomes, counts the
/// trailing run of identical failures, and derives whether the player is stuck and which help
/// fires — a colleague, the protégé, or a note in the drawer — escalating with the streak depth.
/// The page writes the outcomes into linear memory and reads the verdict back; it computes no
/// stuckness and no help rule of its own, and the help is diegetic by type ([`visor::HelpKind`]
/// carries that it arrives as a person). See [`visor::visor_mode`] and [`visor::help_state`].
pub mod visor;

/// The street outside the window: the exterior's dimensions, as numbers.
///
/// R5 of `docs/ROOM-DEPTH.md`. The exterior — a verge, a road, a terrace of houses, the poles and the
/// wire between them — is a *painting* rung, and the temptation is to hang it in the shader as literals.
/// The project's rule forbids that: nothing is drawn that has no state, and a number written into a
/// shader is a number nothing can check. [`street::Street`] owns the dimensions and derives what is
/// derivable — the sag a wire is allowed from the attachment height and the clearance it must hold, the
/// ridge from the eaves and the pitch — and [`street::Street::wire`] is the catenary the wire actually
/// takes, solved in closed form rather than approximated with a parabola. The pole span is **pinned and
/// said to be pinned**: a span is set by a conductor's allowable tension, which this project does not
/// model, so any derivation of it would be arithmetic dressed as physics.
///
/// The city is the quest board — contract generation (§11.1).
///
/// §11.1: *"No quest markers. Contracts arrive as paper, phone calls, people at the gate, and
/// bulletin boards. Jobs are generated from real catalogs and real economics, so they are infinite
/// without being random nonsense."* The **contract generation rule** is the kernel's, not the
/// page's: [`city::contract_generate`] takes a seed and the company's economic state (Block 16's
/// [`company::CompanyPath`]) and produces a contract deterministically — the same seed and path
/// give the same contract on every platform, every run. The parameters are drawn from ranges around
/// the price model's reference point and **modulated by the company's path** ("real economics": the
/// quest board is a function of the company's balance sheet). The price is
/// [`mission::contract_price`] — the kernel's price model. The arrival channel
/// ([`city::ContractChannel`]: paper, phone call, at the gate, bulletin board) is **derived** from
/// the contract's own price and risk, not chosen by the page. The page writes a seed and the path
/// code into linear memory and reads the contract back; it holds no catalog, no generation rule,
/// and no channel-picking logic. See [`city::contract_generate`].
pub mod city;

pub mod street;

/// Awe budgeting (§10).
///
/// §10: *"Awe is the most valuable and most easily spent resource in the game."* The five rules —
/// ration by act, never announce it, the overview is earned, contrast is the mechanism, and never
/// fake scale with numbers — are all kernel rules, not page-side presentation. [`awe::awe_budget`]
/// rations the one designed awe event per act (§10 rule 1); [`awe::awe_contrast`] is the contrast
/// between the cramped room and the sky — the mechanism that makes the sky large (§10 rule 4);
/// [`awe::awe_overview`] derives whether the overview moment is earned from the contrast and the
/// room's return count (§10 rule 3); [`awe::awe_value`] is the awe value, a function of the
/// contrast and the event's source (found > designed), never a fabricated number (§10 rules 2, 5).
/// The page writes the session's awe state into linear memory and reads the verdict back; it
/// computes no budget, no contrast, no overview, and no value of its own. See [`awe::awe_verdict`].
pub mod awe;

/// The playable session (§3.2, §3.3, §8).
///
/// §3.2 defines the mission loop (`BRIEF → DESIGN → PREDICT → EXECUTE → DEBRIEF → RECORD`) and
/// §3.3 defines the session arc that contains it: two or three missions, rising through first
/// contact → struggle → the moment it works → a quiet return, ending on the designed ending and
/// one open loop. The mission-loop *mechanics* are owned by their own modules (built in earlier
/// blocks); what this module owns is the **session arc** — the one claim that says where in the
/// arc the player is and whether the session should end. It is a pure function of the missions'
/// outcomes, recomputable from a verified replay (§4.3 rule 4). The page orchestrates the beats
/// (game flow) but reads the arc verdict back from the kernel; it holds no arc counter and no
/// end rule of its own. See [`session::session_arc`].
pub mod session;

/// The Anomaly Drawer and the logic rack: the failure-design and session-architecture layer
/// (bible §7.3, §7.4, §5.5, §4, §9.2).
///
/// Not astrodynamics, for the same reason [`mission`], [`essence`], [`cryo`], [`thermal`] and
/// [`rocket`] are here: `helicity-astro` is the only `no_std` crate in the workspace, gated by the
/// same kernel rules, and the `E_an` rating is a pure function of a mission's divergence (§4:
/// "Blind, ranked, clocked root-cause resolution. Duel-style Elo per mission; weighted by how deep
/// the fault was hidden and how little telemetry you were given"). [`mission`] scores a single
/// prediction and [`essence`] aggregates a career into `E_cal`; this module is the third Esse axis,
/// built on the Anomaly Drawer (§7.3, capped at five), rescue over restart (§7.4), and the logic
/// rack (§5.5). See [`anomaly::anomaly_from_mission`].
pub mod anomaly;

/// The Competence Mirror: the felt-learning-paradox fix.
///
/// Not astrodynamics, for the same reason [`mission`], [`essence`], [`cryo`], [`thermal`] and
/// [`rocket`] are here: `helicity-astro` is the only `no_std`, `forbid(unsafe_code)` crate in the
/// workspace, gated by the same kernel rules, and the mirror is a pure function of a sequence of
/// point predictions (§2.2a). [`mission`] scores a single prediction and [`essence`] aggregates a
/// career's *categorical probability* predictions into the `E_cal` curve; this module aggregates a
/// career's *point* predictions — a committed value against the value that actually occurred — into
/// the debrief's three numbers: the last prediction's relative error, the mean error, and the signed
/// bias. The two are complements: Esse answers "are your probability calls calibrated?", the mirror
/// answers "are your point estimates calibrated, and in which direction do you lean?" See
/// [`competence::competence_mirror`].
pub mod competence;

/// The protégé's teaching arc: the progression that turns a junior who replays your errors into a
/// colleague who can catch what you missed.
///
/// Not astrodynamics, for the same reason [`mission`], [`essence`], [`cryo`], [`thermal`] and
/// [`rocket`] are here: `helicity-astro` is the only `no_std`, `forbid(unsafe_code)` crate in the
/// workspace, gated by the same kernel rules. The arc is a pure function of the reputation count
/// and the kernel's own readings, so the protégé's tier, question depth, and notice level are
/// recomputable from a verified replay. See [`protege::protege_tier`].
pub mod protege;

/// Orbital rendezvous: the Hohmann transfer Δv, the transfer time, the phase angle, and the
/// rendezvous window that turn two circular orbits into a meeting.
///
/// Not astrodynamics in a new sense — it is Kepler mechanics applied to the transfer problem —
/// but it lives in this crate for the same reason every other module does: `helicity-astro` is the
/// only `no_std`, `forbid(unsafe_code)` crate in the workspace, gated by the same kernel rules.
/// The Hohmann transfer is the textbook minimum-Δv two-burn transfer between co-planar circular
/// orbits, and it is the two-body foundation the J2-aware rendezvous layer will build on. See
/// [`rendezvous::rendezvous_transfer_dv`].
pub mod rendezvous;

/// Light-time and the comms link: the delay a signal takes to cross the distance between two
/// positions, and the arrival time it predicts.
///
/// Not astrodynamics in the orbital sense, for the same reason [`cryo`], [`thermal`] and [`rocket`]
/// are here: `helicity-astro` is the only `no_std` crate in the workspace, gated by the same kernel
/// rules, and light-time is a pure function of two positions and the one defined constant
/// [`lighttime::SPEED_OF_LIGHT_KM_S`]. It is the primitive the causal-mail claim
/// (`GAME-DESIGN-BIBLE.md` §11.2) is built from: a message sent at a known time over a known
/// distance arrives at a time this module predicts, deterministically. See [`lighttime::light_time_s`].
pub mod lighttime;

/// The deeper light-cone structure of comms: the light-cone envelope, causal reachability, the
/// relativistic Doppler shift, and signal attenuation.
///
/// Not a new physics constant — the speed of light is owned by [`lighttime`] and reused here, never
/// duplicated. This module answers the questions that come *after* light-time: what the causal
/// structure of the sky looks like, not just how long a signal takes. See [`lightcone::light_cone_radius_km`].
pub mod lightcone;

/// The museum gallery layout: where each archive exhibit sits.
///
/// Not physics — the museum (`GAME-DESIGN-BIBLE.md` §11.4) is the archive made physical, and the
/// layout of its gallery is a deterministic placement rule. It lives in the kernel because the same
/// archive must produce the same gallery on every platform: a verifier who loads the archive and
/// calls [`museum::museum_layout`] walks the same aisles the player walked. The page owns the
/// rendering of the geometry; the kernel owns where each exhibit sits.
pub mod museum;

/// Lambert's problem: given two positions and a time of flight, find the transfer orbit.
///
/// The inverse of [`propagate`]: it answers "what velocity at each end gets the body from `r₁` to
/// `r₂` in the given time", which is the transfer-planning primitive a rendezvous or interplanetary
/// trajectory needs once the endpoints are chosen. Uses the same universal-variable formulation as
/// the propagator — one conic type, the same [`stumpff`] functions, the same Lagrange coefficients.
pub mod lambert;

/// Relativistic corrections: the Schwarzschild periapsis advance.
///
/// The first-order general-relativistic correction to the two-body problem. A mass curves spacetime
/// so that the periapsis of an elliptic orbit does not stay put — it advances by a small but
/// measurable amount each orbit. The historical test case is Mercury: the Schwarzschild
/// prediction of 43.0″/century is the residual that remains after planetary perturbations are
/// subtracted from the observed 574.1″/century, and it was the first quantitative confirmation of
/// general relativity. This module reproduces it from first principles.
///
/// The correction is a **secular** effect — a rotation of the argument of periapsis — and is applied
/// as an option, not baked into [`propagate`]. The Newtonian propagator is unchanged.
pub mod relativity;

/// Ecliptic frame: the ICRF ↔ ecliptic transformation.
///
/// The ecliptic is the plane the solar system actually lives in — planetary orbits are nearly
/// coplanar with it, so interplanetary transfer trajectories are naturally two-dimensional here.
/// The ICRF frame is tilted by the obliquity of the ecliptic (~23.4°), which makes every
/// interplanetary trajectory look like it has an out-of-plane component that is just the frame's
/// tilt.
///
/// The transformation is a pure rotation about the x-axis by the obliquity, a single published
/// constant. It needs no ephemeris — that is a misconception this module exists to correct: the
/// ephemeris is needed for *body-fixed* frames of other planets, not for the ecliptic, which is a
/// fixed frame defined by one angle.
pub mod ecliptic;

/// Interplanetary Hohmann transfer planning.
///
/// Plans a transfer between two co-planar elliptical orbits around a central body: the transfer
/// ellipse, the departure and arrival Δv, the transfer time, and the phase angle. This is the first
/// module to actually *use* the ecliptic frame — planetary orbits are nearly coplanar with the
/// ecliptic, so the transfer is a two-dimensional problem in that plane.
///
/// Generalises [`crate::rendezvous`] from circular orbits to elliptical ones, and adds the ICRF →
/// ecliptic inclination transformation so published planetary elements can be fed in directly.
pub mod transfer;

/// Gravitational parameters, km³/s².
///
/// Values from the IAU/JPL published constants. They are *data*, not physics: a body's `mu` is a
/// measured quantity with a stated uncertainty, and in the full kernel it will arrive as a
/// `Provenance` node rather than a bare `f64`. For now the constants are marked with their source so
/// that the eventual upgrade is a mechanical change rather than an archaeology exercise.
pub mod mu {
    /// Earth, from the C00 value `GM = 398600.4418 km³/s²` (EGM/IAU 2009).
    pub const EARTH: f64 = 398_600.441_8;
    /// Moon.
    pub const MOON: f64 = 4_902.800_066;
    /// Mars system barycentre is not a useful `mu` for local orbits; this is Mars itself.
    pub const MARS: f64 = 42_828.37;
    /// Sun.
    pub const SUN: f64 = 132_712_440_041.938_5;
    /// Jupiter.
    pub const JUPITER: f64 = 126_686_534.0;
}

/// Mean equatorial radii, km. Also data, also to become `Provenance` later.
pub mod radius {
    /// Earth mean equatorial radius.
    pub const EARTH: f64 = 6_378.137;
    /// Moon mean radius.
    pub const MOON: f64 = 1_737.4;
    /// Mars mean equatorial radius.
    pub const MARS: f64 = 3_396.19;
    /// Sun mean radius.
    pub const SUN: f64 = 695_700.0;
}

/// Propagation, periods, and the elements in both directions.
pub mod orbit;

/// `Vec3`: the kernel's one vector type, and the arithmetic it needs.
pub mod vec3;

// The names below are the crate's root surface: what its own modules and other crates reach for by
// `crate::` or `helicity_astro::`. Re-exported here so that moving a definition between modules never
// moves a path.
pub use orbit::{cos_rad, sin_rad};
pub use orbit::{period, propagate, stumpff, true_anomaly};
pub use orbit::{Degeneracy, Elements, Propagation};
pub use vec3::Vec3;

pub(crate) use helicity_dmath::{atan2, sqrt};

// ---------------------------------------------------------------------------------------------
// state
// ---------------------------------------------------------------------------------------------

/// A state vector: where something is and how fast, at one epoch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    /// Position, km.
    pub r: Vec3,
    /// Velocity, km/s.
    pub v: Vec3,
}

impl State {
    /// Construct a state.
    #[inline]
    pub const fn new(r: Vec3, v: Vec3) -> Self {
        State { r, v }
    }

    /// Specific orbital energy, km²/s². Negative for elliptic, zero for parabolic, positive for
    /// hyperbolic.
    #[inline]
    pub fn specific_energy(&self, mu: f64) -> f64 {
        0.5 * self.v.dot(self.v) - mu / self.r.norm()
    }

    /// Specific angular momentum vector, km²/s.
    #[inline]
    pub fn angular_momentum(&self) -> Vec3 {
        self.r.cross(self.v)
    }

    /// Semi-major axis from the vis-viva equation. Infinite for a parabolic orbit.
    #[inline]
    pub fn semi_major_axis(&self, mu: f64) -> f64 {
        let a_inv = 2.0 / self.r.norm() - self.v.dot(self.v) / mu;
        if a_inv == 0.0 {
            f64::INFINITY
        } else {
            1.0 / a_inv
        }
    }
}

/// Wrap an angle into `[0, 2π)`.
///
/// The input can be large: `Ẇ·t` over a year at Earth is about 2.3e6 radians, so a single conditional is not
/// enough and this reduces against `TAU` first. `f64::rem_euclid` would express it in one call and is *not*
/// available: it lives in `std`, not `core`, because it is built on the float remainder operation. This
/// function exists for the same reason the rest of the arithmetic does — to specify the behaviour rather than
/// inherit it. NaN propagates, which is what we want.
///
/// The callers under `(−π, π]` (every `atan2` result) take the same branch they always did: with `|x| < TAU`
/// the quotient truncates to `0` or `−1`, so the remainder is `x` or `x + TAU`.
#[inline]
pub(crate) fn wrap_two_pi(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    // `f64::floor` is a host method and unavailable; the cast to i64 truncates toward zero, which is what a
    // floor is for a positive quotient and one step off for a negative one — corrected immediately below.
    // Truncation is also exact here, because `x/TAU` is far inside i64's range.
    let q = x / helicity_dmath::TAU;
    let n = if q >= 0.0 { q as i64 } else { (q as i64) - 1 };
    let r = x - (n as f64) * helicity_dmath::TAU;
    if r < 0.0 {
        r + helicity_dmath::TAU
    } else if r >= helicity_dmath::TAU {
        r - helicity_dmath::TAU
    } else {
        r
    }
}
