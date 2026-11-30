//! Awe budgeting (§10).
//!
//! §10: *"Awe is the most valuable and most easily spent resource in the game."* The five rules:
//!
//! 1. **Ration by act.** One designed awe event per act. Everything else must be found.
//! 2. **Never announce it.** The best moment is one the player was not looking at — the
//!    "unphotographed launch," worth more than a cutscene because it belongs to the player's
//!    attention.
//! 3. **The overview moment is earned, physical, and quiet.** First cupola. No music. The
//!    reflection in the glass. The instruments still ticking. The player's own hand on the frame.
//! 4. **Contrast is the mechanism.** The cramped room is the instrument that makes the sky large.
//!    Return to it deliberately, years later, in-game.
//! 5. **Never fake scale with numbers.** Awe comes from *being somewhere*, not from a
//!    "1,000,000 km" label.
//!
//! This module owns the **awe model** — the kernel-side half of §10. The page renders the awe
//! budget, the contrast, and the overview verdict, but **the budget, the contrast, and the
//! verdict are the kernel's rules**, not page-side presentation. The page writes the session's awe
//! state into linear memory and reads the verdict back; it holds no awe counter, no contrast rule,
//! and no overview rule of its own.
//!
//! Four mechanisms, all pure functions so they are recomputable from a verified replay
//! (§4.3 rule 4):
//!
//! 1. **THE BUDGET IS RATIONED BY ACT.** [`awe_budget`] takes the number of *designed* awe events
//!    already spent in the current act and returns whether another is permitted. §10 rule 1: one
//!    designed awe event per act. A second designed event in the same act is **refused** — the
//!    budget is the kernel's fold, so the page cannot spend a second designed awe by calling the
//!    export twice. Everything beyond the one designed event must be *found*.
//!
//! 2. **CONTRAST IS THE MECHANISM.** [`awe_contrast`] is the contrast between the cramped room and
//!    the sky — the difference that makes the sky large (§10 rule 4). It is a pure function of
//!    presence: the room is the *instrument*, so the contrast exists only when the player is in
//!    the room **and** the sky is visible. Without the room, the sky is just a sky; without the
//!    sky, there is nothing to contrast. The contrast is the mechanism, not a number label.
//!
//! 3. **THE OVERVIEW IS EARNED.** [`awe_overview`] derives whether the overview moment is earned
//!    (§10 rule 3): the contrast must be above a pinned threshold (the sky is large enough to be an
//!    overview) **and** the room must have been returned to deliberately (the player chose to come
//!    back — "return to it deliberately, years later, in-game"). The overview is earned, not
//!    given: it is a function of the session's contrast and history, not a page-side flag.
//!
//! 4. **NEVER FAKE SCALE.** [`awe_value`] is the awe value — a function of the contrast and the
//!    event's *source*, never a fabricated number (§10 rule 5). A *found* awe event (the
//!    unphotographed launch the player was not looking at) is worth more than a *designed* one
//!    (§10 rule 2: it belongs to the player's attention). The value comes from *being somewhere*
//!    (the contrast, the presence), not from a "1,000,000 km" label the page could type.
//!
//! Every function is a pure function of its arguments: the same awe state gives the same budget,
//! contrast, overview, and value on every platform, every run. No allocation, no hidden state, no
//! clock — the same rules every kernel module follows. The thresholds and the contrast constants
//! are pinned and folded into [`awe_design_hash`], so a budget or a contrast computed under
//! different rules is detectable.

use helicity_dmath::is_finite;

// =============================================================================================
// The pinned constants
// =============================================================================================

/// The maximum number of *designed* awe events permitted per act (§10 rule 1: "one designed awe
/// event per act"). A second designed event in the same act is refused by [`awe_budget`]. Pinned
/// and folded into [`awe_design_hash`].
pub const MAX_DESIGNED_PER_ACT: u32 = 1;

/// The contrast value of the cramped room — the *instrument* that makes the sky large (§10 rule
/// 4). The room is small, confined, close. Pinned and folded into [`awe_design_hash`].
pub const CONTRAST_ROOM: f64 = 1.0;

/// The contrast value of the sky — the large, the vast. The contrast is the *difference* between
/// the sky and the room, and it is what makes the sky feel large. Pinned and folded into
/// [`awe_design_hash`].
pub const CONTRAST_SKY: f64 = 10.0;

/// The contrast at or above which the overview moment is earned (§10 rule 3: the sky is large
/// enough to be an overview). The overview requires the contrast to clear this threshold *and* the
/// room to have been returned to. Pinned and folded into [`awe_design_hash`].
pub const OVERVIEW_CONTRAST_THRESHOLD: f64 = 5.0;

/// The multiplier on the awe value for a *found* awe event vs a *designed* one (§10 rule 2: the
/// unphotographed launch "is worth more than any cutscene because it belongs to the player's
/// attention"). A found event is worth this many times a designed one. Pinned and folded into
/// [`awe_design_hash`].
pub const FOUND_VALUE_MULTIPLIER: f64 = 2.0;

