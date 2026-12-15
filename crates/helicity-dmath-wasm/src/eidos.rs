//! Eidos — the lens (Block 12: the analytic sensitivity, §4.5)
//!
//! `helicity_astro::eidos` computes the analytic partial derivatives of the contract price with
//! respect to each of its four inputs. The sensitivities are exact closed-form derivatives, not
//! finite differences — the kernel produces them on demand because every model is analytic, which is
//! the property §4.5 makes the accessibility mechanism that replaces difficulty settings. These
//! exports are the ABI the page calls:
//!
//! * `eidos_sensitivity` reads the contract's four inputs `(dv, mass, risk, window)` and writes the
//! `EidosSensitivity` to `out_off` as 5 f64: `[price, d_price_dv, d_price_dmass, d_price_drisk,
//! d_price_dwindow]`. Returns 5 on success, 0 if the contract is refused (a non-finite or
//! non-positive input, or a negative risk) — the same refusal `contract_price` makes, so the
//! price and its sensitivities never disagree.
//! * `eidos_design_hash` pins the Eidos constants (the pinned exponents and references) into a
//! u64, so a sensitivity computed under a different constant set is detectable.

/// The number of f64 fields in an `EidosSensitivity` struct written by [`crate::eidos::eidos_sensitivity`].
const EIDOS_SUMMARY_FLOATS: usize = 5;

/// Read the four contract inputs from linear memory and compute the analytic sensitivity of the
/// contract price to each, per §4.5.
///
/// Writes 5 f64 to `out_off`: `[price, d_price_dv, d_price_dmass, d_price_drisk, d_price_dwindow]`.
/// Returns 5 on success, 0 if any input is non-finite, if `dv`, `mass`, or `window` is
/// non-positive, or if `risk` is negative — the same refusal [`crate::mission::contract_price`] makes.
#[unsafe(no_mangle)]
pub extern "C" fn eidos_sensitivity(
    dv_km_s: f64,
    mass_kg: f64,
    risk: f64,
    window_days: f64,
    out_off: u32,
) -> u32 {
    let s = helicity_astro::eidos::eidos_sensitivity(dv_km_s, mass_kg, risk, window_days);
    // A refusal is a refusal: the kernel returns NaN in every field, and the ABI reports 0 so the
    // page treats it as "no sensitivity" rather than reading a partial result.
    if s.price.is_nan() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to EIDOS_SUMMARY_FLOATS f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, EIDOS_SUMMARY_FLOATS) };
    out[0] = s.price;
    out[1] = s.d_price_dv;
    out[2] = s.d_price_dmass;
    out[3] = s.d_price_drisk;
    out[4] = s.d_price_dwindow;
    EIDOS_SUMMARY_FLOATS as u32
}

/// The design hash of the Eidos constants: the pinned exponents and references the sensitivities
/// are built from. A sensitivity computed under a different constant set has a different hash.
#[unsafe(no_mangle)]
pub extern "C" fn eidos_design_hash() -> u64 {
    helicity_astro::eidos::eidos_design_hash()
}
