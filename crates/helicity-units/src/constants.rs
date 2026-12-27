//! The constants: seven exact, everything else measured and attributable.
//!
//! ## The split, and why it is the whole point
//!
//! Since 20 May 2019 the SI **defines** seven constants. They are not measurements; they are the definition of
//! the metre, the second, the kilogram, the ampere, the kelvin, the mole and the candela. So a comparison
//! against them is a comparison of **bits**: any difference at all is an arithmetic bug, and there is no
//! uncertainty to hide in.
//!
//! Everything else is measured, and every measured value here must name its dataset and revision, because on
//! 2026-12-13 this repository produced two different values of α⁻¹ from two sources — 137.035 999 084(21) for
//! CODATA 2018 and 137.035 999 177(21) for CODATA 2022 — a 1.5σ disagreement that would have silently shifted
//! every derived constant in the battery. The type below makes that mistake impossible to make quietly:
//! there is no constructor without a dataset, and no constructor without a revision.

/// A measured constant: value, one-sigma uncertainty, dataset, revision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    value: f64,
    sigma: f64,
    dataset: &'static str,
    revision: &'static str,
}

impl Measured {
    /// The only constructor. A sigma of zero is rejected: a measurement with no uncertainty is a claim of
    /// infinite precision, and `Prov::measured` in `helicity-astro` rejects the same thing for the same
    /// reason.
    pub const fn new(
        value: f64,
        sigma: f64,
        dataset: &'static str,
        revision: &'static str,
    ) -> Measured {
        assert!(sigma > 0.0, "a measured constant needs sigma > 0");
        Measured {
            value,
            sigma,
            dataset,
            revision,
        }
    }

    /// The central value.
    pub const fn value(&self) -> f64 {
        self.value
    }

    /// The one-sigma uncertainty, in the constant's own unit.
    pub const fn sigma(&self) -> f64 {
        self.sigma
    }

    /// Which dataset this came from.
    pub const fn dataset(&self) -> &'static str {
        self.dataset
    }

    /// Which revision of it.
    pub const fn revision(&self) -> &'static str {
        self.revision
    }

    /// Relative uncertainty. The number a tolerance is derived from.
    pub fn relative_sigma(&self) -> f64 {
        self.sigma / self.value
    }
}

// -----------------------------------------------------------------------------------------------
// The seven defining constants of the SI (2019). Exact by definition: no sigma, because there is no
// measurement. `K_CD` is included for completeness even though no physics here needs it yet — a list
// that omits one of seven is a list somebody will later "fix" by adding a measured value.
// -----------------------------------------------------------------------------------------------

/// Caesium-133 hyperfine transition frequency. Defines the second. Exact.
pub const DELTA_NU_CS: f64 = 9_192_631_770.0;
/// Speed of light in vacuum, m/s. Defines the metre. Exact.
pub const C: f64 = 299_792_458.0;
/// Planck constant, J s. Defines the kilogram with `h`. Exact.
pub const H: f64 = 6.626_070_15e-34;
/// Elementary charge, C. Exact.
pub const ELEMENTARY_CHARGE: f64 = 1.602_176_634e-19;
/// Boltzmann constant, J/K. Defines the kelvin. Exact.
pub const K_B: f64 = 1.380_649e-23;
/// Avogadro constant, mol⁻¹. Defines the mole. Exact.
pub const N_A: f64 = 6.022_140_76e23;
/// Luminous efficacy, lm/W. Defines the candela. Exact. Assigned, not measured.
pub const K_CD: f64 = 683.0;

/// `ħ = h / 2π`, exact because `h` is. Stored to full f64 precision (verified against `h/(2π)` by the battery,
/// which is why the literal carries the digits NIST truncates at `1.054 571 817…`).
pub const H_BAR: f64 = 1.054_571_817_646_156_5e-34;

// -----------------------------------------------------------------------------------------------
// Measured. Each with dataset and revision, because these are the numbers a revision can move.
// -----------------------------------------------------------------------------------------------

