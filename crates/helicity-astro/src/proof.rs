//! The Proof-of-Flight verifier — making every rating recomputable (CREDIBILITY.md §5, §4.3 rule 4).
//!
//! §4.3 rule 4: *"Recomputable. Anyone can download the input log and re-simulate. The rating is a
//! function of a verified replay, not a server's word."* That rule is a promise about a *bundle*,
//! and this module is the kernel half of it. CREDIBILITY.md §5.2 defines the bundle and §5.3 the
//! verifier:
//!
//! > A `<100 KB` file ... containing ... `checkpoints: [ { "t_us": ..., "state_hash": ... }, ... ]`.
//! > Two implementations ... Both **compare checkpoint hashes and refuse on mismatch, reporting the
//! > first divergent tick.**
//!
//! The bundle is a *replay credential*: the input log, the committed prediction, the seeds, and a
//! chain of checkpoints, each stamped with a hash of the simulation state at that tick. A verifier
//! replays the input log, recomputes each checkpoint's state hash, and compares it against the
//! recorded one. If they disagree at any tick, the replay is not the replay that produced the
//! rating, and the verifier refuses — reporting *which* tick diverged, so the divergence is
//! localised rather than merely detected.
//!
//! This module provides the three deterministic primitives that promise needs, and none of them
//! allocates, reads a clock, or depends on the platform:
//!
//! * [`replay_state_hash`] — the hash of a checkpoint *state*: the simulation state at one tick,
//!   folded into a `u64`. The same state gives the same hash on every platform, every run.
//! * [`replay_checkpoint_hash`] — the hash of one *checkpoint*: its tick and its state hash, so a
//!   checkpoint is a self-identifying line of the bundle.
//! * [`replay_bundle_hash`] / [`replay_bundle`] — the hash of the *whole* bundle: the epoch, the
//!   kernel, the design, the committed prediction, the seeds, the result, and every checkpoint. A
//!   bundle whose any field was edited — a rating retro-fitted, a checkpoint moved, a tick
//!   deleted — has a different bundle hash, which is what makes the bundle tamper-evident.
//! * [`replay_verify`] — **the verifier**: compares the recorded checkpoint hashes against the
//!   recomputed ones and returns [`Verification::Verified`] or [`Verification::Mismatch`] with the
//!   first divergent tick. This is the function that *refuses*.
//!
//! Why this is the kernel's job and not the page's: a hash is a number, and a page-computed hash is
//! a number any page can rewrite. The bundle hash and the verifier are computed here, in the same
//! `no_std` kernel that produced the rating, folded with the same FNV-1a the rest of the project
//! uses, and pinned by [`proof_design_hash`]. A verifier given the same bundle and the same replay
//! gets the same verdict on every platform — which is the entire content of "recomputable."
//!
//! No allocation, no hidden state, no clock — the same rules every kernel module follows. The
//! checkpoint cap and the state-word cap are pinned and folded into [`proof_design_hash`], so a
//! bundle built under a different kernel is detectable.

use helicity_dmath::is_finite;

// =============================================================================================
// The pinned constants
// =============================================================================================

/// The maximum number of checkpoints a bundle may record. Pinned and folded into
/// [`proof_design_hash`]. A replay of a single mission is short; the cap is a bound, not a target.
pub const PROOF_MAX_CHECKPOINTS: usize = 32;

/// The maximum number of `f64` state words a checkpoint may hash. Pinned and folded into
/// [`proof_design_hash`]. A state vector is bounded so the hash is a fixed-size, allocation-free
/// fold over the words rather than a walk of a heap structure.
pub const PROOF_MAX_STATE_WORDS: usize = 8;

/// The domain separator folded into [`replay_state_hash`], so a state hash can never be confused
/// with a checkpoint hash or a bundle hash built from the same bits. Pinned and folded into
/// [`proof_design_hash`].
pub const PROOF_STATE_DOMAIN: u64 = 0x7072_6f6f_665f_7374;

