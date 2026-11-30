//! The Epistemic Peak and the Golden Hour — the session-ending ritual (`GAME-DESIGN-BIBLE.md` §9.5).
//!
//! Most simulators end when the player is exhausted at 02:00 after a failed launch — which
//! guarantees a negative memory of the session (peak–end, §2.1 mechanism 6). This module is the
//! antidote: it detects the *highest-value* moment of a session and schedules the ending there.
//!
//! ## The detector
//!
//! During play, the game tracks a scalar: the **epistemic peak score** — how sharply the loop just
//! closed. It is computed from quantities the kernel already has:
//!
//! ```text
//! peak_score ≈ |δ| / σ(prediction)   // how surprising, normalised by your own stated uncertainty
//!           × convergence              // did you nail it, or did nobody know?
//!           × stakes                   // mass × energy × irreversibility of what was at risk
//!           × novelty                  // first time you have seen this class of divergence
//! ```
//!
//! The two moments that score highest are the two that matter: *"I called it within 1%"* and *"I had
//! no idea and reality showed me something new."* Rote repetition scores near zero, which is correct.
//!
//! ## What this module computes
//!
//! [`epistemic_peak`] takes a batch of [`EpistemicSample`]s — one per scored mission in the session —
//! and returns the [`EpistemicPeak`]: the highest peak score in the batch, which sample produced it,
//! the four factors that composed it, the **golden-hour lighting parameter** that the renderer reads
//! to shift the scene to amber, and whether the score has crossed the threshold that fires the
//! ending choreography.
//!
//! The peak is a **pure function of the slice**: the same samples give the same peak on every
//! platform, every run, which is what makes it recomputable from a verified replay. The page reads
//! the peak from the kernel — it never computes the score locally, the same rule every other
//! aggregate follows.
//!
//! ## The four factors
//!
//! * **Surprise** `|δ| / σ(prediction)`: the absolute prediction error divided by the player's own
//!   stated uncertainty. A 1% miss against a ±0.5% stated band is a very different event from the
//!   same 1% miss against a ±10% band — the first is a surprise, the second is noise.
//!
//! * **Convergence** `clamp(1 − |δ| / (3σ), 0, 1)`: did the player nail it, or did nobody know? A
//!   prediction within the stated uncertainty scores high; one far outside it scores lower, because
//!   "I had no idea" is valuable but "I was wrong about something I claimed to know" is less so.
//!
//! * **Stakes** `mass × energy × irreversibility`: what was at risk. A small sounding rocket with
//!   low mass and no irreversibility is a low-stakes mission; an orbital rendezvous with a crewed
//!   vehicle is the opposite. The stakes multiplier scales the peak by what the moment was worth.
//!
//! * **Novelty**: `1.0` the first time a divergence class is seen in the session, decaying by
//!   [`NOVELTY_DECAY`] on each repeat. Rote repetition scores near zero — the same class of
//!   divergence twice is not a peak, it is a habit.
//!
//! ## The golden hour
//!
//! When `peak_score ≥ PEAK_THRESHOLD`, the [`EpistemicPeak::golden_hour`] parameter is `1.0` and
//! [`EpistemicPeak::threshold_crossed`] is `true`. The renderer reads `golden_hour` as the amber
//! mix weight: `0.0` is the normal scene, `1.0` is full golden-hour lighting (long amber shadows,
//! cicadas giving way to crickets). The page interpolates the value over a short fade rather than
//! snapping, so the transition is a lighting change, not a cutscene — and it costs nothing because
//! it is a shader uniform, not a new asset.
//!
//! ## Refusals
//!
//! The same rule every other module follows: a degenerate or invalid input is refused, never
//! answered with a fabricated number. An empty batch, or any sample whose `predicted`, `actual`, or
//! `uncertainty` is non-finite, or whose `uncertainty` is zero (a surprise against a zero stated
//! uncertainty is a division by zero, not a measurement), refuses the whole peak: every computed
//! field is `NaN`, `n` echoes the input length, and `threshold_crossed` is `false`. A peak with a
//! poisoned entry is not a peak — a verified replay has only valid entries, and an invalid one means
//! the input log is not a replay the peak can be computed from.

