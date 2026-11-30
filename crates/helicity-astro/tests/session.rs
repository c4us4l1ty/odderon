//! Block 20 tests: the playable session arc (§3.2, §3.3). The session arc (where the player is
//! in first-contact → struggle → works → return, and whether the session ends) is kernel-owned and
//! recomputable from the replay.

use helicity_astro::session::{
    session_arc, session_design_hash, SessionPhase, ARC_COMPLETE_MISSIONS,
};

#[test]
fn no_missions_is_first_contact() {
    // §3.3: before any mission is flown, the player has not yet made first contact.
    let a = session_arc(0, 0, false);
    assert_eq!(a.phase, SessionPhase::First);
    assert!(!a.ends_session);
    assert_eq!(a.missions, 0);
    assert_eq!(a.met, 0);
}

#[test]
fn a_missed_prediction_is_the_struggle_phase() {
    // §3.3: missions are flowing but the predictions are not all met — the productive-failure
    // phase. The arc has not turned.
    let a = session_arc(1, 0, false);
    assert_eq!(a.phase, SessionPhase::Struggle);
    assert!(!a.ends_session);
}

#[test]
fn a_partial_met_count_is_still_the_struggle_phase() {
    // Two missions, one met: the player is missing predictions, so the arc has not turned.
    let a = session_arc(2, 1, false);
    assert_eq!(a.phase, SessionPhase::Struggle);
    assert!(!a.ends_session);
}

#[test]
fn meeting_every_prediction_turns_the_arc_to_works() {
    // §3.3: the player has met every prediction so far. The arc has turned — the moment it works.
    let a = session_arc(1, 1, false);
    assert_eq!(a.phase, SessionPhase::Works);
    assert!(
        !a.ends_session,
        "the works phase is not the end — the quiet return is still to come"
    );
}

#[test]
fn the_arc_completes_after_the_pinned_mission_count() {
    // §3.3: "two or three missions, or one large one." The arc completes at the pinned count.
    let a = session_arc(ARC_COMPLETE_MISSIONS, ARC_COMPLETE_MISSIONS, false);
    assert_eq!(a.phase, SessionPhase::Return);
    assert!(a.ends_session);
}

#[test]
fn the_arc_completes_even_with_a_missed_prediction_at_the_bound() {
    // The arc completes on the mission count, not on perfection: a session that reaches the
    // bound ends on the designed ending, carrying its failures through (§3.3: never a failure
    // screen). The return phase is the ending, not a reward for meeting every prediction.
    let a = session_arc(ARC_COMPLETE_MISSIONS, ARC_COMPLETE_MISSIONS - 1, false);
    assert_eq!(a.phase, SessionPhase::Return);
    assert!(a.ends_session);
}

#[test]
fn the_peak_does_not_end_a_struggle_session() {
    // §3.3: the session "never ends on a failure screen." A peak that fires during the struggle
    // is the moment it works, not the ending — the arc carries the failure through.
    let a = session_arc(1, 0, true);
    assert_eq!(a.phase, SessionPhase::Struggle);
    assert!(!a.ends_session);
}

#[test]
fn the_peak_closes_a_session_that_has_turned() {
    // §9.5: the peak closes the session at its highest point — but only once the arc has turned
    // (the works phase). The peak firing in the works phase ends the session early.
    let a = session_arc(1, 1, true);
    assert_eq!(a.phase, SessionPhase::Works);
    assert!(a.ends_session);
}

#[test]
fn the_peak_does_not_end_a_first_contact_session() {
    // A peak cannot fire before any mission is flown: there is no session to close.
    let a = session_arc(0, 0, true);
    assert_eq!(a.phase, SessionPhase::First);
    assert!(!a.ends_session);
}

#[test]
fn the_return_phase_ends_the_session_regardless_of_the_peak() {
    // The arc is complete: the session ends on the designed ending, whether or not the peak fired.
    let with_peak = session_arc(ARC_COMPLETE_MISSIONS, ARC_COMPLETE_MISSIONS, true);
    let without_peak = session_arc(ARC_COMPLETE_MISSIONS, ARC_COMPLETE_MISSIONS, false);
    assert_eq!(with_peak.phase, SessionPhase::Return);
    assert!(with_peak.ends_session);
    assert_eq!(without_peak.phase, SessionPhase::Return);
    assert!(without_peak.ends_session);
}

#[test]
fn the_arc_is_total_over_valid_inputs() {
    // The arc is total over valid inputs: u32 counts cannot be non-finite, and the phase is
    // derived, so no combination of valid inputs refuses.
    for missions in 0..=5u32 {
        for met in 0..=missions {
            for peak in [false, true] {
                let a = session_arc(missions, met, peak);
                assert!(!a.is_refused(), "the arc must not refuse valid inputs");
            }
        }
    }
}

#[test]
fn the_phase_codes_are_stable() {
    // The four phases have stable ABI codes.
    assert_eq!(SessionPhase::First.code(), 0);
    assert_eq!(SessionPhase::Struggle.code(), 1);
    assert_eq!(SessionPhase::Works.code(), 2);
    assert_eq!(SessionPhase::Return.code(), 3);
}

#[test]
fn the_phase_names_are_stable() {
    assert_eq!(SessionPhase::First.name(), "first contact");
    assert_eq!(SessionPhase::Struggle.name(), "struggle");
    assert_eq!(SessionPhase::Works.name(), "it works");
    assert_eq!(SessionPhase::Return.name(), "the return");
}

#[test]
fn the_arc_is_deterministic() {
    // The same outcomes give the same arc on every call — the P3 replay claim.
    let a = session_arc(2, 1, false);
    let b = session_arc(2, 1, false);
    assert_eq!(a, b);
}

#[test]
fn the_design_hash_is_stable() {
    // The design hash is deterministic — the same constants give the same hash on every call.
    assert_eq!(session_design_hash(), session_design_hash());
}

#[test]
fn the_design_hash_is_pinned() {
    // The design hash pins the arc's constants: the arc-complete count and the four phase codes.
    // Pinned so an arc computed under different rules is detectable.
    assert_eq!(session_design_hash(), 0xfa1b_7b03_a769_1a62);
}

#[test]
fn the_design_hash_pins_the_arc_constants() {
    // The design hash changes if the arc-complete count changes: it pins the constants, so an
    // arc computed under different rules is detectable. (The hash is a fold of the constants,
    // not a function of the inputs — this asserts the pin is present and stable.)
    let h = session_design_hash();
    assert_ne!(h, 0, "the design hash must not be the empty-fold identity");
}
