//! # `helicity-state` — what the universe is not allowed to forget
//!
//! Two things live here, and they are the two things every later block is built on.
//!
//! **The ledger** ([`ledger`]) holds the books. Discrete quantities — baryons, charge — are integers, so
//! "conserved" is a statement about integers rather than about floating-point luck. Continuous quantities are
//! compensated sums, so a book is not written in the same rounding that a naive `+=` would quietly lose. And the
//! one book that exists to hold *non*-conservation, the expansion term, cannot be written without naming its
//! cause. `docs/IMPLEMENTATION.md` §4.3 is the design; this is the implementation.
//!
//! **The dynamics** ([`dynamics`]) is the propagator: a symplectic step, a law that declares which books it may
//! move, and a fingerprint of the state so a replay is compared bit for bit rather than within a tolerance.
//!
//! **The expanding frame** ([`expand`]) is where non-conservation is allowed to exist, provided it is booked
//! under its own name. Redshift is division; the energy it removes is a line in the open book, not a rescale.
//!
//! **The clock** ([`clock`]) is epochs. `i64` microseconds runs out at 292 000 years and recombination is at
//! 380 000 years, so a single scale cannot hold the universe — the defect is written down in §6, and the fix is
//! an epoch with its own tick and its own span, with the boundaries tested rather than assumed.
//!
//! Neither module knows about any particular law. A law declares which books it may move; the ledger refuses the
//! rest. That is the whole enforcement mechanism, and it is deliberate: the alternative is a comment saying a
//! number is conserved.

#![no_std]

pub mod clock;
pub mod dynamics;
pub mod expand;
pub mod ledger;
pub mod reaction;

pub use clock::{CosmicTime, Epoch};
pub use dynamics::{Body, Law, NewtonianGravity, StepReport, System, VectorAudit};
pub use expand::{one_plus_z, stretch};
pub use ledger::{Audit, Books, Ledger, Refusal, Sum};
pub use reaction::{Imbalance, Nuclide, Reaction};
