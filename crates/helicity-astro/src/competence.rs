//! The Competence Mirror — the felt-learning-paradox fix (`GAME-DESIGN-BIBLE.md` §2.2a).
//!
//! After every point prediction, the debrief does not say "great job". It says:
//!
//! > You predicted a 42.0 s burn. Actual: 43.1 s. Error 2.6%. Across your last nine
//! > predictions, your mean error is 3.1% and your bias is +0.8% (you consistently
//! > overestimate nozzle efficiency). That bias is your next lesson.
//!
//! That is a *specific, numeric, personal* statement of growing competence. It is not praise. It
//! cannot be faked and it cannot be ground out. It is the antidote to the felt-learning paradox,
//! and it is also the seed of Esse. It costs us nothing to compute, because we already have both
//! curves.
//!
//! ## What this module is, and what it is not
//!
//! [`crate::essence`] aggregates **categorical probability** predictions — a committed probability
//! `p ∈ [0,1]` against a binary outcome — into the `E_cal` reliability curve. [`crate::mission::crps`]
//! scores an **interval** prediction. This module scores a **point** prediction: the player commits a
//! single predicted value (a burn time, a Δv, an apogee) before execution, and the actual value comes
//! back after. The mirror turns the sequence of `(predicted, actual)` pairs into the debrief's three
//! numbers: the last prediction's relative error, the mean error across the sequence, and the signed
//! bias.
//!
//! The two are complements, not competitors. Esse answers "are your probability calls calibrated?";
//! the mirror answers "are your point estimates well-calibrated, and in which direction do you lean?"
//! A player can be a perfectly calibrated probability forecaster and still systematically overestimate
//! every burn time — the mirror is what makes that visible, and the bias is what makes it a lesson
//! rather than a number.
//!
//! ## The three numbers
//!
//! For a point prediction `(predicted, actual)`:
//!
//! ```text
//! relative error = |predicted - actual| / |actual|     // always ≥ 0; how far off, relative to truth
//! signed bias    = (predicted - actual) / actual       // > 0 overestimate, < 0 underestimate
//! ```
//!
//! The error is divided by `|actual|`, not `|predicted|`, because the actual is the ground truth:
//! the question "how far off was I" is answered relative to what happened, not relative to what I
//! guessed. The bias is signed so the direction of the lean is visible — the debrief's "you
//! consistently overestimate" is the sign of the mean bias, and "that bias is your next lesson" is
//! the consequence of reading it.
//!
//! ## Refusals
//!
//! The same rule every other module follows: a degenerate or invalid input is refused, never answered
//! with a fabricated number. An empty sequence, or any prediction whose `predicted` or `actual` is
//! non-finite, or whose `actual` is zero (a relative error against a zero actual is a division by
//! zero, not a measurement), refuses the whole mirror: every computed field is `NaN`, `n` echoes the
//! input length, and `provisional` reflects it. A mirror with a poisoned entry is not a mirror — a
//! verified replay has only valid entries, and an invalid one means the input log is not a replay the
//! mirror can be computed from.

use helicity_dmath::{fabs, is_finite};

/// The minimum N before the mirror is *measured* rather than *provisional*. The bible's debrief
/// example speaks of "your last nine predictions"; below this the mean error and bias are a claim
/// about a small sample, not a measurement of a lean. Pinned, and folded into
/// [`competence_design_hash`].
pub const MIRROR_PROVISIONAL_N: usize = 9;

/// One point prediction: the value the player committed before execution, and the value that
/// actually occurred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointPrediction {
    /// The predicted value, committed before execution.
    pub predicted: f64,
    /// The actual value, measured after execution. The ground truth the prediction is scored
    /// against.
    pub actual: f64,
}

/// The Competence Mirror aggregated from a sequence of point predictions, per §2.2a.
///
/// A refusal is expressed as `NaN` in every computed field (`last_predicted`, `last_actual`,
/// `last_error`, `mean_error`, `bias`), with `n` echoing the input length, `overestimates` set to
/// `false` (a NaN bias has no sign), and `provisional` reflecting the input length. The same rule
/// every other module follows: a degenerate or invalid input is refused, never answered with a
/// fabricated number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompetenceMirror {
    /// The number of predictions the mirror was computed from.
    pub n: usize,
    /// The most recent predicted value. `NaN` if the input is empty or invalid.
    pub last_predicted: f64,
    /// The most recent actual value. `NaN` if the input is empty or invalid.
    pub last_actual: f64,
    /// The relative error of the most recent prediction: `|predicted - actual| / |actual|`.
    /// Always ≥ 0 for a valid input. `NaN` if the input is empty or invalid.
    pub last_error: f64,
    /// The mean relative error across the sequence. `NaN` if the input is empty or invalid.
    pub mean_error: f64,
    /// The signed bias: mean of `(predicted - actual) / actual`. Positive means the player
    /// overestimates; negative means underestimates. `NaN` if the input is empty or invalid.
    pub bias: f64,
    /// True when the bias is positive: the player consistently overestimates. False when the bias is
    /// zero or negative, or when the mirror was refused (a NaN bias has no sign to read).
    pub overestimates: bool,
    /// True until N ≥ [`MIRROR_PROVISIONAL_N`]: the mirror is a claim, not yet a measurement.
    pub provisional: bool,
}

