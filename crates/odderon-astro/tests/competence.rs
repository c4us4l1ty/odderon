//! The Competence Mirror, as measurable claims.
//!
//! `GAME-DESIGN-BIBLE.md` §2.2a names the mirror's job: after every point prediction, the debrief
//! reports the last prediction's error, the mean error across the sequence, and the signed bias —
//! a *specific, numeric, personal* statement of growing competence, the antidote to the felt-learning
//! paradox. [`odderon_astro::mission`] scores a single prediction and [`odderon_astro::essence`]
//! aggregates a career's *categorical probability* predictions; this module aggregates a career's
//! *point* predictions. The claims, each falsifiable, grouped by which part they can falsify:
//!
//! 1. **The refusals.** An empty sequence, a non-finite prediction, or a zero actual refuses the whole
//!    mirror with `NaN` — never a fabricated number. A mirror with a poisoned entry is not a mirror.
//! 2. **The three numbers match an independent computation.** The last prediction's relative error,
//!    the mean relative error, and the signed bias are each re-derived on the platform and compared
//!    against the kernel, so a kernel arithmetic error is caught rather than asserted.
//! 3. **The bias carries its sign.** Positive bias reads as overestimation, negative as
//!    underestimation, zero as neither. The debrief's "you consistently overestimate" is the sign.
//! 4. **The last prediction is carried separately.** The debrief leads with the specific ("You
//!    predicted 42.0 s. Actual: 43.1 s.") and then widens to the personal; the last prediction's
//!    numbers must be consistent with the sequence they were drawn from.
//! 5. **Provisional until N ≥ 9 (§2.2a).** The mirror is a claim below the threshold and a
//!    measurement at or above it — the bible's debrief example speaks of "your last nine predictions."
//! 6. **Determinism and recomputability.** The same predictions give the same mirror every call, and
//!    the design hash pins the mirror's constant.
//!
//! Every number quoted in a comment was computed against the same constants before being written
//! down, so a failure says which of the two disagreed.

use odderon_astro::competence::{
    competence_design_hash, competence_mirror, PointPrediction, MIRROR_PROVISIONAL_N,
};

/// The expected scalar summary of a sequence of point predictions, computed independently on the
/// platform. Returns `(last_predicted, last_actual, last_error, mean_error, bias)`.
fn expected_summary(preds: &[PointPrediction]) -> (f64, f64, f64, f64, f64) {
    let last = preds[preds.len() - 1];
    let last_error = (last.predicted - last.actual).abs() / last.actual.abs();
    let n = preds.len() as f64;
    let mut sum_error = 0.0;
    let mut sum_bias = 0.0;
    for p in preds {
        sum_error += (p.predicted - p.actual).abs() / p.actual.abs();
        sum_bias += (p.predicted - p.actual) / p.actual;
    }
    (
        last.predicted,
        last.actual,
        last_error,
        sum_error / n,
        sum_bias / n,
    )
}

/// Build a prediction from a `(predicted, actual)` pair.
const fn pred(predicted: f64, actual: f64) -> PointPrediction {
    PointPrediction { predicted, actual }
}

// -----------------------------------------------------------------------------------------------
// 1. The refusals
// -----------------------------------------------------------------------------------------------

#[test]
fn empty_sequence_is_a_refusal() {
    let m = competence_mirror(&[]);
    assert_eq!(m.n, 0);
    assert!(
        m.last_predicted.is_nan(),
        "an empty sequence has no last prediction"
    );
    assert!(m.last_actual.is_nan());
    assert!(m.last_error.is_nan());
    assert!(m.mean_error.is_nan());
    assert!(m.bias.is_nan());
    assert!(
        !m.overestimates,
        "a NaN bias has no sign, so it does not read as overestimating"
    );
    assert!(m.provisional, "an empty sequence is provisional");
}

#[test]
fn a_non_finite_prediction_refuses_the_whole_mirror() {
    // One valid prediction and one with a NaN predicted value: the mirror is refused, not averaged
    // over the valid half. A mirror with a poisoned entry is not a mirror.
    let preds = [pred(42.0, 43.1), pred(f64::NAN, 43.1)];
    let m = competence_mirror(&preds);
    assert_eq!(
        m.n, 2,
        "n echoes the input length so the refusal is visible"
    );
    assert!(
        m.last_predicted.is_nan(),
        "a poisoned entry refuses the last field"
    );
    assert!(m.last_error.is_nan());
    assert!(m.mean_error.is_nan());
    assert!(m.bias.is_nan());
    assert!(!m.overestimates);
    assert!(m.provisional, "n=2 is below the provisional threshold");
}

#[test]
fn a_non_finite_actual_refuses_the_mirror() {
    let preds = [pred(42.0, f64::NAN), pred(42.0, 43.1)];
    let m = competence_mirror(&preds);
    assert!(
        m.mean_error.is_nan(),
        "a non-finite actual refuses the mean"
    );
    assert!(m.bias.is_nan());
}

