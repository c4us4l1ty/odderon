//! The two visors and the adaptive help (§13.1, §13.2).
//!
//! §13.1: *"`Visor down` (annotated, Eidos, cause-and-effect language) and `visor up` (raw
//! instruments, ranked). The player flips a *physical object* to change it. Same physics. No
//! mode-selection menu, because a menu is an admission that the world isn't enough."*
//!
//! §13.2: *"When the player is stuck (repeated identical failure), help arrives **as a person**: a
//! colleague walks over, or the protégé asks a question, or the drawer has a note in someone else's
//! handwriting. Never a popup. Never 'hint'."*
//!
//! Two mechanisms, one module, both kernel-owned and recomputable from the verified replay
//! (§4.3 rule 4):
//!
//! 1. **THE VISOR (§13.1).** The visor *position* — down or up — is a player input: a physical
//!    object the player flips, so the position itself lives on the page the same way the mission's
//!    Δv budget does. But **what each visor shows** is the kernel's rule, not a page-side
//!    presentation choice: visor down is *annotated* (the Eidos lens, cause-and-effect language,
//!    progressive disclosure — §13.3's "the Eidos visor *is* the accessibility feature"); visor up
//!    is *raw* instruments, ranked, no annotations. The page asks [`visor_mode`] what the current
//!    visor permits and renders that; it does not decide what each visor shows. **Same physics
//!    either way** — the visor changes the lens, never the model, which is the whole point of
//!    "two visors, not two difficulties."
//!
//! 2. **THE ADAPTIVE HELP (§13.2).** "Repeated identical failure" is a property of the mission
//!    log, not of a page-side timer or a popup counter. The kernel folds the missions' outcomes —
//!    each one whether it met its Δv budget — and derives whether the player is *stuck* and which
//!    help event fires: a colleague walking over, the protégé asking a question, or a note in the
//!    drawer. The page writes the outcomes into linear memory and reads the verdict back; it
//!    computes no stuckness and no help rule of its own. The help **escalates with the depth of
//!    the failure streak** — a deeper streak of identical failures reaches a more present help —
//!    and the thresholds are pinned and folded into [`visor_design_hash`], so a stuck verdict
//!    computed under different thresholds is detectable.
//!
//! The help is **never a popup and never a "hint"**: [`HelpKind`] carries, for each non-`None`
//! kind, that it *arrives as a person* ([`HelpKind::arrives_as_person`]). A kind that is not a
//! person is not representable, so the rule that help is diegetic is a type, not a convention.
//!
//! Every function is a pure function of its arguments: the same visor and the same outcomes give
//! the same mode and the same help on every platform, every run. No allocation, no hidden state,
//! no clock — the same rules every kernel module follows. The thresholds are pinned and folded
//! into [`visor_design_hash`], so a mode or a stuck verdict computed under different tiers is
//! detectable.

// =============================================================================================
// The pinned constants
// =============================================================================================

/// The number of consecutive missed budgets (identical failures) at which the player is declared
/// *stuck* and help begins to fire, per §13.2. Pinned and folded into [`visor_design_hash`].
pub const STUCK_STREAK: u32 = 3;

/// The streak depth at which the help is a *colleague walking over* — the first, lightest help,
/// for a player newly stuck. Pinned and folded into [`visor_design_hash`].
pub const COLLEAGUE_STREAK: u32 = STUCK_STREAK;

/// The streak depth at which the help escalates to the *protégé asking a question*. Pinned and
/// folded into [`visor_design_hash`].
pub const PROTEGE_STREAK: u32 = 5;

/// The streak depth at which the help escalates to *a note in the drawer, in someone else's
/// handwriting* — the most present help, for a player long stuck. Pinned and folded into
/// [`visor_design_hash`].
pub const DRAWER_STREAK: u32 = 8;

