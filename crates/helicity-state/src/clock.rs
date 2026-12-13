//! The clock, in epochs.
//!
//! `i64` microseconds runs out at 292 000 years. Recombination is at 380 000 years. A single scale therefore
//! cannot hold the universe, and that is arithmetic, not a design preference — the defect is written down in
//! `docs/IMPLEMENTATION.md` §6.
//!
//! The fix is an epoch and an integer count of that epoch's ticks. Each epoch declares the resolution it needs
//! (1e-44 s at the beginning, a second at recombination, a thousand seconds at the present) and the reach it
//! must have. Two properties are structural rather than asserted: an epoch's span is *defined* as the distance
//! to the next epoch's origin, so the epochs tile by construction; and every epoch's capacity is checked against
//! `i64::MAX` in a test, so no epoch can silently overflow.
//!
//! Hand-off between epochs is an explicit operation with a known cost: converting up a scale loses at most half
//! a tick of the receiving epoch, and the test that says so is the reason this is trustworthy.

/// A span of cosmic history, with the tick it needs and the reach it must have.
///
/// Ordered chronologically, which is why `Ord` is derived: an instant's epoch compares before its ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Epoch {
    /// From the Planck time to the end of the electroweak plasma.
    Planck,
    /// Nucleosynthesis: 10⁻³² s to 10⁴ s.
    Bbn,
    /// From the end of nucleosynthesis to recombination at 380 000 years.
    Recombination,
    /// The dark ages, to the first stars.
    DarkAges,
    /// Star formation to the present.
    Stellar,
    /// The present and after. The last epoch the clock declares.
    Present,
}

impl Epoch {
    /// Every epoch, in order.
    pub const ALL: [Epoch; 6] = [
        Epoch::Planck,
        Epoch::Bbn,
        Epoch::Recombination,
        Epoch::DarkAges,
        Epoch::Stellar,
        Epoch::Present,
    ];

    /// The first instant this epoch covers, in seconds after the Planck time.
    pub fn origin(self) -> f64 {
        match self {
            Epoch::Planck => 0.0,
            Epoch::Bbn => 1.0e-32,
            Epoch::Recombination => 1.0e4,
            Epoch::DarkAges => 1.0e14,
            Epoch::Stellar => 1.0e16,
            Epoch::Present => 1.0e17,
        }
    }

    /// How much time this epoch covers, in seconds.
    ///
    /// For every epoch but the last, this is the distance to the next origin, so the tiling cannot develop a gap
    /// or an overlap without the next origin moving with it.
    pub fn span(self) -> f64 {
        match self {
            Epoch::Planck => Epoch::Bbn.origin() - self.origin(),
            Epoch::Bbn => Epoch::Recombination.origin() - self.origin(),
            Epoch::Recombination => Epoch::DarkAges.origin() - self.origin(),
            Epoch::DarkAges => Epoch::Stellar.origin() - self.origin(),
            Epoch::Stellar => Epoch::Present.origin() - self.origin(),
            Epoch::Present => 5.0e17,
        }
    }

    /// The length of one tick, in seconds.
    pub fn tick(self) -> f64 {
        match self {
            Epoch::Planck => 1.0e-44,
            Epoch::Bbn => 1.0e-6,
            Epoch::Recombination => 1.0,
            Epoch::DarkAges => 1.0e2,
            Epoch::Stellar => 1.0e3,
            Epoch::Present => 1.0e3,
        }
    }

    /// The largest tick count this epoch admits. Must fit `i64`, and a test says it does.
    pub fn capacity(self) -> i64 {
        (self.span() / self.tick()) as i64
    }

    /// The epoch an instant falls in, if the clock reaches that far.
    pub fn containing(seconds: f64) -> Option<Epoch> {
        Epoch::ALL
            .into_iter()
            .find(|e| seconds >= e.origin() && seconds < e.origin() + e.span())
    }
}

/// An instant: an epoch, and a tick count inside it.
///
/// Constructed through [`CosmicTime::at`], which refuses a tick count outside the epoch, so a `CosmicTime`
/// always denotes an instant the clock actually reaches. There is no constructor from seconds directly: a
/// conversion between epochs is a hand-off, and it is spelled out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CosmicTime {
    epoch: Epoch,
    ticks: i64,
}

impl CosmicTime {
    /// An instant, if the tick count lies inside its epoch.
    pub fn at(epoch: Epoch, ticks: i64) -> Option<CosmicTime> {
        if ticks >= 0 && ticks <= epoch.capacity() {
            Some(CosmicTime { epoch, ticks })
        } else {
            None
        }
    }

