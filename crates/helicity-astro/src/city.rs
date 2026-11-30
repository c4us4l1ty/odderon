//! The city is the quest board — contract generation (§11.1).
//!
//! §11.1: *"No quest markers. Contracts arrive as paper, phone calls, people at the gate, and
//! bulletin boards. Jobs are generated from real catalogs and real economics, so they are infinite
//! without being random nonsense."*
//!
//! This module owns the **contract generation rule** — the kernel-side half of §11.1. The page
//! renders contracts arriving through four diegetic channels (a paper, a phone call, a person at
//! the gate, a bulletin board), but **what contract arrives, and through which channel, is the
//! kernel's rule**, not a page-side random draw. The page writes a seed and the company's current
//! economic state into linear memory and reads the generated contract back; it holds no catalog, no
//! generation rule, and no channel-picking logic of its own.
//!
//! Three mechanisms, all pure functions so they are recomputable from a verified replay
//! (§4.3 rule 4):
//!
//! 1. **THE GENERATION IS DETERMINISTIC.** [`contract_generate`] takes a `seed` (a `u64`) and the
//!    company's path code (from [`crate::company::CompanyPath`], Block 16's economic state) and
//!    produces a contract by mixing the seed through a pinned hash. The same seed and the same
//!    company state give the same contract on every platform, every run. There is no clock, no
//!    `Math.random`, no hidden state — "infinite without being random nonsense" is a pure function
//!    of the seed, which is what makes the contract recomputable from a replay.
//!
//! 2. **THE ECONOMICS ARE REAL.** The contract's parameters are drawn from ranges around the price
//!    model's reference point ([`crate::mission::DV_REF_KM_S`], [`crate::mission::MASS_REF_KG`],
//!    [`crate::mission::WINDOW_REF_DAYS`]) — the same constants that price a contract in §12.1 —
//!    and the company's path **modulates** those ranges. A solvent rocket company gets standard
//!    contracts; a backyard shed gets small, safe jobs; a freelancer gets tighter windows and more
//!    risk; a pirate gets large, risky, high-paying contracts. That is "real economics": the
//!    company's state (Block 16's balance sheet) determines what work is available, so the quest
//!    board is a function of the verified replay, not a fixed list.
//!
//! 3. **THE PRICE IS THE KERNEL'S.** The contract's price is [`crate::mission::contract_price`] —
//!    the same price model §12.1 makes kernel-owned. The page generates no price of its own; it
//!    asks the kernel for the price the generated parameters produce.
//!
//! 4. **THE CHANNEL IS DERIVED, NOT CHOSEN.** [`ContractChannel`] is the four arrival channels
//!    §11.1 names. The channel is a function of the contract's own properties (its price tier and
//!    risk), not a page-side presentation choice — so the way a contract arrives is as much a
//!    consequence of the replay as the contract itself.
//!
//! Every function is a pure function of its arguments: the same seed and the same company path
//! give the same contract, the same price, and the same channel on every platform, every run. No
//! allocation, no hidden state, no clock — the same rules every kernel module follows. The ranges,
//! the modulation, and the channel thresholds are pinned and folded into [`city_design_hash`], so
//! a contract generated under different catalog ranges or channel rules is detectable.

use helicity_dmath::is_finite;

// =============================================================================================
// The pinned constants
// =============================================================================================

/// The reference Δv, km/s, the contract generation is centred on — the same reference the price
/// model (§12.1) is calibrated against. A contract's Δv is drawn from a range around this value,
/// modulated by the company's path. Pinned and folded into [`city_design_hash`].
pub const DV_CENTRE_KM_S: f64 = crate::mission::DV_REF_KM_S;

/// The reference mass, kg, the contract generation is centred on — the same reference the price
/// model uses. Pinned and folded into [`city_design_hash`].
pub const MASS_CENTRE_KG: f64 = crate::mission::MASS_REF_KG;

/// The reference window, days, the contract generation is centred on — the same reference the
/// price model uses. Pinned and folded into [`city_design_hash`].
pub const WINDOW_CENTRE_DAYS: f64 = crate::mission::WINDOW_REF_DAYS;

/// The half-width of the Δv range, km/s, around [`DV_CENTRE_KM_S`] for a standard rocket-company
/// contract. A contract's Δv is drawn from `[centre − half, centre + half]` before path
/// modulation. Pinned and folded into [`city_design_hash`].
pub const DV_HALF_WIDTH_KM_S: f64 = 3.0;

/// The half-width of the mass range, kg, around [`MASS_CENTRE_KG`] for a standard contract.
/// Pinned and folded into [`city_design_hash`].
pub const MASS_HALF_WIDTH_KG: f64 = 200.0;