/// The maximum number of mission outcomes the ABI will fold in one call. A cap, not a policy: the
/// page writes the archive's outcomes into linear memory and the kernel folds them; an unbounded
/// log is not a kernel concern, but a bounded one keeps the memory contract explicit.
pub const HELP_MAX_OUTCOMES: usize = 256;

// =============================================================================================
// The types
// =============================================================================================

/// The visor position the player flips (§13.1). This is a *player input* — a physical object — so
/// the position itself is page state. The kernel owns what each position *shows* ([`visor_mode`]),
/// not the position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visor {
    /// Visor down: annotated, Eidos, cause-and-effect language.
    Down,
    /// Visor up: raw instruments, ranked.
    Up,
}

impl Visor {
    /// The ABI code for the visor: `0` = down, `1` = up.
    pub fn code(self) -> u32 {
        match self {
            Visor::Down => 0,
            Visor::Up => 1,
        }
    }

    /// The human-readable name of the visor, for the panel.
    pub fn name(self) -> &'static str {
        match self {
            Visor::Down => "visor down",
            Visor::Up => "visor up",
        }
    }

    /// Parse an ABI code back into a visor. `None` for any code that is not a visor — a refusal,
    /// so an invalid position has no mode rather than silently rendering as one.
    pub fn from_code(code: u32) -> Option<Visor> {
        match code {
            0 => Some(Visor::Down),
            1 => Some(Visor::Up),
            _ => None,
        }
    }
}

/// What the visor permits (§13.1): the lens, not the physics. **Same physics either way** — the
/// visor changes what is shown, never the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisorMode {
    /// Visor down: annotated. The Eidos lens and cause-and-effect language; progressive
    /// disclosure is the default (§13.3's cognitive budget).
    Annotated,
    /// Visor up: raw. Instruments ranked, no annotations. The complexity is opt-in by flipping
    /// the visor up.
    Raw,
}

impl VisorMode {
    /// The ABI code for the mode: `0` = annotated, `1` = raw.
    pub fn code(self) -> u32 {
        match self {
            VisorMode::Annotated => 0,
            VisorMode::Raw => 1,
        }
    }

    /// The human-readable name of the mode, for the panel.
    pub fn name(self) -> &'static str {
        match self {
            VisorMode::Annotated => "annotated",
            VisorMode::Raw => "raw",
        }
    }
}

/// The kind of help that fires (§13.2). Each non-`None` kind **arrives as a person** — never a
/// popup, never a "hint."
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpKind {
    /// No help: the player is not stuck.
    None,
    /// A colleague walks over.
    Colleague,
    /// The protégé asks a question.
    Protege,
    /// The drawer has a note, in someone else's handwriting.
    DrawerNote,
}

impl HelpKind {
    /// The ABI code for the help kind: `0` = none, `1` = colleague, `2` = protégé, `3` = note.
    pub fn code(self) -> u32 {
        match self {
            HelpKind::None => 0,
            HelpKind::Colleague => 1,
            HelpKind::Protege => 2,
            HelpKind::DrawerNote => 3,
        }
    }

    /// The human-readable name of the help, for the panel.
    pub fn name(self) -> &'static str {
        match self {
            HelpKind::None => "no help",
            HelpKind::Colleague => "a colleague walks over",
            HelpKind::Protege => "the protégé asks a question",
            HelpKind::DrawerNote => "a note in the drawer",
        }
    }

    /// Whether this help **arrives as a person** (§13.2). `None` does not; every real help does.
    /// This is the rule that help is diegetic, carried on the type so a popup cannot be
    /// represented.
    pub fn arrives_as_person(self) -> bool {
        matches!(
            self,
            HelpKind::Colleague | HelpKind::Protege | HelpKind::DrawerNote
        )
    }
}

