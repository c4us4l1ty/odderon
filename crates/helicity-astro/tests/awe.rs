//! Block 19 tests: awe budgeting (§10). The awe budget (rationed by act), the contrast (the
//! mechanism that makes the sky large), the earned overview, and the awe value (a function of
//! contrast and source, never a fake number) — all kernel-owned and recomputable.

use helicity_astro::awe::{
    awe_budget, awe_contrast, awe_design_hash, awe_overview, awe_value, awe_verdict, AweSource,
    CONTRAST_ROOM, CONTRAST_SKY, FOUND_VALUE_MULTIPLIER, MAX_DESIGNED_PER_ACT,
    OVERVIEW_CONTRAST_THRESHOLD,
};

#[test]
fn no_designed_event_permits_one() {
    // §10 rule 1: with no designed event spent, the act's one is permitted.
    let b = awe_budget(0);
    assert!(b.permits_designed);
    assert_eq!(b.designed_spent, 0);
}

#[test]
fn one_designed_event_rations_the_budget() {
    // §10 rule 1: once the act's one designed event is spent, the budget is rationed.
    let b = awe_budget(1);
    assert!(!b.permits_designed);
    assert_eq!(b.designed_spent, 1);
}

#[test]
fn the_budget_cap_is_one_per_act() {
    // The cap is exactly one designed awe event per act.
    assert_eq!(MAX_DESIGNED_PER_ACT, 1);
}

#[test]
fn the_budget_is_deterministic() {
    // The same count gives the same budget on every call — the P3 replay claim.
    assert_eq!(awe_budget(0), awe_budget(0));
    assert_eq!(awe_budget(1), awe_budget(1));
}

#[test]
fn contrast_exists_only_when_both_are_present() {
    // §10 rule 4: the room is the instrument. The contrast exists only when the player is in the
    // room AND the sky is visible — without the room, the sky is just a sky.
    assert_eq!(awe_contrast(true, true), CONTRAST_SKY - CONTRAST_ROOM);
    // Without the room, no contrast — the instrument is absent.
    assert_eq!(awe_contrast(false, true), 0.0);
    // Without the sky, nothing to contrast against.
    assert_eq!(awe_contrast(true, false), 0.0);
    // Neither present: no contrast.
    assert_eq!(awe_contrast(false, false), 0.0);
}

#[test]
fn the_contrast_is_the_sky_minus_the_room() {
    // The contrast is the difference between the sky's value and the room's value — the gap that
    // makes the sky feel vast.
    let c = awe_contrast(true, true);
    assert_eq!(c, CONTRAST_SKY - CONTRAST_ROOM);
    assert!(
        c > 0.0,
        "the sky must be larger than the room — contrast is positive"
    );
}

#[test]
fn the_contrast_is_deterministic() {
    // The same presence gives the same contrast on every call.
    assert_eq!(awe_contrast(true, true), awe_contrast(true, true));
    assert_eq!(awe_contrast(false, true), awe_contrast(false, true));
}

#[test]
fn the_overview_requires_contrast_and_a_return() {
    // §10 rule 3: the overview is earned, not given. Both the contrast threshold and a room return
    // are required.
    // High contrast, no return: not earned — the room was never returned to.
    assert!(!awe_overview(CONTRAST_SKY - CONTRAST_ROOM, 0));
    // No contrast, a return: not earned — the sky is not large enough.
    assert!(!awe_overview(0.0, 1));
    // Both: earned.
    assert!(awe_overview(CONTRAST_SKY - CONTRAST_ROOM, 1));
}

#[test]
fn the_overview_threshold_is_below_the_full_contrast() {
    // The threshold must be below the full contrast, so a room-and-sky contrast can clear it.
    // The contrast is read through awe_contrast (a kernel call, not a bare constant) so the assert
    // is a real check rather than a constant the compiler folds away.
    let full = awe_contrast(true, true);
    assert!(OVERVIEW_CONTRAST_THRESHOLD < full);
    assert!(awe_overview(full, 1));
}

#[test]
fn the_overview_is_deterministic() {
    // The same contrast and return count give the same overview on every call.
    assert_eq!(awe_overview(6.0, 1), awe_overview(6.0, 1));
    assert_eq!(awe_overview(6.0, 0), awe_overview(6.0, 0));
}

