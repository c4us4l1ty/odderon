//! The playable session (§3.2, §3.3, §8).
//!
//! §3.2 defines the mission loop — `BRIEF → DESIGN → PREDICT → EXECUTE → DEBRIEF → RECORD` — and
//! §3.3 defines the session arc that contains it: *"Two or three missions, or one large one.
//! Rises: first contact with a new system → struggle → the moment it works → a quiet return.
//! Ends on a designed ending and one open loop."*
//!
//! The mission-loop *mechanics* — the contract, the price, the prediction, the achieved Δv, the
//! score, the Esse rating, the peak, the ending — are owned by their own modules and were built
//! in earlier blocks. What this module owns is the **session arc**: the one mechanical claim that
//! says *where in the arc the player is* and *whether the session should end*. It is a pure
//! function of the missions' outcomes, so it is recomputable from a verified replay (§4.3 rule 4)
//! and cannot be a page-side flag the player could skip past.
//!
//! The page orchestrates the beats (which contract is live, what the player does next) — that is
//! game flow, the same way the mission's Δv budget is a page input. But **the arc verdict is the
//! kernel's**: [`session_arc`] takes the missions' outcomes and the peak state and reads the phase
//! and the end-of-session verdict back. The page holds no arc counter and no end rule of its own.
//!
//! The phase model, straight from §3.3:
//!
//! 1. **FIRST** — before any mission is flown. The player has not yet made first contact.
//! 2. **STRUGGLE** — missions are flowing but the predictions are not all met. This is the
//!    productive-failure phase (§2.2): the player is learning, and the arc has not yet turned.
//! 3. **WORKS** — the player has met every prediction so far. The arc has turned: the moment it
//!    works. The session is not over; the quiet return is still to come.
//! 4. **RETURN** — the arc is complete. The session ends on the designed ending (§9.2) and one
//!    open loop, never on a failure screen (§3.3).
//!
//! The arc completes after a bounded number of missions ([`ARC_COMPLETE_MISSIONS`]): §3.3 says
//! "two or three missions, or one large one." The bound is pinned and folded into
//! [`session_design_hash`], so an arc computed under different rules is detectable.

use odderon_dmath::is_finite;

// =============================================================================================
// The pinned constants
// =============================================================================================

/// The number of missions at which the session arc is complete and the session ends on the
/// designed ending (§3.3: "two or three missions, or one large one"). Pinned and folded into
/// [`session_design_hash`].
pub const ARC_COMPLETE_MISSIONS: u32 = 3;

// =============================================================================================
// The types
// =============================================================================================

/// Where the player is in the session arc (§3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionPhase {
    /// Before any mission is flown. The player has not yet made first contact.
    First,
    /// Missions are flowing but the predictions are not all met — the productive-failure phase.
    Struggle,
    /// The player has met every prediction so far. The arc has turned: the moment it works.
    Works,
    /// The arc is complete. The session ends on the designed ending and one open loop.
    Return,
}

impl SessionPhase {
    /// The ABI code for the phase: `0` = first, `1` = struggle, `2` = works, `3` = return.
    pub fn code(self) -> u32 {
        match self {
            SessionPhase::First => 0,
            SessionPhase::Struggle => 1,
            SessionPhase::Works => 2,
            SessionPhase::Return => 3,
        }
    }

    /// The human-readable name of the phase, for the panel.
    pub fn name(self) -> &'static str {
        match self {
            SessionPhase::First => "first contact",
            SessionPhase::Struggle => "struggle",
            SessionPhase::Works => "it works",
            SessionPhase::Return => "the return",
        }
    }
}

/// The session arc verdict (§3.3): the phase, the missions flown, how many met their prediction,
/// and whether the session should end on the designed ending.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SessionArc {
    /// Where the player is in the arc.
    pub phase: SessionPhase,
    /// The number of missions flown and scored in the session.
    pub missions: u32,
    /// The number of those missions whose committed prediction was met.
    pub met: u32,
    /// Whether the arc is complete and the session should end on the designed ending (§9.2).
    /// `true` only in the return phase.
    pub ends_session: bool,
}

impl SessionArc {
    /// Whether this arc is a refusal — the inputs are non-finite or the phase is out of range.
    /// The arc is total over valid inputs (`u32` counts cannot be non-finite), so this is the
    /// ABI's contract check, defensive against a poisoned input.
    pub fn is_refused(self) -> bool {
        // The phase code must be one of the four; the counts are u32 and always finite. The check
        // is the contract: a phase code outside the enum is a refusal, not a phase.
        !(self.phase.code() <= 3)
    }
}

// =============================================================================================
// The arc model
// =============================================================================================

/// The session arc at a session's outcomes (§3.3).
///
/// A pure function of:
///
/// * `missions`: the number of missions flown and scored in the session.
/// * `met`: how many of those missions met their committed prediction.
/// * `peak_fired`: whether the epistemic peak (§9.5) has fired — the golden-hour lighting that
///   can close the session at its highest point. The peak itself is owned by the epistemic module;
///   this module takes its firing state as an input and folds it into the end verdict.
///
/// The phase:
///
/// * `missions == 0` → **First**: the player has not yet made first contact.
/// * `missions >= 1` and `met < missions` → **Struggle**: the player is missing predictions, the
///   productive-failure phase. The arc has not turned.
/// * `missions >= 1` and `met == missions` and `missions < ARC_COMPLETE_MISSIONS` → **Works**:
///   the player has met every prediction. The arc has turned — the moment it works.
/// * `missions >= ARC_COMPLETE_MISSIONS` → **Return**: the arc is complete.
///
/// The end verdict: the session ends when the arc is in the return phase, **or** when the peak
/// has fired and the player is in the works phase (the peak closes the session at its highest
/// point, §9.5). A session never ends in the struggle phase: §3.3 says it "never ends on a failure
/// screen," and the struggle phase is exactly the failure the arc is built to carry through.
pub fn session_arc(missions: u32, met: u32, peak_fired: bool) -> SessionArc {
    // The peak can close the session early, but only once the player has actually made the arc
    // turn — a peak that fires during the struggle is the moment it works, not the ending. The
    // peak closes the session from the works phase onward.
    let phase = if missions >= ARC_COMPLETE_MISSIONS {
        SessionPhase::Return
    } else if missions == 0 {
        SessionPhase::First
    } else if met < missions {
        SessionPhase::Struggle
    } else {
        SessionPhase::Works
    };

    // The end verdict: the arc is complete (return), or the peak has fired and the arc has turned
    // (works or return). Never in first or struggle — the session carries the failure through.
    let ends_session = matches!(phase, SessionPhase::Return)
        || (peak_fired && matches!(phase, SessionPhase::Works | SessionPhase::Return));

    SessionArc {
        phase,
        missions,
        met,
        ends_session,
    }
}

/// The design hash of the session arc's constants: the arc-complete mission count and the four
/// phase codes. Mixed so an arc computed under different rules is detectable. FNV-1a, the
/// project's standard.
pub fn session_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fn mix(hash: &mut u64, v: u64) {
        *hash ^= v;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    mix(&mut hash, ARC_COMPLETE_MISSIONS as u64);
    mix(&mut hash, SessionPhase::First.code() as u64);
    mix(&mut hash, SessionPhase::Struggle.code() as u64);
    mix(&mut hash, SessionPhase::Works.code() as u64);
    mix(&mut hash, SessionPhase::Return.code() as u64);
    hash
}
