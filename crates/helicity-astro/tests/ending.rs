//! The Ending Ritual, as measurable claims.
//!
//! `GAME-DESIGN-BIBLE.md` §9.2 names the ending's job: every session ends with the player *leaving*.
//! Not with a menu. The diegetic exit is a walk, a climb, or a curtain, and the one open loop is
//! shown once, in-world. The claims, each falsifiable, grouped by which part they can falsify:
//!
//! 1. **The refusals.** A mission with a non-finite peak score, or a class that is not 0 or 1,
//!    refuses the whole ending with `NaN` — never a fabricated number. An ending with a poisoned
//!    record is not an ending.
//! 2. **The exit type is derived from the last mission.** An orbital mission → climb, a suborbital
//!    mission → walk, no missions → curtain. The exit is a pure function of the records.
//! 3. **The one open loop is the most significant.** The ending shows exactly one loop, ranked by
//!    `depth × stakes`. A clean session (no open loops) is a valid clean exit, not a refusal.
//! 4. **The summary reports the peak and the count.** The session's best peak score and the number
//!    of scored missions are reported in the ending summary.
//! 5. **An empty session is a clean exit.** No loops and no missions: curtain exit, zero summary,
//!    `clean` true. This is not a refusal.
//! 6. **Determinism and recomputability.** The same records give the same ending every call, and the
//!    design hash pins the ending's constants.
//!
//! Every number quoted in a comment was computed against the same constants before being written
//! down, so a failure says which of the two disagreed.

use helicity_astro::ending::{ending_design_hash, ending_state, ExitType, OpenLoop};

