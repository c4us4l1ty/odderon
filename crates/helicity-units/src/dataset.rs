//! Where a number came from, and what kind of claim it is.
//!
//! [`Tier`] and [`Class`] are the two axes every battery row carries. They are different questions:
//!
//! * `Tier` asks **how well established is the physics** — measured, derived-but-untested, or speculative
//!   (`docs/PHYSICS.md` §5, `docs/GENESIS.md` §5).
//! * `Class` asks **how the comparison is made** — bit-exact for a defining constant, a derived value whose
//!   inputs are exact, or a measurement with an uncertainty band.
//!
//! A row that cannot answer both is not a battery row, it is a wish.

use core::fmt;

/// How well established the claim is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// **T1 — measured.** The value has been measured and we match the measurement.
    Measured,
    /// **T2 — derived, untested.** Follows from T1 laws; no experiment isolates it. Allowed as a consequence,
    /// labelled.
    DerivedUntested,
    /// **T3 — speculative.** No experimental anchor. Never touches mechanics; exists only as text a player
    /// reads. Counted against a published budget (`docs/BLOCKS.md` F10).
    Speculative,
}

impl fmt::Display for Tier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Tier::Measured => "T1",
                Tier::DerivedUntested => "T2",
                Tier::Speculative => "T3",
            }
        )
    }
}

/// How a computed value is compared to the published one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// A defining constant of the SI. Compared bit-for-bit: there is no uncertainty, so any difference is a
    /// bug in the arithmetic.
    Exact,
    /// Derived from exact inputs only (for example σ from `h`, `k`, `c`). The published value is truncated to
    /// the digits NIST prints, so the gate is relative and tiny, not zero.
    ExactDerived,
    /// A measured quantity. Compared within a band derived from the propagated uncertainty of the inputs we
    /// hold, which is *our* σ and not the published `ur` — they differ, and the report prints both.
    Measured,
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Class::Exact => "exact",
                Class::ExactDerived => "derived",
                Class::Measured => "measured",
            }
        )
    }
}

/// A dataset: identity, revision, location, licence.
///
/// The revision is not decoration. A battery row that names a dataset without a revision can silently compare
/// CODATA 2018 against CODATA 2022 and pass, because the two agree to 1.5σ and a loose gate would hide it.
#[derive(Clone, Copy, Debug)]
pub struct Dataset {
    /// Stable identifier, used by battery rows and by the manifest.
    pub id: &'static str,
    /// Revision or retrieval date. Compared, never inferred.
    pub revision: &'static str,
    /// Where a human can re-fetch it.
    pub url: &'static str,
    /// Licence, as it will be recorded in `docs/DATA-LICENSING.md`. Public-domain work of the US Government.
    pub licence: &'static str,
}

/// CODATA 2022, the recommended values of the fundamental physical constants.
///
/// NIST Special Publication 961 (May 2024). Public domain as a work of the US Government. This is the single
/// revision B0 tests against; a later revision is a new `Dataset` and a new battery, never an edit in place.
pub const CODATA_2022: Dataset = Dataset {
    id: "codata-2022",
    revision: "2022",
    url: "https://physics.nist.gov/cuu/Constants/",
    licence: "public-domain (US Government work)",
};

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn every_dataset_carries_a_revision_and_a_licence() {
        // A dataset with no revision is a claim that cannot be re-checked; one with no licence cannot ship.
        for d in [CODATA_2022] {
            assert!(!d.revision.is_empty(), "{}: no revision", d.id);
            assert!(!d.licence.is_empty(), "{}: no licence", d.id);
            assert!(d.url.starts_with("https://"), "{}: no reachable source", d.id);
        }
    }

    #[test]
    fn tiers_and_classes_render_as_the_documents_name_them() {
        assert_eq!(std::format!("{}", Tier::Measured), "T1");
        assert_eq!(std::format!("{}", Tier::Speculative), "T3");
        assert_eq!(std::format!("{}", Class::ExactDerived), "derived");
    }
}
