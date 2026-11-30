//! Block 14 tests: the Proof-of-Flight verifier (CREDIBILITY.md §5, §4.3 rule 4). The replay
//! bundle, the checkpoint hashes, and the verifier that refuses on the first divergent tick.

use helicity_astro::proof::{
    proof_design_hash, replay_bundle, replay_bundle_hash, replay_checkpoint_hash,
    replay_state_hash, replay_verify, Checkpoint, Verification, PROOF_MAX_CHECKPOINTS,
    PROOF_MAX_STATE_WORDS,
};

/// A checkpoint helper: tick `t`, state hash `h`.
fn cp(t: u64, h: u64) -> Checkpoint {
    Checkpoint {
        t_us: t,
        state_hash: h,
    }
}

/// A small, fixed state vector for the state-hash tests.
fn state() -> [f64; PROOF_MAX_STATE_WORDS] {
    [1.0, -2.5, 3.25, 0.0, 100.0, -7.0, 0.5, 42.0]
}

#[test]
fn state_hash_is_deterministic() {
    let s = state();
    assert_eq!(
        replay_state_hash(&s, PROOF_MAX_STATE_WORDS),
        replay_state_hash(&s, PROOF_MAX_STATE_WORDS)
    );
}

#[test]
fn state_hash_folds_every_word() {
    // Folding more words changes the hash: the hash is of the whole state, not of one word.
    let s = state();
    let full = replay_state_hash(&s, PROOF_MAX_STATE_WORDS).unwrap();
    let one = replay_state_hash(&s, 1).unwrap();
    assert_ne!(full, one);
}

#[test]
fn state_hash_distinguishes_states() {
    let s = state();
    let mut other = s;
    other[3] += 1.0;
    assert_ne!(
        replay_state_hash(&s, PROOF_MAX_STATE_WORDS),
        replay_state_hash(&other, PROOF_MAX_STATE_WORDS)
    );
}

#[test]
fn state_hash_refuses_non_finite() {
    let mut s = state();
    s[2] = f64::NAN;
    assert_eq!(replay_state_hash(&s, PROOF_MAX_STATE_WORDS), None);

    let mut t = state();
    t[5] = f64::INFINITY;
    assert_eq!(replay_state_hash(&t, PROOF_MAX_STATE_WORDS), None);
}

#[test]
fn state_hash_refuses_over_cap() {
    let s = state();
    assert_eq!(replay_state_hash(&s, PROOF_MAX_STATE_WORDS + 1), None);
}

#[test]
fn checkpoint_hash_distinguishes_tick_and_state() {
    let h = 12345u64;
    // Same state hash, different tick: different checkpoint identity.
    assert_ne!(replay_checkpoint_hash(10, h), replay_checkpoint_hash(20, h));
    // Same tick, different state hash: different checkpoint identity.
    assert_ne!(
        replay_checkpoint_hash(10, h),
        replay_checkpoint_hash(10, h + 1)
    );
    // The same inputs give the same identity.
    assert_eq!(replay_checkpoint_hash(10, h), replay_checkpoint_hash(10, h));
}

#[test]
fn bundle_hash_is_deterministic() {
    let cps = [cp(0, 1), cp(1000, 2), cp(2000, 3)];
    let a = replay_bundle_hash(1, 2, 3, 4, 5, 6, &cps, 3).unwrap();
    let b = replay_bundle_hash(1, 2, 3, 4, 5, 6, &cps, 3).unwrap();
    assert_eq!(a, b);
}

#[test]
fn bundle_hash_changes_when_a_pinned_field_changes() {
    let cps = [cp(0, 1), cp(1000, 2)];
    let base = replay_bundle_hash(1, 2, 3, 4, 5, 6, &cps, 2).unwrap();
    // Edit the epoch hash: the bundle is no longer the same credential.
    let edited = replay_bundle_hash(11, 2, 3, 4, 5, 6, &cps, 2).unwrap();
    assert_ne!(base, edited);
    // Edit the prediction hash: a retro-fitted prediction changes the bundle.
    let edited = replay_bundle_hash(1, 2, 3, 44, 5, 6, &cps, 2).unwrap();
    assert_ne!(base, edited);
}

