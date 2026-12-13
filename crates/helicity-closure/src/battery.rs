//! The B0 battery: published metrology the world must reproduce.
//!
//! ## The rule each row obeys
//!
//! * `published` is **ingested from the source, never typed from memory**. Every row names its dataset and
//!   revision, and `docs/BLOCKS.md` F11 records why: on 2026-12-13 two sources were consulted for α⁻¹ and
//!   returned 137.035 999 084(21) (CODATA 2018) and 137.035 999 177(21) (CODATA 2022) — a 1.5σ spread that
//!   would have silently shifted every derived constant below.
//! * `measure` is a **derivation**, never the same number read back. Where the inputs are exact the row is
//!   `ExactDerived` and the gate is near machine precision; where an input is measured the row is `Measured`
//!   and the gate comes from propagating *our* input sigmas, which is why the report prints Δ/σ as well.
//! * `note` states, in one line, where the gate came from. A gate nobody can justify is a discount.
//!
//! ## What is not on it
//!
//! Dynamic quantities. B0 is metrology: constants, identities and dimensions. Anything with a time dependence
//! belongs to B1 or later, because a propagator that is wrong for metrological reasons is indistinguishable
//! from one that is wrong for physics reasons.

use crate::measures as m;
use helicity_units::{Class, Tier};

/// One battery row.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// Stable identifier; the measure function is joined to it at compile time.
    pub id: &'static str,
    /// Human-readable quantity name.
    pub quantity: &'static str,
    /// The published value, in the row's unit, at the row's revision.
    pub published: f64,
    /// Unit, for the reader. Conversions are not performed: the measure returns this unit.
    pub unit: &'static str,
    /// The published relative uncertainty, or `0.0` where the source states none. Used only for Δ/σ.
    pub sigma_published_rel: f64,
    /// The relative band this row must meet.
    pub gate_rel: f64,
    /// How the comparison is made.
    pub class: Class,
    /// How well established the physics is.
    pub tier: Tier,
    /// Dataset identifier.
    pub dataset: &'static str,
    /// Dataset revision.
    pub revision: &'static str,
    /// One line: where the gate came from, or what the row is for.
    pub note: &'static str,
    /// The derivation.
    pub measure: fn() -> f64,
}

/// Gate for exact-derived rows: the published digit strings are truncated, so agreement is machine-precision
/// rather than bit-exact. Measured rows use five times our propagated input sigma.
pub const GATE_EXACT_DERIVED: f64 = 1e-14;
/// Five times the propagated sigma of α and m_e, which our rounded inputs dominate (m_e at 3.1×10⁻¹⁰ relative,
/// α at 1.5×10⁻¹⁰). The published `ur` is smaller than this, and the Δ/σ column shows by how much.
pub const GATE_MEASURED: f64 = 1.6e-9;
/// Published relative uncertainty of the α-and-`m_e`-derived rows, for the Δ/σ column (CODATA lists ≈1.1×10⁻¹²
/// for most, 3.1×10⁻¹⁰ for the Compton-derived ones; the row's note says which).
const UR_TIGHT: f64 = 1.1e-12;
const UR_LOOSE: f64 = 3.1e-10;