/// The state of the adaptive help (§13.2): whether the player is stuck, which help fires, and how
/// deep the failure streak is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelpState {
    /// Whether the player is stuck: the failure streak has reached [`STUCK_STREAK`].
    pub stuck: bool,
    /// Which help fires. `HelpKind::None` when not stuck.
    pub kind: HelpKind,
    /// The depth of the current run of consecutive missed budgets — the "repeated identical
    /// failure" the streak is made of.
    pub streak: u32,
}

// =============================================================================================
// The visor rule
// =============================================================================================

/// What the visor shows (§13.1): the kernel's rule, not a page-side presentation choice.
///
/// Visor down is [`VisorMode::Annotated`] — the Eidos lens and cause-and-effect language,
/// progressive disclosure. Visor up is [`VisorMode::Raw`] — instruments ranked, no annotations.
/// **Same physics either way**: the visor changes the lens, never the model, which is what makes
/// "two visors, not two difficulties" mechanical rather than a claim.
pub fn visor_mode(visor: Visor) -> VisorMode {
    match visor {
        Visor::Down => VisorMode::Annotated,
        Visor::Up => VisorMode::Raw,
    }
}

// =============================================================================================
// The adaptive help model
// =============================================================================================

/// The state of the adaptive help at a run of mission outcomes (§13.2).
///
/// `outcomes` is each mission's result, in order: `1` = the mission met its Δv budget, `0` = it
/// missed (a failure). "Repeated identical failure" is a **run of consecutive misses at the end
/// of the log** — the player keeps failing the same way — and the kernel counts that trailing run.
///
/// The verdict is a pure function of the outcomes:
///
/// * `streak < STUCK_STREAK`: not stuck — [`HelpKind::None`]. The player is failing but has not
///   yet failed *repeatedly*; no help fires, because §13.2 help is for being *stuck*.
/// * `streak >= STUCK_STREAK`: stuck. The help **escalates with the depth of the streak**:
///   at or above [`COLLEAGUE_STREAK`] a colleague walks over; at or above [`PROTEGE_STREAK`] the
///   protégé asks a question; at or above [`DRAWER_STREAK`] a note appears in the drawer. A deeper
///   streak reaches a more present help — the rule is monotone in the streak, so a player who
///   stays stuck long enough gets more help, never less.
///
/// An empty log is a streak of `0`: a player who has flown nothing is not stuck, and no help
/// fires. The function is total over valid `u8` outcomes — there is no non-finite case — so the
/// only refusal is the ABI's over-cap log, which the page treats as "no help."
pub fn help_state(outcomes: &[u8]) -> HelpState {
    // Count the trailing run of misses. "Repeated identical failure" is the run at the *end* of
    // the log: the player's most recent attempts are the identical failures that make them stuck.
    let mut streak: u32 = 0;
    for &o in outcomes.iter().rev() {
        if o == 0 {
            streak += 1;
        } else {
            break;
        }
    }
    let stuck = streak >= STUCK_STREAK;
    let kind = if !stuck {
        HelpKind::None
    } else if streak >= DRAWER_STREAK {
        HelpKind::DrawerNote
    } else if streak >= PROTEGE_STREAK {
        HelpKind::Protege
    } else {
        HelpKind::Colleague
    };
    HelpState {
        stuck,
        kind,
        streak,
    }
}

/// The design hash of the visor and help model's constants: the stuck and escalation thresholds
/// and the outcome cap. Mixed so a mode or a stuck verdict computed under different tiers is
/// detectable. FNV-1a, the project's standard.
pub fn visor_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fn mix(hash: &mut u64, v: u64) {
        *hash ^= v;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    mix(&mut hash, STUCK_STREAK as u64);
    mix(&mut hash, COLLEAGUE_STREAK as u64);
    mix(&mut hash, PROTEGE_STREAK as u64);
    mix(&mut hash, DRAWER_STREAK as u64);
    mix(&mut hash, HELP_MAX_OUTCOMES as u64);
    mix(&mut hash, Visor::Down.code() as u64);
    mix(&mut hash, Visor::Up.code() as u64);
    hash
}
