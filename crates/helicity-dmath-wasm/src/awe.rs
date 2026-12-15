//! Awe budgeting (Block 19: §10)
//!
//! `helicity_astro::awe` owns the awe model §10 makes kernel-owned rather than page-side: the budget
//! (rationed by act), the contrast (the mechanism that makes the sky large), the earned overview,
//! and the awe value (a function of contrast and source, never a fake number). These exports are
//! the ABI the page calls:
//!
//! * `awe_verdict` takes the session's awe state — the designed events spent in the current act
//! (u32), whether the player is in the room (u32: 1 = present), whether the sky is visible
//! (u32: 1 = present), and how many times the room has been returned to (u32) — and writes the
//! `AweVerdict` to `out_off` as: contrast (f64 at `out_off`), awe_value (f64 at `out_off + 8`),
//! permits_designed (u32 at `out_off + 16`), designed_spent (u32 at `out_off + 20`),
//! overview_earned (u32 at `out_off + 24`). The two f64 fields are written first, 8-byte
//! aligned, then the three u32 fields — the alignment discipline every other export follows.
//! Returns 5 on success, 0 on refusal (the page treats 0 as "no verdict").
//! * `awe_design_hash` pins the awe model's constants (the designed-per-act cap, the contrast
//! values, the overview threshold, and the found multiplier).

/// The number of fields written by [`crate::awe::awe_verdict`]: the contrast (f64), the two budget fields
/// (u32 each), the overview flag (u32), and the awe value (f64).
const AWE_VERDICT_FLOATS: usize = 2;

const AWE_VERDICT_U32S: usize = 3;

/// The full awe verdict at a session's awe state, §10.
///
/// Takes the designed events spent in the current act (`designed_spent`), whether the player is in
/// the cramped room (`room_present`: `1` = present, `0` = absent), whether the sky is visible
/// (`sky_present`: `1` = present, `0` = absent), and how many times the room has been returned to
/// (`room_returns`). Writes the `AweVerdict` to `out_off` as: contrast (f64 at `out_off`),
/// awe_value (f64 at `out_off + 8`), permits_designed (u32 at `out_off + 16`), designed_spent
/// (u32 at `out_off + 20`), overview_earned (u32 at `out_off + 24`). The two f64 fields are
/// written first, 8-byte aligned, then the three u32 fields. Returns 5 on success, 0 on refusal
/// (the page must treat 0 as "no verdict," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn awe_verdict(
    designed_spent: u32,
    room_present: u32,
    sky_present: u32,
    room_returns: u32,
    out_off: u32,
) -> u32 {
    let v = helicity_astro::awe::awe_verdict(
        designed_spent,
        room_present != 0,
        sky_present != 0,
        room_returns,
    );
    // A refusal is a refusal: the kernel returns a refused verdict (non-finite contrast or value),
    // and the ABI reports 0. The verdict is total over valid inputs, but the check is the contract.
    if v.is_refused() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to 28 bytes of linear memory, laid out as:
    // contrast (f64 at byte 0), awe_value (f64 at byte 8), permits_designed (u32 at byte 16),
    // designed_spent (u32 at byte 20), overview_earned (u32 at byte 24). The two f64 fields sit at
    // 8-byte-aligned offsets and the three u32 fields at 4-byte-aligned offsets, so every
    // `from_raw_parts_mut` here is properly aligned.
    let f_contrast = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, 1) };
    f_contrast[0] = v.contrast;
    let f_awe = unsafe { core::slice::from_raw_parts_mut((out_off + 8) as *mut f64, 1) };
    f_awe[0] = v.awe_value;
    let u_permits = unsafe { core::slice::from_raw_parts_mut((out_off + 16) as *mut u32, 1) };
    u_permits[0] = u32::from(v.budget.permits_designed);
    let u_spent = unsafe { core::slice::from_raw_parts_mut((out_off + 20) as *mut u32, 1) };
    u_spent[0] = v.budget.designed_spent;
    let u_overview = unsafe { core::slice::from_raw_parts_mut((out_off + 24) as *mut u32, 1) };
    u_overview[0] = u32::from(v.overview_earned);
    // 5 = the two f64 fields plus the three u32 fields.
    (AWE_VERDICT_FLOATS + AWE_VERDICT_U32S) as u32
}

/// The design hash of the awe model's constants: the designed-per-act cap, the contrast values,
/// the overview threshold, the found multiplier, and the event cap.
#[unsafe(no_mangle)]
pub extern "C" fn awe_design_hash() -> u64 {
    helicity_astro::awe::awe_design_hash()
}
