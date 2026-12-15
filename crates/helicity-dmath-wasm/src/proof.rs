//! The Proof-of-Flight verifier (Block 14: the replay bundle, CREDIBILITY.md §5, §4.3 rule 4)
//!
//! `helicity_astro::proof` hashes a replay's checkpoint states and verifies a bundle, refusing on
//! the first divergent tick. It is the kernel half of §4.3 rule 4 ("Anyone can download the input
//! log and re-simulate"): the bundle hash and the verifier are computed here, in the same `no_std`
//! kernel that produced the rating, so a verifier given the same bundle and replay gets the same
//! verdict on every platform. These exports are the ABI the page calls:
//!
//! * `replay_state_hash` reads `n` state words from linear memory and returns their hash, or
//! `PROOF_REFUSAL_HASH` if `n` exceeds the cap or any word is non-finite.
//! * `replay_checkpoint_hash` folds a tick and a state hash into one checkpoint identity.
//! * `replay_bundle_hash` reads `n` checkpoints (each `t_us`, `state_hash`, 16 bytes) from
//! `cp_off` and folds them with the six pinned bundle fields into the bundle hash, or
//! `PROOF_REFUSAL_HASH` if `n` exceeds the cap.
//! * `replay_verify` compares `n` recorded checkpoints (from `rec_off`) against `n` recomputed
//! checkpoints (from `recmp_off`): returns 1 if they agree (Verified), 0 if they diverge (and
//! writes the first divergent tick to `out_tick_off` as a u32), or -1 if `n` exceeds the cap
//! (Refused).
//! * `proof_design_hash` pins the verifier's constants.

/// The maximum number of checkpoints the verifier exports accept, mirroring the kernel's cap.
const PROOF_MAX_CHECKPOINTS_WASM: usize = helicity_astro::proof::PROOF_MAX_CHECKPOINTS;

/// Read `n` checkpoints from linear memory. Each checkpoint is two `u64` (16 bytes): `t_us` then
/// `state_hash`. Returns `None` if `n` exceeds the cap.
fn read_proof_checkpoints(
    cp_off: u32,
    n: u32,
) -> Option<[helicity_astro::proof::Checkpoint; PROOF_MAX_CHECKPOINTS_WASM]> {
    let n = n as usize;
    if n > PROOF_MAX_CHECKPOINTS_WASM {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against PROOF_MAX_CHECKPOINTS_WASM above;
    // each checkpoint is two u64, so the slice is n * 16 bytes.
    let raw = unsafe { core::slice::from_raw_parts(cp_off as *const u64, n * 2) };
    let mut arr = [helicity_astro::proof::Checkpoint {
        t_us: 0,
        state_hash: 0,
    }; PROOF_MAX_CHECKPOINTS_WASM];
    for i in 0..n {
        arr[i] = helicity_astro::proof::Checkpoint {
            t_us: raw[2 * i],
            state_hash: raw[2 * i + 1],
        };
    }
    Some(arr)
}

/// The hash of a checkpoint state read from linear memory. Returns the hash, or
/// `PROOF_REFUSAL_HASH` if `n` exceeds the cap or any word is non-finite.
#[unsafe(no_mangle)]
pub extern "C" fn replay_state_hash(state_off: u32, n: u32) -> u64 {
    let n = n as usize;
    if n > helicity_astro::proof::PROOF_MAX_STATE_WORDS {
        return helicity_astro::proof::PROOF_REFUSAL_HASH;
    }
    // SAFETY: bounded by the caller's guarantee, checked against PROOF_MAX_STATE_WORDS above.
    let state = unsafe { core::slice::from_raw_parts(state_off as *const f64, n) };
    match helicity_astro::proof::replay_state_hash(state, n) {
        Some(h) => h,
        None => helicity_astro::proof::PROOF_REFUSAL_HASH,
    }
}

/// Fold a tick and a state hash into one checkpoint identity.
#[unsafe(no_mangle)]
pub extern "C" fn replay_checkpoint_hash(t_us: u64, state_hash: u64) -> u64 {
    helicity_astro::proof::replay_checkpoint_hash(t_us, state_hash)
}

/// The hash of a whole replay bundle. Reads `n` checkpoints from `cp_off` and folds them with the
/// six pinned fields. Returns the bundle hash, or `PROOF_REFUSAL_HASH` if `n` exceeds the cap.
#[unsafe(no_mangle)]
pub extern "C" fn replay_bundle_hash(
    epoch_hash: u64,
    kernel_hash: u64,
    design_hash: u64,
    prediction_hash: u64,
    seeds_hash: u64,
    result_hash: u64,
    cp_off: u32,
    n: u32,
) -> u64 {
    let checkpoints = match read_proof_checkpoints(cp_off, n) {
        Some(c) => c,
        None => return helicity_astro::proof::PROOF_REFUSAL_HASH,
    };
    let n = n as usize;
    match helicity_astro::proof::replay_bundle_hash(
        epoch_hash,
        kernel_hash,
        design_hash,
        prediction_hash,
        seeds_hash,
        result_hash,
        &checkpoints[..n],
        n,
    ) {
        Some(h) => h,
        None => helicity_astro::proof::PROOF_REFUSAL_HASH,
    }
}

/// The verifier: compare `n` recorded checkpoints against `n` recomputed ones.
///
/// Returns 1 if they agree (Verified), 0 if they diverge at a tick (and writes that tick to
/// `out_tick_off` as a u32, when `out_tick_off` is non-zero), or -1 if `n` exceeds the cap
/// (Refused).
#[unsafe(no_mangle)]
pub extern "C" fn replay_verify(rec_off: u32, recmp_off: u32, n: u32, out_tick_off: u32) -> i32 {
    if n as usize > PROOF_MAX_CHECKPOINTS_WASM {
        return -1;
    }
    let recorded = match read_proof_checkpoints(rec_off, n) {
        Some(c) => c,
        None => return -1,
    };
    let recomputed = match read_proof_checkpoints(recmp_off, n) {
        Some(c) => c,
        None => return -1,
    };
    let n = n as usize;
    match helicity_astro::proof::replay_verify(&recorded[..n], &recomputed[..n], n) {
        helicity_astro::proof::Verification::Verified => 1,
        helicity_astro::proof::Verification::Refused => -1,
        helicity_astro::proof::Verification::Mismatch { tick } => {
            if out_tick_off != 0 {
                // SAFETY: the caller guarantees `out_tick_off` points to one u32 in linear memory.
                unsafe {
                    *(out_tick_off as *mut u32) = tick as u32;
                }
            }
            0
        }
    }
}

/// The design hash of the Proof-of-Flight constants: the checkpoint cap, the state-word cap, and
/// the domain separators.
#[unsafe(no_mangle)]
pub extern "C" fn proof_design_hash() -> u64 {
    helicity_astro::proof::proof_design_hash()
}
