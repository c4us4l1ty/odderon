//! The company balance sheet and the bankruptcy ending (§12.2).
//!
//! §12.2: *"Bankruptcy is real, recoverable (you keep your knowledge and your Akashi), and moves
//! you to a different path — the backyard shed, the freelancer, the pirate. A game about
//! competence must allow you to lose the company without losing the skill."*
//!
//! [`crate::economy::mission_margin`] is the per-mission balance sheet: the contract price minus
//! the mission's cost. This module is the *company* that accumulates those margins: the running
//! balance, the bankruptcy that a negative balance is, and the recovery path it moves to.
//!
//! The balance is a pure function of the missions' margins — a fold, in the kernel, never in the
//! page. The page holds no running total and no bankruptcy rule; it writes the archive's margins
//! into linear memory and reads the balance, the bankrupt flag, and the path back. That is what
//! makes §12.2 testable: a verifier, given the mission log, calls [`company_balance`] and
//! [`company_state`] and gets the same balance and path the panel shows — and the path is a
//! function of the balance, so the recovery cannot be a page-side choice.
//!
//! Knowledge is preserved across bankruptcy by construction: the recovery path is derived from the
//! *balance*, not from resetting the record. The mission log — the Akashi, the scores, the proofs
//! — is untouched; a bankrupt company keeps everything it earned and only loses the balance sheet.
//!
//! Every function is a pure function of its arguments: the same margins give the same balance and
//! the same path on every platform, every run. That determinism is what makes the company state
//! recomputable from a verified replay (§4.3 rule 4). No allocation, no hidden state, no clock —
//! the same rules every kernel module follows. The debt limits are pinned and folded into
//! [`company_design_hash`], so a balance or path computed under different tiers is detectable.

use helicity_dmath::is_finite;

// =============================================================================================
// The pinned constants
// =============================================================================================

/// The debt — the magnitude of a negative balance — at or below which a bankrupt company falls to
/// the *backyard shed*: the smallest, most recoverable path. Pinned and folded into
/// [`company_design_hash`].
pub const SHED_DEBT_LIMIT_MCU: f64 = 50_000.0;

/// The debt at or below which a bankrupt company falls to the *freelancer*: a deeper hole than the
/// shed, but still a known trade. Above this the path is the *pirate*. Pinned and folded into
/// [`company_design_hash`].
pub const FREELANCER_DEBT_LIMIT_MCU: f64 = 250_000.0;

/// The maximum number of margins the ABI will fold in one call. A cap, not a policy: the page
/// writes the archive's margins into linear memory and the kernel sums them; an unbounded log is
/// not a kernel concern, but a bounded one keeps the memory contract explicit.
pub const COMPANY_MAX_MARGINS: usize = 256;

// =============================================================================================
// The types
// =============================================================================================

/// The path a company is on, per §12.2.
///
/// [`CompanyPath::RocketCompany`] is the company itself — the state when the balance is not
/// negative. The other three are the recovery paths a bankrupt company moves to, ordered by how
/// deep the debt is: the shed (shallowest), the freelancer, the pirate (deepest). The ordering is
/// the model: deeper debt, more desperate path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompanyPath {
    /// The company, solvent. The balance is not negative.
    RocketCompany,
    /// The backyard shed — the shallowest recovery path.
    BackyardShed,
    /// The freelancer — a deeper recovery path.
    Freelancer,
    /// The pirate — the deepest recovery path.
    Pirate,
}

impl CompanyPath {
    /// The ABI code for the path: `0` = the company, `1` = shed, `2` = freelancer, `3` = pirate.
    pub fn code(self) -> u32 {
        match self {
            CompanyPath::RocketCompany => 0,
            CompanyPath::BackyardShed => 1,
            CompanyPath::Freelancer => 2,
            CompanyPath::Pirate => 3,
        }
    }

    /// The human-readable name of the path, for the panel.
    pub fn name(self) -> &'static str {
        match self {
            CompanyPath::RocketCompany => "rocket company",
            CompanyPath::BackyardShed => "backyard shed",
            CompanyPath::Freelancer => "freelancer",
            CompanyPath::Pirate => "pirate",
        }
    }
}

/// The state of the company: the path it is on and whether it is bankrupt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompanyState {
    /// The path the company is on.
    pub path: CompanyPath,
    /// Whether the balance is negative — the bankruptcy itself. `bankrupt` is `true` exactly when
    /// the balance is negative, and the path is then one of the recovery paths.
    pub bankrupt: bool,
}

// =============================================================================================
// The balance model
// =============================================================================================

/// The company's balance, in mission credits (MCU): the running sum of the missions' margins.
///
/// A pure fold of the margins — [`crate::economy::mission_margin`] is the per-mission balance
/// sheet, and the company's balance is the sum of them. A positive balance is a solvent company;
/// a negative balance is the bankruptcy §12.2 makes a valid ending.
///
/// `NaN` (a refusal) if any margin is non-finite, or if the sum overflows to a non-finite value —
/// a company whose margin log is poisoned has no balance, the same rule every other module follows.
/// An empty log is a balance of `0.0`: a company that has flown nothing has neither profit nor
/// debt.
pub fn company_balance(margins: &[f64]) -> f64 {
    let mut balance = 0.0;
    for m in margins {
        if !is_finite(*m) {
            return f64::NAN;
        }
        balance += *m;
    }
    // Overflow to infinity is a refusal, not an infinite balance: a margin log that sums past the
    // finite range is poisoned, not solvent.
    if !is_finite(balance) {
        return f64::NAN;
    }
    balance
}

/// The state of the company at a balance, per §12.2.
///
/// `None` (a refusal) if `balance_mcu` is non-finite: a company with a poisoned balance has no
/// state, and the page must treat the refusal as "no state," not read a partial path.
///
/// The state is a pure function of the balance:
///
/// * `balance >= 0`: solvent — [`CompanyPath::RocketCompany`], not bankrupt. This is the recovery:
///   a company that was bankrupt and flew profitable missions again is back on the company path,
///   having kept its knowledge and its Akashi (the mission log is not touched).
/// * `balance < 0`: bankrupt. The debt is `-balance`, and the path is the tier the debt falls in:
///   at or below [`SHED_DEBT_LIMIT_MCU`] the backyard shed, at or below
///   [`FREELANCER_DEBT_LIMIT_MCU`] the freelancer, above it the pirate.
pub fn company_state(balance_mcu: f64) -> Option<CompanyState> {
    if !is_finite(balance_mcu) {
        return None;
    }
    let bankrupt = balance_mcu < 0.0;
    let path = if !bankrupt {
        CompanyPath::RocketCompany
    } else {
        let debt = -balance_mcu;
        if debt <= SHED_DEBT_LIMIT_MCU {
            CompanyPath::BackyardShed
        } else if debt <= FREELANCER_DEBT_LIMIT_MCU {
            CompanyPath::Freelancer
        } else {
            CompanyPath::Pirate
        }
    };
    Some(CompanyState { path, bankrupt })
}

/// The design hash of the company model's constants: the shed and freelancer debt tiers and the
/// margin cap. Mixed so a balance or path computed under different tiers is detectable. FNV-1a,
/// the project's standard.
pub fn company_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fn mix(hash: &mut u64, v: u64) {
        *hash ^= v;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    mix(&mut hash, SHED_DEBT_LIMIT_MCU.to_bits());
    mix(&mut hash, FREELANCER_DEBT_LIMIT_MCU.to_bits());
    mix(&mut hash, COMPANY_MAX_MARGINS as u64);
    hash
}
