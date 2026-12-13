//! A value that knows its dimension.
//!
//! Two rules, both chosen to make the wrong thing hard to write:
//!
//! * **`add` and `sub` check.** Mixing dimensions is a panic naming both exponent vectors.
//! * **`scale` is the only way to multiply by a bare `f64`.** A dimensionless number is a different thing
//!   from a physical quantity, and the types say so.

use crate::dim::Dim;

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
    pub fn add(self, other: Q) -> Q {
        self.d.require(other.d, "+");
        Q::new(self.v + other.v, self.d)
    }

    /// Difference, with a dimension check.
    pub fn sub(self, other: Q) -> Q {
        self.d.require(other.d, "-");
        Q::new(self.v - other.v, self.d)
    }

    /// Product. Dimensions add.
    pub fn mul(self, other: Q) -> Q {
        Q::new(self.v * other.v, self.d.mul(other.d))
    }

    /// Quotient. Dimensions subtract, by inverting one.
    pub fn div(self, other: Q) -> Q {
        Q::new(self.v / other.v, self.d.mul(other.d.inv()))
    }

    /// Integer power, positive or negative. `Q.raised(0)` is dimensionless `1`.
    pub fn raised(self, n: i8) -> Q {
        Q::new(pow_f64(self.v, n), self.d.raised(n))
    }

    /// Multiply by a pure number.
    pub fn scale(self, k: f64) -> Q {
        Q::new(self.v * k, self.d)
    }

    /// Negate.
    pub fn neg(self) -> Q {
        Q::new(-self.v, self.d)
    }

    /// Panic unless this value has the expected dimension — the check a function's contract needs at the
    /// boundary, where a caller built the value somewhere else.
    pub fn expect(self, d: Dim, what: &'static str) -> Q {
        if !self.d.same(d) {
            panic!("{} has the wrong dimension: {:?} not {:?}", what, self.d.e, d.e);
        }
        self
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
    use crate::dim::{HERTZ, JOULE, METRE, WATT};

    #[test]
    fn the_watt_is_a_joule_per_second() {
        let j = Q::new(1.0, JOULE);
        let s = Q::new(1.0, crate::dim::Dim::new([0, 0, 1, 0, 0, 0, 0]));
        assert!(j.div(s).dim().same(WATT));
        assert!(j.div(s).mul(s).dim().same(JOULE));
    }

    #[test]
    fn integer_powers_are_exact_for_small_exponents() {
        assert_eq!(pow_f64(2.0, 4), 16.0);
        assert_eq!(pow_f64(2.0, 0), 1.0);
        assert_eq!(pow_f64(2.0, -2), 0.25);
        assert!(Q::new(2.0, METRE).raised(2).dim().same(crate::dim::SQUARE_METRE));
    }

    #[test]
    fn a_scale_leaves_the_dimension_alone() {
        let hz = Q::new(440.0, HERTZ).scale(2.0);
        assert!(hz.dim().same(HERTZ));
        assert_eq!(hz.value(), 880.0);
    }

    #[test]
    #[should_panic(expected = "dimension mismatch")]
    fn adding_a_joule_to_a_metre_panics() {
        Q::new(1.0, JOULE).add(Q::new(1.0, METRE));
    }
}