/// The domain separator folded into [`replay_checkpoint_hash`]. Pinned and folded into
/// [`proof_design_hash`].
pub const PROOF_CHECKPOINT_DOMAIN: u64 = 0x7072_6f6f_665f_6370;

/// The domain separator folded into [`replay_bundle_hash`]. Pinned and folded into
/// [`proof_design_hash`].
pub const PROOF_BUNDLE_DOMAIN: u64 = 0x7072_6f6f_665f_6275;

/// The sentinel a refusing hash returns. A state or bundle that fails its bounds or carries a
/// non-finite value has no hash; the ABI reports this exact value so the page can tell a refusal
/// from a real hash. Pinned and folded into [`proof_design_hash`].
pub const PROOF_REFUSAL_HASH: u64 = 0xffff_ffff_ffff_fffe;

/// The FNV-1a prime, the project's standard mixer.
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// The FNV-1a offset basis.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// Mix one `u64` into the running FNV-1a hash: XOR then multiply. The project's standard fold.
fn mix(hash: &mut u64, v: u64) {
    *hash ^= v;
    *hash = hash.wrapping_mul(FNV_PRIME);
}

// =============================================================================================
// The types
// =============================================================================================

/// One checkpoint of a replay bundle: the tick it was taken at, and the hash of the simulation
/// state at that tick.
///
/// The `t_us` is the simulation time in microseconds; the `state_hash` is
/// [`replay_state_hash`] of the state at that tick. A checkpoint is a self-identifying line of the
/// bundle: its own hash ([`replay_checkpoint_hash`]) folds in both, so moving a tick or swapping a
/// state hash changes the line's identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// The simulation time of the checkpoint, in microseconds since the replay's epoch.
    pub t_us: u64,
    /// The hash of the simulation state at this tick, as [`replay_state_hash`] computes it.
    pub state_hash: u64,
}

/// The verdict of [`replay_verify`]: whether the recorded checkpoints match the recomputed ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verification {
    /// Every checkpoint's recorded hash matches the recomputed hash: the replay is the replay that
    /// produced the rating.
    Verified,
    /// The replay diverges from the bundle at a specific tick: the first tick where the recorded
    /// checkpoint does not match the recomputed one. This is the refusal — a rating is not
    /// recomputable from a replay that does not reproduce the bundle.
    Mismatch {
        /// The index of the first divergent checkpoint, in bundle order.
        tick: usize,
    },
    /// The bundle exceeds the pinned checkpoint cap, so it cannot be verified. A refusal, not a
    /// verdict: the bundle is not a valid replay credential under this kernel.
    Refused,
}

/// A complete Proof-of-Flight bundle: the pinned identity of the replay, plus its checkpoint chain
/// and the bundle's aggregate hash (CREDIBILITY.md §5.2).
///
/// Built by [`replay_bundle`]. The `bundle_hash` is [`replay_bundle_hash`] over the pinned fields
/// and every checkpoint, so editing any field — a rating retro-fitted, a checkpoint moved, a tick
/// deleted — changes the hash and makes the tampering detectable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProofBundle {
    /// The number of checkpoints in the chain.
    pub n: usize,
    /// The epoch hash: the catalog and ephemerides the replay ran against (§4.3 rule 3,
    /// epoch-scoped).
    pub epoch_hash: u64,
    /// The kernel hash: the kernel version the replay was produced by.
    pub kernel_hash: u64,
    /// The design hash: the input parameters of the design, not the mesh.
    pub design_hash: u64,
    /// The prediction hash: the committed prediction card, hashed before execution (§4.3 rule 2).
    pub prediction_hash: u64,
    /// The seeds hash: the replay's random seeds (anomaly, material scatter).
    pub seeds_hash: u64,
    /// The result hash: the outcome and its measured figures.
    pub result_hash: u64,
    /// The checkpoint chain, in tick order.
    pub checkpoints: [Checkpoint; PROOF_MAX_CHECKPOINTS],
    /// The aggregate bundle hash: [`replay_bundle_hash`] over every field above.
    pub bundle_hash: u64,
}

