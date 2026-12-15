//! The mathematical constants, spelled out.
//!
//! None of these comes from `core::f64::consts`. They are the same values today, and that is not the point:
//! the bits of every constant that enters the kernel should be visible in this repository, reviewable in a
//! diff, and incapable of changing because a standard library revised a literal.

/// π to double precision.
pub const PI: f64 = 3.141_592_653_589_793;
/// π/2.
pub const FRAC_PI_2: f64 = 1.570_796_326_794_896_6;
/// π/4.
pub const FRAC_PI_4: f64 = 0.785_398_163_397_448_3;
/// 2π.
pub const TAU: f64 = 6.283_185_307_179_586;
/// 2/π, for reduction by multiplication rather than division.
pub(crate) const TWO_OVER_PI: f64 = 0.636_619_772_367_581_3;
/// ln 2.
pub const LN_2: f64 = 0.693_147_180_559_945_3;

/// ln 2 split into two parts that sum to it exactly, for reduction without loss.
///
/// These are the classic FDLIBM values: the high part carries the leading bits so that `k*HI` is
/// exact for moderate `k`, and the low part carries the tail. Reducing with `(x - k·HI) - k·LO`
/// instead of `x - k·LN_2` is what keeps `exp` accurate at large |x| — measured 8e-14 against
/// 2.2e-16.
pub(crate) const LN_2_HI: f64 = 6.931_471_803_691_238e-1;
pub(crate) const LN_2_LO: f64 = 1.908_214_929_270_587_7e-10;
/// 1/ln 2.
pub(crate) const LOG2_E: f64 = 1.442_695_040_888_963_4;
/// √2, the boundary between the two `ln` reduction branches.
pub(crate) const SQRT_2: f64 = 1.414_213_562_373_095_1;
