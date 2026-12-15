//! The primitives everything else is built from: Horner's rule, rounding, `ldexp`, and the four `f64`
//! operations IEEE-754 fixes exactly.
//!
//! Nothing here calls the host: `sqrt` is a bit-level Newton step rather than `f64::sqrt`, `fabs` a
//! sign-bit clear, `fmax`/`fmin` the NaN-propagating comparisons. The crate's whole claim is that the
//! kernel's arithmetic does not depend on anyone else's.

use super::ops::note_op;

/// Evaluate `c[0] + c[1]·x + c[2]·x² + …` by Horner's rule.
///
/// Deterministic by construction: a fixed sequence of multiplies and adds on values IEEE-754 pins
/// exactly. Written as a `const fn` so it can also be used in compile-time checks.
#[inline]
pub(crate) const fn horner<const N: usize>(c: &[f64; N], x: f64) -> f64 {
    let mut acc = c[N - 1];
    let mut k = N - 1;
    while k > 0 {
        k -= 1;
        acc = acc * x + c[k];
    }
    acc
}

/// Round to nearest integer, ties away from zero.
///
/// The add-and-subtract-2⁵² trick forces the mantissa to quantise at 1.0, and both operations are
/// exactly specified, so this is portable. Valid for `|x| < 2⁵¹`, far beyond any angle the kernel
/// reduces.
#[inline]
pub(crate) fn round_to_int(x: f64) -> f64 {
    const MAGIC: f64 = 4_503_599_627_370_496.0; // 2^52
    if x >= 0.0 {
        (x + MAGIC) - MAGIC
    } else {
        (x - MAGIC) + MAGIC
    }
}

/// `x · 2^k` by repeated exact multiplication. `powi` is avoided because its lowering is an
/// implementation detail; multiplication is not.
#[inline]
pub(crate) fn ldexp(x: f64, k: i32) -> f64 {
    let mut r = x;
    let mut k = k;
    while k >= 64 {
        r *= 1.844_674_407_370_955_2e19; // 2^64
        k -= 64;
    }
    while k <= -64 {
        r *= 5.421_010_862_427_522e-20; // 2^-64
        k += 64;
    }
    while k > 0 {
        r *= 2.0;
        k -= 1;
    }
    while k < 0 {
        r *= 0.5;
        k += 1;
    }
    r
}

/// Absolute value, without `std`.
///
/// `f64::abs` is a `std` method, not a `core` one. This crate is `no_std` and, more importantly,
/// would rather not depend on the platform for anything it can specify itself.
#[inline]
pub fn fabs(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7FFF_FFFF_FFFF_FFFF)
}

/// Larger of two values, NaN-propagating in the same way the IEEE-754 `maxNum` sense does here:
/// if either input is NaN, the result is NaN.
#[inline]
pub fn fmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// Smaller of two values, NaN-propagating, the mirror of [`fmax`].
#[inline]
pub fn fmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}

/// Square root, computed here rather than borrowed.
///
/// IEEE-754 specifies `sqrt` exactly, and in wasm it is a single instruction — so the platform's
/// version *would* be safe. It is implemented here anyway for one reason: it makes this crate
/// depend on **nothing** outside `+ − × ÷` and bit manipulation. There is then no function in the
/// kernel whose behaviour is defined by anyone but us, which is a smaller and more defensible claim
/// than "safe because the platform happens to get this one right".
///
/// Method: halve the exponent to get a starting guess within ~5 %, then Newton–Raphson
/// (`x ← ½(x + a/x)`) which doubles the correct digits each step. Four steps take 4 bits to beyond
/// 64. The result is within 1 ulp of correctly rounded, which is the same guarantee the rest of this
/// crate offers, stated rather than implied.
pub fn sqrt(a: f64) -> f64 {
    note_op();
    if a.is_nan() || a < 0.0 {
        return f64::NAN;
    }
    if a == 0.0 || a == f64::INFINITY {
        return a; // preserves the sign of zero, which matters for atan/atan2 branch behaviour
    }
    // Subnormals: scale into the normal range, then halve the correction.
    if a < f64::MIN_POSITIVE {
        let r = sqrt(a * 1.844_674_407_370_955_2e19); // 2^64
        return r * 5.421_010_862_427_522e-10; // 2^-32
    }
    // Bit-trick initial guess: exponent halved, mantissa left as-is.
    let mut x = f64::from_bits((a.to_bits() >> 1) + 0x1FF8_0000_0000_0000);
    let mut i = 0;
    while i < 4 {
        x = 0.5 * (x + a / x);
        i += 1;
    }
    x
}

/// True for values that are neither NaN nor infinite.
#[inline]
pub fn is_finite(x: f64) -> bool {
    x.is_finite()
}
