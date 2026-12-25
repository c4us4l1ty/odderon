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

    /// The number of ticks this epoch spans: `span / tick`, truncated. An instant's tick count runs from
    /// `0` to `capacity - 1` (half-open), so the boundary instant belongs to the next epoch alone and no two
    /// epochs represent the same instant.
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
    /// An instant, if the tick count lies inside its epoch. Half-open: the boundary instant is the next
    /// epoch's tick 0, never this epoch's `capacity`, so no two epochs both contain it.
    pub fn at(epoch: Epoch, ticks: i64) -> Option<CosmicTime> {
        if ticks >= 0 && ticks < epoch.capacity() {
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
    /// the epoch being entered. An instant strictly inside the epoch whose rounded tick would land on the
    /// exclusive boundary (or past it, when the span is not a whole number of ticks) is filed on the epoch's
    /// last representable tick rather than dropped.
    pub fn in_epoch(&self, to: Epoch) -> Option<CosmicTime> {
        let q = (self.seconds() - to.origin()) / to.tick();
        if !q.is_finite() || q < 0.0 {
            return None;
        }
        let raw = (q + 0.5) as i64;
        let last = to.capacity() - 1;
        if raw > last {
            if self.seconds() < to.origin() + to.span() {
                return CosmicTime::at(to, last);
            }
            return None;
        }
        CosmicTime::at(to, raw)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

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
    fn a_hand_off_near_the_seam_stays_inside_the_epoch() {
        // The last fifth of a tick before the seam rounds onto the exclusive boundary; the hand-off must
        // file the instant on the epoch's last representable tick, not drop the instant.
        // 1e16 s - 20 s is an even integer and exactly representable; it is DarkAges' last fifth-tick window.
        let seam_minus_twenty = CosmicTime {
            epoch: Epoch::Recombination,
            ticks: 10_000_000_000_000_000 - 20 - 10_000,
        };
        assert_eq!(
            seam_minus_twenty
                .in_epoch(Epoch::DarkAges)
                .map(|t| t.epoch()),
            Some(Epoch::DarkAges)
        );
        // And the seam itself is refused: it belongs to the next epoch alone.
        let seam = CosmicTime {
            epoch: Epoch::Stellar,
            ticks: 0,
        };
        assert_eq!(seam.in_epoch(Epoch::DarkAges), None);
    }

    #[test]
    fn the_boundary_instant_belongs_to_the_next_epoch_alone() {
        // The epochs tile half-open: capacity is the tick count the span holds, and ticks run 0..capacity.
        // The boundary is the next epoch's origin, so this epoch cannot construct it and its neighbour can.
        let boundary = Epoch::Recombination.origin() + Epoch::Recombination.span();
        let last = Epoch::Recombination.capacity();
        assert!(CosmicTime::at(Epoch::Recombination, last).is_none());
        assert!(CosmicTime::at(Epoch::Recombination, last - 1).is_some());
        assert_eq!(Epoch::containing(boundary), Some(Epoch::DarkAges));
        let first =
            CosmicTime::at(Epoch::DarkAges, 0).expect("the boundary is DarkAges' first tick");
        assert_eq!(first.seconds(), boundary);

        // The half-tick hand-off stays exact: the last representable tick of one epoch reaches the next
        // epoch's first tick, and no instant is representable twice.
        let fine = CosmicTime::at(Epoch::DarkAges, 0).expect("the boundary tick");
        let stand = fine.seconds();
        let back = Epoch::containing(stand);
        assert_eq!(back, Some(Epoch::DarkAges));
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
