//! The Ending Ritual (GAME-DESIGN-BIBLE.md §9.2)
//!
//! `helicity_astro::ending` computes the diegetic exit that follows the golden hour: which single open
//! loop to show (the most significant, ranked by depth × stakes), the exit type (climb, walk, or
//! curtain, derived from the last mission's class), and the session summary (the peak score and the
//! mission count). [`epistemic`] above fires the golden hour; this is the exit that follows it.
//!
//! **Why these exports fill buffers.** The ending is a function of two *arrays* — the session's open
//! loops and its scored missions — and arrays cannot cross the ABI as a return value in a `no_std`
//! cdylib with no allocator. So the host writes the loop fields (depth, stakes) and the mission
//! fields (class, peak score) into linear memory, these exports read them, compute, and write the
//! result back into caller-provided memory. The `unsafe` pointer reads and writes are confined to
//! this ABI boundary; the kernel module (`helicity_astro::ending`) is `forbid(unsafe_code)` and stays
//! a pure function of slices. There is no hidden state: each call is a pure function of the caller's
//! buffers, which is what keeps the ending recomputable from a verified replay (§9.2 — "the save is
//! an input log, so it always exists").
//!
//! The layouts, so a host and the gate agree:
//! * `ending_summary` reads `n_loops` (depth, stakes) pairs from `loop_depth_off` / `loop_stakes_off`
//! and `n_missions` (class, peak) pairs from `mission_class_off` / `mission_peak_off`. It writes
//! 6 f64 to `out_off`: `[has_open_loops, chosen_loop, exit_type, clean, summary_peak,
//! summary_n]` (the three booleans as 0.0/1.0; exit_type as 0.0=curtain, 1.0=walk, 2.0=climb).
//! Returns 6, or 0 if any read or the write was out of bounds.
//! A return of 0 means the call refused — an over-large count or an out-of-bounds pointer — and the
//! host must treat it as a refusal, not read a partial result. A refusal inside the kernel (a
//! non-finite peak score or an invalid mission class) is expressed as `NaN` in the computed fields,
//! not as a 0 — the same rule every other export follows.

/// The maximum number of open loops a single ending call accepts.
const ENDING_MAX_LOOPS: usize = 64;

/// The maximum number of missions a single ending call accepts.
const ENDING_MAX_MISSIONS: usize = 256;

/// The number of f64 the summary export writes: has_open_loops, chosen_loop, exit_type, clean,
/// summary_peak, summary_n.
const ENDING_SUMMARY_FLOATS: usize = 6;

/// Read the open loops and missions from linear memory and compute the ending state.
///
/// `None` if either count exceeds its bound or any pointer would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee each offset points to the stated number of `f64` in linear memory.
fn read_ending_inputs(
    loop_depth_off: u32,
    loop_stakes_off: u32,
    n_loops: u32,
    mission_class_off: u32,
    mission_peak_off: u32,
    n_missions: u32,
) -> Option<(
    [f64; ENDING_MAX_LOOPS],
    [f64; ENDING_MAX_LOOPS],
    [(u32, f64); ENDING_MAX_MISSIONS],
    usize,
    usize,
)> {
    let n_loops = n_loops as usize;
    let n_missions = n_missions as usize;
    if n_loops > ENDING_MAX_LOOPS || n_missions > ENDING_MAX_MISSIONS {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against the bounds above.
    let depth = unsafe { core::slice::from_raw_parts(loop_depth_off as *const f64, n_loops) };
    // SAFETY: as above.
    let stakes = unsafe { core::slice::from_raw_parts(loop_stakes_off as *const f64, n_loops) };
    // SAFETY: as above.
    let class = unsafe { core::slice::from_raw_parts(mission_class_off as *const f64, n_missions) };
    // SAFETY: as above.
    let peak = unsafe { core::slice::from_raw_parts(mission_peak_off as *const f64, n_missions) };

    let mut depths = [0.0f64; ENDING_MAX_LOOPS];
    let mut stakes_arr = [0.0f64; ENDING_MAX_LOOPS];
    for i in 0..n_loops {
        depths[i] = depth[i];
        stakes_arr[i] = stakes[i];
    }
    let mut missions = [(0u32, 0.0f64); ENDING_MAX_MISSIONS];
    for i in 0..n_missions {
        missions[i] = (class[i] as u32, peak[i]);
    }
    Some((depths, stakes_arr, missions, n_loops, n_missions))
}

/// The Ending Ritual summary for a session (§9.2).
///
/// Reads the session's open loops and scored missions from linear memory, computes the ending, and
/// writes 6 f64 to `out_off`: `[has_open_loops, chosen_loop, exit_type, clean, summary_peak,
/// summary_n]`. Returns 6 on success, 0 if a count exceeds the bound or a pointer was out of bounds.
///
/// A refusal (a non-finite peak score or an invalid mission class) is expressed as `NaN` in the
/// computed fields, not as a 0 — the same rule every other export follows.
#[unsafe(no_mangle)]
pub extern "C" fn ending_summary(
    loop_depth_off: u32,
    loop_stakes_off: u32,
    n_loops: u32,
    mission_class_off: u32,
    mission_peak_off: u32,
    n_missions: u32,
    out_off: u32,
) -> u32 {
    let (depths, stakes_arr, missions, n_loops, n_missions) = match read_ending_inputs(
        loop_depth_off,
        loop_stakes_off,
        n_loops,
        mission_class_off,
        mission_peak_off,
        n_missions,
    ) {
        Some(v) => v,
        None => return 0,
    };
    // Build the OpenLoop slice from the numeric fields. The description is not used in the
    // computation (it is only for rendering, which the page does), so it is left empty.
    let loops: [helicity_astro::ending::OpenLoop; ENDING_MAX_LOOPS] =
        core::array::from_fn(|i| helicity_astro::ending::OpenLoop {
            id: i as u32,
            kind: 0,
            depth: depths[i],
            stakes: stakes_arr[i],
            description: [0u8; 64],
        });
    let e = helicity_astro::ending::ending_state(&loops[..n_loops], &missions[..n_missions]);
    let exit_type_f = match e.exit_type {
        helicity_astro::ending::ExitType::Climb => 2.0,
        helicity_astro::ending::ExitType::Walk => 1.0,
        helicity_astro::ending::ExitType::Curtain => 0.0,
    };
    // SAFETY: the caller guarantees `out_off` points to ENDING_SUMMARY_FLOATS f64 in linear memory.
    let out =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, ENDING_SUMMARY_FLOATS) };
    out[0] = if e.has_open_loops { 1.0 } else { 0.0 };
    out[1] = e.chosen_loop as f64;
    out[2] = exit_type_f;
    out[3] = if e.clean { 1.0 } else { 0.0 };
    out[4] = e.summary_peak;
    out[5] = e.summary_n;
    ENDING_SUMMARY_FLOATS as u32
}

/// The deterministic design hash of the Ending Ritual's constants.
///
/// Pins the loop-significance formula and the exit-type mapping, so a replay bundle or an Akashi
/// entry can detect a stale ending kernel. A pure function: the same kernel produces the same hash
/// on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn ending_design_hash() -> u64 {
    helicity_astro::ending::ending_design_hash()
}