/// Build an open loop with the given fields.
fn loop_at(id: u32, kind: u32, depth: f64, stakes: f64, desc: &str) -> OpenLoop {
    let mut description = [0u8; 64];
    let bytes = desc.as_bytes();
    let len = bytes.len().min(64);
    description[..len].copy_from_slice(&bytes[..len]);
    OpenLoop {
        id,
        kind,
        depth,
        stakes,
        description,
    }
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 1. Refusals
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn non_finite_peak_refuses_the_ending() {
    let missions = [(1, f64::NAN)];
    let ending = ending_state(&[], &missions);
    assert!(
        ending.summary_peak.is_nan(),
        "a non-finite peak score must refuse the summary peak with NaN"
    );
    assert!(!ending.clean, "a refused ending must not read as clean");
    assert!(
        !ending.has_open_loops,
        "a refused ending must not report open loops"
    );
}

#[test]
fn invalid_class_refuses_the_ending() {
    // Class 2 is neither suborbital (0) nor orbital (1).
    let missions = [(2, 1.0)];
    let ending = ending_state(&[], &missions);
    assert!(
        ending.summary_peak.is_nan(),
        "an invalid mission class must refuse the summary peak"
    );
    assert!(!ending.clean, "a refused ending must not read as clean");
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 2. The exit type is derived from the last mission
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn orbital_mission_exits_with_climb() {
    let missions = [(1, 0.5)]; // orbital
    let ending = ending_state(&[], &missions);
    assert_eq!(
        ending.exit_type,
        ExitType::Climb,
        "an orbital last mission must exit with a climb"
    );
}

#[test]
fn suborbital_mission_exits_with_walk() {
    let missions = [(0, 0.3)]; // suborbital
    let ending = ending_state(&[], &missions);
    assert_eq!(
        ending.exit_type,
        ExitType::Walk,
        "a suborbital last mission must exit with a walk"
    );
}

#[test]
fn no_missions_exits_with_curtain() {
    let ending = ending_state(&[], &[]);
    assert_eq!(
        ending.exit_type,
        ExitType::Curtain,
        "a session with no missions must exit with a curtain"
    );
}

#[test]
fn exit_type_uses_the_last_mission_not_the_first() {
    // First mission orbital, last mission suborbital → walk (the last one decides).
    let missions = [(1, 0.5), (0, 0.3)];
    let ending = ending_state(&[], &missions);
    assert_eq!(
        ending.exit_type,
        ExitType::Walk,
        "the exit type must come from the LAST mission, not the first"
    );
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 3. The one open loop is the most significant
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn picks_the_most_significant_loop() {
    // Three loops: depth × stakes gives 0.9×0.8=0.72, 0.5×0.5=0.25, 0.8×0.9=0.72.
    // The first and third tie at 0.72. The first wins (it comes first, and the comparison is `>`
    // not `>=`, so ties keep the earlier index).
    let loops = [
        loop_at(0, 0, 0.9, 0.8, "anomaly: pump cavitation"),
        loop_at(1, 0, 0.5, 0.5, "mission: rendezvous unfinished"),
        loop_at(2, 0, 0.8, 0.9, "anomaly: thermal runaway"),
    ];
    let ending = ending_state(&loops, &[]);
    assert!(
        ending.has_open_loops,
        "a session with open loops must report them"
    );
    assert_eq!(
        ending.chosen_loop, 0,
        "the most significant loop (depth × stakes) must be chosen; ties keep the earlier index"
    );
    assert!(
        !ending.clean,
        "a session with open loops must not read as clean"
    );
}

#[test]
fn picks_higher_stakes_over_higher_depth() {
    // Loop 0: depth 0.9, stakes 0.1 → 0.09. Loop 1: depth 0.2, stakes 1.0 → 0.2.
    // Loop 1 wins because stakes dominates the product.
    let loops = [
        loop_at(0, 0, 0.9, 0.1, "deep but low-stakes"),
        loop_at(1, 0, 0.2, 1.0, "shallow but high-stakes"),
    ];
    let ending = ending_state(&loops, &[]);
    assert_eq!(
        ending.chosen_loop, 1,
        "the loop with the higher depth × stakes product must win"
    );
}

#[test]
fn no_loops_is_a_clean_exit() {
    let ending = ending_state(&[], &[(1, 0.5)]);
    assert!(
        !ending.has_open_loops,
        "a session with no open loops must not report them"
    );
    assert!(
        ending.clean,
        "a session with no open loops must read as clean"
    );
    assert_eq!(
        ending.chosen_loop, 0,
        "a clean exit has no chosen loop (index 0)"
    );
}

#[test]
fn empty_session_is_a_clean_exit() {
    let ending = ending_state(&[], &[]);
    assert!(
        ending.clean,
        "an empty session must be a clean exit, not a refusal"
    );
    assert_eq!(
        ending.exit_type,
        ExitType::Curtain,
        "an empty session must exit with a curtain"
    );
    assert_eq!(
        ending.summary_n, 0.0,
        "an empty session has zero scored missions"
    );
    assert_eq!(
        ending.summary_peak, 0.0,
        "an empty session has no peak (zero, not NaN — it is a valid clean exit)"
    );
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 4. The summary reports the peak and the count
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn summary_peak_is_the_maximum() {
    let missions = [(0, 0.3), (1, 0.7), (0, 0.5)];
    let ending = ending_state(&[], &missions);
    assert_eq!(
        ending.summary_peak, 0.7,
        "the summary peak must be the maximum peak score across the session"
    );
    assert_eq!(
        ending.summary_n, 3.0,
        "the summary count must be the number of scored missions"
    );
}

#[test]
fn summary_peak_is_zero_for_no_missions() {
    let ending = ending_state(&[], &[]);
    assert_eq!(
        ending.summary_peak, 0.0,
        "a session with no missions has a zero summary peak (valid, not refused)"
    );
    assert_eq!(
        ending.summary_n, 0.0,
        "a session with no missions has a zero summary count"
    );
}

// ──────────────────────────────────────────────────────────────────────────────────────────────
// 6. Determinism and recomputability
// ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn deterministic_and_recomputable() {
    let loops = [
        loop_at(0, 0, 0.9, 0.8, "anomaly one"),
        loop_at(1, 0, 0.2, 1.0, "anomaly two"),
    ];
    let missions = [(1, 0.7), (0, 0.3)];
    let a = ending_state(&loops, &missions);
    let b = ending_state(&loops, &missions);
    assert_eq!(
        a, b,
        "the same records must give the same ending every call"
    );
}

#[test]
fn design_hash_is_deterministic() {
    let a = ending_design_hash();
    let b = ending_design_hash();
    assert_eq!(a, b, "the design hash must be deterministic across calls");
    assert_ne!(a, 0, "the design hash must not be zero");
}
