//! # `helicity-units` — dimensions, constants, and where each number came from
//!
//! Layer L0 of the physics build (`docs/IMPLEMENTATION.md` §4, `docs/BLOCKS.md` B0). Three jobs:
//!
//! 1. **Dimensions the compiler can carry.** [`Dim`] is a vector of seven `i8` exponents over the SI base
//!    units, and [`Q`] is a value that knows its own. Adding a temperature to a length is a panic with the
//!    two exponents printed, not a wrong answer that propagates into a hundred tests.
//! 2. **The seven defining constants, exact by definition.** Since 20 May 2019 the SI fixes Δν_Cs, `c`, `h`,
//!    `e`, `k`, `N_A` and `K_cd`. A test that compares them to a published value must compare *bits*: there
//!    is no uncertainty to be within, and a difference of one ulp is a bug in the arithmetic, not in physics.
//! 3. **The measured constants, with their dataset and revision.** [`Measured`] cannot be constructed without
//!    both. This is the mechanism that stops a number being typed from memory — the failure mode that
//!    produced a 1.5σ disagreement in this very repository on 2026-12-13, when two sources were consulted for
//!    α⁻¹ and returned 137.035 999 084(21) and 137.035 999 177(21), the 2018 and 2022 adjustments.
//!
//! ## What is deliberately *not* here
//!
//! No `Prov` — the provenance sum type still lives in `helicity-astro::provenance`, and moving it is its own
//! commit with a re-export, so that this layer does not arrive by breaking another crate. No dynamic
//! quantities: this crate holds constants and the algebra over them, and nothing that depends on time.
//!
//! ## Why `Dim` is a runtime value and not seven const parameters
//!
//! The obvious design is `Q<const M: i8, const L: i8, …>` with `Mul` producing `Q<{M1 + M2}, …>`. That
//! requires `generic_const_exprs`, which is **not stable** on Rust 1.83, the pinned toolchain here. The
//! alternative — a newtype per derived unit with hand-written impls — is O(units²) code for a checker whose
//! whole purpose is to stop a category error that happens once per formula. So dimensions are a seven-byte
//! value checked at every operation: one array comparison, and it fits in a cache line.

#![no_std]

pub mod constants;
pub mod dataset;
pub mod dim;
pub mod isotope;
pub mod quantity;

pub use constants::{Measured, ALPHA_INV, ATOMIC_MASS_UNIT, G, M_E};
pub use constants::{C, DELTA_NU_CS, ELEMENTARY_CHARGE, H, K_B, K_CD, N_A};
pub use constants::{
    AU_M, L_SUN_NOMINAL_W, R_SUN_NOMINAL_M, STANDARD_ATMOSPHERE_PA, STANDARD_GRAVITY,
    STEFAN_BOLTZMANN, T_EFF_SUN_NOMINAL_K,
};
pub use dataset::{Class, Dataset, Tier, CODATA_2022};
pub use dim::Dim;
pub use isotope::{abundance, atomic_mass, standard_atomic_weight, H1, H2, N1, O16, O17, O18};
pub use quantity::{DIMENSIONLESS, Q};
