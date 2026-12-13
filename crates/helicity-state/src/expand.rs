//! The expanding frame, and the one book that is allowed to hold what it costs.
//!
//! In comoving coordinates the expansion is arithmetic: a photon's frequency falls by exactly the ratio of the
//! scale factors, so redshift is division rather than a fudge factor.
//!
//! In the books it is a *loss*. Energy is not conserved in an expanding universe, and F9 is about the habit of
//! pretending otherwise — of writing "energy is conserved" and then quietly rescaling. So the loss is neither
//! hidden nor absorbed: it is booked to the open book under the cause `"expansion"`, with a negative sign,
//! because the open book holds the correction that reconciles the books with the state. The invariant is
//! `energy + open == the state`: after a stretch it still holds, while `energy` alone no longer does. That
//! difference is the physics, stated.

use crate::ledger::{Books, Ledger, Refusal};

/// `1 + z`, from the scale factor at emission to the scale factor at observation.
pub fn one_plus_z(a_emit: f64, a_observe: f64) -> f64 {
    a_observe / a_emit
}

/// Carry a photon's energy from one scale factor to another, booking what the expansion takes.
///
/// Returns the observed energy. The energy book is left alone — it still holds what was emitted — and the
/// difference is booked to the open book, so `energy + open` is what the photon has now. `mask` is the caller's
/// grant: a ledger that has not been granted the open book refuses the stretch rather than letting the energy
/// evaporate.
pub fn stretch(
    ledger: &mut Ledger,
    energy: f64,
    a_emit: f64,
    a_observe: f64,
    mask: Books,
) -> Result<f64, Refusal> {
    let observed = energy * a_emit / a_observe;
    let lost = energy - observed;
    ledger.book_open(-lost, "expansion", mask)?;
    Ok(observed)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use helicity_dmath::fabs;

    #[test]
    fn the_redshift_identity_holds_to_the_last_bit() {
        // An emitter at half the present scale factor is at z = 1, exactly.
        assert_eq!(one_plus_z(0.5, 1.0), 2.0);
        // And the recombination identity, where the number is not a convenient power of two.
        let a_emit = 1.0 / 1101.0;
        let z = one_plus_z(a_emit, 1.0);
        assert!(fabs(z - 1101.0) < 1e-12);
    }

    #[test]
    fn the_expansion_books_exactly_what_it_takes() {
        let mask = Books::ENERGY.union(Books::OPEN);
        let mut ledger = Ledger::EMPTY;
        ledger.move_energy(1.0, Books::ENERGY)
            .expect("energy is granted");
        let observed = stretch(&mut ledger, 1.0, 0.5, 1.0, mask).expect("the loss is booked");
        assert_eq!(observed, 0.5);
        // The book still says one; the correction says minus a half; the photon has a half.
        assert_eq!(ledger.energy(), 1.0);
        assert_eq!(ledger.open(), -0.5);
        assert_eq!(ledger.open_cause(), "expansion");
        let audit = ledger.audit(0.5);
        assert!(audit.passes(1e-15));
    }

    #[test]
    fn a_ledger_without_the_open_book_refuses_to_stretch() {
        let mut ledger = Ledger::EMPTY;
        ledger.move_energy(1.0, Books::ENERGY)
            .expect("energy is granted");
        let refusal = stretch(&mut ledger, 1.0, 0.5, 1.0, Books::ENERGY);
        assert_eq!(refusal, Err(Refusal::NotInMask(Books::OPEN)));
        // And nothing moved: a refused booking is not a partial one.
        assert_eq!(ledger.open(), 0.0);
    }
}
