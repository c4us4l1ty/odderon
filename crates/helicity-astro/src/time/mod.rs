//! Time systems: the difference between *when the universe did something* and *what the clock on the wall
//! said*.
//!
//! ## Why this is a module and not a helper
//!
//! Every other module in this crate takes a `dt` in seconds and returns a `dt` in seconds, deliberately: a
//! propagator that never sees a date cannot get a date wrong. But a pass prediction is a **schedule**, and a
//! schedule is read off a clock. The moment this project prints "rise at 14:31:20" it has made a claim about
//! which 14:31:20 — and there are four of them, differing by up to 69 seconds in 2026.
//!
//! The four, in the order they must be converted:
//!
//! ```text
//! UTC  ── leap seconds ──►  TAI  ── 32.184 s ──►  TT  ── ≤1.658 ms periodic ──►  TDB
//! ```
//!
//! * **UTC** is what a clock reads. It has 60-second minutes and, historically, 61-second minutes.
//! * **TAI** is a uniform atomic count with no leap seconds. `TAI − UTC` is 37 s since 2017-01-01, and it
//!   only ever increases.
//! * **TT** is TAI + 32.184 s, by definition — the offset is the epoch difference between the atomic and
//!   dynamical timescales, not an observation.
//! * **TDB** is the barycentric dynamical timescale, what the ephemerides and this kernel's `dt` use. It
//!   differs from TT by a **periodic** term of amplitude 1.658 ms.
//!
//! ## The magnitude, because "it's only milliseconds" is the trap
//!
//! 1.658 ms sounds negligible. At low Earth orbit a satellite covers **12.7 m** in that time. A leap second
//! is **7.7 km** of along-track position. And the four time systems differ by 69 s in total, which is a
//! **different pass** rather than a late one.
//!
//! For comparison, the constant-precision residual documented in `tests/observe.rs` is 4.7 m. So the TDB
//! correction is `2.7×` the size of the error the project already went to some trouble to *state*. Applying
//! the big corrections and skipping the small one is not a coherent position; both are here.
//!
//! ## What is modelled, and what is refused
//!
//! * **Leap seconds: modelled exactly**, from a table that ships as data with its range declared. Before
//!   1972 UTC had no leap seconds and drifted against atomic time by an amount that is *not* a table of
//!   integer steps — it was a rubber-second system with fractional offsets. This module therefore
//!   **refuses** to convert dates before 1972 rather than extrapolate the table backwards and produce a
//!   number that looks authoritative.
//! * **The two ends of that range are different questions**, and conflating them was a real bug. The last
//!   *row* of [`LEAP_SECONDS`] is 2017-01-01: the instant 37 s became current. How far the offset is known is
//!   a separate claim, published by the IERS, and it runs to the end of 2026 — a span of nine years in which
//!   no leap second was inserted, the longest such gap since the system began. A table row cannot express
//!   "and nothing changed for nine years", so [`TAI_UTC_COVERED_THROUGH`] states the coverage and
//!   [`TAI_UTC_PINNED_THROUGH`] states the span over which the last row's value still applies. Bounding at
//!   2017 would have refused every date in the game's own present.
//! * **TDB − TT: modelled to 1.658 ms** with the leading periodic term. The full expression is a
//!   Fairhead–Bretagnon series; the leading term captures the amplitude to a few tens of microseconds, and
//!   the residual is stated rather than implied.
//! * **UT1 − UTC is not modelled at all, and cannot be.** UT1 is the Earth's actual rotation angle; it is
//!   *measured*, published in advance by the IERS as a prediction, and revised afterwards. It differs from
//!   UTC by up to 0.9 s. This crate's frames rotate at a constant sidereal rate, so they are not UT1-aligned
//!   either — see `frames.rs`. The honest statement is: **this module does not convert to UT1, so it cannot
//!   be used to point a telescope.** Anything that needs Earth's true rotation angle needs a table that
//!   arrives with the data and expires.
//!
//! ## The future, which is the interesting part
//!
//! A game clock runs into the future, and leap seconds are not scheduled — they are announced about six
//! months ahead. So a conversion for a date beyond the announced range is not a computation, it is a
//! **guess**, and this module says so in the type: [`TimeError::BeyondLeapSecondTable`]. The caller can then
//! decide whether to present a time as provisional. A simulation that quietly extrapolated would show a
//! player a mission scheduled to the second, 40 years out, whose error is unknown and growing.
//!
//! The announcement is what makes the covered range a fact rather than a guess, and it is also what makes it
//! *finite*. Extending it means going back to IERS Bulletin C, not assuming the current offset persists: the
//! next possible insertion date after 2026-12-31 is 2027-06-30, and continuous UTC takes effect 2027-05-20,
//! so the question stops being askable in this form almost immediately after the range ends.
//!
//! ## Where the code is
//!
//! * `civil` — [`Civil`], [`Scale`], [`TimeError`], and the calendar arithmetic that turns a date into a day
//!   number and back.
//! * `leap` — the table, the two constants that bound its authority, and the lookups that read it.
//! * `tdb` — the conversions themselves: [`utc_to_tdb`], [`tdb_to_utc`], the periodic term, and the
//!   constant-offset shim between scales.

mod civil;
mod leap;
mod tdb;

pub use civil::{Civil, Scale, TimeError};
pub use leap::{
    LeapSecond, LEAP_SECONDS, TAI_UTC_COVERED_THROUGH, TAI_UTC_PINNED_START, TAI_UTC_PINNED_THROUGH,
};
pub use tdb::{convert_constant_offset, tdb_minus_tt, tdb_to_utc, utc_to_tdb};