/// Inverse fine-structure constant, CODATA 2022: 137.035 999 177(21).
pub const ALPHA_INV: Measured =
    Measured::new(137.035_999_177, 0.000_000_021, "codata-2022", "2022");

/// Electron mass, kg, CODATA 2022: 9.109 383 7139(28) × 10⁻³¹.
pub const M_E: Measured = Measured::new(9.109_383_713_9e-31, 2.8e-40, "codata-2022", "2022");

/// Newtonian constant of gravitation, m³ kg⁻¹ s⁻², CODATA 2022: 6.674 30(15) × 10⁻¹¹.
///
/// Included although B0 does not use it, because it is the weakest constant in the kit (2.2×10⁻⁵ relative) and
/// keeping it visible at the bottom of the ledger is the habit that stops it being quietly treated as exact.
pub const G: Measured = Measured::new(6.674_30e-11, 0.000_15e-11, "codata-2022", "2022");

/// Proton mass, kg, CODATA 2022: 1.672 621 925 95(52) × 10⁻²⁷.
pub const M_P: Measured = Measured::new(1.672_621_925_95e-27, 5.2e-37, "codata-2022", "2022");

/// Vacuum magnetic permeability, N A⁻², CODATA 2022: 1.256 637 061 27(20) × 10⁻⁶.
///
/// Measured since 2019, not exact: `μ₀ = 4παħ/e²c` and the fine-structure constant is measured. The hyperfine
/// row in B2 is the one place in this project where that matters at the 10⁻¹⁰ level.
pub const MU_0: Measured = Measured::new(1.256_637_061_27e-6, 2.0e-16, "codata-2022", "2022");

/// Bohr magneton, J T⁻¹, CODATA 2022: 9.274 010 0657(29) × 10⁻²⁴.
pub const MU_B: Measured = Measured::new(9.274_010_065_7e-24, 2.9e-33, "codata-2022", "2022");

/// Nuclear magneton, J T⁻¹, CODATA 2022: 5.050 783 7393(16) × 10⁻²⁷.
pub const MU_N: Measured = Measured::new(5.050_783_739_3e-27, 1.6e-36, "codata-2022", "2022");

/// Electron magnetic moment magnitude, J T⁻¹, CODATA 2022: 9.284 764 6917(29) × 10⁻²⁴.
///
/// The magnitude: the moment itself is negative, and the sign convention belongs in the formula that uses it.
pub const MU_E: Measured = Measured::new(9.284_764_691_7e-24, 2.9e-33, "codata-2022", "2022");

/// Proton magnetic moment, J T⁻¹, CODATA 2022: 1.410 606 795 45(60) × 10⁻²⁶.
pub const MU_P: Measured = Measured::new(1.410_606_795_45e-26, 6.0e-36, "codata-2022", "2022");

/// Atomic mass constant, kg, CODATA 2022: 1.660 539 068 92(52) × 10⁻²⁷.
pub const ATOMIC_MASS_UNIT: Measured =
    Measured::new(1.660_539_068_92e-27, 5.2e-37, "codata-2022", "2022");

// -----------------------------------------------------------------------------------------------
// Derived-exact and conventional constants. Derived-exact means the value follows from the seven
// defining constants with no measurement left in it (the Stefan–Boltzmann constant since 2019);
// conventional means a standards body assigned the number (the AU, standard gravity, the IAU nominal
// solar values). Neither kind carries a sigma, and for opposite reasons: there is nothing to measure
// in the first case, and nothing to re-measure in the second.
// -----------------------------------------------------------------------------------------------

/// Stefan–Boltzmann constant, W m⁻² K⁻⁴. Since the 2019 SI redefinition `k`, `h` and `c` are exact,
/// so σ = 2π⁵k⁴/(15c²h³) is exact too: the stored digits are that expression rounded to f64, and the
/// test below recomputes it rather than trusting them.
pub const STEFAN_BOLTZMANN: f64 = 5.670_374_419_184_43e-8;

/// The astronomical unit, m. Exact by the IAU 2012 definition (Resolution B2): 149 597 870 700 m.
pub const AU_M: f64 = 149_597_870_700.0;