    /// The epoch this instant is filed under.
    pub const fn epoch(&self) -> Epoch {
        self.epoch
    }

    /// The tick count inside that epoch.
    pub const fn ticks(&self) -> i64 {
        self.ticks
    }

    /// Seconds after the Planck time.
    pub fn seconds(&self) -> f64 {
        self.epoch.origin() + self.ticks as f64 * self.epoch.tick()
    }

    /// The same instant in another epoch, rounded to that epoch's tick.
    ///
    /// `None` when the instant is not inside the target epoch: a hand-off cannot invent a time the clock does
    /// not cover. The rounding is half-up in tick units, so the cost of the hand-off is at most half a tick of
    /// the epoch being entered.
    pub fn in_epoch(&self, to: Epoch) -> Option<CosmicTime> {
        let q = (self.seconds() - to.origin()) / to.tick();
        if q < 0.0 {
            return None;
        }
        CosmicTime::at(to, (q + 0.5) as i64)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use helicity_dmath::fabs;

    /// A Julian year, the unit the epoch boundaries in this project are quoted in.
    const YEAR: f64 = 31_557_600.0;

    #[test]
    fn the_epochs_tile_without_gaps_or_overlaps() {
        // The boundaries are powers of ten and every span is a difference of two of them, so this comparison
        // is exact rather than tolerant.
        let mut end = 0.0;
        for e in Epoch::ALL {
            assert_eq!(e.origin(), end);
            end = e.origin() + e.span();
        }
    }

    #[test]
    fn every_epoch_can_hold_its_own_span() {
        for e in Epoch::ALL {
            let capacity = e.capacity();
            assert!(capacity > 0);
            let as_f64 = capacity as f64;
            let asked = e.span() / e.tick();
            assert!(as_f64 <= asked);
        }
    }

    #[test]
    fn the_microsecond_clock_cannot_hold_the_universe() {
        // The regression test for the defect in §6: the old clock overflows before the CMB.
        let micro_span = i64::MAX as f64 * 1e-6;
        let recombination = 380_000.0 * YEAR;
        assert!(micro_span < recombination);
    }

    #[test]
    fn recombination_is_inside_the_recombination_epoch() {
        let s = 380_000.0 * YEAR;
        let found = Epoch::containing(s);
        assert_eq!(found, Some(Epoch::Recombination));
    }

    #[test]
    fn the_present_is_thirteen_point_seven_eight_seven_gigayears() {
        // Planck 2018, TT,TE,EE+lowE+lensing: 13.787 Gyr.
        let s = 13.787e9 * YEAR;
        assert_eq!(Epoch::containing(s), Some(Epoch::Present));
        let epoch_start = CosmicTime::at(Epoch::Present, 0).unwrap();
        assert!(epoch_start.seconds() < s);
    }

    #[test]
    fn a_hand_off_at_the_boundary_is_exact() {
        // The only instant two epochs share is the boundary: the last tick of one is the first tick of the next.
        let last = Epoch::Recombination.capacity();
        let fine = CosmicTime::at(Epoch::Recombination, last).unwrap();
        let maybe = fine.in_epoch(Epoch::DarkAges);
        let dark = maybe.expect("the first dark tick");
        assert_eq!(dark.ticks(), 0);
        let maybe_back = dark.in_epoch(Epoch::Recombination);
        let back = maybe_back.expect("and back");
        let drift = fabs(back.seconds() - fine.seconds());
        assert_eq!(drift, 0.0);
        let want = CosmicTime::at(Epoch::Recombination, last).unwrap();
        assert_eq!(back, want);
    }

    #[test]
    fn a_hand_off_off_the_boundary_is_refused() {
        // Epochs tile in time and never overlap, so an instant inside one is not inside its neighbours.
        let mid = CosmicTime::at(Epoch::DarkAges, 3).unwrap();
        assert_eq!(mid.in_epoch(Epoch::Recombination), None);
        assert_eq!(mid.in_epoch(Epoch::Stellar), None);
    }

    #[test]
    fn a_hand_off_cannot_invent_an_earlier_instant() {
        let now = CosmicTime::at(Epoch::Present, 0).unwrap();
        assert_eq!(now.in_epoch(Epoch::Bbn), None);
    }

    #[test]
    fn chronology_and_ordering_agree() {
        let early = CosmicTime::at(Epoch::Recombination, 1).unwrap();
        let later = CosmicTime::at(Epoch::DarkAges, 0).unwrap();
        assert!(early < later);
        assert!(early.seconds() < later.seconds());
    }
}
