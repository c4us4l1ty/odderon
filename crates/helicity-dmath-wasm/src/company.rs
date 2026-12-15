//! The company balance sheet and the bankruptcy ending (Block 16: §12.2)
//!
//! `helicity_astro::company` is the company that accumulates [`helicity_astro::economy::mission_margin`]
//! into a running balance, derives the bankruptcy a negative balance is, and picks the recovery path
//! (§12.2). The balance is a kernel fold of the missions' margins and the path is a function of the
//! balance, so the company state is recomputable from the verified replay and the recovery cannot be
//! a page-side choice.

/// Read `n` margins from linear memory at `margins_off` into a bounded owned array, refusing if `n`
/// exceeds [`helicity_astro::company::COMPANY_MAX_MARGINS`].
fn read_margins(
    margins_off: u32,
    n: u32,
) -> Option<[f64; helicity_astro::company::COMPANY_MAX_MARGINS]> {
    let n = n as usize;
    if n > helicity_astro::company::COMPANY_MAX_MARGINS {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against COMPANY_MAX_MARGINS above.
    let raw = unsafe { core::slice::from_raw_parts(margins_off as *const f64, n) };
    let mut arr = [0.0f64; helicity_astro::company::COMPANY_MAX_MARGINS];
    arr[..n].copy_from_slice(raw);
    Some(arr)
}

/// The company's balance, in mission credits (MCU): the running sum of the missions' margins, §12.2.
///
/// Reads `n` margins from linear memory at `margins_off`, sums them, and writes the balance to
/// `out_off[0]`. Returns 1 on success, 0 if `n` exceeds the margin cap, a margin is non-finite, or
/// the sum overflows (a refusal — the page must treat 0 as "no balance," not read a partial sum).
#[unsafe(no_mangle)]
pub extern "C" fn company_balance(margins_off: u32, n: u32, out_off: u32) -> u32 {
    let margins = match read_margins(margins_off, n) {
        Some(m) => m,
        None => return 0,
    };
    let balance = helicity_astro::company::company_balance(&margins[..n as usize]);
    // A refusal is a refusal: the kernel returns NaN on a poisoned or overflowing log, and the ABI
    // reports 0.
    if balance.is_nan() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to one f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, 1) };
    out[0] = balance;
    1
}

/// The state of the company at a balance: the recovery path and the bankrupt flag, §12.2.
///
/// Writes the path code (u32) to `out_off` and the bankrupt flag (u32, `1` = bankrupt) to
/// `out_off + 4`. Returns 2 on success, 0 if the balance is non-finite (a refusal — the page must
/// treat 0 as "no state," not read a default path).
#[unsafe(no_mangle)]
pub extern "C" fn company_state(balance_mcu: f64, out_off: u32) -> u32 {
    let Some(st) = helicity_astro::company::company_state(balance_mcu) else {
        return 0;
    };
    // SAFETY: the caller guarantees `out_off` points to two u32 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut u32, 2) };
    out[0] = st.path.code();
    out[1] = if st.bankrupt { 1 } else { 0 };
    2
}

/// The design hash of the company model's constants: the shed and freelancer debt tiers and the
/// margin cap.
#[unsafe(no_mangle)]
pub extern "C" fn company_design_hash() -> u64 {
    helicity_astro::company::company_design_hash()
}
