//! The books, and the two rules that make them worth keeping.
//!
//! Rule one: what is discrete is an integer. Baryon number and charge are `i128`, so "the reaction balanced" is
//! a fact about integers and cannot be off by a rounding.
//!
//! Rule two: what is continuous is compensated. A sum that spans 10⁴ orbits, or 10¹⁰ timesteps, accumulates
//! rounding in proportion to the number of additions; `Sum` carries its own error term (Neumaier's variant of
//! Kahan's algorithm) so the book reports what a naive `+=` would have lost, and would have lost silently.
//!
//! Rule three, and the one that makes this a ledger rather than a checklist: the book that holds
//! non-conservation — the expansion term — cannot be written without naming its cause. Energy that moves without
//! that entry is a bug, and [`Ledger::audit`] says so.

use helicity_dmath::fabs;
use helicity_dmath::sqrt;

/// A compensated running sum.
///
/// `total` is what a naive accumulation would report; `correction` is the part that naive accumulation threw
/// away. [`Sum::value`] folds them together, and [`Sum::correction`] exposes the remainder so a test can show
/// the remainder is real rather than assumed to be zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sum {
    total: f64,
    correction: f64,
}

impl Sum {
    /// The empty sum.
    pub const ZERO: Sum = Sum {
        total: 0.0,
        correction: 0.0,
    };

    /// Add one term.
    pub fn add(&mut self, x: f64) {
        let t = self.total + x;
        if fabs(self.total) >= fabs(x) {
            self.correction += (self.total - t) + x;
        } else {
            self.correction += (x - t) + self.total;
        }
        self.total = t;
    }

    /// The sum, with the correction folded in.
    pub fn value(&self) -> f64 {
        self.total + self.correction
    }

    /// What naive accumulation would have lost on this term.
    pub fn correction(&self) -> f64 {
        self.correction
    }
}

/// Which books a law is allowed to move.
///
/// A law declares this mask; the ledger refuses any change outside it. It is the difference between "energy is
/// conserved" as a sentence and as a fact: a law that cannot see the momentum book cannot spend it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Books(u8);

impl Books {
    /// No book at all. Useful for a pure observer.
    pub const NONE: Books = Books(0);
    /// Baryon number, an integer count of nucleons.
    pub const BARYON: Books = Books(1 << 0);
    /// Electric charge, an integer count in units of the elementary charge.
    pub const CHARGE: Books = Books(1 << 1);
    /// Energy. Closes inside a freely falling frame; under expansion it books to [`Books::OPEN`].
    pub const ENERGY: Books = Books(1 << 2);
    /// Linear momentum, three components.
    pub const MOMENTUM: Books = Books(1 << 3);
    /// Angular momentum, three components.
    pub const ANGULAR: Books = Books(1 << 4);
    /// Entropy produced. May rise, never fall.
    pub const ENTROPY: Books = Books(1 << 5);
    /// The declared expansion term: the one book that exists to hold non-conservation.
    pub const OPEN: Books = Books(1 << 6);

    /// Whether every book in `asked` is granted by this mask.
    pub const fn contains(self, asked: Books) -> bool {
        self.0 & asked.0 == asked.0
    }

    /// The books in `asked` that this mask does not grant.
    pub const fn missing(self, asked: Books) -> Books {
        Books(asked.0 & !self.0)
    }

    /// Two masks at once: momentum and energy, say.
    pub const fn union(self, other: Books) -> Books {
        Books(self.0 | other.0)
    }

    /// The number of books in the mask, so a report can print it.
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }
}

impl core::ops::BitOr for Books {
    type Output = Books;

    fn bitor(self, other: Books) -> Books {
        self.union(other)
    }
}

/// Why the ledger refused a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The law tried to move a book it did not declare in its mask. Carries what it asked for.
    NotInMask(Books),
    /// A booking to the open book arrived without a cause.
    UnnamedCause,
    /// Entropy was asked to fall.
    EntropyFell,
    /// A momentum component outside the three that exist.
    NoSuchAxis,
}

