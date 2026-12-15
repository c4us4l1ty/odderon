//! The playable session (Block 20: §3.2, §3.3, §8)
//!
//! `helicity_astro::session` owns the session arc §3.3 makes kernel-owned rather than page-side:
//! where the player is in the arc (first contact → struggle → works → return) and whether the
//! session should end on the designed ending. The mission-loop mechanics are owned by their own
//! modules; this is the one claim that says where in the arc the player is and whether to end. It
//! is a pure function of the missions' outcomes, recomputable from the verified replay. These
//! exports are the ABI the page calls:
//!
//! * `session_arc` takes the missions flown (u32), how many met their prediction (u32), and
//! whether the epistemic peak has fired (u32: 1 = fired), and writes the `SessionArc` to
//! `out_off` as: phase (u32 at `out_off`), missions (u32 at `out_off + 4`), met (u32 at
//! `out_off + 8`), ends_session (u32 at `out_off + 12`). Returns 4 on success, 0 on refusal
//! (the page treats 0 as "no arc").
//! * `session_design_hash` pins the arc's constants (the arc-complete mission count and the four
//! phase codes).

/// The number of fields written by [`crate::session::session_arc`]: the phase, the missions, the met count, and
/// the end flag -- four u32 fields.
const SESSION_ARC_U32S: usize = 4;

/// The session arc at a session's outcomes (§3.3).
///
/// Takes the missions flown and scored (`missions`), how many met their committed prediction
/// (`met`), and whether the epistemic peak has fired (`peak_fired`: `1` = fired, `0` = not).
/// Writes the `SessionArc` to `out_off` as: phase (u32 at `out_off`), missions (u32 at
/// `out_off + 4`), met (u32 at `out_off + 8`), ends_session (u32 at `out_off + 12`). Returns 4
/// on success, 0 on refusal (the page must treat 0 as "no arc," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn session_arc(missions: u32, met: u32, peak_fired: u32, out_off: u32) -> u32 {
    let a = helicity_astro::session::session_arc(missions, met, peak_fired != 0);
    // A refusal is a refusal: the kernel returns a refused arc (an out-of-range phase code), and
    // the ABI reports 0. The arc is total over valid inputs, but the check is the contract.
    if a.is_refused() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to 16 bytes of linear memory, laid out as
    // four u32 fields at 4-byte-aligned offsets: phase (0), missions (4), met (8), ends_session
    // (12). Every offset is 4-byte aligned.
    let u_phase = unsafe { core::slice::from_raw_parts_mut(out_off as *mut u32, 1) };
    u_phase[0] = a.phase.code();
    let u_missions = unsafe { core::slice::from_raw_parts_mut((out_off + 4) as *mut u32, 1) };
    u_missions[0] = a.missions;
    let u_met = unsafe { core::slice::from_raw_parts_mut((out_off + 8) as *mut u32, 1) };
    u_met[0] = a.met;
    let u_end = unsafe { core::slice::from_raw_parts_mut((out_off + 12) as *mut u32, 1) };
    u_end[0] = u32::from(a.ends_session);
    SESSION_ARC_U32S as u32
}

/// The design hash of the session arc's constants: the arc-complete mission count and the four
/// phase codes.
#[unsafe(no_mangle)]
pub extern "C" fn session_design_hash() -> u64 {
    helicity_astro::session::session_design_hash()
}