/// The maximum number of awe events the ABI will fold in one call. A cap, not a policy: the page
/// writes the session's awe log into linear memory and the kernel folds it; an unbounded log is
/// not a kernel concern, but a bounded one keeps the memory contract explicit.
pub const AWE_MAX_EVENTS: usize = 256;

// =============================================================================================
// The types
// =============================================================================================

/// The source of an awe event (§10 rules 1 and 2): *designed* (rationed, one per act, the
/// scripted/announced moment) or *found* (not announced, the unphotographed launch the player was
/// not looking at — worth more because it belongs to the player's attention).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AweSource {
    /// A designed awe event: the scripted moment, rationed to one per act.
    Designed,
    /// A found awe event: the unphotographed launch, not announced, worth more.
    Found,
}

impl AweSource {
    /// The ABI code for the source: `0` = designed, `1` = found.
    pub fn code(self) -> u32 {
        match self {
            AweSource::Designed => 0,
            AweSource::Found => 1,
        }
    }

    /// The human-readable name of the source, for the panel.
    pub fn name(self) -> &'static str {
        match self {
            AweSource::Designed => "designed",
            AweSource::Found => "found",
        }
    }
}

/// The state of the awe budget (§10 rule 1): whether another *designed* awe event is permitted in
/// the current act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AweBudget {
    /// Whether another designed awe event is permitted in the current act. `false` once the one
    /// designed event for the act has been spent — the budget is rationed, and a second is
    /// refused.
    pub permits_designed: bool,
    /// The number of designed awe events already spent in the current act. At most
    /// [`MAX_DESIGNED_PER_ACT`].
    pub designed_spent: u32,
}

/// The full awe verdict (§10): the contrast, the budget, whether the overview is earned, and the
/// awe value.
///
/// Every field is `NaN` (or `false`) if the inputs are invalid — a poisoned awe state has no
/// verdict, the same rule every other module follows. The page treats a refusal as "no awe
/// verdict," not a partial result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AweVerdict {
    /// The contrast between the room and the sky (§10 rule 4). `NaN` on a refusal.
    pub contrast: f64,
    /// The awe budget: whether another designed event is permitted.
    pub budget: AweBudget,
    /// Whether the overview moment is earned (§10 rule 3).
    pub overview_earned: bool,
    /// The awe value: a function of the contrast and the source, never a fake number (§10 rule 5).
    /// `NaN` on a refusal.
    pub awe_value: f64,
}

impl AweVerdict {
    /// Whether this verdict is a refusal — the contrast or the awe value is non-finite. The
    /// verdict is total over valid inputs (boolean presence and `u32` counts cannot be
    /// non-finite), so this is defensive: it is the ABI's contract check, and it would catch a
    /// poisoned contrast if the constants were ever changed to produce one.
    pub fn is_refused(self) -> bool {
        !is_finite(self.contrast) || !is_finite(self.awe_value)
    }
}

// =============================================================================================
// The contrast model
// =============================================================================================

/// The contrast between the cramped room and the sky (§10 rule 4: "contrast is the mechanism").
///
/// The room is the *instrument* that makes the sky large. The contrast exists only when the player
/// is **in the room** (`room_present`) **and** the **sky is visible** (`sky_present`): without the
/// room, the sky is just a sky; without the sky, there is nothing to contrast. The contrast is the
/// difference between the sky's value and the room's value — the gap that makes the sky feel vast.
///
/// `room_present` and `sky_present` are `bool`: whether the player is in the cramped room and
/// whether the sky is in view. The contrast is `CONTRAST_SKY − CONTRAST_ROOM` when both are
/// present, and `0.0` otherwise.
///
/// This is a pure function of presence — it is the *mechanism*, not a number label. The page does
/// not compute the contrast; it asks the kernel and reads it back.
pub fn awe_contrast(room_present: bool, sky_present: bool) -> f64 {
    if room_present && sky_present {
        CONTRAST_SKY - CONTRAST_ROOM
    } else {
        0.0
    }
}

// =============================================================================================
// The budget model
// =============================================================================================

/// The awe budget at a count of designed events already spent in the current act (§10 rule 1:
/// "ration by act. One designed awe event per act.").
///
/// A pure function of `designed_spent`:
///
/// * `designed_spent < MAX_DESIGNED_PER_ACT`: another designed event is **permitted** — the act's
///   one designed awe event has not yet been spent.
/// * `designed_spent >= MAX_DESIGNED_PER_ACT`: the budget is **rationed** — the act's one designed
///   awe event has been spent, and a second is refused. Everything beyond it must be *found*
///   (§10 rule 1: "everything else must be found").
///
/// The budget is the kernel's fold, so the page cannot spend a second designed awe by calling the
/// export twice: the count is the input, and the refusal is the kernel's rule.
pub fn awe_budget(designed_spent: u32) -> AweBudget {
    let permits_designed = designed_spent < MAX_DESIGNED_PER_ACT;
    AweBudget {
        permits_designed,
        designed_spent,
    }
}

// =============================================================================================
// The overview model
// =============================================================================================