#[test]
fn a_zero_actual_refuses_the_mirror() {
    // A relative error against a zero actual is a division by zero, not a measurement. The mirror
    // refuses rather than returning an infinite error or a fabricated number.
    let preds = [pred(42.0, 0.0), pred(42.0, 43.1)];
    let m = competence_mirror(&preds);
    assert!(m.mean_error.is_nan(), "a zero actual refuses the mean");
    assert!(m.bias.is_nan());
    assert!(m.last_error.is_nan());
}

#[test]
fn a_refused_mirror_still_echoes_n() {
    // Even a fully poisoned sequence reports how many entries it was given, so the refusal is
    // visible rather than silent — the same rule the Esse rating follows.
    let preds = [pred(f64::NAN, f64::NAN), pred(1.0, 0.0), pred(2.0, 3.0)];
    let m = competence_mirror(&preds);
    assert_eq!(m.n, 3);
    assert!(m.mean_error.is_nan());
}

// --------------------------------------------------------------------------------------------
// 2. The three numbers match an independent computation
// --------------------------------------------------------------------------------------------

#[test]
fn the_three_numbers_match_an_independent_computation() {
    // A mixed, realistic sequence: predictions that overshoot and undershoot, computed against the
    // platform's own arithmetic so a kernel error is caught, not just the shape.
    let preds = [
        pred(42.0, 43.1),   // under: bias (42-43.1)/43.1
        pred(100.0, 96.0),  // over
        pred(55.0, 55.0),   // exact: zero error, zero bias contribution
        pred(80.0, 72.0),   // over
        pred(30.0, 33.0),   // under
        pred(12.0, 12.5),   // under
        pred(200.0, 195.0), // over
        pred(7.0, 7.0),     // exact
    ];
    let m = competence_mirror(&preds);
    let (lp, la, le, me, b) = expected_summary(&preds);
    assert_eq!(m.n, 8);
    assert!((m.last_predicted - lp).abs() < 1e-12, "last predicted");
    assert!((m.last_actual - la).abs() < 1e-12, "last actual");
    assert!((m.last_error - le).abs() < 1e-12, "last error");
    assert!((m.mean_error - me).abs() < 1e-12, "mean error");
    assert!((m.bias - b).abs() < 1e-12, "bias");
    assert!(
        m.provisional,
        "n=8 is below the threshold, so it is provisional"
    );
}

#[test]
fn the_bible_example_numbers_are_reproduced() {
    // The bible's debrief: "You predicted a 42.0 s burn. Actual: 43.1 s. Error 2.6%." The error is
    // |42.0 - 43.1| / 43.1 = 1.1 / 43.1 ≈ 0.02552, i.e. 2.55%, which rounds to the bible's 2.6%.
    let m = competence_mirror(&[pred(42.0, 43.1)]);
    assert_eq!(m.n, 1);
    assert_eq!(m.last_predicted, 42.0);
    assert_eq!(m.last_actual, 43.1);
    let expected_error = (42.0f64 - 43.1).abs() / 43.1f64;
    assert!((m.last_error - expected_error).abs() < 1e-12);
    // The single-prediction bias is the same signed quantity: (42.0 - 43.1) / 43.1, negative, i.e.
    // an underestimate.
    let expected_bias = (42.0f64 - 43.1) / 43.1f64;
    assert!((m.bias - expected_bias).abs() < 1e-12);
    assert!(
        !m.overestimates,
        "a negative bias is an underestimate, not an overestimate"
    );
}

#[test]
fn a_single_prediction_mirror_is_the_prediction_itself() {
    // With one prediction, the mean error and the bias are the last prediction's error and bias.
    let m = competence_mirror(&[pred(100.0, 90.0)]);
    let expected_error = (100.0f64 - 90.0).abs() / 90.0f64;
    let expected_bias = (100.0f64 - 90.0) / 90.0f64;
    assert!((m.last_error - expected_error).abs() < 1e-12);
    assert!(
        (m.mean_error - expected_error).abs() < 1e-12,
        "mean equals last for n=1"
    );
    assert!((m.bias - expected_bias).abs() < 1e-12);
    assert!(
        m.overestimates,
        "predicting 100 against an actual 90 is an overestimate"
    );
}

// ----------------------------------------------------------------------------------------------
// 3. The bias carries its sign
// ----------------------------------------------------------------------------------------------

#[test]
fn a_consistent_overestimate_reads_as_overestimating() {
    // Every prediction overshoots: every signed bias term is positive, so the mean bias is positive
    // and the mirror reads as overestimating. This is the debrief's "you consistently overestimate."
    let preds = [pred(110.0, 100.0), pred(120.0, 100.0), pred(105.0, 100.0)];
    let m = competence_mirror(&preds);
    assert!(
        m.bias > 0.0,
        "every term overshoots, so the bias is positive"
    );
    assert!(m.overestimates, "a positive bias reads as overestimating");
}

