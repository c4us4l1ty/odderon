//! The Epistemic Peak and the Golden Hour (GAME-DESIGN-BIBLE.md §9.5)
//!
//! `helicity_astro::epistemic` detects the session's highest-value moment and returns the
//! golden-hour lighting parameter that fires the ending choreography. The peak score is
//! `|δ| / σ × convergence × stakes × novelty` — a pure function of a session's scored missions,
//! each carrying the predicted-vs-actual pair, the player's stated uncertainty, the stakes, and a
//! divergence class for novelty. [`competence`] above aggregates point predictions into a debrief;
//! [`essence`] aggregates probability predictions into a reliability curve; this aggregates the
//! session's *best moment* into a single score and a lighting parameter.
//!
//! **Why these exports fill buffers, like the essence and competence exports.** The peak is a
//! function of an *array* of samples — a session's scored missions — and an array cannot cross the
//! ABI as a return value in a `no_std` cdylib with no allocator. So the host writes the seven
//! per-sample fields into linear memory (one array per field), these exports read them, compute,
//! and write the result back into caller-provided memory. The `unsafe` pointer reads and writes are
//! confined to this ABI boundary; the kernel module (`helicity_astro::epistemic`) is
//! `forbid(unsafe_code)` and stays a pure function of a slice. There is no hidden state: each call
//! is a pure function of the caller's buffers, which is what keeps the peak recomputable from a
//! verified replay (§9.5 — "it cannot be exploited, it fires on real δ").
//!
//! The layouts, so a host and the gate agree:
//! * `epistemic_summary` reads `n` samples from seven offsets: `pred_off, act_off, unc_off,
//! mass_off, energy_off, irr_off, class_off`, each pointing to `n` f64 in linear memory (the
//! divergence class is written as f64 and cast to u32). It writes 10 f64 to `out_off`:
//! `[n, peak_score, best_index, surprise, convergence, stakes, novelty, golden_hour,
//! threshold_crossed, provisional]` (the three booleans as 0.0/1.0). Returns 10, or 0 if any
//! read or the write was out of bounds.
//! A return of 0 means the call refused — an over-large `n` or an out-of-bounds pointer — and the
//! host must treat it as a refusal, not read a partial result. A refusal inside the kernel (an empty
//! batch, a non-finite value, or a zero uncertainty) is expressed as `NaN` in the computed fields,
//! not as a 0 — the same rule every other export follows.

/// The maximum number of samples a single peak call accepts. A session's mission log is bounded in
/// practice; beyond this the call refuses (returns 0) rather than reading past a sane bound.
const EPISTEMIC_MAX_N: usize = 256;

/// The number of f64 the summary export writes: n, peak_score, best_index, surprise, convergence,
/// stakes, novelty, golden_hour, threshold_crossed, provisional.
const EPISTEMIC_SUMMARY_FLOATS: usize = 10;

/// Read `n` epistemic samples from seven linear-memory offsets into a fixed-size stack array.
/// `None` if `n` exceeds the bound or any pointer would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee each offset points to `n` `f64` in linear memory.
fn read_epistemic_samples(
    pred_off: u32,
    act_off: u32,
    unc_off: u32,
    mass_off: u32,
    energy_off: u32,
    irr_off: u32,
    class_off: u32,
    n: u32,
) -> Option<[helicity_astro::epistemic::EpistemicSample; EPISTEMIC_MAX_N]> {
    let n = n as usize;
    if n > EPISTEMIC_MAX_N {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against EPISTEMIC_MAX_N above.
    let pred = unsafe { core::slice::from_raw_parts(pred_off as *const f64, n) };
    // SAFETY: as above.
    let act = unsafe { core::slice::from_raw_parts(act_off as *const f64, n) };
    // SAFETY: as above.
    let unc = unsafe { core::slice::from_raw_parts(unc_off as *const f64, n) };
    // SAFETY: as above.
    let mass = unsafe { core::slice::from_raw_parts(mass_off as *const f64, n) };
    // SAFETY: as above.
    let energy = unsafe { core::slice::from_raw_parts(energy_off as *const f64, n) };
    // SAFETY: as above.
    let irr = unsafe { core::slice::from_raw_parts(irr_off as *const f64, n) };
    // SAFETY: as above.
    let class = unsafe { core::slice::from_raw_parts(class_off as *const f64, n) };
    let mut arr = [helicity_astro::epistemic::EpistemicSample {
        predicted: 0.0,
        actual: 0.0,
        uncertainty: 0.0,
        mass: 0.0,
        energy: 0.0,
        irreversibility: 0.0,
        divergence_class: 0,
    }; EPISTEMIC_MAX_N];
    for i in 0..n {
        arr[i] = helicity_astro::epistemic::EpistemicSample {
            predicted: pred[i],
            actual: act[i],
            uncertainty: unc[i],
            mass: mass[i],
            energy: energy[i],
            irreversibility: irr[i],
            divergence_class: class[i] as u32,
        };
    }
    Some(arr)
}

/// The Epistemic Peak summary of a session's scored missions (§9.5).
///
/// Reads `n` samples from seven linear-memory offsets, aggregates them, and writes 10 f64 to
/// `out_off`: `[n, peak_score, best_index, surprise, convergence, stakes, novelty, golden_hour,
/// threshold_crossed, provisional]`. Returns 10 on success, 0 if `n` exceeds the bound or a
/// pointer was out of bounds.
///
/// A refusal (empty batch, a non-finite value, or a zero uncertainty) is expressed as `NaN` in the
/// computed fields, not as a 0 — the same rule every other export follows.
#[unsafe(no_mangle)]
pub extern "C" fn epistemic_summary(
    pred_off: u32,
    act_off: u32,
    unc_off: u32,
    mass_off: u32,
    energy_off: u32,
    irr_off: u32,
    class_off: u32,
    n: u32,
    out_off: u32,
) -> u32 {
    let samples = match read_epistemic_samples(
        pred_off, act_off, unc_off, mass_off, energy_off, irr_off, class_off, n,
    ) {
        Some(s) => s,
        None => return 0,
    };
    let p = helicity_astro::epistemic::epistemic_peak(&samples[..n as usize]);
    // SAFETY: the caller guarantees `out_off` points to EPISTEMIC_SUMMARY_FLOATS f64 in linear
    // memory.
    let out =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, EPISTEMIC_SUMMARY_FLOATS) };
    out[0] = p.n as f64;
    out[1] = p.peak_score;
    out[2] = p.best_index as f64;
    out[3] = p.surprise;
    out[4] = p.convergence;
    out[5] = p.stakes;
    out[6] = p.novelty;
    out[7] = p.golden_hour;
    out[8] = if p.threshold_crossed { 1.0 } else { 0.0 };
    out[9] = if p.provisional { 1.0 } else { 0.0 };
    EPISTEMIC_SUMMARY_FLOATS as u32
}

/// The deterministic design hash of the Epistemic Peak's constants.
///
/// Pins the threshold, the provisional N, the novelty decay, the convergence sigma multiplier, and
/// the golden-hour full value, so a replay bundle or an Akashi entry can detect a stale peak kernel.
/// A pure function: the same kernel produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn epistemic_design_hash() -> u64 {
    helicity_astro::epistemic::epistemic_design_hash()
}