/// Whether the overview moment is earned (§10 rule 3: "the overview moment is earned, physical,
/// and quiet").
///
/// The overview is **earned**, not given — it is a function of the session's contrast and history:
///
/// * `contrast >= OVERVIEW_CONTRAST_THRESHOLD`: the sky is large enough to be an overview. The
///   contrast must clear the threshold — a sky that is not large enough has no overview.
/// * `room_returns > 0`: the room has been returned to deliberately. §10 rule 4: "return to it
///   deliberately, years later, in-game." The overview is earned by coming back to the room that
///   makes the sky large, not by arriving at the sky once.
///
/// Both conditions must hold. A high contrast with no return is not earned; a return with no
/// contrast is not earned. The overview is a pure function of the contrast and the return count —
/// the page computes no overview rule of its own.
pub fn awe_overview(contrast: f64, room_returns: u32) -> bool {
    contrast >= OVERVIEW_CONTRAST_THRESHOLD && room_returns > 0
}

// =============================================================================================
// The awe value model
// =============================================================================================

/// The awe value of an event (§10 rule 5: "never fake scale with numbers. Awe comes from *being
/// somewhere*, not from a '1,000,000 km' label.").
///
/// The value is a function of the **contrast** (being somewhere — the room and sky both present)
/// and the event's **source** (§10 rule 2: the unphotographed launch is worth more than a
/// cutscene because it belongs to the player's attention):
///
/// ```text
/// awe_value = contrast × (source == Found ? FOUND_VALUE_MULTIPLIER : 1.0)
/// ```
///
/// A *found* event is worth [`FOUND_VALUE_MULTIPLIER`] times a *designed* one at the same
/// contrast. The value comes from *being somewhere* (the contrast), never from a fabricated number
/// label the page could type. `NaN` (a refusal) if `contrast` is non-finite: a poisoned contrast
/// has no awe value.
pub fn awe_value(contrast: f64, source: AweSource) -> f64 {
    if !is_finite(contrast) {
        return f64::NAN;
    }
    let mult = match source {
        AweSource::Designed => 1.0,
        AweSource::Found => FOUND_VALUE_MULTIPLIER,
    };
    contrast * mult
}

// =============================================================================================
// The full verdict
// =============================================================================================

/// The full awe verdict at a session's awe state (§10).
///
/// A pure function of the session's awe inputs:
///
/// * `designed_spent`: the number of designed awe events already spent in the current act (§10
///   rule 1). The budget is derived from this.
/// * `room_present`: whether the player is in the cramped room (§10 rule 4 — the room is the
///   instrument).
/// * `sky_present`: whether the sky is visible (§10 rule 4 — the contrast needs both).
/// * `room_returns`: how many times the room has been returned to deliberately (§10 rule 3 — the
///   overview is earned by returning).
///
/// The verdict derives the contrast ([`awe_contrast`]), the budget ([`awe_budget`]), whether the
/// overview is earned ([`awe_overview`]), and the awe value ([`awe_value`]) — all from the kernel's
/// rules. The page writes these inputs into linear memory and reads the verdict back; it computes
/// no contrast, no budget, no overview, and no value of its own.
///
/// `NaN` in the contrast and the awe value (a refusal) if any input is invalid: `designed_spent`
/// and `room_returns` are `u32` (no non-finite case), but the contrast is `0.0` when either
/// presence is absent, and the awe value is `NaN` only if the contrast itself is non-finite —
/// which cannot happen from boolean presence, so the verdict is total over valid inputs. The only
/// refusal is the ABI's over-cap event log, which the page treats as "no verdict."
pub fn awe_verdict(
    designed_spent: u32,
    room_present: bool,
    sky_present: bool,
    room_returns: u32,
) -> AweVerdict {
    let contrast = awe_contrast(room_present, sky_present);
    let budget = awe_budget(designed_spent);
    let overview_earned = awe_overview(contrast, room_returns);
    // The awe value is for a *found* event by default: the unphotographed launch is the awe §10
    // rules are built around. The page can call awe_value separately for a designed event.
    let awe_value = awe_value(contrast, AweSource::Found);
    AweVerdict {
        contrast,
        budget,
        overview_earned,
        awe_value,
    }
}

/// The design hash of the awe model's constants: the designed-per-act cap, the room and sky
/// contrast values, the overview threshold, the found multiplier, and the event cap. Mixed so a
/// budget, contrast, or overview computed under different rules is detectable. FNV-1a, the
/// project's standard.
pub fn awe_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fn mix(hash: &mut u64, v: u64) {
        *hash ^= v;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    mix(&mut hash, MAX_DESIGNED_PER_ACT as u64);
    mix(&mut hash, CONTRAST_ROOM.to_bits());
    mix(&mut hash, CONTRAST_SKY.to_bits());
    mix(&mut hash, OVERVIEW_CONTRAST_THRESHOLD.to_bits());
    mix(&mut hash, FOUND_VALUE_MULTIPLIER.to_bits());
    mix(&mut hash, AWE_MAX_EVENTS as u64);
    mix(&mut hash, AweSource::Designed.code() as u64);
    mix(&mut hash, AweSource::Found.code() as u64);
    hash
}