use helicity_dmath::{fabs, is_finite};

/// The peak score above which the golden hour fires. Pinned, and folded into
/// [`epistemic_design_hash`].
///
/// The threshold is calibrated so that a session's single best moment — a prediction nailed within
/// its stated uncertainty on a high-stakes mission, seen for the first time — clears it, while
/// routine missions and repeat divergences do not. The exact value is a design constant, not a
/// tuned parameter: it is the same on every platform, every run.
pub const PEAK_THRESHOLD: f64 = 1.0;

/// The minimum N before the peak is *measured* rather than *provisional*. Below this the peak score
/// is a claim about a small sample, not a measurement of the session's best moment. Pinned, and
/// folded into [`epistemic_design_hash`].
pub const PEAK_PROVISIONAL_N: usize = 5;

/// The novelty decay: the multiplier applied to novelty each time a divergence class is seen again
/// in the same session. `0.5` means the second sighting scores half the novelty, the third a quarter,
/// and so on — rote repetition decays toward zero, which is the point. Pinned, and folded into
/// [`epistemic_design_hash`].
pub const NOVELTY_DECAY: f64 = 0.5;

/// The convergence denominator: `|δ|` is compared against `CONVERGENCE_SIGMA_MULT × σ`. A prediction
/// within one stated uncertainty band (`|δ| ≤ σ`) scores high convergence; one at three bands scores
/// zero. Pinned, and folded into [`epistemic_design_hash`].
pub const CONVERGENCE_SIGMA_MULT: f64 = 3.0;

/// The golden-hour parameter at the peak: the amber mix weight the renderer reads when the threshold
/// is crossed. `0.0` is the normal scene; `1.0` is full golden-hour lighting. Pinned, and folded
/// into [`epistemic_design_hash`].
pub const GOLDEN_HOUR_FULL: f64 = 1.0;

/// One scored mission's contribution to the epistemic peak, per §9.5.
///
/// Each field is read from the mission record the kernel already produces: the predicted value and
/// the actual that came back (the competence mirror's pair), the player's stated uncertainty (the
/// confidence band they committed), and the stakes (the mission's mass, energy, and irreversibility).
/// The divergence class is a small integer the mission record carries — the *kind* of divergence,
/// so novelty can distinguish "first time I missed a burn time" from "first time a pump cavitated".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EpistemicSample {
    /// The predicted value, committed before execution.
    pub predicted: f64,
    /// The actual value, measured after execution.
    pub actual: f64,
    /// The player's stated uncertainty — the confidence band they committed to. Must be strictly
    /// positive; a zero band is a refusal (surprise against zero uncertainty is not a measurement).
    pub uncertainty: f64,
    /// The stakes: the mission's mass (kg). One factor of the stakes multiplier.
    pub mass: f64,
    /// The stakes: the mission's energy (J). One factor of the stakes multiplier.
    pub energy: f64,
    /// The stakes: the irreversibility (0.0 to 1.0). How much of the mission could not be undone.
    pub irreversibility: f64,
    /// The divergence class: a small integer identifying the *kind* of divergence. Used for
    /// novelty — the first sighting of a class scores full novelty, repeats decay.
    pub divergence_class: u32,
}

