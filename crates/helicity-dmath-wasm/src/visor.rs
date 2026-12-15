//! The two visors and the adaptive help (Block 17: §13.1, §13.2)
//!
//! `helicity_astro::visor` owns the two rules §13 makes kernel-owned rather than page-side: what
//! each visor shows, and the stuck verdict + help kind derived from a run of mission outcomes.
//! These exports are the ABI the page calls:
//!
//! * `visor_mode` takes the visor position (`0` = down, `1` = up — a player input, a physical
//! object flipped) and returns what the visor shows (`0` = annotated, `1` = raw). **Same
//! physics either way** — the visor changes the lens, never the model. Returns 2 on refusal (an
//! invalid visor code has no mode, so the page treats it as "no mode" rather than rendering a
//! default).
//! * `help_state` reads `n` mission outcomes (`u8`: `1` = met the Δv budget, `0` = missed) from
//! linear memory at `outcomes_off`, folds the trailing run of identical failures, and writes the
//! `HelpState` to `out_off` as 3 u32: `[stuck, kind, streak]`. Returns 3 on success, 0 if `n`
//! exceeds the cap (a refusal — the page treats 0 as "no help"). The help escalates with the
//! streak depth: colleague → protégé → drawer note.
//! * `visor_design_hash` pins the visor and help constants (the stuck and escalation thresholds and
//! the outcome cap) into a u64, so a mode or a stuck verdict computed under different tiers is
//! detectable.

/// The number of u32 fields written by [`crate::visor::help_state`]: the stuck flag, the help kind, and the
/// failure streak.
const VISOR_HELP_U32S: usize = 3;

/// What the visor shows, per §13.1. Takes the visor position code (`0` = down, `1` = up) and
/// returns the mode code (`0` = annotated, `1` = raw), or `2` on refusal.
///
/// The visor position is a player input — a physical object the player flips — so the page owns
/// the position; the kernel owns what each position *shows*. **Same physics either way**: the
/// visor changes the lens, never the model, which is what makes "two visors, not two
/// difficulties" mechanical.
#[unsafe(no_mangle)]
pub extern "C" fn visor_mode(visor_code: u32) -> u32 {
    let Some(visor) = helicity_astro::visor::Visor::from_code(visor_code) else {
        return 2;
    };
    helicity_astro::visor::visor_mode(visor).code()
}

/// The state of the adaptive help, per §13.2.
///
/// Reads `n` mission outcomes (`u8`: `1` = met the Δv budget, `0` = missed) from linear memory at
/// `outcomes_off`, folds the trailing run of identical failures, and writes the `HelpState` to
/// `out_off` as 3 u32: `[stuck, kind, streak]`. Returns 3 on success, 0 if `n` exceeds
/// [`helicity_astro::visor::HELP_MAX_OUTCOMES`] (a refusal — the page treats 0 as "no help," not a
/// partial verdict).
///
/// The kernel counts the trailing run of misses: "repeated identical failure" is the run at the
/// *end* of the log, and the help escalates with its depth (colleague → protégé → drawer note).
/// The page writes the outcomes and reads the verdict back; it computes no stuckness and no help
/// rule of its own.
#[unsafe(no_mangle)]
pub extern "C" fn help_state(outcomes_off: u32, n: u32, out_off: u32) -> u32 {
    let n = n as usize;
    if n > helicity_astro::visor::HELP_MAX_OUTCOMES {
        return 0;
    }
    // SAFETY: bounded by the caller's guarantee, checked against HELP_MAX_OUTCOMES above.
    let raw = unsafe { core::slice::from_raw_parts(outcomes_off as *const u8, n) };
    let s = helicity_astro::visor::help_state(raw);
    // SAFETY: the caller guarantees `out_off` points to VISOR_HELP_U32S u32 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut u32, VISOR_HELP_U32S) };
    out[0] = u32::from(s.stuck);
    out[1] = s.kind.code();
    out[2] = s.streak;
    VISOR_HELP_U32S as u32
}

/// The design hash of the visor and help model's constants: the stuck and escalation thresholds,
/// the outcome cap, and the visor codes. A mode or a stuck verdict computed under a different
/// constant set has a different hash.
#[unsafe(no_mangle)]
pub extern "C" fn visor_design_hash() -> u64 {
    helicity_astro::visor::visor_design_hash()
}