/// Standard gravity, m s⁻². A conventional value (3rd CGPM, 1901), not the gravity of any place:
/// local `g` differs by latitude and altitude, which is a reading the atmosphere module computes.
pub const STANDARD_GRAVITY: f64 = 9.806_65;

/// IAU 2015 nominal solar luminosity, W (Resolution B3), recorded here once so that no module carries
/// its own copy of the Sun. Nominal means defined by IAU convention, not measured by TIM.
pub const L_SUN_NOMINAL_W: f64 = 3.828e26;

/// IAU 2015 nominal solar effective temperature, K (Resolution B3).
pub const T_EFF_SUN_NOMINAL_K: f64 = 5772.0;

/// IAU 2015 nominal solar radius, m (Resolution B3).
pub const R_SUN_NOMINAL_M: f64 = 6.957e8;

/// Pressure of one standard atmosphere, Pa. Exact by definition since 1954 (101 325 Pa).
pub const STANDARD_ATMOSPHERE_PA: f64 = 101_325.0;

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn the_defining_constants_are_bit_exact() {
        // There is no sigma to be within. These are the definitions of the units, so the comparison is of
        // representations, not of measurements — and it is why B0's "exact" class can fail on one ulp.
        assert_eq!(C.to_bits(), 299_792_458.0f64.to_bits());
        assert_eq!(H.to_bits(), 6.626_070_15e-34f64.to_bits());
        let e = ELEMENTARY_CHARGE.to_bits();
        assert_eq!(e, 1.602_176_634e-19f64.to_bits());
        assert_eq!(K_B.to_bits(), 1.380_649e-23f64.to_bits());
        assert_eq!(N_A.to_bits(), 6.022_140_76e23f64.to_bits());
        let cs = DELTA_NU_CS.to_bits();
        assert_eq!(cs, 9_192_631_770.0f64.to_bits());
        assert_eq!(K_CD.to_bits(), 683.0f64.to_bits());
    }

    #[test]
    fn a_measured_constant_names_its_provenance() {
        assert_eq!(ALPHA_INV.dataset(), "codata-2022");
        assert_eq!(ALPHA_INV.revision(), "2022");
        assert_eq!(ALPHA_INV.sigma(), 2.1e-8);
        // The 2022 value, not the 2018 one. This assertion exists because the difference is real.
        assert!(ALPHA_INV.value() > 137.035_999_1);
    }

    #[test]
    fn stefan_boltzmann_is_derived_from_the_defining_constants() {
        // σ = 2π⁵k⁴ / (15c²h³), every factor exact since 2019. Recomputing it here (integer powers
        // by multiplication, so no host transcendental enters even the test) is what licenses the
        // literal above: a typed-from-memory σ would pass a value comparison and fail this one.
        let pi = core::f64::consts::PI;
        let pi5 = pi * pi * pi * pi * pi;
        let k4 = K_B * K_B * K_B * K_B;
        let h3 = H * H * H;
        let sigma = 2.0 * pi5 * k4 / (15.0 * C * C * h3);
        let rel = (sigma - STEFAN_BOLTZMANN) / STEFAN_BOLTZMANN;
        assert!(
            rel > -1.0e-12 && rel < 1.0e-12,
            "sigma recomputation {sigma} rel {rel}"
        );
        assert_eq!(AU_M.to_bits(), 149_597_870_700.0f64.to_bits());
        assert_eq!(STANDARD_GRAVITY.to_bits(), 9.806_65f64.to_bits());
        assert_eq!(STANDARD_ATMOSPHERE_PA.to_bits(), 101_325.0f64.to_bits());
    }

    #[test]
    fn gravity_is_the_weakest_number_in_the_kit() {
        // 2.2e-5 relative. If this ever reads "exact", someone has improved an experiment or made a mistake.
        assert!(G.relative_sigma() > 2.0e-5);
        assert!(K_B.to_bits() != 0);
    }

    #[test]
    #[should_panic(expected = "needs sigma > 0")]
    fn a_measurement_without_an_uncertainty_is_refused() {
        let _ = Measured::new(1.0, 0.0, "invented", "0");
    }
}
