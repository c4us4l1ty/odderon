//! The city is the quest board (Block 18: §11.1)
//!
//! `helicity_astro::city` owns the contract generation rule §11.1 makes kernel-owned rather than
//! page-side: contracts arrive through four diegetic channels (paper, phone call, at the gate,
//! bulletin board), but what contract arrives, and through which channel, is the kernel's rule.
//! These exports are the ABI the page calls:
//!
//! * `contract_generate` takes a `seed` (u64) and the company's path code (Block 16's
//! `CompanyPath`: `0` = rocket company, `1` = backyard shed, `2` = freelancer, `3` = pirate)
//! and generates a contract deterministically — the same seed and path give the same contract on
//! every platform, every run. The parameters are drawn from ranges around the price model's
//! reference point and modulated by the company's path ("real economics"); the price is the
//! kernel's `contract_price`; the arrival channel is derived from the contract's own price and
//! risk. Writes the contract to `out_off` as 5 f64 then a u32 channel code. Returns 6 on
//! success, 0 on refusal (an invalid path code or a non-finite price).
//! * `city_design_hash` pins the city/contract model's constants.

/// The number of f64 fields written by [`crate::city::contract_generate`]: the Δv, mass, risk, window, and
/// price. The channel code follows as a u32.
const CITY_CONTRACT_FLOATS: usize = 5;

/// Generate a contract from a seed and the company's economic state, §11.1.
///
/// Takes a `seed` (u64) and the company's path code (u32: `0` = rocket company, `1` = backyard
/// shed, `2` = freelancer, `3` = pirate), generates a contract deterministically, and writes it to
/// `out_off` as 5 f64 followed by a u32 channel code: `[dv_km_s, mass_kg, risk, window_days,
/// price_mcu]` then `channel`. Returns 6 on success, 0 on refusal (an invalid path code or a
/// non-finite price — the page must treat 0 as "no contract," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn contract_generate(seed: u64, path_code: u32, out_off: u32) -> u32 {
    let c = helicity_astro::city::contract_generate(seed, path_code);
    // A refusal is a refusal: the kernel returns a refused contract (any field NaN), and the ABI
    // reports 0.
    if c.is_refused() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to CITY_CONTRACT_FLOATS f64 followed by one
    // u32 in linear memory.
    let out_f =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, CITY_CONTRACT_FLOATS) };
    out_f[0] = c.dv_km_s;
    out_f[1] = c.mass_kg;
    out_f[2] = c.risk;
    out_f[3] = c.window_days;
    out_f[4] = c.price_mcu;
    // The channel code is a u32 written after the five f64 (at byte offset CITY_CONTRACT_FLOATS * 8).
    let out_u = unsafe {
        core::slice::from_raw_parts_mut((out_off + CITY_CONTRACT_FLOATS as u32 * 8) as *mut u32, 1)
    };
    out_u[0] = c.channel.code();
    // 6 = the five f64 fields plus the one u32 channel code.
    6
}

/// The design hash of the city/contract model's constants: the reference centres, the range
/// half-widths, the path modulation multipliers, the channel thresholds, and the contract cap.
#[unsafe(no_mangle)]
pub extern "C" fn city_design_hash() -> u64 {
    helicity_astro::city::city_design_hash()
}
