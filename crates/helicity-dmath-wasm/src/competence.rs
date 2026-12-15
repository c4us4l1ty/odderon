//! The Competence Mirror (Block 9: the felt-learning-paradox fix, bible §2.2a)
//!
//! `helicity_astro::competence` aggregates a career's *point* predictions — a committed value against
//! the value that actually occurred — into the debrief's three numbers: the last prediction's
//! relative error, the mean error, and the signed bias. [`essence`] above aggregates *categorical
//! probability* predictions into the `E_cal` curve; this is its continuous counterpart. The two answer
//! different questions: Esse asks "are your probability calls calibrated?", the mirror asks "are your
//! point estimates calibrated, and in which direction do you lean?"
//!
//! **Why these exports fill buffers, like the essence exports.** The mirror is a function of an
//! *array* — a career's point-prediction log — and an array cannot cross the ABI as a return value in
//! a `no_std` cdylib with no allocator. So the host writes the `(predicted, actual)` pairs into linear
//! memory and these exports read them, compute, and write the result back into caller-provided memory.
//! The `unsafe` pointer reads and writes are confined to this ABI boundary; the kernel module
//! (`helicity_astro::competence`) is `forbid(unsafe_code)` and stays a pure function of a slice. There
//! is no hidden state: each call is a pure function of the caller's buffer, which is what keeps the
//! debrief recomputable from a verified replay (§2.2a — "it costs us nothing to compute, because we
//! already have both curves").
//!
//! The layouts, so a host and the gate agree:
//! * `competence_summary` writes 8 f64: `[n, last_predicted, last_actual, last_error, mean_error,
//! bias, overestimates, provisional]` (the two booleans as 0.0/1.0). Returns 8, or 0 if the read
//! or write was out of bounds.
//! A return of 0 means the call refused — an over-large `n` or an out-of-bounds pointer — and the
//! host must treat it as a refusal, not read a partial result. A refusal inside the kernel (an empty
//! log, a poisoned prediction, or a zero actual) is expressed as `NaN` in the computed fields, not as
//! a 0 — the same rule every other export follows.

/// The maximum number of point predictions a single mirror call accepts. A career log is bounded in
/// practice; beyond this the call refuses (returns 0) rather than reading past a sane bound.
const COMPETENCE_MAX_N: usize = 256;

/// The number of f64 the summary export writes: n, last_predicted, last_actual, last_error,
/// mean_error, bias, overestimates, provisional.
const COMPETENCE_SUMMARY_FLOATS: usize = 8;

/// Read `n` `(predicted, actual)` pairs from linear memory at `pred_off` / `act_off` into a fixed-size
/// stack array. `None` if `n` exceeds the bound or the pointers would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee `pred_off` points to `n` `f64` and `act_off` to `n` `f64` in linear
/// memory.
fn read_point_predictions(
    pred_off: u32,
    act_off: u32,
    n: u32,
) -> Option<[(f64, f64); COMPETENCE_MAX_N]> {
    let n = n as usize;
    if n > COMPETENCE_MAX_N {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against COMPETENCE_MAX_N above.
    let pred = unsafe { core::slice::from_raw_parts(pred_off as *const f64, n) };
    // SAFETY: as above, for the actual values.
    let act = unsafe { core::slice::from_raw_parts(act_off as *const f64, n) };
    let mut arr = [(0.0f64, 0.0f64); COMPETENCE_MAX_N];
    for i in 0..n {
        arr[i] = (pred[i], act[i]);
    }
    Some(arr)
}

/// The Competence Mirror summary of a career's point predictions (§2.2a).
///
/// Reads `n` `(predicted, actual)` pairs from linear memory at `pred_off` / `act_off`, aggregates
/// them, and writes 8 f64 to `out_off`: `[n, last_predicted, last_actual, last_error, mean_error,
/// bias, overestimates, provisional]`. Returns 8 on success, 0 if `n` exceeds the bound or a pointer
/// was out of bounds.
///
/// A refusal (empty log or a poisoned prediction) is expressed as `NaN` in the computed fields, not
/// as a 0 — the same rule every other export follows.
#[unsafe(no_mangle)]
pub extern "C" fn competence_summary(pred_off: u32, act_off: u32, n: u32, out_off: u32) -> u32 {
    let pairs = match read_point_predictions(pred_off, act_off, n) {
        Some(p) => p,
        None => return 0,
    };
    let preds: [helicity_astro::competence::PointPrediction; COMPETENCE_MAX_N] =
        core::array::from_fn(|i| helicity_astro::competence::PointPrediction {
            predicted: pairs[i].0,
            actual: pairs[i].1,
        });
    let m = helicity_astro::competence::competence_mirror(&preds[..n as usize]);
    // SAFETY: the caller guarantees `out_off` points to COMPETENCE_SUMMARY_FLOATS f64 in linear
    // memory.
    let out =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, COMPETENCE_SUMMARY_FLOATS) };
    out[0] = m.n as f64;
    out[1] = m.last_predicted;
    out[2] = m.last_actual;
    out[3] = m.last_error;
    out[4] = m.mean_error;
    out[5] = m.bias;
    out[6] = if m.overestimates { 1.0 } else { 0.0 };
    out[7] = if m.provisional { 1.0 } else { 0.0 };
    COMPETENCE_SUMMARY_FLOATS as u32
}

/// The deterministic design hash of the Competence Mirror's constants.
///
/// Pins the provisional threshold, so a replay bundle or an Akashi entry can detect a stale mirror
/// kernel. A pure function: the same kernel produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn competence_design_hash() -> u64 {
    helicity_astro::competence::competence_design_hash()
}
