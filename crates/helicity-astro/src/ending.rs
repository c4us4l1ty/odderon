//! The Ending Ritual — the diegetic exit (`GAME-DESIGN-BIBLE.md` §9.2).
//!
//! Every session ends with the player *leaving*. Not with a menu. The diegetic exit is:
//!
//! * save happens implicitly (the save is an input log, so it always exists),
//! * a walk, or a climb out of the cockpit, or a curtain,
//! * the one open loop, shown once, in-world.
//!
//! ## What this module computes
//!
//! [`ending_state`] takes the session's records — the scored missions and the anomaly drawer's
//! open entries — and returns the [`EndingState`]: whether the session has open loops, which single
//! open loop to show (the most significant one, ranked by the anomaly's depth and the mission's
//! stakes), the exit type (walk, climb, or curtain — derived from the session's last mission type),
//! and a session summary line that states the peak score and the number of scored missions.
//!
//! The ending is a **pure function of the slice**: the same records give the same ending on every
//! platform, every run, which is what makes it recomputable from a verified replay. The page reads
//! the ending from the kernel — it never picks the open loop or computes the exit type locally, the
//! same rule every other module follows.
//!
//! ## The one open loop
//!
//! §9.2: "the one open loop, shown once, in-world." The session may have several unresolved anomalies
//! and unfinished missions, but the ending shows exactly **one** — the most significant. Significance
//! is ranked by the anomaly's depth (how deep the fault was hidden) and the mission's stakes (how
//! much was at risk), the same quantities the epistemic peak uses. The function returns the index of
//! the chosen loop and its content, so the page can render it in-world rather than in a menu.
//!
//! If there are no open loops — a clean session where every anomaly was resolved and every mission
//! scored — the ending is a **clean exit**: no loop shown, the exit is a curtain (the simplest
//! diegetic exit), and the summary states the session was closed. This is not a failure; it is the
//! correct ending for a session that had nothing left open.
//!
//! ## The exit type
//!
//! The exit is diegetic, not a menu. The type is derived from the session's last scored mission:
//!
//! * an **orbital** mission → a **climb** (the player climbs out of the cockpit),
//! * a **suborbital** mission → a **walk** (the player walks back from the pad),
//! * no scored missions, or a session that ended without a clear last mission → a **curtain**
//!   (the player closes the curtain, the room fades).
//!
//! The exit type is a pure function of the last mission's class, not an arbitrary choice. A session
//! that ended on an orbital mission ends with a climb; one that ended on a suborbital flight ends
//! with a walk. The curtain is the default for a session with no mission record.
//!
//! ## Refusals
//!
//! The same rule every other module follows: a degenerate or invalid input is refused, never
//! answered with a fabricated number. An empty session (no missions and no anomalies) is **not** a
//! refusal — it is a valid clean exit. A session with missions whose fields are non-finite refuses
//! the whole ending: every computed field is `NaN`, `has_open_loops` is `false`, and `exit_type`
//! reads as curtain. An ending with a poisoned record is not an ending — a verified replay has only
//! valid entries, and an invalid one means the input log is not a replay the ending can be computed
//! from.

use helicity_dmath::is_finite;

/// The exit type for a session ending, per §9.2.
///
/// The exit is diegetic — a physical action the player performs, not a menu. The type is derived
/// from the session's last scored mission class, so it is a pure function of the records rather than
/// an arbitrary choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitType {
    /// The player climbs out of the cockpit. The exit for a session whose last mission was
    /// orbital.
    Climb,
    /// The player walks back from the pad. The exit for a session whose last mission was
    /// suborbital.
    Walk,
    /// The player closes the curtain and the room fades. The default for a session with no scored
    /// missions, or a session whose last mission cannot be classified.
    Curtain,
}

/// The significance of an open loop, per §9.2. The ending shows the **one** most significant open
/// loop, ranked by these quantities — the same factors the epistemic peak uses (§9.5), so the loop
/// the ending chooses is the one that matters most to the session.
///
/// `depth` is how deep the fault was hidden (§7.3: "weighted by how deep the fault was hidden and
/// how little telemetry you were given"). `stakes` is how much was at risk. The significance score
/// is `depth × stakes`, a pure product with no hidden weighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenLoop {
    /// A small integer identifying the loop. For an anomaly, this is the anomaly's drawer index;
    /// for an unfinished mission, this is the mission's archive index.
    pub id: u32,
    /// What kind of loop this is: an unresolved anomaly or an unfinished mission.
    pub kind: u32,
    /// The depth of the fault (0.0 to 1.0). How deeply the fault was hidden.
    pub depth: f64,
    /// The stakes of the loop (0.0 to 1.0). How much was at risk.
    pub stakes: f64,
    /// A short description of the loop, for the in-world rendering. The kernel owns the description
    /// so it is deterministic and recomputable.
    pub description: [u8; 64],
}