/// The verdict on one step: does the state's energy agree with the books?
///
/// `booked` is energy plus the open term; `measured` is what the integrator actually holds. In a freely falling
/// frame the two must agree to rounding; under expansion they differ by exactly the amount the open book
/// declares, which is the whole point of declaring it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Audit {
    /// The energy the state holds.
    pub measured: f64,
    /// Energy plus every booked non-conservation.
    pub booked: f64,
    /// `|booked - measured|` relative to the mean of the two scales.
    pub relative: f64,
}

impl Audit {
    /// Whether the step closes to the given relative gate.
    pub fn passes(&self, gate: f64) -> bool {
        self.relative <= gate
    }
}

/// The five books, plus entropy and the open term.
#[derive(Clone, Copy, Debug)]
pub struct Ledger {
    nucleons: i128,
    charge: i128,
    energy: Sum,
    momentum: [Sum; 3],
    angular: [Sum; 3],
    entropy: Sum,
    open: Sum,
    open_cause: &'static str,
}

impl Ledger {
    /// A universe with nothing in it and nothing owing.
    pub const EMPTY: Ledger = Ledger {
        nucleons: 0,
        charge: 0,
        energy: Sum::ZERO,
        momentum: [Sum::ZERO; 3],
        angular: [Sum::ZERO; 3],
        entropy: Sum::ZERO,
        open: Sum::ZERO,
        open_cause: "",
    };

    /// Baryon number, exactly.
    pub const fn nucleons(&self) -> i128 {
        self.nucleons
    }

    /// Charge in units of the elementary charge, exactly.
    pub const fn charge(&self) -> i128 {
        self.charge
    }

    /// Energy, compensated.
    pub fn energy(&self) -> f64 {
        self.energy.value()
    }

    /// Linear momentum, compensated component by component.
    pub fn momentum(&self) -> [f64; 3] {
        [
            self.momentum[0].value(),
            self.momentum[1].value(),
            self.momentum[2].value(),
        ]
    }

    /// Angular momentum, compensated component by component.
    pub fn angular(&self) -> [f64; 3] {
        [
            self.angular[0].value(),
            self.angular[1].value(),
            self.angular[2].value(),
        ]
    }

    /// Entropy produced so far. Non-decreasing by construction.
    pub fn entropy(&self) -> f64 {
        self.entropy.value()
    }

    /// The declared non-conservation, in energy units: the signed correction that reconciles the books with the
    /// state, so that `energy + open` is what the system actually holds.
    pub fn open(&self) -> f64 {
        self.open.value()
    }