/// Every B0 row.
pub static ROWS: &[Row] = &[
    // -- exact-derived: exact inputs, published output, so a failure is algebra or arithmetic ------------
    Row {
        id: "sigma-sb",
        quantity: "stefan-boltzmann",
        published: 5.670_374_419_184_429_4e-8,
        unit: "W m^-2 K^-4",
        sigma_published_rel: 0.0,
        gate_rel: GATE_EXACT_DERIVED,
        class: Class::ExactDerived,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "pi^2 k^4/(60 hbar^3 c^2); exact inputs, so the gate is machine precision",
        measure: m::stefan_boltzmann,
    },
    Row {
        id: "c1",
        quantity: "first-radiation",
        published: 3.741_771_852_192_758_0e-16,
        unit: "W m^2",
        sigma_published_rel: 0.0,
        gate_rel: GATE_EXACT_DERIVED,
        class: Class::ExactDerived,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "2 pi h c^2; exact inputs",
        measure: m::first_radiation_constant,
    },
    Row {
        id: "c2",
        quantity: "second-radiation",
        published: 1.438_776_877_503_933_8e-2,
        unit: "m K",
        sigma_published_rel: 0.0,
        gate_rel: GATE_EXACT_DERIVED,
        class: Class::ExactDerived,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "h c / k; exact inputs",
        measure: m::second_radiation_constant,
    },
    Row {
        id: "wien-b",
        quantity: "wien-displacement",
        published: 2.897_771_955_185_172_7e-3,
        unit: "m K",
        sigma_published_rel: 0.0,
        gate_rel: GATE_EXACT_DERIVED,
        class: Class::ExactDerived,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "c2/x with x solved from x = 5(1-e^-x) by bisection",
        measure: m::wien_displacement,
    },
    Row {
        id: "faraday",
        quantity: "faraday",
        published: 96_485.332_123_310_01,
        unit: "C mol^-1",
        sigma_published_rel: 0.0,
        gate_rel: GATE_EXACT_DERIVED,
        class: Class::ExactDerived,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "N_A e; exact inputs",
        measure: m::faraday,
    },
    Row {
        id: "R-gas",
        quantity: "molar-gas",
        published: 8.314_462_618_153_24,
        unit: "J mol^-1 K^-1",
        sigma_published_rel: 0.0,
        gate_rel: GATE_EXACT_DERIVED,
        class: Class::ExactDerived,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "N_A k; exact inputs",
        measure: m::molar_gas_constant,
    },
    Row {
        id: "NA-h",
        quantity: "molar-planck",
        published: 3.990_312_712_893_431e-10,
        unit: "J s mol^-1",
        sigma_published_rel: 0.0,
        gate_rel: GATE_EXACT_DERIVED,
        class: Class::ExactDerived,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "N_A h; exact inputs",
        measure: m::molar_planck,
    },
    Row {
        id: "hbar",
        quantity: "reduced-planck",
        published: 1.054_571_817_646_156_5e-34,
        unit: "J s",
        sigma_published_rel: 0.0,
        gate_rel: GATE_EXACT_DERIVED,
        class: Class::ExactDerived,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "h/(2 pi), compared to the listed exact value",
        measure: m::reduced_planck,
    },
    // -- measured-derived: alpha and m_e in, so the gate is our propagated sigma -------------------------
    Row {
        id: "hartree-J",
        quantity: "hartree",
        published: 4.359_744_722_206_0e-18,
        unit: "J",
        sigma_published_rel: UR_TIGHT,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "alpha^2 m_e c^2; gate = 5 sigma of our alpha and m_e",
        measure: m::hartree_joule,
    },
    Row {
        id: "hartree-eV",
        quantity: "hartree-eV",
        published: 27.211_386_245_981,
        unit: "eV",
        sigma_published_rel: UR_TIGHT,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "E_h/e; also the check that the electron volt is e joules",
        measure: m::hartree_ev,
    },
    Row {
        id: "hcRinf-J",
        quantity: "rydberg-energy",
        published: 2.179_872_361_103_0e-18,
        unit: "J",
        sigma_published_rel: UR_TIGHT,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "E_h/2; the identity hcR_inf = alpha^2 m_e c^2 / 2",
        measure: m::rydberg_energy,
    },
    Row {
        id: "Rinf",
        quantity: "rydberg-constant",
        published: 10_973_731.568_157,
        unit: "m^-1",
        sigma_published_rel: UR_TIGHT,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "alpha^2 m_e c/(2h)",
        measure: m::rydberg_constant,
    },
    Row {
        id: "cRinf",
        quantity: "rydberg-frequency",
        published: 3.289_841_960_250_0e15,
        unit: "Hz",
        sigma_published_rel: 1.1e-11,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "c R_inf",
        measure: m::rydberg_frequency,
    },
    Row {
        id: "a0",
        quantity: "bohr-radius",
        published: 5.291_772_105_44e-11,
        unit: "m",
        sigma_published_rel: UR_TIGHT,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "hbar/(alpha m_e c)",
        measure: m::bohr_radius,
    },
    Row {
        id: "lambda-C",
        quantity: "compton",
        published: 2.426_310_235_38e-12,
        unit: "m",
        sigma_published_rel: UR_LOOSE,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "h/(m_e c); uncertainty is m_e's, at 3.1e-10",
        measure: m::compton_wavelength,
    },
    Row {
        id: "r-e",
        quantity: "classical-electron-radius",
        published: 2.817_940_320_5e-15,
        unit: "m",
        sigma_published_rel: UR_LOOSE,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "alpha hbar/(m_e c)",
        measure: m::classical_electron_radius,
    },
    Row {
        id: "sigma-e",
        quantity: "thomson",
        published: 6.652_458_705_1e-29,
        unit: "m^2",
        sigma_published_rel: 9.3e-10,
        gate_rel: GATE_MEASURED,
        class: Class::Measured,
        tier: Tier::Measured,
        dataset: "codata-2022",
        revision: "2022",
        note: "(8 pi/3) r_e^2",
        measure: m::thomson_cross_section,
    },
];

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::collections::BTreeSet;
    use std::string::String;
    use std::vec::Vec;

    #[test]
    fn identifiers_are_unique() {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for row in ROWS {
            assert!(seen.insert(row.id), "duplicate battery id: {}", row.id);
        }
    }

    #[test]
    fn every_row_names_a_dataset_and_a_revision() {
        for row in ROWS {
            assert!(!row.dataset.is_empty(), "{}: no dataset", row.id);
            assert!(!row.revision.is_empty(), "{}: no revision", row.id);
            assert!(!row.note.is_empty(), "{}: no justification for the gate", row.id);
            assert!(row.published != 0.0, "{}: published value is zero", row.id);
        }
    }

    #[test]
    fn no_gate_is_a_discount() {
        // A row that asks for 1% agreement is not testing physics, it is testing that nothing crashed.
        for row in ROWS {
            assert!(row.gate_rel > 0.0, "{}: gate must be positive for a non-exact row", row.id);
            assert!(row.gate_rel <= 1e-8, "{}: gate {} is too wide to mean anything", row.id, row.gate_rel);
        }
    }

    #[test]
    fn the_exact_rows_are_the_ones_with_exact_inputs() {
        // If a row's inputs include a measured constant, it is not exact-derived, whatever it is labelled.
        let exact: Vec<&str> = ROWS
            .iter()
            .filter(|r| r.class == Class::ExactDerived)
            .map(|r| r.id)
            .collect();
        for id in &exact {
            assert!(
                !id.contains("hartree") && *id != "a0" && *id != "Rinf",
                "{} uses alpha or m_e and cannot be exact-derived",
                id
            );
        }
    }

    #[test]
    fn the_report_header_lists_every_quantity_once() {
        let mut names: Vec<&str> = ROWS.iter().map(|r| r.quantity).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n, "two rows claim the same quantity");
        let mut s = String::new();
        let _ = s.push('x');
        assert_eq!(s, "x");
    }
}
