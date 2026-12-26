//! The nuclide masses: a table, not a constant.
//!
//! [`crate::constants`] holds a dozen numbers that CODATA fixes to parts in 10¹⁰ and revises every four years.
//! This module holds one number per **nuclide**, keyed by `(Z, A)`, from a different evaluation with a different
//! revision — and the distinction is not bookkeeping. A constant is a property of nature that everybody shares;
//! a mass table is an *evaluated compilation* of measurements that disagree, and its values move between
//! AME2016, AME2012 and AME2020 in the last digits. Mixing the two in one file would make it impossible to say
//! which revision a physical number inherited.
//!
//! ## What the number is
//!
//! The **atomic** mass of the neutral atom, in unified atomic mass units: the nucleus, its electrons, and the
//! binding energy of both subtracted. That sign is why `¹H` is *below* `m_p + m_e` by exactly one Rydberg —
//! 1.4608×10⁻⁸ u — and the test below uses that as a closed-form check rather than as a remark: the two sides
//! come from different tables, and they agree to `1e−10 u`.
//!
//! Atomic rather than nuclear is the choice a chemistry calculation needs, because a bond's energies are on the
//! scale of the electrons that are already counted. It is also the harder number to get wrong quietly: a
//! nuclear mass would be 0.03 % low for hydrogen, which is a frequency three parts in ten thousand wrong.
//!
//! ## Where the values come from
//!
//! AME2020, the Atomic Mass Evaluation of Wang, Huang, Kondev, Audi and Naimi — the rounded table it prints, as
//! transcribed by `python-periodictable` 2.0.1 in `periodictable/mass.py` at commit
//! `38db4f9c4c200748e92cc475be7ed300b379881f`, lines 730, 731 and 810–812:
//!
//! | nuclide | field, verbatim | line | sigma, u |
//! |---|---|---|---|
//! | ¹H | `1.0078250319000(100)` | 730 | 1.0e−11 |
//! | ²H | `2.0141017778400(200)` | 731 | 2.0e−11 |
//! | ¹⁶O | `15.994914619300(300)` | 810 | 3.0e−10 |
//! | ¹⁷O | `16.999131756000(700)` | 811 | 7.0e−10 |
//! | ¹⁸O | `17.999159612100(700)` | 812 | 7.0e−10 |
//!
//! The parenthesised uncertainty is the published one, read the way the notation means it: `(300)` on a value
//! with twelve decimals is `3.00×10⁻¹⁰`, and `(200)` on one with thirteen is `2.00×10⁻¹¹`. A table that dropped
//! the parentheses would be a table of numbers with no scale attached. These five are the rows [`atomic_mass`]
//! holds: water's two hydrogens and its oxygen, so that a normal-mode analysis can be done on `H₂¹⁶O`, `D₂¹⁶O`
//! and `H₂¹⁸O` with the isotope shift measured rather than assumed.
//!
//! The reactions of hydrogen burning (`helicity_laws::fusion`) need
//! twelve more, constants rather than rows, from the same file and commit (the digest below, verified again on
//! 2026-12-22):
//!
//! | nuclide | field, verbatim | line | sigma, u |
//! |---|---|---|---|
//! | ³He | `3.0160293219700(600)` | 736 | 6.0e−11 |
//! | ⁴He | `4.002603254130(160)` | 737 | 1.6e−10 |
//! | ⁷Li | `7.01600343400(400)` | 747 | 4.0e−9 |
//! | ⁷Be | `7.0169287100(800)` | 755 | 8.0e−8 |
//! | ⁸B | `8.02460730(110)` | 764 | 1.1e−6 |
//! | ¹²C | `12.0(0)` | 780 | exact |
//! | ¹³C | `13.003354835340(250)` | 781 | 2.5e−10 |
//! | ¹³N | `13.005738610(290)` | 794 | 2.9e−7 |
//! | ¹⁴N | `14.003074004250(240)` | 795 | 2.4e−10 |
//! | ¹⁵N | `15.000108898300(600)` | 796 | 6.0e−10 |
//! | ¹⁵O | `15.003065600(500)` | 809 | 5.0e−7 |
//! | ¹⁷F | `17.002095240(270)` | 824 | 2.7e−7 |
//!
//! The transcription is public domain. The fetch is on record as a URL, a date and a SHA-256 —
//! `api.github.com/repos/python-periodictable/periodictable/contents/periodictable/mass.py?ref=38db4f9c`,
//! **2026-12-15 UTC**, `b99817ef6b26aa5610445137c6d898350f6efaf60562d8786997923e52cbda73` — and the bytes were
//! checked against the hash in this working tree on 2026-12-17 before any of the five numbers was typed: the file
//! is 135 216 bytes, the digest matches, and the five fields appear at the lines claimed. The file itself is not
//! committed — five numbers do not need a 135 kB parser beside them — so what a reader can check here is the
//! arithmetic: the tests below hold these digits against CODATA's `M_P` and `M_E` and against the pairing
//! systematics of the oxygen chain, and the compositions average back to the standard atomic weights printed in
//! the file's own last column. A tree that needed the evaluated table at its own precision would ingest the table
//! itself, with its own licence and its own revision, exactly as `helicity-laws::nuclear` ingests ENDF.
//!
//! ## The neutron, and why it comes from a comment
//!
//! A Q-value needs the neutron, and `mass.py` has no neutron row: element 0 is not a table there. The neutron is
//! two lines in `periodictable/constants.py` of the same commit —
//! `api.github.com/repos/python-periodictable/periodictable/contents/periodictable/constants.py?ref=38db4f9c`,
//! fetched **2026-12-17 UTC**, 1 409 bytes, SHA-256
//! `8bea7df13ed88a45a7bba5322644b5382de72a7c74a1ced3898bf5e3abe87a1b` — and there the live value is CODATA
//! 2022's `neutron_mass = 1.00866491606 #(40) u`, with AME2020's own **commented out** beside it:
//! `#neutron_mass = 1.00866491590 #(47) u [AME 2020]`.
//!
//! [`N1`] is that commented-out AME2020 value rather than the live CODATA one, and the reason is a seam, not a
//! taste for comments: `helicity-laws::nuclear::NuclideSource` attaches **one** provenance per source and refuses
//! to difference across two, so a neutron labelled `codata-2022` beside five nuclides labelled `ame2020` could
//! not enter a Q-value at all. The two values differ by 1.6×10⁻¹⁰ u — 0.15 keV of Q, four orders below the
//! deuteron's binding — and the line they sit on has carried CODATA 2006, CODATA 2018, AME2020 and CODATA 2022
//! within its last two digits, which is what a mass measured this well looks like.