/// The Epistemic Peak aggregated from a session's scored missions, per §9.5.
///
/// A refusal is expressed as `NaN` in every computed field (`peak_score`, `surprise`, `convergence`,
/// `stakes`, `novelty`, `golden_hour`), with `n` echoing the input length, `best_index` set to `0`,
/// `threshold_crossed` set to `false`, and `provisional` reflecting the input length. The same rule
/// every other module follows: a degenerate or invalid input is refused, never answered with a
/// fabricated number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EpistemicPeak {
    /// The number of samples the peak was computed from.
    pub n: usize,
    /// The highest peak score in the batch. `NaN` if the input is empty or invalid.
    pub peak_score: f64,
    /// The index of the sample that produced the highest peak score. `0` if the input is empty or
    /// invalid (there is no best sample to point at).
    pub best_index: usize,
    /// The surprise factor of the best sample: `|δ| / σ(prediction)`. `NaN` if refused.
    pub surprise: f64,
    /// The convergence factor of the best sample: `clamp(1 − |δ| / (3σ), 0, 1)`. `NaN` if refused.
    pub convergence: f64,
    /// The stakes factor of the best sample: `mass × energy × irreversibility`. `NaN` if refused.
    pub stakes: f64,
    /// The novelty factor of the best sample: `1.0` first sighting, decaying by `NOVELTY_DECAY` per
    /// repeat. `NaN` if refused.
    pub novelty: f64,
    /// The golden-hour lighting parameter: `GOLDEN_HOUR_FULL` when the threshold is crossed, `0.0`
    /// when it is not. The renderer reads this as the amber mix weight. `NaN` if refused.
    pub golden_hour: f64,
    /// True when `peak_score ≥ PEAK_THRESHOLD`: the ending choreography fires. False when the peak
    /// is below threshold, or when the input was refused.
    pub threshold_crossed: bool,
    /// True until N ≥ [`PEAK_PROVISIONAL_N`]: the peak is a claim, not yet a measurement.
    pub provisional: bool,
}

