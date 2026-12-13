//! A seeded generator, because a statistical test that cannot be repeated is an anecdote.
//!
//! SplitMix64: the state is one `u64`, the advance is an odd increment, and the output is a fixed avalanche of
//! that state. It is not cryptographic and does not claim to be; what it must be is *deterministic across
//! targets*, so a draw sequence in CI on x86-64 is the same sequence a reader gets on their own machine, and a
//! failing statistical gate can be reproduced from the seed alone.
//!
//! No clock, no entropy source, no `std` — `ci/kernel-policy.sh` R2 forbids the clock, and a physics engine that
//! sampled from the wall clock would be unable to write down the run that produced a number.

/// SplitMix64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

/// The increment: `2⁶⁴/φ`, the golden ratio's fractional part at 64 bits.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

impl Rng {
    /// A generator from a seed. The same seed is the same stream, everywhere, forever.
    pub const fn new(seed: u64) -> Rng {
        Rng { state: seed }
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// The next draw, uniform in `[0, 1)`: the top 53 bits, which is exactly the mantissa's worth.
    pub fn next_f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / 9_007_199_254_740_992.0;
        (self.next_u64() >> 11) as f64 * SCALE
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use helicity_dmath::fabs;

    use super::*;

    #[test]
    fn the_same_seed_is_the_same_stream() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn a_different_seed_is_a_different_stream() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(8);
        let mut same = 0;
        for _ in 0..64 {
            if a.next_u64() == b.next_u64() {
                same += 1;
            }
        }
        assert_eq!(same, 0);
    }

    #[test]
    fn the_draws_are_uniform_on_the_unit_interval() {
        let mut rng = Rng::new(0xC0FF_EE00);
        let n = 100_000;
        let mut sum = 0.0;
        let mut outside = 0;
        for _ in 0..n {
            let u = rng.next_f64();
            if !(0.0..1.0).contains(&u) {
                outside += 1;
            }
            sum += u;
        }
        // Uniform mean 0.5, standard error 1/√(12n) = 9.1e-4; the gate is 5.5 of those.
        let mean = sum / n as f64;
        assert_eq!(outside, 0);
        assert!(fabs(mean - 0.5) < 5e-3, "mean {}", mean);
    }

    #[test]
    fn the_state_advances_by_a_full_period_increment() {
        // wrapping_add of an odd number is a full-period step; the low bit must toggle every call.
        let mut rng = Rng::new(0);
        let mut flips = 0;
        let mut previous = (rng.state & 1) == 1;
        for _ in 0..64 {
            rng.next_u64();
            let now = (rng.state & 1) == 1;
            if now != previous {
                flips += 1;
            }
            previous = now;
        }
        assert_eq!(flips, 64);
    }
}
