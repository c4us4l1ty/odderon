//! # `helicity-laws` — the laws, and the observables that follow from them
//!
//! `docs/IMPLEMENTATION.md` §3 gives a crate one reason to exist: a new claim on the dependency graph. This one's
//! claim is that a *spectrum* is something the code computes, not something it looks up.
//!
//! [`hydrogen`] integrates the radial Coulomb equation and takes the bound states from the sign changes of the
//! solution — the closed form appears in the tests as an oracle and nowhere else. [`hyperfine`] assembles the
//! 21 cm line out of measured magnetic moments and the wavefunction at the origin, and states its known gap to
//! the measurement instead of absorbing it.
//!
//! The ensemble substrate — density operators, seeded sampling, the statistical gates of B2's later half — lands
//! here too, in its own files: a new phenomenon is a new file in this crate, never a new crate.

#![no_std]

pub mod hydrogen;
pub mod hyperfine;

pub use hydrogen::{air_wavelength, energy, h_alpha_air, lyman_alpha, wavelength};
pub use hyperfine::{hydrogen_21cm_hz, psi_squared_at_origin};