/// The half-width of the window range, days, around [`WINDOW_CENTRE_DAYS`] for a standard
/// contract. Pinned and folded into [`city_design_hash`].
pub const WINDOW_HALF_WIDTH_DAYS: f64 = 15.0;

/// The reference risk, the centre of the risk range for a standard contract. Risk is in `[0, 1]`.
/// Pinned and folded into [`city_design_hash`].
pub const RISK_CENTRE: f64 = 0.4;

/// The half-width of the risk range for a standard contract. A contract's risk is drawn from
/// `[centre − half, centre + half]`, clamped to `[0, 1]`. Pinned and folded into
/// [`city_design_hash`].
pub const RISK_HALF_WIDTH: f64 = 0.3;

/// The multiplier on the Δv range for a backyard-shed company: smaller jobs, lower Δv. Below 1.0.
/// Pinned and folded into [`city_design_hash`].
pub const SHED_DV_MULT: f64 = 0.5;

/// The multiplier on the mass range for a backyard-shed company: lighter vehicles. Below 1.0.
/// Pinned and folded into [`city_design_hash`].
pub const SHED_MASS_MULT: f64 = 0.4;

/// The multiplier on the risk range centre for a backyard-shed company: safer jobs. Below 1.0.
/// Pinned and folded into [`city_design_hash`].
pub const SHED_RISK_MULT: f64 = 0.6;

/// The multiplier on the Δv range for a freelancer company: medium jobs, slightly higher Δv.
/// Pinned and folded into [`city_design_hash`].
pub const FREELANCER_DV_MULT: f64 = 1.1;

/// The multiplier on the risk range centre for a freelancer company: more risk. Above 1.0.
/// Pinned and folded into [`city_design_hash`].
pub const FREELANCER_RISK_MULT: f64 = 1.4;

/// The multiplier on the window range for a freelancer company: tighter windows. Below 1.0.
/// Pinned and folded into [`city_design_hash`].
pub const FREELANCER_WINDOW_MULT: f64 = 0.7;

/// The multiplier on the Δv range for a pirate company: large, ambitious jobs. Above 1.0.
/// Pinned and folded into [`city_design_hash`].
pub const PIRATE_DV_MULT: f64 = 1.6;

/// The multiplier on the mass range for a pirate company: heavier payloads. Above 1.0.
/// Pinned and folded into [`city_design_hash`].
pub const PIRATE_MASS_MULT: f64 = 1.8;

/// The multiplier on the risk range centre for a pirate company: far more risk. Above 1.0.
/// Pinned and folded into [`city_design_hash`].
pub const PIRATE_RISK_MULT: f64 = 2.0;

/// The price, in MCU, at which a contract is considered *high-value* for channel derivation: above
/// this, a contract arrives by phone call (a personal call for a big job). Pinned and folded into
/// [`city_design_hash`].
pub const PHONE_PRICE_THRESHOLD_MCU: f64 = 150_000.0;

/// The risk at which a contract is considered *risky* for channel derivation: at or above this, a
/// risky contract arrives by phone call (a personal call for a dangerous job). Pinned and folded
/// into [`city_design_hash`].
pub const PHONE_RISK_THRESHOLD: f64 = 0.7;

/// The maximum number of contracts the ABI will generate in one call. A cap, not a policy: the
/// page writes a batch of seeds into linear memory and the kernel generates each; an unbounded
/// batch is not a kernel concern, but a bounded one keeps the memory contract explicit.
pub const CITY_MAX_CONTRACTS: usize = 64;

// =============================================================================================
// The types
// =============================================================================================

/// The channel a contract arrives through (§11.1): the four diegetic arrivals, no quest markers.
///
/// The channel is **derived** from the contract's own properties (its price and risk), not chosen
/// by the page — so the way a contract arrives is as much a consequence of the replay as the
/// contract itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContractChannel {
    /// A paper contract, on a desk. The routine, formal arrival.
    Paper,
    /// A phone call. A personal arrival, for a high-value or high-risk contract.
    Phone,
    /// A person at the gate. A direct, in-person arrival.
    Gate,
    /// A bulletin board. A public, posted arrival.
    Bulletin,
}

impl ContractChannel {
    /// The ABI code for the channel: `0` = paper, `1` = phone, `2` = gate, `3` = bulletin.
    pub fn code(self) -> u32 {
        match self {
            ContractChannel::Paper => 0,
            ContractChannel::Phone => 1,
            ContractChannel::Gate => 2,
            ContractChannel::Bulletin => 3,
        }
    }

