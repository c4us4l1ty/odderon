//! A high-precision zonal-harmonic numerical integrator, used as the *reference* for the secular theory.
//!
//! ## Why this is not the game's propagator
//!
//! The game coasts bodies with closed forms — [`crate::propagate`] for two-body and
//! [`crate::j2::propagate_j2_secular`] for the averaged oblateness drift. Neither integrates anything.
//! This module does, deliberately and expensively, for one purpose: to answer the question
//! `CREDIBILITY.md` §3.1 asks of the secular theory —
//!
//! > how wrong is it, really?
//!
//! A formula cannot validate itself. Comparing [`crate::j2::secular_rates`] to the algebra it was
//! transcribed from is circular: it agrees by construction, including when both are wrong. The only
//! non-circular check is to integrate the actual equations of motion and measure the drift that comes
//! out. That is what this module exists for, and it is why it lives in the crate rather than in a test:
//! the test would have to reimplement it, and two copies of a reference are worse than one.
//!
//! ## The equations
//!
//! Acceleration under point-mass gravity plus the J2, J3, and J4 zonal harmonics. The potential is
//! `U = −μ/r · [1 − J2(Rₑ/r)²P₂(s) − J3(Rₑ/r)³P₃(s) − J4(Rₑ/r)⁴P₄(s)]` where `s = z/r` is the sine of
//! the geocentric latitude and `P₂, P₃, P₄` are Legendre polynomials. The acceleration is `a = −∇U`:
//! the central `−μr̂/r²` plus the gradient of the perturbation potential. The J2 term (Curtis eq. 12.30,
//! with `J2` as a positive magnitude so the sign convention matches [`crate::j2::EARTH_J2`]) is:
//!
//! ```text
//! a_x = -(3/2) J2 μ Rₑ² / r⁵ · (1 − 5z²/r²) · x      and likewise for y
//! a_z = -(3/2) J2 μ Rₑ² / r⁵ · (3 − 5z²/r²) · z
//! ```
//!
//! The J3 and J4 terms follow the same structure with their own Legendre polynomials and powers of
//! `(Rₑ/r)`. All three are applied together by [`accel_zonal`]; setting `j3 = 0, j4 = 0` reproduces
//! the J2-only field exactly, which is what [`accel_j2`] does.
//!
//! ## Why Dormand–Prince 5(4)
//!
//! Adaptive, embedded, and about thirty lines. The embedded fourth-order solution gives a local error
//! estimate at every step for free, which is what makes "high precision" a measured claim rather than a
//! hope: the step controller compares that estimate against a tolerance and rejects steps that miss.
//! A fixed-step RK4 would need the same code length and give no error signal at all.
//!
//! The integrator is *not* optimised. It is allowed to be slow, because it runs in a test and never in a
//! frame.
//!
//! ## Where the code is
//!
//! * `field` — the zonal field itself: [`accel_zonal`] (`J2 + J3 + J4`), the `J2`-only wrapper and the
//!   two potentials they are the gradient of, plus the state-form derivatives the integrator calls.
//! * `rk` — Dormand–Prince 5(4), its tableau, [`Integrated`], and the two entry points that drive it.

mod field;
mod rk;

pub use field::{accel_j2, accel_zonal, potential_j2, potential_zonal};
pub use rk::{integrate_j2, integrate_zonal, integrate_zonal_observed, raan_of, Integrated};