#[test]
fn a_found_event_is_worth_more_than_a_designed_one() {
    // §10 rule 2: the unphotographed launch is worth more than a cutscene because it belongs to
    // the player's attention.
    let contrast = CONTRAST_SKY - CONTRAST_ROOM;
    let designed = awe_value(contrast, AweSource::Designed);
    let found = awe_value(contrast, AweSource::Found);
    assert!(
        found > designed,
        "a found event must be worth more than a designed one"
    );
    assert_eq!(found, designed * FOUND_VALUE_MULTIPLIER);
}

#[test]
fn the_awe_value_is_a_function_of_the_contrast() {
    // §10 rule 5: the value comes from *being somewhere* (the contrast), not from a fake number.
    // A higher contrast gives a higher value, for the same source.
    let low = awe_value(2.0, AweSource::Found);
    let high = awe_value(8.0, AweSource::Found);
    assert!(high > low);
}

#[test]
fn the_awe_value_refuses_a_non_finite_contrast() {
    // A poisoned contrast has no awe value — the refusal rule.
    let v = awe_value(f64::NAN, AweSource::Found);
    assert!(v.is_nan());
}

#[test]
fn the_awe_value_is_deterministic() {
    // The same contrast and source give the same value on every call.
    assert_eq!(
        awe_value(5.0, AweSource::Found),
        awe_value(5.0, AweSource::Found)
    );
    assert_eq!(
        awe_value(5.0, AweSource::Designed),
        awe_value(5.0, AweSource::Designed)
    );
}

#[test]
fn source_codes_are_stable() {
    // The two sources have stable ABI codes.
    assert_eq!(AweSource::Designed.code(), 0);
    assert_eq!(AweSource::Found.code(), 1);
}

#[test]
fn the_verdict_derives_all_four_rules() {
    // The full verdict derives the contrast, the budget, the overview, and the value from the
    // kernel's rules — the page computes none of them.
    let v = awe_verdict(0, true, true, 1);
    assert!(!v.is_refused());
    // Contrast: both present.
    assert_eq!(v.contrast, CONTRAST_SKY - CONTRAST_ROOM);
    // Budget: no designed event spent, so the act's one is permitted.
    assert!(v.budget.permits_designed);
    assert_eq!(v.budget.designed_spent, 0);
    // Overview: contrast clears the threshold and the room was returned to.
    assert!(v.overview_earned);
    // Awe value: found event at the full contrast.
    assert_eq!(
        v.awe_value,
        (CONTRAST_SKY - CONTRAST_ROOM) * FOUND_VALUE_MULTIPLIER
    );
}

#[test]
fn the_verdict_rations_a_spent_budget() {
    // With the act's designed event spent, the verdict's budget is rationed.
    let v = awe_verdict(1, true, true, 1);
    assert!(!v.budget.permits_designed);
    assert_eq!(v.budget.designed_spent, 1);
}

#[test]
fn the_verdict_withholds_the_overview_without_a_return() {
    // High contrast, no return: the overview is not earned.
    let v = awe_verdict(0, true, true, 0);
    assert!(!v.overview_earned);
}

#[test]
fn the_verdict_withholds_the_overview_without_contrast() {
    // A return with no contrast: the overview is not earned — the sky is not large enough.
    let v = awe_verdict(0, false, true, 1);
    assert_eq!(v.contrast, 0.0);
    assert!(!v.overview_earned);
}

#[test]
fn the_verdict_is_deterministic() {
    // The same inputs give the same verdict on every call — the P3 replay claim.
    let a = awe_verdict(0, true, true, 1);
    let b = awe_verdict(0, true, true, 1);
    assert_eq!(a, b);
}

#[test]
fn the_verdict_is_total_over_valid_inputs() {
    // The verdict is total over valid inputs: boolean presence and u32 counts cannot be
    // non-finite, so no combination refuses.
    for designed in 0..=2u32 {
        for room in [true, false] {
            for sky in [true, false] {
                for returns in 0..=2u32 {
                    let v = awe_verdict(designed, room, sky, returns);
                    assert!(!v.is_refused(), "the verdict must not refuse valid inputs");
                }
            }
        }
    }
}

#[test]
fn the_design_hash_is_stable() {
    // The design hash is deterministic — the same constants give the same hash on every call.
    assert_eq!(awe_design_hash(), awe_design_hash());
}

#[test]
fn the_design_hash_is_a_u64() {
    // The design hash is a u64 (non-zero, since the constants are mixed in).
    let h = awe_design_hash();
    assert_ne!(h, 0);
}

#[test]
fn the_design_hash_matches_the_pinned_value() {
    // The design hash is pinned so a budget, contrast, or overview computed under different rules
    // is detectable.
    assert_eq!(awe_design_hash(), 0x93f8_322e_0529_9c57);
}