// =============================================================================================
// The hashing primitives
// =============================================================================================

/// The hash of a checkpoint *state*: the simulation state at one tick, folded into a `u64`.
///
/// Folds the bits of each of the first `n` state words, prefixed with [`PROOF_STATE_DOMAIN`], so
/// the hash is a pure function of the state and cannot be confused with a checkpoint or bundle
/// hash. Returns `None` — a refusal — if `n` exceeds [`PROOF_MAX_STATE_WORDS`] or any state word
/// is non-finite: a state with a poisoned word has no hash, exactly as a Pareto set with a
/// non-finite point has no hypervolume.
pub fn replay_state_hash(state: &[f64], n: usize) -> Option<u64> {
    if n > PROOF_MAX_STATE_WORDS {
        return None;
    }
    let mut hash: u64 = FNV_OFFSET;
    mix(&mut hash, PROOF_STATE_DOMAIN);
    for w in state.iter().take(n) {
        if !is_finite(*w) {
            return None;
        }
        mix(&mut hash, w.to_bits());
    }
    Some(hash)
}

/// The hash of one *checkpoint*: its tick and its state hash, folded into a single `u64` with the
/// [`PROOF_CHECKPOINT_DOMAIN`] separator.
///
/// This is the identity of a single line of the bundle. Two checkpoints with the same state hash
/// but different ticks hash differently, and a checkpoint whose state hash was swapped hashes
/// differently — which is what lets [`replay_bundle_hash`] detect a moved or edited line.
pub fn replay_checkpoint_hash(t_us: u64, state_hash: u64) -> u64 {
    let mut hash: u64 = FNV_OFFSET;
    mix(&mut hash, PROOF_CHECKPOINT_DOMAIN);
    mix(&mut hash, t_us);
    mix(&mut hash, state_hash);
    hash
}

/// The hash of a whole replay bundle: the epoch, kernel, design, prediction, seeds and result
/// hashes, plus every checkpoint's own hash, folded into a single `u64` with the
/// [`PROOF_BUNDLE_DOMAIN`] separator.
///
/// This is the tamper-evidence of the bundle (CREDIBILITY.md §5.2): editing any field — a rating
/// retro-fitted, a checkpoint's tick moved, a tick deleted, a seed changed — changes the hash.
/// Returns `None` — a refusal — if `n` exceeds [`PROOF_MAX_CHECKPOINTS`]; an over-cap bundle is not
/// a valid credential under this kernel.
// The six hash fields are the bundle's pinned identity: epoch, kernel, design, prediction, seeds,
// result. They are the bundle's own fields, not an arbitrary argument list, so the arity is
// intentional and not a sign of a function that should be split.
#[allow(clippy::too_many_arguments)]
pub fn replay_bundle_hash(
    epoch_hash: u64,
    kernel_hash: u64,
    design_hash: u64,
    prediction_hash: u64,
    seeds_hash: u64,
    result_hash: u64,
    checkpoints: &[Checkpoint],
    n: usize,
) -> Option<u64> {
    if n > PROOF_MAX_CHECKPOINTS {
        return None;
    }
    let mut hash: u64 = FNV_OFFSET;
    mix(&mut hash, PROOF_BUNDLE_DOMAIN);
    mix(&mut hash, epoch_hash);
    mix(&mut hash, kernel_hash);
    mix(&mut hash, design_hash);
    mix(&mut hash, prediction_hash);
    mix(&mut hash, seeds_hash);
    mix(&mut hash, result_hash);
    for cp in checkpoints.iter().take(n) {
        mix(&mut hash, replay_checkpoint_hash(cp.t_us, cp.state_hash));
    }
    Some(hash)
}

