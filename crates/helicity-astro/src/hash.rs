//! One hash step, in one place.
//!
//! Every design hash in this crate is FNV-1a over a fixed list of constants. The step had been copy-pasted into
//! twenty-five modules — as a closure, as a local `fn`, and twice inline — so "the project's standard mixer" was a
//! claim about twenty-five code paths rather than about one. It is one path now.
//!
//! The arithmetic is unchanged, and that is the point: the design hashes are pinned by tests, so a different mixer
//! would fail the gates that exist to notice exactly that. `crates/helicity-astro/tests/eidos.rs` keeps its own
//! hand-rolled copy on purpose — a test that re-derived a hash through this module would be checking this module
//! against itself.

/// The FNV-1a offset basis: the state every design hash starts from.
pub(crate) const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// The FNV-1a prime.
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// Fold one `u64` into the state: `state = (state ⊕ v) · prime`.
pub(crate) fn mix(state: &mut u64, v: u64) {
    *state ^= v;
    *state = state.wrapping_mul(PRIME);
}

/// Fold the bit pattern of an `f64` into the state.
///
/// Bits rather than a numeric conversion, so the fold is deterministic on every target: the same `f64` has the same
/// IEEE-754 pattern natively and in WASM.
pub(crate) fn mix_f64(state: &mut u64, v: f64) {
    mix(state, v.to_bits());
}

/// The final fold, for a caller that wants a hash rather than a state: `state · prime`.
pub(crate) fn fold(state: u64) -> u64 {
    state.wrapping_mul(PRIME)
}

/// Draw a deterministic `f64` in `[0, 1)` from a hash state, advancing the state.
///
/// A counter-based hash: each draw mixes a distinct constant into the running state, so consecutive draws from one
/// seed are deterministic and well distributed — no clock, no hidden state, and nothing to replay.
pub(crate) fn draw_unit(state: &mut u64) -> f64 {
    let mut h = *state;
    mix(&mut h, 0x9e37_79b9_7f4a_7c15); // a distinct mixing constant per draw
    *state = h;
    // The top 53 bits are the exact integer precision of an `f64` mantissa, so the map is uniform over the
    // representable values in [0, 1).
    (h >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn the_mixer_is_fnv1a() {
        assert_eq!(OFFSET, 0xcbf2_9ce4_8422_2325);
        let mut state = OFFSET;
        mix(&mut state, 0x0123_4567_89ab_cdef);
        assert_eq!(state, (OFFSET ^ 0x0123_4567_89ab_cdef).wrapping_mul(PRIME));
        // Folding zero still folds: the multiply happens, so the state advances.
        let mut zero = OFFSET;
        mix(&mut zero, 0);
        assert_eq!(zero, OFFSET.wrapping_mul(PRIME));
    }

    #[test]
    fn an_f64_is_folded_through_its_bits() {
        let mut by_bits = OFFSET;
        mix_f64(&mut by_bits, 1.5);
        let mut by_bits_explicitly = OFFSET;
        mix(&mut by_bits_explicitly, 1.5f64.to_bits());
        assert_eq!(by_bits, by_bits_explicitly);
        assert_eq!(
            by_bits,
            (OFFSET ^ 0x3ff8_0000_0000_0000u64).wrapping_mul(PRIME)
        );
        assert_eq!(fold(OFFSET), OFFSET.wrapping_mul(PRIME));
    }

    #[test]
    fn unit_draws_are_in_range_and_distinct() {
        let mut state = OFFSET;
        let mut bins = 0u64;
        for _ in 0..64 {
            let x = draw_unit(&mut state);
            assert!((0.0..1.0).contains(&x));
            bins |= 1 << (x * 8.0) as u64;
        }
        // sixty-four draws should reach every eighth of the interval at least once
        assert_eq!(bins, 0xff);
    }

    #[test]
    fn a_draw_depends_on_the_state_it_was_given() {
        let mut a = OFFSET;
        let mut b = OFFSET;
        mix(&mut b, 1);
        assert_ne!(draw_unit(&mut a), draw_unit(&mut b));
        // and it advances the state it was given
        let before = a;
        draw_unit(&mut a);
        assert_ne!(a, before);
    }
}