/// Aggregate a sequence of point predictions into the Competence Mirror, per §2.2a.
///
/// Each prediction is a [`PointPrediction`] — the value the player committed before execution and the
/// value that actually occurred. The mirror is a **pure function of the slice**: the same
/// predictions give the same mirror on every platform, every run, which is what makes it recomputable
/// from a verified replay.
///
/// The last prediction's `(predicted, actual)` and its relative error are carried separately from the
/// aggregate, because the debrief leads with the specific ("You predicted 42.0 s. Actual: 43.1 s.
/// Error 2.6%.") and then widens to the personal ("Across your last nine predictions, your mean error
/// is 3.1% and your bias is +0.8%"). Both come from this one call, so the debrief cannot present a
/// last-prediction error that is inconsistent with the sequence it was drawn from.
///
/// **Refusals.** An empty slice, or any prediction whose `predicted` or `actual` is non-finite, or
/// whose `actual` is zero (a relative error against a zero actual is a division by zero, not a
/// measurement), refuses the whole mirror: every computed field is `NaN`, `overestimates` is `false`
/// (a NaN bias has no sign), and `n` echoes the input length and `provisional` reflects it, so the
/// refusal is visible rather than silent.
pub fn competence_mirror(predictions: &[PointPrediction]) -> CompetenceMirror {
    let n = predictions.len();
    let provisional = n < MIRROR_PROVISIONAL_N;

    // A refusal: every computed field NaN, overestimates false, n echoed, provisional set.
    let refusal = CompetenceMirror {
        n,
        last_predicted: f64::NAN,
        last_actual: f64::NAN,
        last_error: f64::NAN,
        mean_error: f64::NAN,
        bias: f64::NAN,
        overestimates: false,
        provisional,
    };
    if n == 0 {
        return refusal;
    }

    // Validate every prediction before computing anything: one poisoned entry refuses the mirror.
    for p in predictions {
        if !is_finite(p.predicted) || !is_finite(p.actual) || p.actual == 0.0 {
            return refusal;
        }
    }

    let last = predictions[n - 1];
    let last_predicted = last.predicted;
    let last_actual = last.actual;
    // Relative error of the last prediction: |p - a| / |a|. The actual is the ground truth, so the
    // error is measured against it. `fabs` of the actual guards a negative actual (well-defined
    // math, even if Δv and burn times are always positive in practice).
    let last_error = fabs(last_predicted - last_actual) / fabs(last_actual);

    let mut sum_error = 0.0f64;
    let mut sum_bias = 0.0f64;
    for p in predictions {
        // Relative error: always ≥ 0. The actual is non-zero (validated above), so the division is
        // well-defined.
        sum_error += fabs(p.predicted - p.actual) / fabs(p.actual);
        // Signed bias: (p - a) / a. Positive overestimates, negative underestimates.
        sum_bias += (p.predicted - p.actual) / p.actual;
    }

    let mean_error = sum_error / n as f64;
    let bias = sum_bias / n as f64;
    // The sign of the bias is the debrief's "you consistently overestimate". A zero bias is neither
    // over nor under, so it reads as false; a NaN bias (impossible here — validated above) would
    // also read as false, which is the correct refusal behaviour.
    let overestimates = bias > 0.0;

    CompetenceMirror {
        n,
        last_predicted,
        last_actual,
        last_error,
        mean_error,
        bias,
        overestimates,
        provisional,
    }
}

/// The deterministic design hash of the Competence Mirror's constants.
///
/// Pins the provisional threshold, so a replay bundle or an Akashi entry can detect a stale mirror
/// kernel — the same way [`crate::essence::essence_design_hash`] pins the Esse aggregation and
/// [`crate::mission::mission_design_hash`] pins the economy. A pure function: the same kernel
/// produces the same hash on every platform, every run. Folding in the pinned constant means changing
/// it changes the hash, which is the point: the mirror is a documented model, and the hash is how a
/// verifier knows which model produced a debrief.
pub fn competence_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: f64| {
        let bits = v.to_bits();
        hash ^= bits;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(MIRROR_PROVISIONAL_N as f64);
    hash
}
