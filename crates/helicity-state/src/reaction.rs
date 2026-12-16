//! Nuclides, reactions, and the two books a nuclear reaction cannot move.
//!
//! A nuclide is `(A, Z)`. A reaction is a multiset of reactants and products. The ledger already holds nucleon
//! number and charge as **integers** ([`crate::ledger`]), for the reason it gives: "the reaction balanced" should
//! be a fact about integers and not a rounding. This module takes the next step and makes it structural — a
//! reaction that does not balance **cannot be constructed**, so there is no downstream code that has to remember
//! to check one, and no test that exists only to prove the table was typed correctly.
//!
//! # Why `Z` is signed and `A` is not
//!
//! A beta decay balances only if the emitted electron is in the sum: `¹⁴C → ¹⁴N + e⁻ + ν̄ₑ` has `A` 14 = 14 and
//! `Z` 6 = 7 − 1 + 0. Drop the electron and the reaction creates a unit of positive charge, which a ledger asked
//! to absorb it would have to move by `+1`. That is exactly the mistake a hand-typed decay table makes, and it is
//! why the electron is a *nuclide* here with `A = 0, Z = −1` rather than an exception the arithmetic has to
//! special-case. Nucleon number cannot be negative, so `A` is unsigned.
//!
//! # What this module does not do, and where it goes
//!
//! No masses, so no `Q`. A `Q` value needs an evaluated mass table (AME), which is a dataset with a licence and
//! a revision — `docs/BLOCKS.md` B4's first task, not this one. What is here is the part that needs no data at
//! all, and that every ingested rate will be checked against.

use crate::ledger::{Books, Ledger, Refusal};

/// A nuclide: `A` nucleons, `Z` protons. The electron is `(0, -1)`; a neutrino is `(0, 0)`.
///
/// `Z` is `i8` because charge is signed — an electron carries one negative unit — and `A` is `u16` because a
/// nucleon count cannot be negative and no nuclide approaches 65 535.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nuclide {
    /// Nucleon number, the baryon book's unit.
    pub a: u16,
    /// Proton number. Negative for the electron.
    pub z: i8,
}

impl Nuclide {
    /// A nuclide from its two counts.
    pub const fn new(a: u16, z: i8) -> Self {
        Nuclide { a, z }
    }

    /// The neutron, `(1, 0)`.
    pub const NEUTRON: Nuclide = Nuclide::new(1, 0);
    /// The proton, `(1, 1)`.
    pub const PROTON: Nuclide = Nuclide::new(1, 1);
    /// The electron, `(0, −1)`.
    pub const ELECTRON: Nuclide = Nuclide::new(0, -1);
    /// The electron neutrino and its antiparticle, `(0, 0)`.
    pub const NEUTRINO: Nuclide = Nuclide::new(0, 0);
}

/// Why a reaction was refused: which book it moved, and by how much.
///
/// Both numbers are integers, so this is a statement about arithmetic rather than about a tolerance, and it is
/// what makes the refusal a report instead of a panic: a caller assembling a network from a data file wants to
/// know that row 4 071 balances to `ΔA = −1, ΔZ = 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Imbalance {
    /// The nucleon book moved by the given amount; a balanced reaction gives zero.
    Nucleons(i32),
    /// The charge book moved by the given amount; a balanced reaction gives zero.
    Charge(i32),
}

/// A reaction, which exists only if its two integer books close.
///
/// Constructed through [`Reaction::new`], the only constructor: the fields are private so that no other module
/// can build one that does not balance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reaction<'a> {
    reactants: &'a [Nuclide],
    products: &'a [Nuclide],
}

impl<'a> Reaction<'a> {
    /// Build a reaction, or report which book it moved.
    ///
    /// The order of the checks is fixed — nucleons first — so that a reaction wrong in both books reports the
    /// same one every time, which is what makes the message in a data-ingestion log reproducible.
    pub fn new(reactants: &'a [Nuclide], products: &'a [Nuclide]) -> Result<Self, Imbalance> {
        let (da, dz) = Self::deltas(reactants, products);
        if da != 0 {
            return Err(Imbalance::Nucleons(da));
        }
        if dz != 0 {
            return Err(Imbalance::Charge(dz));
        }
        Ok(Reaction {
            reactants,
            products,
        })
    }