#[test]
fn a_consistent_underestimate_reads_as_not_overestimating() {
    // Every prediction undershoots: the bias is negative, so the mirror does NOT read as
    // overestimating. The sign is the lesson.
    let preds = [pred(90.0, 100.0), pred(80.0, 100.0), pred(95.0, 100.0)];
    let m = competence_mirror(&preds);
    assert!(
        m.bias < 0.0,
        "every term undershoots, so the bias is negative"
    );
    assert!(
        !m.overestimates,
        "a negative bias does not read as overestimating"
    );
}

#[test]
fn a_balanced_sequence_has_a_zero_bias() {
    // Two predictions that overshoot and undershoot by the same relative amount: the biases cancel
    // and the mean bias is zero. Zero reads as neither over nor under.
    let preds = [pred(110.0, 100.0), pred(90.0, 100.0)];
    let m = competence_mirror(&preds);
    assert!(m.bias.abs() < 1e-12, "the biases cancel");
    assert!(
        !m.overestimates,
        "a zero bias reads as neither over nor under"
    );
}

#[test]
fn the_bias_is_relative_not_absolute() {
    // The same absolute error on a small actual and a large actual gives different relative errors.
    // This is the point of dividing by the actual: a 10-unit miss on a 100-unit actual is a 10%
    // error; the same miss on a 20-unit actual is a 50% error. The mirror must reflect that.
    let small = competence_mirror(&[pred(30.0, 20.0)]);
    let large = competence_mirror(&[pred(110.0, 100.0)]);
    assert!(
        (small.last_error - 0.5).abs() < 1e-12,
        "30 vs 20 is a 50% error"
    );
    assert!(
        (large.last_error - 0.1).abs() < 1e-12,
        "110 vs 100 is a 10% error"
    );
    assert!(
        small.last_error > large.last_error,
        "the same absolute miss is a larger relative error"
    );
}

// ----------------------------------------------------------------------------------------------
// 4. The last prediction is carried separately
// ----------------------------------------------------------------------------------------------

#[test]
fn the_last_prediction_is_the_most_recent_not_the_first() {
    // The debrief leads with the most recent prediction. The last field must be the last entry,
    // not the first, so the specific opening of the debrief is current.
    let preds = [pred(10.0, 20.0), pred(42.0, 43.1), pred(99.0, 98.0)];
    let m = competence_mirror(&preds);
    assert_eq!(
        m.last_predicted, 99.0,
        "the last field is the most recent prediction"
    );
    assert_eq!(m.last_actual, 98.0);
    let expected_last_error = (99.0f64 - 98.0).abs() / 98.0f64;
    assert!((m.last_error - expected_last_error).abs() < 1e-12);
    // The aggregate is over all three, not just the last.
    assert_eq!(m.n, 3);
    let (_, _, _, me, _) = expected_summary(&preds);
    assert!(
        (m.mean_error - me).abs() < 1e-12,
        "the mean is over the whole sequence"
    );
}

// ----------------------------------------------------------------------------------------------
// 5. Provisional until N ≥ 9
// ----------------------------------------------------------------------------------------------

#[test]
fn the_mirror_is_provisional_below_the_threshold() {
    let below = vec![pred(42.0, 43.1); MIRROR_PROVISIONAL_N - 1];
    let m = competence_mirror(&below);
    assert_eq!(m.n, MIRROR_PROVISIONAL_N - 1);
    assert!(
        m.provisional,
        "one short of the threshold is still provisional"
    );
}

#[test]
fn the_mirror_is_measured_at_the_threshold() {
    let at = vec![pred(42.0, 43.1); MIRROR_PROVISIONAL_N];
    let m = competence_mirror(&at);
    assert_eq!(m.n, MIRROR_PROVISIONAL_N);
    assert!(
        !m.provisional,
        "at the threshold the mirror is a measurement"
    );
}

#[test]
fn the_provisional_threshold_is_nine() {
    // The bible's debrief example speaks of "your last nine predictions." The threshold is pinned
    // so the mirror's claim is the bible's claim, and the design hash pins it for a verifier.
    assert_eq!(MIRROR_PROVISIONAL_N, 9);
}

// ----------------------------------------------------------------------------------------------
// 6. Determinism and recomputability
// ----------------------------------------------------------------------------------------------

#[test]
fn the_mirror_is_a_pure_function_of_the_slice() {
    let preds = [pred(42.0, 43.1), pred(110.0, 100.0), pred(9.0, 10.0)];
    let a = competence_mirror(&preds);
    let b = competence_mirror(&preds);
    assert_eq!(
        a, b,
        "the same predictions give the same mirror every call"
    );
}

#[test]
fn the_design_hash_is_stable_and_pins_the_constant() {
    let a = competence_design_hash();
    let b = competence_design_hash();
    assert_eq!(a, b, "the design hash is a pure function");
    // The hash is a non-zero, finite u64 — a pinned constant folded in, not an empty fold.
    assert_ne!(a, 0, "the hash folds in the provisional threshold");
}
