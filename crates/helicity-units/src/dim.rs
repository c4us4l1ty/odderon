//! The seven SI base dimensions, as exponents.
//!
//! Order is the one the SI brochure uses when it writes a derived unit out: mass, length, time, electric
//! current, amount of substance, thermodynamic temperature, luminous intensity.

use core::fmt;

/// Number of base dimensions. Fixed, because the SI is.
pub const NDIM: usize = 7;

/// Exponent index for mass (kg).
pub const MASS: usize = 0;
/// Exponent index for length (m).
pub const LENGTH: usize = 1;
/// Exponent index for time (s).
pub const TIME: usize = 2;
/// Exponent index for electric current (A).
pub const CURRENT: usize = 3;
/// Exponent index for amount of substance (mol).
pub const AMOUNT: usize = 4;
/// Exponent index for thermodynamic temperature (K).
pub const TEMPERATURE: usize = 5;
/// Exponent index for luminous intensity (cd).
pub const LUMINOUS: usize = 6;

/// A dimension, as seven integer exponents.
///
/// `i8` because the largest exponent any formula in this project reaches is 4 (the `T⁴` of Stefan–Boltzmann)
/// and the smallest is −4 (the `m⁻⁴` of a view factor). An `i8` also means the whole value is seven bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dim {
    /// Exponents, indexed by the constants above.
    pub e: [i8; NDIM],
}

impl Dim {
    /// The dimensionless dimension, `1`.
    pub const NONE: Dim = Dim { e: [0; NDIM] };

    /// Build a dimension from exponents in SI order.
    pub const fn new(e: [i8; NDIM]) -> Dim {
        Dim { e }
    }

    /// Product of two dimensions: exponents add.
    ///
    /// Exponents are small (see the type comment), so the `i8` additions here cannot overflow for any
    /// expression this project writes. If one ever did, the panic would name the operation.
    pub const fn mul(self, other: Dim) -> Dim {
        let mut e = [0i8; NDIM];
        let mut i = 0;
        while i < NDIM {
            e[i] = self.e[i] + other.e[i];
            i += 1;
        }
        Dim { e }
    }

    /// Reciprocal: exponents negate.
    pub const fn inv(self) -> Dim {
        let mut e = [0i8; NDIM];
        let mut i = 0;
        while i < NDIM {
            e[i] = -self.e[i];
            i += 1;
        }
        Dim { e }
    }

    /// Integer power: exponents scale. Negative powers invert, which is why this is not a `mul` loop.
    pub const fn raised(self, n: i8) -> Dim {
        let mut e = [0i8; NDIM];
        let mut i = 0;
        while i < NDIM {
            e[i] = self.e[i] * n;
            i += 1;
        }
        Dim { e }
    }

    /// Are these the same dimension?
    pub fn same(self, other: Dim) -> bool {
        self.e == other.e
    }

    /// Panic unless the two dimensions agree, naming the operation.
    ///
    /// A dimensional error is not a numerical error to be tolerated: it is a category error, and the earliest
    /// place it can be caught is here. `op` is the operand symbol so the message reads like the formula did.
    pub fn require(self, other: Dim, op: &'static str) {
        if !self.same(other) {
            panic!(
                "dimension mismatch on `{}`: {:?} vs {:?}",
                op, self.e, other.e
            );
        }
    }
}

impl fmt::Display for Dim {
    /// Renders as `kg^1 m^2 s^-2` and so on, for the report.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const SYMBOL: [&str; NDIM] = ["kg", "m", "s", "A", "mol", "K", "cd"];
        let mut written = false;
        let mut i = 0;
        while i < NDIM {
            let e = self.e[i];
            if e != 0 {
                if written {
                    write!(f, " ")?;
                }
                if e == 1 {
                    write!(f, "{}", SYMBOL[i])?;
                } else {
                    write!(f, "{}^{}", SYMBOL[i], e)?;
                }
                written = true;
            }
            i += 1;
        }
        if !written {
            write!(f, "1")?;
        }
        Ok(())
    }
}

// -----------------------------------------------------------------------------------------------
// The dimensions the physics actually names. Each is a const, so a formula is written in units rather
// than in exponents: `WATT`, not `Dim::new([1, 2, -3, 0, 0, 0, 0])`.
// -----------------------------------------------------------------------------------------------