use crate::constants::{Measured, ALPHA_INV, ATOMIC_MASS_UNIT, M_E, M_P};

/// **¹H**, the atomic mass of protium, u. AME2020 through `periodictable` 2.0.1.
pub const H1: Measured = Measured::new(1.007_825_031_9, 1.0e-11, "ame2020", "2020");

/// **²H**, the atomic mass of deuterium, u. AME2020 through `periodictable` 2.0.1.
pub const H2: Measured = Measured::new(2.014_101_777_84, 2.0e-11, "ame2020", "2020");

/// **¹⁶O**, the atomic mass of the common oxygen, u. AME2020 through `periodictable` 2.0.1.
pub const O16: Measured = Measured::new(15.994_914_619_3, 3.0e-10, "ame2020", "2020");

/// **¹⁷O**, u. AME2020 through `periodictable` 2.0.1.
pub const O17: Measured = Measured::new(16.999_131_756, 7.0e-10, "ame2020", "2020");

/// **¹⁸O**, u. AME2020 through `periodictable` 2.0.1.
pub const O18: Measured = Measured::new(17.999_159_612_1, 7.0e-10, "ame2020", "2020");

/// **n**, the mass of the free neutron, u. AME2020 through `periodictable` 2.0.1's `constants.py` — the
/// commented-out AME2020 line, not the live CODATA 2022 one; the module doc says why, and what it costs.
///
/// This is a *nuclear* mass in the sense that matters here: a free neutron has no electrons, so its mass is
/// measured rather than assembled, and the difference `N1 − H1` is the energy a neutron releases on decaying
/// into an atom of protium.
pub const N1: Measured = Measured::new(1.008_664_915_9, 4.7e-11, "ame2020", "2020");