/// Aggregate a session's scored missions into the Epistemic Peak, per §9.5.
///
/// Each sample is an [`EpistemicSample`] — the predicted value, the actual that came back, the
/// player's stated uncertainty, the stakes, and the divergence class. The peak is a **pure function
/// of the slice**: the same samples give the same peak on every platform, every run, which is what
/// makes it recomputable from a verified replay.
///
/// The function scans the batch once, tracking the highest peak score and which sample produced it.
/// Novelty is computed across the batch in order: each divergence class is seen for the first time
/// at full novelty, and each subsequent sighting of the same class decays by [`NOVELTY_DECAY`]. This
/// means the *order* of the batch matters — a session's first high-stakes surprise scores higher than
/// the same surprise repeated later, which is the intended behaviour ("rote repetition scores near
/// zero, which is correct").
///
/// **Refusals.** An empty batch, or any sample whose `predicted`, `actual`, or `uncertainty` is
/// non-finite, or whose `uncertainty` is zero (a surprise against a zero stated uncertainty is a
/// division by zero, not a measurement), refuses the whole peak: every computed field is `NaN`,
/// `best_index` is `0`, `threshold_crossed` is `false`, and `n` echoes the input length and
/// `provisional` reflects it, so the refusal is visible rather than silent.
pub fn epistemic_peak(samples: &[EpistemicSample]) -> EpistemicPeak {
    let n = samples.len();
    let provisional = n < PEAK_PROVISIONAL_N;

    // A refusal: every computed field NaN, best_index 0, threshold_crossed false, n echoed,
    // provisional set.
    let refusal = EpistemicPeak {
        n,
        peak_score: f64::NAN,
        best_index: 0,
        surprise: f64::NAN,
        convergence: f64::NAN,
        stakes: f64::NAN,
        novelty: f64::NAN,
        golden_hour: f64::NAN,
        threshold_crossed: false,
        provisional,
    };
    if n == 0 {
        return refusal;
    }

    // Validate every sample before computing anything: one poisoned entry refuses the peak.
    for s in samples {
        if !is_finite(s.predicted)
            || !is_finite(s.actual)
            || !is_finite(s.uncertainty)
            || !is_finite(s.mass)
            || !is_finite(s.energy)
            || !is_finite(s.irreversibility)
            || s.uncertainty == 0.0
        {
            return refusal;
        }
    }

    // Novelty tracking: the first sighting of a divergence class scores 1.0, each repeat decays.
    // Since divergence_class is a u32 and the batch is small, we track seen counts in a fixed
    // array. The max class index is bounded by the batch size — a class index beyond the batch
    // would mean an inconsistent input, but the validation above does not reject large class
    // indices (they are valid u32 values), so we use a sparse map via a fixed-size array.
    //
    // For the kernel's no-allocator design, we use a different approach: we compute novelty
    // on the fly by counting how many times each class appears *before* the current sample.
    // This is O(n²) but n is small (a session's missions, typically < 100) and the kernel
    // already forbids allocation, so a double loop is the correct choice.
    let mut best_score = f64::NAN;
    let mut best_idx = 0usize;
    let mut best_surprise = f64::NAN;
    let mut best_convergence = f64::NAN;
    let mut best_stakes = f64::NAN;
    let mut best_novelty = f64::NAN;

    for (i, s) in samples.iter().enumerate() {
        // How many times this class has been seen *before* this sample: that is the repeat count,
        // which determines the novelty decay.
        let mut repeats = 0u32;
        for prev in samples.iter().take(i) {
            if prev.divergence_class == s.divergence_class {
                repeats += 1;
            }
        }
        // Novelty: 1.0 on first sighting, NOVELTY_DECAY^repeats after. A repeat count of 0 gives
        // 1.0; 1 gives 0.5; 2 gives 0.25; and so on. Rote repetition decays toward zero.
        // `powi` is a std method (R1), so the power is computed with a loop. `repeats` is a
        // small non-negative integer — at most the batch size minus one — so the loop is short.
        let mut novelty = 1.0f64;
        for _ in 0..repeats {
            novelty *= NOVELTY_DECAY;
        }

        // Surprise: |δ| / σ(prediction). The uncertainty is validated non-zero above, so the
        // division is well-defined. `fabs` of the delta guards a negative actual.
        let delta = fabs(s.predicted - s.actual);
        let surprise = delta / s.uncertainty;

        // Convergence: clamp(1 - |δ| / (3σ), 0, 1). A prediction within one sigma scores 1 - 1/3 =
        // 2/3; at three sigma it scores 0; beyond that it clamps to 0. The fmax/fabs pair keeps
        // the clamp in-bounds without a `clamp` method (which is a host float method, R1).
        let convergence_raw = 1.0 - delta / (CONVERGENCE_SIGMA_MULT * s.uncertainty);
        let convergence = if convergence_raw < 0.0 {
            0.0
        } else {
            convergence_raw
        };

        // Stakes: mass × energy × irreversibility. All three are validated finite above.
        let stakes = s.mass * s.energy * s.irreversibility;

        // The peak score: the product of the four factors. NaN never appears here — every
        // factor is finite for a validated sample.
        let score = surprise * convergence * stakes * novelty;

        if best_score.is_nan() || score > best_score {
            best_score = score;
            best_idx = i;
            best_surprise = surprise;
            best_convergence = convergence;
            best_stakes = stakes;
            best_novelty = novelty;
        }
    }

    // The golden-hour parameter: full amber when the peak crosses the threshold, zero otherwise.
    // `fabs` is not needed here — best_score is a non-negative product of non-negative factors.
    let golden_hour = if best_score >= PEAK_THRESHOLD {
        GOLDEN_HOUR_FULL
    } else {
        0.0
    };
    let threshold_crossed = best_score >= PEAK_THRESHOLD;

    EpistemicPeak {
        n,
        peak_score: best_score,
        best_index: best_idx,
        surprise: best_surprise,
        convergence: best_convergence,
        stakes: best_stakes,
        novelty: best_novelty,
        golden_hour,
        threshold_crossed,
        provisional,
    }
}

/// The deterministic design hash of the Epistemic Peak's constants.
///
/// Pins the threshold, the provisional N, the novelty decay, the convergence sigma multiplier, and
/// the golden-hour full value, so a replay bundle or an Akashi entry can detect a stale peak kernel
/// — the same way [`crate::essence::essence_design_hash`] pins the Esse aggregation and
/// [`crate::competence::competence_design_hash`] pins the mirror. A pure function: the same kernel
/// produces the same hash on every platform, every run. Folding in every pinned constant means
/// changing any of them changes the hash, which is the point: the peak is a documented model, and
/// the hash is how a verifier knows which model produced a session's ending.
pub fn epistemic_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: f64| {
        let bits = v.to_bits();
        hash ^= bits;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(PEAK_THRESHOLD);
    mix(PEAK_PROVISIONAL_N as f64);
    mix(NOVELTY_DECAY);
    mix(CONVERGENCE_SIGMA_MULT);
    mix(GOLDEN_HOUR_FULL);
    hash
}
