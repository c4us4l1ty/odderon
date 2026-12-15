//! A lumped thermal network, and a vapour-compression loop that removes heat from it.
//!
//! ## Why this is in the astrodynamics crate
//!
//! It is not. It is here because `helicity-astro` is currently the only crate in the workspace that is
//! `#![no_std]`, `#![forbid(unsafe_code)]` and gated by the same kernel rules, and a second crate would mean a
//! second copy of those rules to keep in step. When the thermal model outgrows this file it moves to
//! `helicity-thermal` and this module becomes a re-export; the algorithms below do not depend on where they live.
//!
//! ## The claim this exists to make testable
//!
//! `GAME-DESIGN-BIBLE.md` §6.7: *"close the curtain."* Peak summer solar gain through 3 m² of glazing at
//! 800 W/m² with SHGC 0.6 is ≈1440 W; closed it is ≈120 W. The room cools by several kelvin over minutes, and
//! the AC's electrical draw **visibly drops on the wall meter.**
//!
//! That is a falsifiable statement about a coupled system, and this module is the smallest thing that can
//! falsify it. Note what it does *not* need: a building-energy model, or a psychrometric chart, or a standard
//! atmosphere table (`atmosphere-1976` is classified OPEN but **absent** in `src/classes.json`, and this module
//! must not be the thing that smuggles it in).
//!
//! ## The two halves
//!
//! 1. [`Zone`] — one lumped thermal mass with a conductance to outdoors. Solar gain enters it directly; the
//!    AC removes heat from it. This is the "room" row of §6.7's table.
//! 2. [`VapourCompression`] — a closed-loop heat pump: compressor, condenser rejecting to outdoor air,
//!    expansion valve, evaporator. Copeland's map gives its coefficient of performance from the evaporating
//!    and condensing temperatures. This is the "window AC unit" row.
//!
//! They are separate because they are separate in the bible, and because one of them is a *measured reference*
//! for the other: [`VapourCompression::nameplate_cop`] is a real unit's cooling divided by its real draw, and
//! [`VapourCompression::cop`] is the correlation that has to agree with it.
//!
//! **What the coupling is not.** An earlier draft of this paragraph claimed the evaporator temperature "changes
//! with the load, which changes its COP". It does not: `cop()` reads fixed stored temperatures, and the only
//! load-dependence in the draw is the duty cycle and the cyclic degradation term. A sunk evaporator temperature is
//! a real modelling choice — it is what makes the correlation checkable against a nameplate, which is rated at one
//! fixed condition — but a choice written up as a mechanism is a false claim, and this one was. Sinking the
//! evaporator properly needs refrigerant properties, which §3.2 of `docs/CREDIBILITY.md` keeps out of scope.
//!
//! ## What is modelled, and what is not
//!
//! Modelled: sensible heat only; a linear conductance `UA`; solar gain as a single irradiance × area × SHGC
//! product; a heat pump whose COP falls as the lift across it grows; a compressor that cycles on and off rather
//! than modulating, which is what a window unit does; and the cyclic degradation that cycling costs.
//!
//! **Not modelled, and each is a real omission rather than a simplification too small to mention:**
//!
//! * **Latent heat.** A real AC removes water vapour as well as heat, and in humid air that is 20–40 % of the
//!   load. Absent here, so the sensible load is the whole load and the draw is understated on a humid day.
//! * **Thermal mass beyond one node.** The walls, the furniture and the air are one `C` here. A real room
//!   responds on three timescales, and one node cannot show the slow one.
//! * **Radiative exchange with surfaces.** `UA` is a single linear conductance standing in for conduction
//!   through the envelope plus a convection coefficient. It cannot distinguish an inner wall from a window.
//! * **Refrigerant properties.** The COP map is a correlation, not a cycle solved from an equation of state,
//!   which is why `docs/CREDIBILITY.md` §3.2 has a separate row demanding < 1 % against REFPROP before the
//!   *real-gas* claim is allowed. Nothing here claims it.
//!
//! The honest summary: this module can show a player that closing a curtain lowers the meter reading, and it
//! can say by how much a lumped model says it should. It cannot be used to size a real air conditioner.
//!
//! ## What is measured, and what is calibrated
//!
//! The distinction the module turns on, because it is the one that was blurred first time round:
//!
//! * **Measured** — the unit's anchor: 12 000 BTU/h for 1 091 W, i.e. COP 3.224. That is a nameplate.
//! * **Calibrated** — `second_law_efficiency = 0.35`, chosen because it makes the Copeland map reproduce that
//!   nameplate at this unit's lift. A calibration agrees with its own anchor by construction, so agreement is
//!   **not** evidence that the correlation generalises; it is evidence that the arithmetic is consistent.
//! * **Predicted** — everything the correlation says away from that operating point, such as
//!   [`cop_ratio_between_lifts`]. Unanchored, and labelled as such.
//!
//! ## Where the code is
//!
//! * `room` — [`Zone`], its state, the outdoors and the internal gain: the network the player's insulation
//!   decisions act on, and the first-order time constant that says how fast it moves.
//! * `unit` — [`VapourCompression`] and the two radiator functions: the box that does the work, its
//!   calibrated second-law factor, and the rejection path.
//!
//! The two constants in this file are `Defined`, so they belong to neither half.


mod room;
mod unit;

pub use room::{first_order_fraction_remaining, InternalGain, Outdoors, Zone, ZoneState};
pub use unit::{
    cop_ratio_between_lifts, radiative_rejection, radiator_temperature, VapourCompression,
};

/// Stefan–Boltzmann constant, W·m⁻²·K⁻⁴. Exact by definition since the 2019 SI redefinition, so this value is
/// `Defined` rather than `Measured` — a distinction [`Prov`] exists to make.
pub const STEFAN_BOLTZMANN: f64 = 5.670_374_419e-8;

/// Celsius to kelvin. `Defined`: the offset is exact.
pub const ZERO_CELSIUS: f64 = 273.15;