#[test]
fn bundle_hash_changes_when_a_checkpoint_changes() {
    let cps = [cp(0, 1), cp(1000, 2), cp(2000, 3)];
    let base = replay_bundle_hash(1, 2, 3, 4, 5, 6, &cps, 3).unwrap();
    // Move a checkpoint's tick.
    let moved = [cp(0, 1), cp(999, 2), cp(2000, 3)];
    assert_ne!(
        base,
        replay_bundle_hash(1, 2, 3, 4, 5, 6, &moved, 3).unwrap()
    );
    // Swap a checkpoint's state hash.
    let swapped = [cp(0, 1), cp(1000, 99), cp(2000, 3)];
    assert_ne!(
        base,
        replay_bundle_hash(1, 2, 3, 4, 5, 6, &swapped, 3).unwrap()
    );
    // Delete a checkpoint.
    let truncated = [cp(0, 1), cp(1000, 2)];
    assert_ne!(
        base,
        replay_bundle_hash(1, 2, 3, 4, 5, 6, &truncated, 2).unwrap()
    );
}

#[test]
fn bundle_hash_refuses_over_cap() {
    let cps = [cp(0, 1); PROOF_MAX_CHECKPOINTS + 1];
    assert_eq!(
        replay_bundle_hash(1, 2, 3, 4, 5, 6, &cps, PROOF_MAX_CHECKPOINTS + 1),
        None
    );
}

#[test]
fn replay_bundle_assembles_the_credential() {
    let cps = [cp(0, 1), cp(1000, 2), cp(2000, 3)];
    let bundle = replay_bundle(1, 2, 3, 4, 5, 6, &cps, 3).unwrap();
    assert_eq!(bundle.n, 3);
    assert_eq!(bundle.epoch_hash, 1);
    assert_eq!(bundle.kernel_hash, 2);
    assert_eq!(bundle.design_hash, 3);
    assert_eq!(bundle.prediction_hash, 4);
    assert_eq!(bundle.seeds_hash, 5);
    assert_eq!(bundle.result_hash, 6);
    assert_eq!(bundle.checkpoints[0], cp(0, 1));
    assert_eq!(bundle.checkpoints[2], cp(2000, 3));
    // The assembled bundle hash matches a direct computation.
    assert_eq!(
        bundle.bundle_hash,
        replay_bundle_hash(1, 2, 3, 4, 5, 6, &cps, 3).unwrap()
    );
}

#[test]
fn replay_bundle_refuses_over_cap() {
    let cps = [cp(0, 1); PROOF_MAX_CHECKPOINTS + 1];
    assert_eq!(
        replay_bundle(1, 2, 3, 4, 5, 6, &cps, PROOF_MAX_CHECKPOINTS + 1),
        None
    );
}

#[test]
fn verify_accepts_a_matching_replay() {
    let cps = [cp(0, 1), cp(1000, 2), cp(2000, 3)];
    assert_eq!(replay_verify(&cps, &cps, 3), Verification::Verified);
}

#[test]
fn verify_refuses_at_the_first_divergent_tick() {
    let recorded = [cp(0, 1), cp(1000, 2), cp(2000, 3)];
    // The replay diverges at tick 1: tick 0 matches, tick 1 does not.
    let recomputed = [cp(0, 1), cp(1000, 99), cp(2000, 3)];
    assert_eq!(
        replay_verify(&recorded, &recomputed, 3),
        Verification::Mismatch { tick: 1 }
    );
}

#[test]
fn verify_reports_the_first_divergence_not_the_last() {
    let recorded = [cp(0, 1), cp(1000, 2), cp(2000, 3)];
    // Two divergences (ticks 0 and 2): the verifier names the first, tick 0.
    let recomputed = [cp(0, 7), cp(1000, 2), cp(2000, 9)];
    assert_eq!(
        replay_verify(&recorded, &recomputed, 3),
        Verification::Mismatch { tick: 0 }
    );
}

#[test]
fn verify_detects_a_tick_moved() {
    let recorded = [cp(0, 1), cp(1000, 2)];
    // Same state hashes, but the replay reaches tick 1 at a different time: diverged.
    let recomputed = [cp(0, 1), cp(1001, 2)];
    assert_eq!(
        replay_verify(&recorded, &recomputed, 2),
        Verification::Mismatch { tick: 1 }
    );
}

#[test]
fn verify_ignores_checkpoints_beyond_n() {
    let recorded = [cp(0, 1), cp(1000, 2)];
    // A divergence at tick 2 is beyond n=2 and must not be reported.
    let recomputed = [cp(0, 1), cp(1000, 2), cp(2000, 99)];
    assert_eq!(
        replay_verify(&recorded, &recomputed, 2),
        Verification::Verified
    );
}

#[test]
fn verify_refuses_over_cap() {
    let cps = [cp(0, 1); PROOF_MAX_CHECKPOINTS + 1];
    assert_eq!(
        replay_verify(&cps, &cps, PROOF_MAX_CHECKPOINTS + 1),
        Verification::Refused
    );
}

#[test]
fn design_hash_is_stable() {
    assert_eq!(proof_design_hash(), proof_design_hash());
    assert_ne!(proof_design_hash(), 0);
}