    /// The human-readable name of the channel, for the panel.
    pub fn name(self) -> &'static str {
        match self {
            ContractChannel::Paper => "paper",
            ContractChannel::Phone => "phone call",
            ContractChannel::Gate => "at the gate",
            ContractChannel::Bulletin => "bulletin board",
        }
    }
}

/// A generated contract (§11.1): the work it asks for, its price, and the channel it arrives
/// through.
///
/// Every field is `NaN` (or an invalid channel) if the generation refused — a poisoned seed or an
/// invalid path code has no contract, the same rule every other module follows. The page treats a
/// refusal as "no contract," not a partial result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contract {
    /// The mission's Δv budget, km/s.
    pub dv_km_s: f64,
    /// The payload mass, kg.
    pub mass_kg: f64,
    /// The mission's risk, in `[0, 1]`.
    pub risk: f64,
    /// The mission window, days.
    pub window_days: f64,
    /// The contract price, in MCU: [`crate::mission::contract_price`] on the generated parameters.
    pub price_mcu: f64,
    /// The channel the contract arrives through. Invalid (`None`-like) on a refusal.
    pub channel: ContractChannel,
}

impl Contract {
    /// A refused contract: every field is `NaN`, the channel is [`ContractChannel::Paper`] (an
    /// unreachable placeholder — a refused contract has no channel). A contract with a poisoned
    /// seed has no work, no price, and no arrival.
    fn refused() -> Self {
        Self {
            dv_km_s: f64::NAN,
            mass_kg: f64::NAN,
            risk: f64::NAN,
            window_days: f64::NAN,
            price_mcu: f64::NAN,
            channel: ContractChannel::Paper,
        }
    }

    /// Whether this contract is a refusal — any field non-finite.
    pub fn is_refused(self) -> bool {
        !is_finite(self.dv_km_s)
            || !is_finite(self.mass_kg)
            || !is_finite(self.risk)
            || !is_finite(self.window_days)
            || !is_finite(self.price_mcu)
    }
}

// =============================================================================================
// The deterministic hash
// =============================================================================================

/// Mix a `u64` into the FNV-1a hash, the project's standard.
fn mix(hash: &mut u64, v: u64) {
    *hash ^= v;
    *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
}

