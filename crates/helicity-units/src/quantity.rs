//! A value that knows its dimension.
//!
//! Two rules, both chosen to make the wrong thing hard to write:
//!
//! * **`+` and `-` check.** Mixing dimensions is a panic naming both exponent vectors. They are operator
//!   impls rather than `add`/`sub` methods so that the notation in the code is the notation in the paper —
//!   and because a method named `add` that is not `Add` is a trap for the next reader (clippy says so too).
//! * **`Q * f64` is a separate impl from `Q * Q`.** A dimensionless number is a different thing from a
//!   physical quantity, and the types say so.

use crate::dim::Dim;
use core::ops::{Add, Div, Mul, Neg, Sub};

/// A physical quantity: a value and its dimension.
#[derive(Clone, Copy, Debug)]
pub struct Q {
    v: f64,
    d: Dim,
}

impl Q {
    /// Construct. `const`, so unit constants are compile-time values with no initialisation cost.
    pub const fn new(v: f64, d: Dim) -> Q {
        Q { v, d }
    }

    /// The bare number. Sanctioned for reporting and for the battery, which compares against published
    /// values in published units; a caller that wants the number here has already decided what it is.
    pub const fn value(self) -> f64 {
        self.v
    }

    /// The dimension.
    pub const fn dim(self) -> Dim {
        self.d
    }

    /// Sum, with a dimension check.
    pub fn checked_add(self, other: Q) -> Q {
        self.d.require(other.d, "+");
        Q::new(self.v + other.v, self.d)
    }

    /// Difference, with a dimension check.
    pub fn checked_sub(self, other: Q) -> Q {
        self.d.require(other.d, "-");
        Q::new(self.v - other.v, self.d)
    }

    /// Product. Dimensions add; no check is needed, the result is whatever the product is.
    pub fn checked_mul(self, other: Q) -> Q {
        Q::new(self.v * other.v, self.d.mul(other.d))
    }

    /// Quotient. Dimensions subtract, by inverting one.
    pub fn checked_div(self, other: Q) -> Q {
        Q::new(self.v / other.v, self.d.mul(other.d.inv()))
    }

    /// Integer power, positive or negative. `Q.pow(0)` is dimensionless `1`.
    pub fn raised(self, n: i8) -> Q {
        Q::new(pow_f64(self.v, n), self.d.raised(n))
    }

    /// Multiply by a pure number. Same operation as `Q * f64`, named for the cases where the intent is a
    /// scale factor rather than a product.
    pub fn scale(self, k: f64) -> Q {
        Q::new(self.v * k, self.d)
    }

    /// Panic unless this value has the expected dimension — the check a function's contract needs at the
    /// boundary, where a caller built the value somewhere else.
    pub fn expect(self, d: Dim, what: &'static str) -> Q {
        if !self.d.same(d) {
            panic!(
                "{} has the wrong dimension: {:?} not {:?}",
                what, self.d.e, d.e
            );
        }
        self
    }
}

impl Add for Q {
    type Output = Q;

    fn add(self, other: Q) -> Q {
        self.checked_add(other)
    }
}

impl Sub for Q {
    type Output = Q;

    fn sub(self, other: Q) -> Q {
        self.checked_sub(other)
    }
}

impl Mul for Q {
    type Output = Q;

    fn mul(self, other: Q) -> Q {
        self.checked_mul(other)
    }
}

impl Div for Q {
    type Output = Q;

    fn div(self, other: Q) -> Q {
        self.checked_div(other)
    }
}

impl Mul<f64> for Q {
    type Output = Q;

    fn mul(self, k: f64) -> Q {
        self.scale(k)
    }
}

impl Div<f64> for Q {
    type Output = Q;

    fn div(self, k: f64) -> Q {
        self.scale(1.0 / k)
    }
}

impl Neg for Q {
    type Output = Q;

    fn neg(self) -> Q {
        Q::new(-self.v, self.d)
    }
}

/// `xⁿ` by repeated multiplication, so no host `powi` is involved.
///
/// `helicity-dmath` owns the transcendentals, but an integer power is not one: it is multiplication, and
/// multiplication is exactly specified by IEEE-754. `n` beyond ±4 does not occur in this project's formulas
/// (the widest is `T⁴`), and the loop is short accordingly.
pub fn pow_f64(x: f64, n: i8) -> f64 {
    if n == 0 {
        return 1.0;
    }
    let mut m = n;
    let mut base = x;
    if m < 0 {
        base = 1.0 / x;
        m = -m;
    }
    let mut acc = 1.0;
    let mut i = 0;
    while i < m {
        acc *= base;
        i += 1;
    }
    acc
}

/// The dimensionless `1`. Useful as the identity when a formula multiplies ratios.
pub const DIMENSIONLESS: Q = Q::new(1.0, Dim::NONE);

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::dim::{HERTZ, JOULE, METRE, SECOND, SQUARE_METRE, WATT};

    #[test]
    fn the_watt_is_a_joule_per_second() {
        let j = Q::new(1.0, JOULE);
        let s = Q::new(1.0, SECOND);
        assert!((j / s).dim().same(WATT));
        assert!(((j / s) * s).dim().same(JOULE));
    }

    #[test]
    fn integer_powers_are_exact_for_small_exponents() {
        assert_eq!(pow_f64(2.0, 4), 16.0);
        assert_eq!(pow_f64(2.0, 0), 1.0);
        assert_eq!(pow_f64(2.0, -2), 0.25);
        let sq = Q::new(2.0, METRE).raised(2);
        assert!(sq.dim().same(SQUARE_METRE));
    }

    #[test]
    fn a_scale_leaves_the_dimension_alone() {
        let hz = Q::new(440.0, HERTZ).scale(2.0);
        assert!(hz.dim().same(HERTZ));
        assert_eq!(hz.value(), 880.0);
        assert_eq!((Q::new(440.0, HERTZ) * 2.0).value(), 880.0);
    }

    #[test]
    fn operators_are_the_notation_of_the_paper() {
        let p = Q::new(2.0, WATT) * Q::new(3.0, SECOND);
        assert!(p.dim().same(JOULE));
        assert_eq!(p.value(), 6.0);
        assert_eq!((p - p).value(), 0.0);
        assert_eq!((-p).value(), -6.0);
    }

    #[test]
    #[should_panic(expected = "dimension mismatch")]
    fn adding_a_joule_to_a_metre_panics() {
        let _ = Q::new(1.0, JOULE) + Q::new(1.0, METRE);
    }

    #[test]
    #[should_panic(expected = "wrong dimension")]
    fn expect_names_the_quantity() {
        let _ = Q::new(1.0, METRE).expect(JOULE, "sigma");
    }
}