// The hydrogen-burning nuclides of the pp chain and the CNO cycle, from the same `mass.py` (lines 736–824), for the
// reaction energies in `helicity-laws::star`. Constants rather than rows of `atomic_mass`: they are used by name.

/// **³He**, u. AME2020 through `periodictable` 2.0.1.
pub const HE3: Measured = Measured::new(3.016_029_321_97, 6.0e-11, "ame2020", "2020");
/// **⁴He**, u.
pub const HE4: Measured = Measured::new(4.002_603_254_13, 1.6e-10, "ame2020", "2020");
/// **⁷Li**, u.
pub const LI7: Measured = Measured::new(7.016_003_434, 4.0e-9, "ame2020", "2020");
/// **⁷Be**, u.
pub const BE7: Measured = Measured::new(7.016_928_71, 8.0e-8, "ame2020", "2020");
/// **⁸B**, u.
pub const B8: Measured = Measured::new(8.024_607_3, 1.1e-6, "ame2020", "2020");
/// **¹²C**, u: exactly 12 by the definition of the unit, so not a measurement.
pub const C12: f64 = 12.0;
/// **¹³C**, u.
pub const C13: Measured = Measured::new(13.003_354_835_34, 2.5e-10, "ame2020", "2020");
/// **¹³N**, u.
pub const N13: Measured = Measured::new(13.005_738_61, 2.9e-7, "ame2020", "2020");
/// **¹⁴N**, u.
pub const N14: Measured = Measured::new(14.003_074_004_25, 2.4e-10, "ame2020", "2020");
/// **¹⁵N**, u.
pub const N15: Measured = Measured::new(15.000_108_898_3, 6.0e-10, "ame2020", "2020");
/// **¹⁵O**, u.
pub const O15: Measured = Measured::new(15.003_065_6, 5.0e-7, "ame2020", "2020");
/// **¹⁷F**, u.
pub const F17: Measured = Measured::new(17.002_095_24, 2.7e-7, "ame2020", "2020");
pub const NA23: Measured = Measured::new(22.989_769_282_0, 2.3e-9, "ame2020", "2020");
pub const CL35: Measured = Measured::new(34.968_852_682, 3.7e-9, "ame2020", "2020");

/// The atomic mass of the neutral atom `(Z, A)`, in atomic mass units, if this table has it.
///
/// The five nuclides here are the ones water is made of, plus the neutron that a Q-value needs. A lookup rather
/// than a sixth constant because the caller that has a nucleus in its hand has a `(Z, A)`, not a name — and
/// because a table with a refusal is how the next five arrive.
pub fn atomic_mass(z: u8, a: u8) -> Option<Measured> {
    match (z, a) {
        (0, 1) => Some(N1),
        (1, 1) => Some(H1),
        (1, 2) => Some(H2),
        (8, 16) => Some(O16),
        (8, 17) => Some(O17),
        (8, 18) => Some(O18),
        _ => None,
    }
}

/// The natural abundance of one nuclide, in percent, if this table has it.
///
/// The same file that carries the masses carries the composition: `1-H-1,...,99.9885(70)` and `1-H-2,...,0.0115(70)`;
/// `8-O-16,...,99.757(16)`, `8-O-17,...,0.038(1)`, `8-O-18,...,0.205(14)`. The two columns are evaluated
/// separately — a mass is a measurement of a nucleus, a composition is a measurement of what the Earth is made of —
/// which is why averaging one with the other is a check rather than a tautology.
pub fn abundance(z: u8, a: u8) -> Option<f64> {
    match (z, a) {
        (1, 1) => Some(99.9885),
        (1, 2) => Some(0.0115),
        (8, 16) => Some(99.757),
        (8, 17) => Some(0.038),
        (8, 18) => Some(0.205),
        _ => None,
    }
}

/// The standard atomic weight of an element: the abundance-weighted mean of the isotope masses, in u.
///
/// Not a constant of nature — the mixture varies by provenance, which is why IUPAC prints an interval for some
/// elements — but for hydrogen and oxygen it is stable enough to be a number with a parenthesis, and the file
/// prints it beside every row (`1.00794(7)`, `15.9994(3)`). Given the masses and the abundances, this is the
/// number that says they are each other's: a digit moved by more than the parenthesis shows up here, and for the
/// three oxygens it is the only check in this module with anything to say.
pub fn standard_atomic_weight(z: u8) -> Option<f64> {
    let mut total = 0.0;
    let mut share = 0.0;
    for a in 1..=250u8 {
        if let (Some(mass), Some(percent)) = (atomic_mass(z, a), abundance(z, a)) {
            total += mass.value() * percent;
            share += percent;
        }
    }
    if share == 0.0 {
        return None;
    }
    Some(total / share)
}