/// Draw a deterministic `f64` in `[0, 1)` from a hash state, advancing the state.
///
/// A counter-based hash: each draw mixes a distinct counter into the running hash, so consecutive
/// draws from the same seed produce a deterministic, well-distributed sequence — no `Math.random`,
/// no clock, no hidden state. "Infinite without being random nonsense" is this function applied
/// to the seed.
fn draw_unit(state: &mut u64) -> f64 {
    let mut h = *state;
    mix(&mut h, 0x9e37_79b9_7f4a_7c15); // a distinct mixing constant per draw
    *state = h;
    // Map the top 53 bits of the hash to [0, 1). 53 bits is the exact integer precision of an
    // f64's mantissa, so the mapping is uniform over the representable values in [0, 1).
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Map a value drawn from `[0, 1)` into `[lo, hi]`.
fn map_range(u: f64, lo: f64, hi: f64) -> f64 {
    lo + u * (hi - lo)
}

/// Clamp a value to `[lo, hi]`.
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

// =============================================================================================
// The contract generation model
// =============================================================================================

/// Generate a contract from a seed and the company's economic state (§11.1).
///
/// A pure function of `seed` and `path_code`:
///
/// 1. **Seed the hash.** The seed and the path code are mixed into a deterministic hash state. The
///    same seed and path give the same hash state on every platform, every run.
/// 2. **Draw the parameters.** Four draws from the hash state produce the contract's Δv, mass,
///    risk, and window, each mapped into a range around the price model's reference point
///    ([`DV_CENTRE_KM_S`], [`MASS_CENTRE_KG`], [`WINDOW_CENTRE_DAYS`], [`RISK_CENTRE`]).
/// 3. **Modulate by the company's path.** The company's economic state (Block 16's
///    [`crate::company::CompanyPath`]) scales those ranges: a shed gets smaller, safer jobs; a
///    freelancer gets tighter windows and more risk; a pirate gets large, risky contracts. This is
///    "real economics" — the quest board is a function of the company's balance sheet.
/// 4. **Price the contract.** The price is [`crate::mission::contract_price`] on the generated
///    parameters — the kernel's price model, not a page-side computation.
/// 5. **Derive the channel.** The arrival channel is a function of the contract's price and risk:
///    a high-value or high-risk contract arrives by phone call; otherwise the channel is derived
///    from the remaining draws.
///
/// `path_code` is the ABI code of [`crate::company::CompanyPath`]: `0` = the rocket company,
/// `1` = the backyard shed, `2` = the freelancer, `3` = the pirate. Any other code is a refusal —
/// an invalid economic state has no contract, so the page treats it as "no contract" rather than
/// generating one for an unknown company.
///
/// `seed` is any `u64`; there is no invalid seed. A seed of `0` is a valid seed (it generates a
/// contract like any other), so the only refusal is an invalid path code or a non-finite result
/// from the price model (a contract whose parameters price to `NaN` has no price, and therefore no
/// contract).
pub fn contract_generate(seed: u64, path_code: u32) -> Contract {
    // Refusal: an invalid company path. The company's economic state is Block 16's; a path code
    // that is not one of the four is not a company the kernel knows, so there is no contract.
    let path = match path_code {
        0 => PathMod::RocketCompany,
        1 => PathMod::BackyardShed,
        2 => PathMod::Freelancer,
        3 => PathMod::Pirate,
        _ => return Contract::refused(),
    };

    // Seed the hash with the seed and the path code, so the same (seed, path) pair always produces
    // the same contract, and different paths produce different contracts for the same seed.
    let mut state = 0xcbf2_9ce4_8422_2325;
    mix(&mut state, seed);
    mix(&mut state, path_code as u64);

    // Draw the four parameters from [0, 1) and map each into its range around the reference point.
    let dv_u = draw_unit(&mut state);
    let mass_u = draw_unit(&mut state);
    let risk_u = draw_unit(&mut state);
    let window_u = draw_unit(&mut state);

    // The base ranges, centred on the price model's reference point.
    let dv_lo = DV_CENTRE_KM_S - DV_HALF_WIDTH_KM_S;
    let dv_hi = DV_CENTRE_KM_S + DV_HALF_WIDTH_KM_S;
    let mass_lo = MASS_CENTRE_KG - MASS_HALF_WIDTH_KG;
    let mass_hi = MASS_CENTRE_KG + MASS_HALF_WIDTH_KG;
    let window_lo = WINDOW_CENTRE_DAYS - WINDOW_HALF_WIDTH_DAYS;
    let window_hi = WINDOW_CENTRE_DAYS + WINDOW_HALF_WIDTH_DAYS;

    // Modulate the ranges by the company's path -- "real economics": the company's state determines
    // what work is available. The modulation scales the centre and the half-width, so a pirate's
    // contracts are both larger and more spread out than a shed's.
    let (dv_lo, dv_hi) = path.modulate_dv(dv_lo, dv_hi);
    let (mass_lo, mass_hi) = path.modulate_mass(mass_lo, mass_hi);
    let (window_lo, window_hi) = path.modulate_window(window_lo, window_hi);
    let risk_centre = path.modulate_risk(RISK_CENTRE);
    let risk_lo = clamp(risk_centre - RISK_HALF_WIDTH, 0.0, 1.0);
    let risk_hi = clamp(risk_centre + RISK_HALF_WIDTH, 0.0, 1.0);

    let dv_km_s = map_range(dv_u, dv_lo, dv_hi);
    let mass_kg = map_range(mass_u, mass_lo, mass_hi);
    let risk = clamp(map_range(risk_u, risk_lo, risk_hi), 0.0, 1.0);
    let window_days = map_range(window_u, window_lo, window_hi);

    // The price is the kernel's price model (§12.1) on the generated parameters. The page computes
    // no price of its own.
    let price_mcu = crate::mission::contract_price(dv_km_s, mass_kg, risk, window_days);

    // A contract whose price is non-finite (a poisoned price model on extreme parameters) has no
    // contract: the price is part of what a contract IS, so a non-finite price is a refusal.
    if !is_finite(price_mcu) {
        return Contract::refused();
    }

    // Derive the channel from the contract's own properties -- not a page-side choice.
    let channel = derive_channel(price_mcu, risk, &mut state);

    Contract {
        dv_km_s,
        mass_kg,
        risk,
        window_days,
        price_mcu,
        channel,
    }
}

/// The path modulation: how a company's economic state scales the contract's parameter ranges.
#[derive(Clone, Copy)]
enum PathMod {
    RocketCompany,
    BackyardShed,
    Freelancer,
    Pirate,
}

impl PathMod {
    /// Modulate the Δv range: scale both endpoints by the path's Δv multiplier.
    fn modulate_dv(self, lo: f64, hi: f64) -> (f64, f64) {
        let m = match self {
            PathMod::RocketCompany => 1.0,
            PathMod::BackyardShed => SHED_DV_MULT,
            PathMod::Freelancer => FREELANCER_DV_MULT,
            PathMod::Pirate => PIRATE_DV_MULT,
        };
        (lo * m, hi * m)
    }

    /// Modulate the mass range: scale both endpoints by the path's mass multiplier.
    fn modulate_mass(self, lo: f64, hi: f64) -> (f64, f64) {
        let m = match self {
            PathMod::RocketCompany => 1.0,
            PathMod::BackyardShed => SHED_MASS_MULT,
            PathMod::Freelancer => 1.0,
            PathMod::Pirate => PIRATE_MASS_MULT,
        };
        (lo * m, hi * m)
    }

    /// Modulate the window range: scale both endpoints by the path's window multiplier.
    fn modulate_window(self, lo: f64, hi: f64) -> (f64, f64) {
        let m = match self {
            PathMod::RocketCompany => 1.0,
            PathMod::BackyardShed => 1.0,
            PathMod::Freelancer => FREELANCER_WINDOW_MULT,
            PathMod::Pirate => 1.0,
        };
        (lo * m, hi * m)
    }

    /// Modulate the risk centre: scale the reference risk by the path's risk multiplier.
    fn modulate_risk(self, centre: f64) -> f64 {
        let m = match self {
            PathMod::RocketCompany => 1.0,
            PathMod::BackyardShed => SHED_RISK_MULT,
            PathMod::Freelancer => FREELANCER_RISK_MULT,
            PathMod::Pirate => PIRATE_RISK_MULT,
        };
        centre * m
    }
}

/// Derive the arrival channel (§11.1) from the contract's own properties.
///
/// The channel is a function of the contract, not a page-side choice:
///
/// * A **high-value** contract (price at or above [`PHONE_PRICE_THRESHOLD_MCU`]) arrives by
///   **phone call** — a personal call for a big job.
/// * A **high-risk** contract (risk at or above [`PHONE_RISK_THRESHOLD`]) arrives by **phone
///   call** — a personal call for a dangerous job.
/// * Otherwise, the remaining hash draws pick among **paper**, **gate**, and **bulletin** — the
///   routine arrivals, derived deterministically from the same seed.
///
/// The function advances the hash state (via `state`) so the channel draw is part of the same
/// deterministic sequence as the parameters — the channel is as much a consequence of the seed as
/// the contract itself.
fn derive_channel(price_mcu: f64, risk: f64, state: &mut u64) -> ContractChannel {
    if price_mcu >= PHONE_PRICE_THRESHOLD_MCU || risk >= PHONE_RISK_THRESHOLD {
        return ContractChannel::Phone;
    }
    // Three routine channels, picked deterministically from the next draw.
    let u = draw_unit(state);
    if u < 0.34 {
        ContractChannel::Paper
    } else if u < 0.67 {
        ContractChannel::Gate
    } else {
        ContractChannel::Bulletin
    }
}

/// The design hash of the city/contract model's constants: the reference centres, the range
/// half-widths, the path modulation multipliers, the channel thresholds, and the contract cap. Mixed
/// so a contract generated under different catalog ranges, modulation, or channel rules is
/// detectable. FNV-1a, the project's standard.
pub fn city_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    mix(&mut hash, DV_CENTRE_KM_S.to_bits());
    mix(&mut hash, MASS_CENTRE_KG.to_bits());
    mix(&mut hash, WINDOW_CENTRE_DAYS.to_bits());
    mix(&mut hash, DV_HALF_WIDTH_KM_S.to_bits());
    mix(&mut hash, MASS_HALF_WIDTH_KG.to_bits());
    mix(&mut hash, WINDOW_HALF_WIDTH_DAYS.to_bits());
    mix(&mut hash, RISK_CENTRE.to_bits());
    mix(&mut hash, RISK_HALF_WIDTH.to_bits());
    mix(&mut hash, SHED_DV_MULT.to_bits());
    mix(&mut hash, SHED_MASS_MULT.to_bits());
    mix(&mut hash, SHED_RISK_MULT.to_bits());
    mix(&mut hash, FREELANCER_DV_MULT.to_bits());
    mix(&mut hash, FREELANCER_RISK_MULT.to_bits());
    mix(&mut hash, FREELANCER_WINDOW_MULT.to_bits());
    mix(&mut hash, PIRATE_DV_MULT.to_bits());
    mix(&mut hash, PIRATE_MASS_MULT.to_bits());
    mix(&mut hash, PIRATE_RISK_MULT.to_bits());
    mix(&mut hash, PHONE_PRICE_THRESHOLD_MCU.to_bits());
    mix(&mut hash, PHONE_RISK_THRESHOLD.to_bits());
    mix(&mut hash, CITY_MAX_CONTRACTS as u64);
    hash
}
