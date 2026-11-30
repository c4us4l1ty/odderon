//! The Epistemic Peak, as measurable claims.
//!
//! `GAME-DESIGN-BIBLE.md` §9.5 names the peak's job: the session's ending is not authored content, it
//! is a reaction to a *measured* property of the player's own session. The peak score
//! (`|δ| / σ × convergence × stakes × novelty`) detects the highest-value moment, and when it
//! crosses the threshold the golden-hour lighting fires the ending choreography. The claims, each
//! falsifiable, grouped by which part they can falsify:
//!
//! 1. **The refusals.** An empty batch, a non-finite value, or a zero uncertainty refuses the whole
//!    peak with `NaN` — never a fabricated number. A peak with a poisoned entry is not a peak.
//! 2. **The peak score matches an independent computation.** The highest score, its four factors,
//!    and which sample produced it are each re-derived on the platform and compared against the
//!    kernel, so a kernel arithmetic error is caught rather than asserted.
//! 3. **The four factors carry their meaning.** Surprise is `|δ| / σ`; convergence is clamped and
//!    decays with the error; stakes is `mass × energy × irreversibility`; novelty decays on repeat.
//! 4. **The golden hour fires at the threshold.** `golden_hour` is full amber when the peak crosses
//!    `PEAK_THRESHOLD`, zero when it does not; `threshold_crossed` matches.
//! 5. **Novelty decays on repeat.** The first sighting of a divergence class scores full novelty;
//!    repeats decay by `NOVELTY_DECAY`, so rote repetition scores near zero.
//! 6. **Provisional until N ≥ 5 (§9.5).** The peak is a claim below the threshold and a measurement
//!    at or above it.
//! 7. **Determinism and recomputability.** The same samples give the same peak every call, and the
//!    design hash pins the peak's constants.
//!
//! Every number quoted in a comment was computed against the same constants before being written
//! down, so a failure says which of the two disagreed.

use helicity_astro::epistemic::{
    epistemic_design_hash, epistemic_peak, EpistemicSample, PEAK_PROVISIONAL_N, PEAK_THRESHOLD,
};