    /// The cause named for the most recent open booking. Empty before the first one.
    pub const fn open_cause(&self) -> &'static str {
        self.open_cause
    }

    fn grant(mask: Books, asked: Books) -> Result<(), Refusal> {
        if mask.contains(asked) {
            Ok(())
        } else {
            Err(Refusal::NotInMask(asked))
        }
    }

    /// Move the baryon book. Integer, so it cannot drift.
    pub fn move_nucleons(&mut self, dn: i128, mask: Books) -> Result<(), Refusal> {
        Self::grant(mask, Books::BARYON)?;
        self.nucleons += dn;
        Ok(())
    }

    /// Move the charge book. Integer, in units of `e`.
    pub fn move_charge(&mut self, dq: i128, mask: Books) -> Result<(), Refusal> {
        Self::grant(mask, Books::CHARGE)?;
        self.charge += dq;
        Ok(())
    }

    /// Move the energy book.
    pub fn move_energy(&mut self, de: f64, mask: Books) -> Result<(), Refusal> {
        Self::grant(mask, Books::ENERGY)?;
        self.energy.add(de);
        Ok(())
    }

    /// Move one component of the momentum book.
    pub fn move_momentum(&mut self, axis: usize, dp: f64, mask: Books) -> Result<(), Refusal> {
        Self::grant(mask, Books::MOMENTUM)?;
        if axis >= 3 {
            return Err(Refusal::NoSuchAxis);
        }
        self.momentum[axis].add(dp);
        Ok(())
    }

    /// Move one component of the angular momentum book.
    ///
    /// This book had a getter and **no mover** until 2026-12-15, which made it a declaration rather than a book:
    /// nothing could write to it, so nothing could audit it, and a law claiming to conserve angular momentum was
    /// claiming something the ledger could not see. It is also the one conserved vector an orbit actually has —
    /// a fixed primary makes linear momentum a statement about the system, but `r × v` is conserved in any
    /// central field — which is why `docs/PHYSICS.md` §3.3 names angular momentum explicitly.
    pub fn move_angular(&mut self, axis: usize, dl: f64, mask: Books) -> Result<(), Refusal> {
        Self::grant(mask, Books::ANGULAR)?;
        if axis >= 3 {
            return Err(Refusal::NoSuchAxis);
        }
        self.angular[axis].add(dl);
        Ok(())
    }

    /// Produce entropy. A negative production is refused, not clamped.
    pub fn move_entropy(&mut self, ds: f64, mask: Books) -> Result<(), Refusal> {
        Self::grant(mask, Books::ENTROPY)?;
        if ds < 0.0 {
            return Err(Refusal::EntropyFell);
        }
        self.entropy.add(ds);
        Ok(())
    }

    /// Book non-conservation, with its cause.
    ///
    /// The cause is a `&'static str` because it must be a number the code can be searched for, not a formatted
    /// string a reader has to trust. `""` is refused: an unnamed energy change is exactly the bug this book
    /// exists to catch.
    pub fn book_open(&mut self, de: f64, cause: &'static str, mask: Books) -> Result<(), Refusal> {
        Self::grant(mask, Books::OPEN)?;
        if cause.is_empty() {
            return Err(Refusal::UnnamedCause);
        }
        self.open.add(de);
        self.open_cause = cause;
        Ok(())
    }

    /// Does the state's energy agree with energy plus the declared open term?
    pub fn audit(&self, measured_energy: f64) -> Audit {
        let booked = self.energy() + self.open();
        let scale = fabs(booked) + fabs(measured_energy);
        let relative = if scale > 0.0 {
            2.0 * fabs(booked - measured_energy) / scale
        } else {
            0.0
        };
        Audit {
            measured: measured_energy,
            booked,
            relative,
        }
    }

    /// Does the state's angular momentum agree with the three angular books?
    ///
    /// [`Audit`] is one relative number, so the three components are compared as **magnitudes**: `booked` and
    /// `measured` hold `|h|` for each and `relative` is `2|Δh| / (|h_books| + |h_state|)`, the same form
    /// [`Ledger::audit`] uses for energy.
    ///
    /// Which components a law books is part of its claim, not a detail: the J2 field is axially symmetric, so it
    /// conserves `h_z` and not `h_x` or `h_y`, and booking `[0, 0, h_z]` is the honest way to say exactly that.
    /// A law that books the full vector is claiming a spherically symmetric field, and this fails it when the
    /// field is not one.
    pub fn audit_angular(&self, measured: [f64; 3]) -> Audit {
        let booked = self.angular();
        let mut d2 = 0.0;
        let mut b2 = 0.0;
        let mut m2 = 0.0;
        for (b, m) in booked.iter().zip(measured.iter()) {
            let d = b - m;
            d2 += d * d;
            b2 += b * b;
            m2 += m * m;
        }
        let booked_norm = sqrt(b2);
        let measured_norm = sqrt(m2);
        let scale = booked_norm + measured_norm;
        let relative = if scale > 0.0 {
            2.0 * sqrt(d2) / scale
        } else {
            0.0
        };
        Audit {
            measured: measured_norm,
            booked: booked_norm,
            relative,
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn a_cancelling_series_loses_nothing() {
        // Naive accumulation gives 0 here: 10^100 absorbs the 1, then cancels with -10^100.
        let mut s = Sum::ZERO;
        for x in [1.0e100, 1.0, -1.0e100] {
            s.add(x);
        }
        assert_eq!(s.value(), 1.0);
        assert_ne!(s.correction(), 0.0);
    }

    #[test]
    fn ten_tenths_are_one() {
        // Naive accumulation reports 0.9999999999999999.
        let mut naive = 0.0;
        let mut s = Sum::ZERO;
        for _ in 0..10 {
            naive += 0.1;
            s.add(0.1);
        }
        assert_ne!(naive, 1.0);
        assert_eq!(s.value(), 1.0);
    }

    #[test]
    fn discrete_books_cannot_drift() {
        let mut l = Ledger::EMPTY;
        let both = Books::BARYON.union(Books::CHARGE);
        l.move_nucleons(3, both).expect("baryons are granted");
        l.move_charge(-2, both).expect("charge is granted");
        l.move_nucleons(-3, both).expect("baryons are granted");
        assert_eq!(l.nucleons(), 0);
        assert_eq!(l.charge(), -2);
    }

    #[test]
    fn a_law_cannot_move_a_book_it_did_not_declare() {
        let mut l = Ledger::EMPTY;
        let e = l.move_energy(1.0, Books::MOMENTUM).unwrap_err();
        assert_eq!(e, Refusal::NotInMask(Books::ENERGY));
    }

    #[test]
    fn the_open_book_must_name_its_cause() {
        let mut l = Ledger::EMPTY;
        let unnamed = l.book_open(1.0, "", Books::OPEN);
        assert_eq!(unnamed, Err(Refusal::UnnamedCause));
        assert!(l.book_open(1.0, "expansion", Books::OPEN).is_ok());
        assert_eq!(l.open_cause(), "expansion");
    }

    #[test]
    fn entropy_cannot_fall() {
        let mut l = Ledger::EMPTY;
        let fell = l.move_entropy(-1.0, Books::ENTROPY);
        assert_eq!(fell, Err(Refusal::EntropyFell));
        l.move_entropy(2.0, Books::ENTROPY)
            .expect("entropy may rise");
        assert_eq!(l.entropy(), 2.0);
    }

    #[test]
    fn unbooked_energy_change_fails_the_audit() {
        let mut l = Ledger::EMPTY;
        l.move_energy(10.0, Books::ENERGY)
            .expect("energy is granted");
        let bad = l.audit(11.0);
        assert!(!bad.passes(1e-15));
        assert!(bad.relative > 0.09);
        // Named non-conservation is not a failure: it is a booking.
        l.book_open(1.0, "expansion", Books::OPEN)
            .expect("open is granted");
        let good = l.audit(11.0);
        assert!(good.passes(1e-15));
    }

    #[test]
    fn a_fourth_axis_does_not_exist() {
        let mut l = Ledger::EMPTY;
        let out = l.move_momentum(3, 1.0, Books::MOMENTUM);
        assert_eq!(out, Err(Refusal::NoSuchAxis));
        assert!(l.move_momentum(2, 1.0, Books::MOMENTUM).is_ok());
        let p = l.momentum();
        assert_eq!(p, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_angular_book_moves_and_audits() {
        let mut l = Ledger::EMPTY;
        l.move_angular(2, 4.0, Books::ANGULAR)
            .expect("the angular book is granted");
        assert_eq!(l.angular(), [0.0, 0.0, 4.0]);

        assert!(l.audit_angular([0.0, 0.0, 4.0]).passes(1e-15));

        // Same magnitude, wrong axis: the books hold h_z and the state reports h_x. Comparing |h| alone could
        // not see this, which is exactly why the components are differenced before the norms are taken.
        assert!(!l.audit_angular([4.0, 0.0, 0.0]).passes(1e-3));

        assert_eq!(
            l.move_angular(3, 1.0, Books::ANGULAR),
            Err(Refusal::NoSuchAxis)
        );
        assert_eq!(
            l.move_angular(0, 1.0, Books::ENERGY),
            Err(Refusal::NotInMask(Books::ANGULAR))
        );
    }

    #[test]
    fn the_mask_counts_what_a_law_may_touch() {
        let m = Books::ENERGY | Books::MOMENTUM;
        assert_eq!(m.count(), 2);
        assert!(m.contains(Books::ENERGY));
        assert_eq!(m.missing(Books::ENERGY), Books::NONE);
        let both = Books::MOMENTUM.union(Books::ANGULAR);
        assert!(m.missing(both).contains(Books::ANGULAR));
    }
}