/// One Rydberg in atomic mass units: `½ α² m_e c²`, expressed as `½ α² (m_e/u)` because the ratio of two masses
/// is what an energy in u is. 1.4608×10⁻⁸ u, which is the binding energy that separates `m_p + m_e` from the
/// mass of the hydrogen atom.
pub fn rydberg_u() -> f64 {
    let alpha = 1.0 / ALPHA_INV.value();
    let electron_in_u = M_E.value() / ATOMIC_MASS_UNIT.value();
    0.5 * alpha * alpha * electron_in_u
}

/// The mass of the proton and the electron together, in atomic mass units.
pub fn hydrogen_ion_mass_u() -> f64 {
    (M_P.value() + M_E.value()) / ATOMIC_MASS_UNIT.value()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The distance between two numbers, without a library: this crate has no dependencies at all, and a
    /// comparison of two masses is not the place to acquire one.
    fn away(first: f64, second: f64) -> f64 {
        let difference = first - second;
        if difference < 0.0 {
            -difference
        } else {
            difference
        }
    }

    #[test]
    fn the_atom_is_the_nucleus_plus_the_electron_less_one_rydberg() {
        // Two tables, one closed form. `M_P` and `M_E` are CODATA 2022, the value on the left is AME2020 as
        // transcribed elsewhere, and the difference between them is a quantity this crate can compute from alpha
        // alone: the electron's binding in the atom. Nothing here is fitted, so the gate is 1e−10 u — a digit
        // in the eighth decimal, where a mis-transcription lands.
        let want = hydrogen_ion_mass_u() - rydberg_u();
        let got = H1.value();
        assert!(
            away(got, want) < 1e-10,
            "¹H = {got:.13} against m_p + m_e − Ry = {want:.13}"
        );
        // And the sign is not an accident of the tolerance: the atom is *lighter* than its parts, by one
        // Rydberg and not by nothing.
        assert!(
            got < hydrogen_ion_mass_u(),
            "the atom is not lighter than its nucleus and its electron"
        );
        assert!(
            away(hydrogen_ion_mass_u() - got, rydberg_u()) < 1e-10,
            "the defect is {:.3e} u against a Rydberg of {:.3e}",
            hydrogen_ion_mass_u() - got,
            rydberg_u()
        );
    }

    #[test]
    fn every_extra_nucleon_is_a_neutron_and_the_even_one_is_the_bound_one() {
        // That a step from one isotope to the next is a neutron and not a proton (1.0073 u) or two electrons
        // (0.0011 u), and that pairing has the sign it is supposed to have — adding a neutron to an odd-N nucleus
        // (¹⁷O, N = 9) buys less binding than adding one to an even-N nucleus (¹⁶O, N = 8), so the second step is
        // the *smaller* one.
        let steps = [
            H2.value() - H1.value(),
            O17.value() - O16.value(),
            O18.value() - O17.value(),
        ];
        for (index, step) in steps.iter().enumerate() {
            assert!(
                (1.0..1.01).contains(step),
                "step {index} is {step:.9} u, which is not a neutron to within a binding energy"
            );
        }
        // Now that the tree carries a neutron mass, the claim is quantitative rather than approximate: a bound
        // neutron is lighter than a free one, so every step is *below* `N1`, and the gap is the binding the
        // neutron brought.
        for (index, step) in steps.iter().enumerate() {
            assert!(
                *step < N1.value(),
                "step {index} is {step:.9} u, heavier than a free neutron"
            );
        }
        // A bound neutron is lighter than a free one, by the binding it brings: 2.22 MeV for the deuteron,
        // 4.1 MeV for the ninth neutron of ¹⁷O, 8.7 MeV for the tenth. So the chain is strictly decreasing, and the
        // gaps are 2–4 MeV — four thousand times the tolerance the digits are known to, which is why an
        // inequality is a check here and not a decoration.
        assert!(
            steps[0] > steps[1],
            "the deuteron's loose binding did not make its step the largest: {steps:?}"
        );
        assert!(
            steps[2] < steps[1],
            "pairing did not favour the even neutron number: {:.9} against {:.9}",
            steps[2],
            steps[1]
        );
    }

    #[test]
    fn the_free_neutron_releases_more_than_the_electron_costs() {
        // n → ¹H + e + ν̄. The difference of *atomic* masses is the whole Q-value, because the hydrogen atom's
        // electron stands in for the emitted one; what is left to check is that the release is big enough to pay
        // for a free electron, which is the reason a free neutron decays and a bound one usually does not. The
        // window is exactly [m_e, 2·m_e]: between 0.511 and 1.022 MeV, and the answer is 0.782.
        let electron = M_E.value() / ATOMIC_MASS_UNIT.value();
        let released = N1.value() - H1.value();
        assert!(
            released > electron,
            "the neutron releases {released:.7} u, less than the {electron:.7} u an electron costs"
        );
        assert!(
            released < 2.0 * electron,
            "the neutron releases {released:.7} u, more than two electron masses"
        );
        // The sigma is the published (47) read as a place, and it is four orders below the difference, so the
        // inequality above cannot be an artefact of the uncertainty.
        assert!(
            N1.sigma() < released / 1.0e3,
            "the neutron's mass is too vague to sign a decay"
        );
    }

    #[test]
    fn the_compositions_average_back_to_the_standard_atomic_weights() {
        // A third column of the same table, evaluated from a different kind of measurement: what the natural
        // mixture is, rather than what a nucleus weighs. The two have to multiply out to the number the file
        // prints beside every row — 1.00794(7) for hydrogen, 15.9994(3) for oxygen — and for the three oxygens
        // this is the only check in the module that can see a digit move, since the Rydberg identity above knows
        // only about ¹H.
        for (z, weight, tolerance) in [(1u8, 1.007_94, 7e-5), (8, 15.9994, 3e-4)] {
            let got = standard_atomic_weight(z).expect("an element in the table");
            assert!(
                away(got, weight) < tolerance,
                "Z = {z} averages to {got:.7} against the file's {weight}"
            );
        }
        // And each element's composition closes: the fractions are of one whole, which a transcription that moved
        // a decimal point in one of the five would break.
        for z in [1u8, 8] {
            let mut share = 0.0;
            for a in 1..=250u8 {
                if let Some(percent) = abundance(z, a) {
                    share += percent;
                }
            }
            assert!(away(share, 100.0) < 1e-3, "Z = {z} sums to {share} percent");
        }
        // A nuclide this table does not carry has no composition either.
        assert!(abundance(8, 19).is_none());
        assert!(standard_atomic_weight(6).is_none());
    }

    #[test]
    fn the_lookup_is_the_constants() {
        // A table that returned a neighbour's value would produce a spectrum wrong by a factor nobody would
        // notice, so the lookup is compared to the constants it names, bit for bit.
        for (z, a, want) in [
            (0u8, 1u8, N1),
            (1, 1, H1),
            (1, 2, H2),
            (8, 16, O16),
            (8, 17, O17),
            (8, 18, O18),
        ] {
            let got = atomic_mass(z, a).expect("a nuclide in the table");
            assert_eq!(got.value().to_bits(), want.value().to_bits(), "{z}-{a}");
            assert_eq!(got.sigma(), want.sigma(), "{z}-{a}");
        }
        // Oxygen-19 is a real nuclide this table does not carry: a refusal, not a nearest neighbour.
        assert!(atomic_mass(8, 19).is_none());
        assert!(atomic_mass(6, 12).is_none());
        // And every sigma is on the scale the published parentheses say it is: worse than 1e−9 relative would mean
        // the parentheses had been read as a digit count rather than as a place.
        for mass in [N1, H1, H2, O16, O17, O18] {
            assert!(
                mass.relative_sigma() > 1e-12,
                "{mass:?} is too exact to be a table"
            );
            assert!(
                mass.relative_sigma() < 1e-9,
                "{mass:?} is too vague to be AME2020"
            );
            assert_eq!(mass.dataset(), "ame2020");
            assert_eq!(mass.revision(), "2020");
        }
    }
}