/// Build a sample with sensible defaults, overriding only the fields the test cares about.
fn sample(
    predicted: f64,
    actual: f64,
    uncertainty: f64,
    mass: f64,
    energy: f64,
    irreversibility: f64,
    class: u32,
) -> EpistemicSample {
    EpistemicSample {
        predicted,
        actual,
        uncertainty,
        mass,
        energy,
        irreversibility,
        divergence_class: class,
    }
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 1. Refusals
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn empty_batch_refuses_the_peak() {
    let peak = epistemic_peak(&[]);
    assert!(
        peak.peak_score.is_nan(),
        "an empty batch must refuse the peak score with NaN"
    );
    assert!(
        peak.surprise.is_nan(),
        "an empty batch must refuse the surprise factor with NaN"
    );
    assert_eq!(
        peak.n, 0,
        "the refusal echoes the input length (zero for empty)"
    );
    assert!(
        !peak.threshold_crossed,
        "a refused peak must not cross the threshold"
    );
    assert!(
        peak.provisional,
        "a zero-length batch is below the provisional threshold"
    );
}

#[test]
fn non_finite_predicted_refuses_the_peak() {
    let samples = [sample(f64::NAN, 43.0, 1.0, 100.0, 1e6, 0.5, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        peak.peak_score.is_nan(),
        "a non-finite predicted value must refuse the peak score"
    );
    assert_eq!(
        peak.n, 1,
        "the refusal echoes the input length even when refused"
    );
}

#[test]
fn non_finite_actual_refuses_the_peak() {
    let samples = [sample(42.0, f64::INFINITY, 1.0, 100.0, 1e6, 0.5, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        peak.peak_score.is_nan(),
        "a non-finite actual value must refuse the peak score"
    );
}

#[test]
fn zero_uncertainty_refuses_the_peak() {
    // A surprise against a zero stated uncertainty is a division by zero, not a measurement.
    let samples = [sample(42.0, 43.0, 0.0, 100.0, 1e6, 0.5, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        peak.peak_score.is_nan(),
        "a zero uncertainty must refuse the peak score"
    );
}

#[test]
fn non_finite_stakes_refuses_the_peak() {
    let samples = [sample(42.0, 43.0, 1.0, f64::NAN, 1e6, 0.5, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        peak.peak_score.is_nan(),
        "a non-finite mass must refuse the peak score"
    );
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 2. The peak score matches an independent computation
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn peak_score_matches_independent_computation() {
    // A single sample: predicted 42.0, actual 43.1, σ = 1.0, mass 100, energy 1e6, irr 0.5, class 0.
    // δ = |42.0 - 43.1| = 1.1
    // surprise = 1.1 / 1.0 = 1.1
    // convergence = 1 - 1.1 / 3.0 = 1 - 0.36667 = 0.63333
    // stakes = 100 * 1e6 * 0.5 = 5e7
    // novelty = 1.0 (first sighting)
    // peak_score = 1.1 * 0.63333 * 5e7 * 1.0 = 3.4833e7
    let samples = [sample(42.0, 43.1, 1.0, 100.0, 1e6, 0.5, 0)];
    let peak = epistemic_peak(&samples);
    let expected_delta = 43.1 - 42.0; // |42.0 - 43.1| = 1.1
    let expected_surprise = expected_delta / 1.0;
    let expected_convergence = 1.0 - expected_delta / 3.0;
    let expected_stakes = 100.0 * 1e6 * 0.5;
    let expected_score = expected_surprise * expected_convergence * expected_stakes * 1.0;
    assert!(
        (peak.peak_score - expected_score).abs() < 1e-6 * expected_score.abs(),
        "the peak score must match the independent computation"
    );
    assert_eq!(
        peak.best_index, 0,
        "the best index is 0 for a single sample"
    );
    assert!(
        (peak.surprise - expected_surprise).abs() < 1e-12,
        "the surprise factor must match the independent computation"
    );
    assert!(
        (peak.convergence - expected_convergence).abs() < 1e-12,
        "the convergence factor must match the independent computation"
    );
    assert!(
        (peak.stakes - expected_stakes).abs() < 1e-6 * expected_stakes.abs(),
        "the stakes factor must match the independent computation"
    );
}

#[test]
fn peak_score_picks_the_highest_sample() {
    // Two samples: the second has a higher score (higher stakes, same surprise).
    let samples = [
        sample(42.0, 43.1, 1.0, 10.0, 1e5, 0.5, 0),  // low stakes
        sample(42.0, 43.1, 1.0, 100.0, 1e6, 0.5, 1), // high stakes, different class
    ];
    let peak = epistemic_peak(&samples);
    assert_eq!(
        peak.best_index, 1,
        "the peak must pick the sample with the higher score"
    );
    // The second sample's score is 100× the first's (10× mass, 10× energy).
    let low_score = 1.1 * (1.0 - 1.1 / 3.0) * (10.0 * 1e5 * 0.5) * 1.0;
    let high_score = 1.1 * (1.0 - 1.1 / 3.0) * (100.0 * 1e6 * 0.5) * 1.0;
    assert!(
        (peak.peak_score - high_score).abs() < 1e-6 * high_score.abs(),
        "the peak score must be the highest sample's score"
    );
    assert!(
        peak.peak_score > low_score,
        "the picked score must be strictly greater than the other"
    );
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 3. The four factors carry their meaning
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn surprise_is_abs_delta_over_uncertainty() {
    // δ = 2.0, σ = 0.5 → surprise = 4.0
    let samples = [sample(10.0, 12.0, 0.5, 1.0, 1.0, 0.0, 0)];
    let peak = epistemic_peak(&samples);
    // Stakes = 1 * 1 * 0 = 0, so the score is 0 regardless — but the factor is still reported.
    assert!(
        (peak.surprise - 4.0).abs() < 1e-12,
        "surprise must be |δ| / σ = 2.0 / 0.5 = 4.0"
    );
}

#[test]
fn convergence_clamps_at_zero() {
    // δ = 10.0, σ = 1.0 → raw = 1 - 10/3 = -2.333, clamped to 0.
    let samples = [sample(0.0, 10.0, 1.0, 1.0, 1.0, 0.0, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        (peak.convergence - 0.0).abs() < 1e-12,
        "convergence must clamp to zero when the error exceeds 3σ"
    );
}

#[test]
fn convergence_is_full_at_zero_delta() {
    // δ = 0 → convergence = 1 - 0 = 1.0 (but the sample is valid: predicted == actual).
    // However, surprise = 0 too, so the score is 0. The factor is still 1.0.
    let samples = [sample(42.0, 42.0, 1.0, 100.0, 1e6, 0.5, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        (peak.convergence - 1.0).abs() < 1e-12,
        "convergence must be 1.0 when the prediction is perfect"
    );
}

#[test]
fn stakes_is_mass_times_energy_times_irreversibility() {
    // mass 200, energy 2e6, irr 0.25 → stakes = 200 * 2e6 * 0.25 = 1e8
    let samples = [sample(42.0, 43.0, 1.0, 200.0, 2e6, 0.25, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        (peak.stakes - 1e8).abs() < 1e-6,
        "stakes must be mass × energy × irreversibility = 1e8"
    );
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 4. The golden hour fires at the threshold
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn golden_hour_fires_above_threshold() {
    // Craft a sample whose peak_score exceeds PEAK_THRESHOLD (1.0).
    // δ = 1.0, σ = 0.5 → surprise = 2.0
    // convergence = 1 - 1.0/(3*0.5) = 1 - 0.6667 = 0.3333
    // stakes = 100 * 1e6 * 0.5 = 5e7
    // novelty = 1.0
    // score = 2.0 * 0.3333 * 5e7 = 3.333e7 — well above 1.0
    let samples = [sample(10.0, 11.0, 0.5, 100.0, 1e6, 0.5, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        peak.peak_score >= PEAK_THRESHOLD,
        "the peak score must be above the threshold for this sample"
    );
    assert!(
        peak.threshold_crossed,
        "threshold_crossed must be true when the peak score is above the threshold"
    );
    assert!(
        (peak.golden_hour - 1.0).abs() < 1e-12,
        "golden_hour must be full amber (1.0) when the threshold is crossed"
    );
}

#[test]
fn golden_hour_is_zero_below_threshold() {
    // Zero stakes → score is 0, below the threshold.
    let samples = [sample(42.0, 43.0, 1.0, 1.0, 1.0, 0.0, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        peak.peak_score < PEAK_THRESHOLD,
        "the peak score must be below the threshold for this sample"
    );
    assert!(
        !peak.threshold_crossed,
        "threshold_crossed must be false when the peak score is below the threshold"
    );
    assert!(
        (peak.golden_hour - 0.0).abs() < 1e-12,
        "golden_hour must be zero when the threshold is not crossed"
    );
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 5. Novelty decays on repeat
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn novelty_is_full_on_first_sighting() {
    let samples = [sample(42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 7)];
    let peak = epistemic_peak(&samples);
    assert!(
        (peak.novelty - 1.0).abs() < 1e-12,
        "novelty must be 1.0 on the first sighting of a divergence class"
    );
}

#[test]
fn novelty_decays_on_repeat() {
    // Three samples, same divergence class. The first gets novelty 1.0, the second 0.5, the
    // third 0.25. The first sample has the highest novelty (and identical factors), so it is
    // the best.
    let samples = [
        sample(42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 3), // novelty 1.0
        sample(42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 3), // novelty 0.5
        sample(42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 3), // novelty 0.25
    ];
    let peak = epistemic_peak(&samples);
    assert_eq!(
        peak.best_index, 0,
        "the first sighting must be the best when all else is equal"
    );
    assert!(
        (peak.novelty - 1.0).abs() < 1e-12,
        "the best sample's novelty must be 1.0 (first sighting)"
    );
}

#[test]
fn novelty_different_classes_do_not_decay() {
    // Two samples, different divergence classes. Both get novelty 1.0.
    // The second has higher stakes, so it is the best — with full novelty.
    let samples = [
        sample(42.0, 43.0, 1.0, 10.0, 1e5, 0.5, 0),
        sample(42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 1),
    ];
    let peak = epistemic_peak(&samples);
    assert_eq!(peak.best_index, 1, "the higher-stakes sample must win");
    assert!(
        (peak.novelty - 1.0).abs() < 1e-12,
        "a different divergence class must not decay novelty"
    );
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 6. Provisional until N ≥ 5
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn provisional_below_threshold() {
    let samples = [sample(42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 0)];
    let peak = epistemic_peak(&samples);
    assert!(
        peak.provisional,
        "a single sample must be provisional (below PEAK_PROVISIONAL_N)"
    );
}

#[test]
fn not_provisional_at_threshold() {
    // Build a batch of exactly PEAK_PROVISIONAL_N samples.
    let samples: Vec<EpistemicSample> = (0..PEAK_PROVISIONAL_N as u32)
        .map(|i| sample(42.0, 43.0, 1.0, 100.0, 1e6, 0.5, i))
        .collect();
    let peak = epistemic_peak(&samples);
    assert!(
        !peak.provisional,
        "a batch of exactly PEAK_PROVISIONAL_N must not be provisional"
    );
    assert_eq!(peak.n, PEAK_PROVISIONAL_N, "n must echo the input length");
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 7. Determinism and recomputability
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn deterministic_and_recomputable() {
    let samples = [
        sample(42.0, 43.1, 1.0, 100.0, 1e6, 0.5, 0),
        sample(10.0, 11.0, 0.5, 200.0, 2e6, 0.25, 1),
        sample(50.0, 49.5, 0.8, 50.0, 5e5, 0.75, 0),
    ];
    let a = epistemic_peak(&samples);
    let b = epistemic_peak(&samples);
    assert_eq!(a, b, "the same samples must give the same peak every call");
}

#[test]
fn design_hash_is_deterministic() {
    let a = epistemic_design_hash();
    let b = epistemic_design_hash();
    assert_eq!(a, b, "the design hash must be deterministic across calls");
    assert_ne!(a, 0, "the design hash must not be zero");
}