    /// How far the two books would have to move to absorb this reaction, without deciding whether that is
    /// acceptable: **products minus reactants**, so a balanced reaction gives `(0, 0)` and a decay that creates a
    /// unit of charge reads `(0, 1)` rather than `(0, −1)`.
    ///
    /// The sign is the ledger's, not the chemistry's. `¹⁴C → ¹⁴N` without its electron *creates* one unit of
    /// positive charge, so a ledger asked to absorb it must move charge by `+1`; reporting `−1` would describe the
    /// reactants being short, which is the same fact stated in the direction nobody debugs from.
    ///
    /// Exposed because a network builder wants to *report* an unbalanced row rather than drop it, and because a
    /// test that asserts a reaction is refused needs the number the refusal quotes.
    pub fn deltas(reactants: &[Nuclide], products: &[Nuclide]) -> (i32, i32) {
        let mut da = 0i32;
        let mut dz = 0i32;
        for n in products {
            da += i32::from(n.a);
            dz += i32::from(n.z);
        }
        for n in reactants {
            da -= i32::from(n.a);
            dz -= i32::from(n.z);
        }
        (da, dz)
    }

    /// The reactants.
    pub fn reactants(&self) -> &'a [Nuclide] {
        self.reactants
    }

    /// The products.
    pub fn products(&self) -> &'a [Nuclide] {
        self.products
    }

    /// Move this reaction's books in a ledger.
    ///
    /// A balanced reaction moves them by zero, which is the point: the call exists so that a rate table's rows go
    /// through the same integer books the world uses, and so that a ledger built from a network has a record of
    /// every reaction that touched it. The mask is the caller's declaration of what its law may move — a
    /// thermodynamic law that touches only energy is refused here, which is the ledger's rule applied to a
    /// reaction rather than to a step.
    pub fn book(&self, ledger: &mut Ledger, mask: Books) -> Result<(), Refusal> {
        let (da, dz) = Self::deltas(self.reactants, self.products);
        // `new` guarantees these are zero; the calls still run so that the ledger, not this comment, is what
        // holds the record.
        ledger.move_nucleons(i128::from(da), mask)?;
        ledger.move_charge(i128::from(dz), mask)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Nuclide = Nuclide::new(2, 1);
    const T: Nuclide = Nuclide::new(3, 1);
    const HE4: Nuclide = Nuclide::new(4, 2);

    #[test]
    fn dt_fusion_balances_and_books_to_zero() {
        let r = Reaction::new(&[D, T], &[HE4, Nuclide::NEUTRON]).expect("D-T balances");
        assert_eq!(Reaction::deltas(r.reactants(), r.products()), (0, 0));

        let both = Books::BARYON | Books::CHARGE;
        let mut ledger = Ledger::EMPTY;
        r.book(&mut ledger, both).expect("both books are granted");
        assert_eq!(ledger.nucleons(), 0);
        assert_eq!(ledger.charge(), 0);
    }

    #[test]
    fn a_fission_channel_balances() {
        // 235U + n -> 141Ba + 92Kr + 3n: A 236 = 141 + 92 + 3, Z 92 = 56 + 36.
        let u235 = Nuclide::new(235, 92);
        let ba141 = Nuclide::new(141, 56);
        let kr92 = Nuclide::new(92, 36);
        let n = Nuclide::NEUTRON;
        Reaction::new(&[u235, n], &[ba141, kr92, n, n, n]).expect("this channel balances");
    }

    #[test]
    fn beta_decay_needs_the_electron_in_the_sum() {
        let c14 = Nuclide::new(14, 6);
        let n14 = Nuclide::new(14, 7);

        // Without the electron the charge book moves by one, and that is the mistake a typed decay table makes.
        assert_eq!(
            Reaction::new(&[c14], &[n14, Nuclide::NEUTRINO]),
            Err(Imbalance::Charge(1))
        );
        Reaction::new(&[c14], &[n14, Nuclide::ELECTRON, Nuclide::NEUTRINO])
            .expect("with the electron it balances");
    }

    #[test]
    fn electron_capture_balances_the_other_way() {
        // 40K + e- -> 40Ar + nu: A 40 = 40, Z 19 - 1 = 18.
        let k40 = Nuclide::new(40, 19);
        let ar40 = Nuclide::new(40, 18);
        Reaction::new(&[k40, Nuclide::ELECTRON], &[ar40, Nuclide::NEUTRINO])
            .expect("capture balances");
    }

    #[test]
    fn the_nucleon_book_is_reported_before_the_charge_book() {
        // Wrong in both, so the report must be the fixed one: nucleons first.
        let he4 = Nuclide::new(4, 2);
        let p = Nuclide::PROTON;
        // `p -> 4He` would have to create three nucleons, so the book moves by +3.
        assert_eq!(Reaction::new(&[p], &[he4]), Err(Imbalance::Nucleons(3)));
    }

    #[test]
    fn a_law_that_cannot_reach_the_books_cannot_book_a_reaction() {
        let r = Reaction::new(&[D, T], &[HE4, Nuclide::NEUTRON]).expect("D-T balances");
        let mut ledger = Ledger::EMPTY;
        let refused = r.book(&mut ledger, Books::ENERGY);
        assert_eq!(refused, Err(Refusal::NotInMask(Books::BARYON)));
    }
}