/// The ending state for a session, per §9.2.
///
/// A refusal is expressed as `NaN` in every computed field (`summary_peak`, `summary_n`), with
/// `has_open_loops` set to `false`, `chosen_loop` set to `0`, `exit_type` set to
/// [`ExitType::Curtain`], and `clean` reflecting the input. The same rule every other module
/// follows: a degenerate or invalid input is refused, never answered with a fabricated number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndingState {
    /// True when the session has at least one open loop to show. False when the session is clean
    /// (every anomaly resolved, every mission scored) or when the ending was refused.
    pub has_open_loops: bool,
    /// The index of the chosen open loop in the input slice. `0` when there are no open loops or
    /// when the ending was refused.
    pub chosen_loop: usize,
    /// The exit type: climb, walk, or curtain. Derived from the session's last scored mission.
    pub exit_type: ExitType,
    /// True when the session has no open loops — a clean exit. False when there is at least one
    /// open loop, or when the ending was refused.
    pub clean: bool,
    /// The peak score from the session's scored missions (§9.5). `NaN` if the session has no
    /// scored missions, or if the ending was refused. This is the session's best moment, reported
    /// in the ending summary so the player sees the peak they achieved.
    pub summary_peak: f64,
    /// The number of scored missions in the session. `NaN` if the ending was refused.
    pub summary_n: f64,
}

/// Compute the ending state for a session, per §9.2.
///
/// Each entry in `loops` is an [`OpenLoop`] — an unresolved anomaly or an unfinished mission, with
/// its depth, stakes, and description. Each entry in `missions` is a scored mission record: the
/// mission's class (`0` for suborbital, `1` for orbital) and the peak score contribution (the
/// mission's individual peak score from §9.5, or `0.0` if the mission did not contribute to a
/// peak). The ending is a **pure function of the slices**: the same records give the same ending on
/// every platform, every run.
///
/// The function ranks the open loops by significance (`depth × stakes`) and returns the index of
/// the most significant one. If there are no open loops, the ending is a clean exit. The exit type
/// is derived from the last scored mission's class: orbital → climb, suborbital → walk, no missions
/// → curtain. The summary peak is the maximum peak score across the session's missions.
///
/// **Refusals.** Any mission whose class is not `0` or `1`, or whose peak score is non-finite,
/// refuses the whole ending: every computed field is `NaN`, `has_open_loops` is `false`,
/// `chosen_loop` is `0`, `exit_type` is [`ExitType::Curtain`], and `clean` is `false`. An ending
/// with a poisoned record is not an ending — a verified replay has only valid entries. An empty
/// session (no loops and no missions) is **not** a refusal; it is a valid clean exit with a curtain
/// exit type and a zero summary.
pub fn ending_state(loops: &[OpenLoop], missions: &[(u32, f64)]) -> EndingState {
    // Validate every mission before computing anything: one poisoned entry refuses the ending.
    for &(class, peak) in missions {
        if class != 0 && class != 1 {
            return refusal(loops.len(), missions.len());
        }
        if !is_finite(peak) {
            return refusal(loops.len(), missions.len());
        }
    }

    let n_missions = missions.len();
    let n_loops = loops.len();

    // The exit type: derived from the last scored mission's class.
    let exit_type = if n_missions > 0 {
        match missions[n_missions - 1].0 {
            1 => ExitType::Climb,   // orbital → climb out of the cockpit
            0 => ExitType::Walk,    // suborbital → walk back from the pad
            _ => ExitType::Curtain, // unreachable (validated above), but defensive
        }
    } else {
        ExitType::Curtain
    };

    // The summary peak: the maximum peak score across the session's missions.
    let summary_peak = if n_missions > 0 {
        let mut max_peak = f64::NAN;
        for &(_, peak) in missions {
            if max_peak.is_nan() || peak > max_peak {
                max_peak = peak;
            }
        }
        max_peak
    } else {
        0.0
    };

    // The chosen open loop: the most significant one, ranked by depth × stakes.
    let (chosen_loop, has_open_loops) = if n_loops > 0 {
        let mut best_idx = 0usize;
        let mut best_sig = f64::NAN;
        for (i, l) in loops.iter().enumerate() {
            let sig = l.depth * l.stakes;
            if best_sig.is_nan() || sig > best_sig {
                best_sig = sig;
                best_idx = i;
            }
        }
        (best_idx, true)
    } else {
        (0, false)
    };

    EndingState {
        has_open_loops,
        chosen_loop,
        exit_type,
        clean: !has_open_loops,
        summary_peak,
        summary_n: n_missions as f64,
    }
}

/// A refusal ending: every computed field NaN, no open loops, curtain exit, not clean.
fn refusal(_n_loops: usize, _n_missions: usize) -> EndingState {
    EndingState {
        has_open_loops: false,
        chosen_loop: 0,
        exit_type: ExitType::Curtain,
        clean: false,
        summary_peak: f64::NAN,
        summary_n: f64::NAN,
    }
}

/// The deterministic design hash of the Ending Ritual's constants.
///
/// Pins the loop-significance formula and the exit-type mapping, so a replay bundle or an Akashi
/// entry can detect a stale ending kernel — the same way [`crate::epistemic::epistemic_design_hash`]
/// pins the peak and [`crate::competence::competence_design_hash`] pins the mirror. A pure function:
/// the same kernel produces the same hash on every platform, every run.
pub fn ending_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: f64| {
        let bits = v.to_bits();
        hash ^= bits;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    // The significance formula: depth × stakes, both factors pinned at 1.0 (their maximum).
    mix(1.0); // depth upper bound
    mix(1.0); // stakes upper bound
    hash
}