/// `kg m² s⁻²` — energy, work, heat.
pub const JOULE: Dim = Dim::new([1, 2, -2, 0, 0, 0, 0]);
/// `kg m² s⁻³` — power, luminosity.
pub const WATT: Dim = Dim::new([1, 2, -3, 0, 0, 0, 0]);
/// `m⁻²` — irradiance per watt.
pub const PER_SQUARE_METRE: Dim = Dim::new([0, -2, 0, 0, 0, 0, 0]);
/// `K⁻⁴`.
pub const PER_KELVIN4: Dim = Dim::new([0, 0, 0, 0, 0, -4, 0]);
/// `W m⁻² K⁻⁴` — the Stefan–Boltzmann constant.
pub const W_PER_M2_K4: Dim = Dim::new([1, 0, -3, 0, 0, -4, 0]);
/// `J s` — action. The Planck constant.
pub const JOULE_SECOND: Dim = Dim::new([1, 2, -1, 0, 0, 0, 0]);
/// `m s⁻¹` — speed.
pub const METRE_PER_SECOND: Dim = Dim::new([0, 1, -1, 0, 0, 0, 0]);
/// `J K⁻¹`.
pub const JOULE_PER_KELVIN: Dim = Dim::new([1, 2, -2, 0, 0, -1, 0]);
/// `C mol⁻¹`.
pub const COULOMB_PER_MOLE: Dim = Dim::new([0, 0, 1, 1, -1, 0, 0]);
/// `J mol⁻¹ K⁻¹`.
pub const JOULE_PER_MOLE_KELVIN: Dim = Dim::new([1, 2, -2, 0, -1, -1, 0]);
/// `J mol⁻¹`.
pub const JOULE_PER_MOLE: Dim = Dim::new([1, 2, -2, 0, -1, 0, 0]);
/// `m` — length.
pub const METRE: Dim = Dim::new([0, 1, 0, 0, 0, 0, 0]);
/// `m²`.
pub const SQUARE_METRE: Dim = Dim::new([0, 2, 0, 0, 0, 0, 0]);
/// `m K` — the second radiation constant, and the Wien constant.
pub const METRE_KELVIN: Dim = Dim::new([0, 1, 0, 0, 0, 1, 0]);
/// `W m²` — the first radiation constant.
pub const WATT_SQUARE_METRE: Dim = Dim::new([1, 4, -3, 0, 0, 0, 0]);
/// `mol⁻¹` — Avogadro.
pub const PER_MOLE: Dim = Dim::new([0, 0, 0, 0, -1, 0, 0]);
/// `K` — thermodynamic temperature.
pub const KELVIN: Dim = Dim::new([0, 0, 0, 0, 0, 1, 0]);
/// `s` — time.
pub const SECOND: Dim = Dim::new([0, 0, 1, 0, 0, 0, 0]);
/// `C` — electric charge.
pub const COULOMB: Dim = Dim::new([0, 0, 1, 1, 0, 0, 0]);
/// `mol`.
pub const MOLE: Dim = Dim::new([0, 0, 0, 0, 1, 0, 0]);
/// `m⁻¹`.
pub const PER_METRE: Dim = Dim::new([0, -1, 0, 0, 0, 0, 0]);
/// `Hz` — frequency, `s⁻¹`.
pub const HERTZ: Dim = Dim::new([0, 0, -1, 0, 0, 0, 0]);

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn exponents_add_and_negate() {
        // J = W / Hz, and W / Hz * Hz = W: the two assertions are one identity read twice.
        assert!(WATT.mul(HERTZ.inv()).same(JOULE));
        assert!(JOULE.mul(HERTZ).same(WATT));
        assert_eq!(METRE.inv().e[LENGTH], -1);
        assert_eq!(METRE.raised(3).e[LENGTH], 3);
    }

    #[test]
    fn stefan_boltzmann_dimension_is_derived_not_assumed() {
        // sigma = pi^2 k^4 / (60 hbar^3 c^2). Its dimension must come out as W m^-2 K^-4.
        let k4 = Dim::new([0, 0, 0, 0, 0, 1, 0]).raised(4);
        let hbar3 = JOULE_SECOND.raised(3);
        let c2 = METRE_PER_SECOND.raised(2);
        let sigma = k4.mul(hbar3.inv()).mul(c2.inv());
        assert!(sigma.same(W_PER_M2_K4), "got {}", sigma);
    }

    #[test]
    fn display_names_the_base_units() {
        let mut s = std::string::String::new();
        use core::fmt::Write;
        write!(&mut s, "{}", JOULE).unwrap();
        assert_eq!(s, "kg^1 m^2 s^-2");
    }

    #[test]
    #[should_panic(expected = "dimension mismatch")]
    fn adding_a_temperature_to_a_length_panics() {
        // A test that a gate can fail, in the same spirit as check-classes-selftest.
        JOULE.require(METRE, "+");
    }
}
