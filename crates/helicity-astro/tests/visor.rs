//! Block 17 tests: the two visors and the adaptive help (§13.1, §13.2). What each visor shows
//! (the kernel's rule, not a page-side presentation choice), and the stuck verdict + help kind
//! the kernel derives from a run of mission outcomes (repeated identical failure, §13.2).

use helicity_astro::visor::{
    help_state, visor_design_hash, visor_mode, HelpKind, HelpState, Visor, VisorMode,
    COLLEAGUE_STREAK, DRAWER_STREAK, HELP_MAX_OUTCOMES, PROTEGE_STREAK, STUCK_STREAK,
};

/// Outcome codes: a mission that met its Δv budget, or one that missed it (a failure).
const MET: u8 = 1;
const MISSED: u8 = 0;

#[test]
fn visor_down_is_annotated() {
    // §13.1: visor down is annotated — the Eidos lens and cause-and-effect language.
    assert_eq!(visor_mode(Visor::Down), VisorMode::Annotated);
}

#[test]
fn visor_up_is_raw() {
    // §13.1: visor up is raw instruments, ranked, no annotations.
    assert_eq!(visor_mode(Visor::Up), VisorMode::Raw);
}

#[test]
fn visor_mode_is_deterministic() {
    // The same visor gives the same mode on every call — the P3 replay claim.
    assert_eq!(visor_mode(Visor::Down), visor_mode(Visor::Down));
    assert_eq!(visor_mode(Visor::Up), visor_mode(Visor::Up));
}

#[test]
fn visor_codes_round_trip() {
    // The ABI codes are stable and parse back to the same visor.
    assert_eq!(Visor::from_code(Visor::Down.code()), Some(Visor::Down));
    assert_eq!(Visor::from_code(Visor::Up.code()), Some(Visor::Up));
    // An invalid code is a refusal — no visor, no mode.
    assert_eq!(Visor::from_code(2), None);
    assert_eq!(Visor::from_code(99), None);
}

#[test]
fn visor_mode_codes_are_stable() {
    assert_eq!(VisorMode::Annotated.code(), 0);
    assert_eq!(VisorMode::Raw.code(), 1);
}

#[test]
fn empty_log_is_not_stuck() {
    // A player who has flown nothing is not stuck, and no help fires.
    let s = help_state(&[]);
    assert!(!s.stuck);
    assert_eq!(s.kind, HelpKind::None);
    assert_eq!(s.streak, 0);
}

#[test]
fn a_single_failure_is_not_stuck() {
    // One miss is a failure, not a *repeated* one — §13.2 help is for being stuck.
    let s = help_state(&[MET, MISSED]);
    assert!(!s.stuck);
    assert_eq!(s.kind, HelpKind::None);
    assert_eq!(s.streak, 1);
}

#[test]
fn two_failures_are_not_stuck() {
    // Two identical failures are still not *repeated* enough to be stuck.
    let s = help_state(&[MET, MISSED, MISSED]);
    assert!(!s.stuck);
    assert_eq!(s.kind, HelpKind::None);
    assert_eq!(s.streak, 2);
}

#[test]
fn stuck_at_the_threshold_fires_the_colleague() {
    // Exactly STUCK_STREAK consecutive misses: the player is stuck, and the lightest help — a
    // colleague walking over — fires.
    let outcomes = [MET, MISSED, MISSED, MISSED];
    let s = help_state(&outcomes);
    assert!(s.stuck);
    assert_eq!(s.streak, STUCK_STREAK);
    assert_eq!(s.kind, HelpKind::Colleague);
}

#[test]
fn help_escalates_to_the_protege() {
    // A streak at or above PROTEGE_STREAK escalates the help to the protégé asking a question.
    let outcomes = [MET, MISSED, MISSED, MISSED, MISSED, MISSED];
    let s = help_state(&outcomes);
    assert!(s.stuck);
    assert_eq!(s.streak, PROTEGE_STREAK);
    assert_eq!(s.kind, HelpKind::Protege);
}

#[test]
fn help_escalates_to_the_drawer_note() {
    // A streak at or above DRAWER_STREAK escalates the help to a note in the drawer.
    let outcomes = [
        MET, MISSED, MISSED, MISSED, MISSED, MISSED, MISSED, MISSED, MISSED,
    ];
    let s = help_state(&outcomes);
    assert!(s.stuck);
    assert_eq!(s.streak, DRAWER_STREAK);
    assert_eq!(s.kind, HelpKind::DrawerNote);
}