/// Assemble a complete [`ProofBundle`] from its pinned fields and checkpoint chain.
///
/// Copies the first `n` checkpoints into the fixed-size chain and computes the [`bundle_hash`]:
/// [`ProofBundle::bundle_hash`]. Returns `None` — a refusal — if `n` exceeds
/// [`PROOF_MAX_CHECKPOINTS`], so an over-cap bundle is never assembled into a credential.
// Same six pinned identity fields as [`replay_bundle_hash`]; the arity is the bundle's own shape.
#[allow(clippy::too_many_arguments)]
pub fn replay_bundle(
    epoch_hash: u64,
    kernel_hash: u64,
    design_hash: u64,
    prediction_hash: u64,
    seeds_hash: u64,
    result_hash: u64,
    checkpoints: &[Checkpoint],
    n: usize,
) -> Option<ProofBundle> {
    let bundle_hash = replay_bundle_hash(
        epoch_hash,
        kernel_hash,
        design_hash,
        prediction_hash,
        seeds_hash,
        result_hash,
        checkpoints,
        n,
    )?;
    let mut cp_arr = [Checkpoint {
        t_us: 0,
        state_hash: 0,
    }; PROOF_MAX_CHECKPOINTS];
    for (dst, cp) in cp_arr.iter_mut().zip(checkpoints.iter()).take(n) {
        *dst = *cp;
    }
    Some(ProofBundle {
        n,
        epoch_hash,
        kernel_hash,
        design_hash,
        prediction_hash,
        seeds_hash,
        result_hash,
        checkpoints: cp_arr,
        bundle_hash,
    })
}

// =============================================================================================
// The verifier
// =============================================================================================

/// The verifier (CREDIBILITY.md §5.3): compare the recorded checkpoint hashes against the
/// recomputed ones, and refuse on the first mismatch.
///
/// `recorded` is the checkpoint chain as the bundle records it; `recomputed` is the chain as the
/// verifier's replay produced it. Both are compared element by element — the tick *and* the state
/// hash, because a replay that reaches the same tick with a different state has diverged even if
/// the tick lines up. Returns [`Verification::Verified`] if all `n` checkpoints agree,
/// [`Verification::Mismatch`] with the index of the first divergent checkpoint otherwise, and
/// [`Verification::Refused`] if `n` exceeds [`PROOF_MAX_CHECKPOINTS`].
///
/// The first-divergent-tick reporting is the point: a verifier that merely says "mismatch" makes
/// the divergence a mystery, while one that names the tick localises it to the step that broke —
/// which is what makes a rating *auditable* rather than merely asserted.
pub fn replay_verify(recorded: &[Checkpoint], recomputed: &[Checkpoint], n: usize) -> Verification {
    if n > PROOF_MAX_CHECKPOINTS {
        return Verification::Refused;
    }
    for ((i, rec), recmp) in recorded.iter().enumerate().zip(recomputed.iter()).take(n) {
        if rec.t_us != recmp.t_us || rec.state_hash != recmp.state_hash {
            return Verification::Mismatch { tick: i };
        }
    }
    Verification::Verified
}

/// The design hash of the Proof-of-Flight constants: the checkpoint cap, the state-word cap, and
/// the three domain separators. Mixed so a bundle or verdict produced under a different cap or a
/// different separator is detectable. FNV-1a, the project's standard.
pub fn proof_design_hash() -> u64 {
    let mut hash: u64 = FNV_OFFSET;
    mix(&mut hash, PROOF_MAX_CHECKPOINTS as u64);
    mix(&mut hash, PROOF_MAX_STATE_WORDS as u64);
    mix(&mut hash, PROOF_STATE_DOMAIN);
    mix(&mut hash, PROOF_CHECKPOINT_DOMAIN);
    mix(&mut hash, PROOF_BUNDLE_DOMAIN);
    mix(&mut hash, PROOF_REFUSAL_HASH);
    hash
}