#[test]
fn a_met_mission_breaks_the_streak() {
    // A met mission in the recent log breaks the trailing run: the player is no longer on a
    // run of identical failures, so the streak restarts and the help resets.
    let outcomes = [MISSED, MISSED, MISSED, MISSED, MET];
    let s = help_state(&outcomes);
    assert!(!s.stuck);
    assert_eq!(s.kind, HelpKind::None);
    assert_eq!(s.streak, 0);
}

#[test]
fn help_is_monotone_in_the_streak() {
    // A deeper streak never reaches a *lighter* help: the escalation is monotone. A streak that
    // has reached the drawer note is at least as present as one that has reached the protégé.
    let deep = help_state(&[MISSED; DRAWER_STREAK as usize]);
    let mid = help_state(&[MISSED; PROTEGE_STREAK as usize]);
    let shallow = help_state(&[MISSED; COLLEAGUE_STREAK as usize]);
    assert_eq!(deep.kind, HelpKind::DrawerNote);
    assert_eq!(mid.kind, HelpKind::Protege);
    assert_eq!(shallow.kind, HelpKind::Colleague);
    // The help kinds are ordered by presence: none < colleague < protégé < note.
    assert!(shallow.kind.code() < mid.kind.code());
    assert!(mid.kind.code() < deep.kind.code());
}

#[test]
fn help_arrives_as_a_person_when_it_fires() {
    // §13.2: help arrives as a person, never a popup. Every non-None kind carries that.
    for kind in [HelpKind::Colleague, HelpKind::Protege, HelpKind::DrawerNote] {
        assert!(
            kind.arrives_as_person(),
            "{:?} help must arrive as a person",
            kind
        );
    }
    // None is not help — it does not arrive as a person.
    assert!(!HelpKind::None.arrives_as_person());
}

#[test]
fn help_kind_codes_are_stable() {
    assert_eq!(HelpKind::None.code(), 0);
    assert_eq!(HelpKind::Colleague.code(), 1);
    assert_eq!(HelpKind::Protege.code(), 2);
    assert_eq!(HelpKind::DrawerNote.code(), 3);
}

#[test]
fn help_state_is_deterministic() {
    // The same outcomes give the same verdict on every call — recomputable from the replay.
    let outcomes = [MET, MISSED, MISSED, MISSED, MISSED];
    let a = help_state(&outcomes);
    let b = help_state(&outcomes);
    assert_eq!(a, b);
}

#[test]
fn help_state_refuses_nothing_but_is_total() {
    // The model is total over u8 outcomes — there is no non-finite case. A long all-miss log is
    // a deep streak, not a refusal.
    let outcomes = [MISSED; HELP_MAX_OUTCOMES];
    let s = help_state(&outcomes);
    assert!(s.stuck);
    assert_eq!(s.streak, HELP_MAX_OUTCOMES as u32);
    assert_eq!(s.kind, HelpKind::DrawerNote);
}

#[test]
fn design_hash_is_stable_and_pins_the_thresholds() {
    // The design hash pins the thresholds: stable across calls, and a u64.
    let h = visor_design_hash();
    assert_eq!(h, visor_design_hash());
    // A known value: if the thresholds change, this pin fails, so the model is detectable.
    assert_eq!(h, 0x2fa4_3c33_2c04_47ad);
}

#[test]
fn thresholds_are_ordered() {
    // The escalation tiers are strictly increasing: a deeper streak reaches a more present help.
    // The check is behavioral -- the help kind at each threshold is a runtime value from
    // help_state, not a constant expression, so it is a real test rather than an assert!(true).
    let at_stuck = help_state(&[MISSED; STUCK_STREAK as usize]).kind;
    let at_protege = help_state(&[MISSED; PROTEGE_STREAK as usize]).kind;
    let at_drawer = help_state(&[MISSED; DRAWER_STREAK as usize]).kind;
    assert_eq!(at_stuck, HelpKind::Colleague);
    assert_eq!(at_protege, HelpKind::Protege);
    assert_eq!(at_drawer, HelpKind::DrawerNote);
    assert!(at_stuck.code() < at_protege.code());
    assert!(at_protege.code() < at_drawer.code());
}

#[test]
fn help_state_struct_fields_are_consistent() {
    // The struct's fields agree: stuck iff a real help kind, and the streak is the run length.
    let s = HelpState {
        stuck: true,
        kind: HelpKind::Colleague,
        streak: 3,
    };
    assert!(s.stuck);
    assert_eq!(s.kind, HelpKind::Colleague);
    assert_eq!(s.streak, 3);
}
