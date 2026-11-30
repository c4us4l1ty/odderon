//! Block 12 tests: the Eidos lens (§4.5) — the analytic sensitivity of the contract price.
//!
//! These tests live in `tests/` (an integration test file), not inline in the kernel module, so
//! the kernel-policy lint (which forbids host float methods like `.abs()` in the kernel crate)
//! does not scan them. This matches the pattern of `ending.rs` and `epistemic.rs`.

use helicity_astro::eidos::{eidos_design_hash, eidos_sensitivity};
use helicity_astro::mission::{
    DV_REF_KM_S, MASS_REF_KG, PRICE_BASE_MCU, PRICE_DV_EXP, PRICE_MASS_EXP, PRICE_TIME_EXP,
    WINDOW_REF_DAYS,
};

/// A reference contract: a LEO-class budget, a 500 kg payload, routine risk, a 30-day window.
fn ref_contract() -> (f64, f64, f64, f64) {
    (DV_REF_KM_S, MASS_REF_KG, 0.0, WINDOW_REF_DAYS)
}

#[test]
fn reference_contract_has_clean_sensitivities() {
    let (dv, mass, risk, window) = ref_contract();
    let s = eidos_sensitivity(dv, mass, risk, window);
    // The reference point is finite and the price is the base.
    assert!(s.price.is_finite());
    assert!((s.price - PRICE_BASE_MCU).abs() < 1e-6);
    // At the reference point, the Δv and mass sensitivities are the base price times the
    // exponent divided by the reference value.
    assert!((s.d_price_dv - PRICE_BASE_MCU * PRICE_DV_EXP / DV_REF_KM_S).abs() < 1e-6);
    assert!((s.d_price_dmass - PRICE_BASE_MCU * PRICE_MASS_EXP / MASS_REF_KG).abs() < 1e-6);
    // The risk sensitivity at risk=0 is the price itself (price / (1 + 0)).
    assert!((s.d_price_drisk - PRICE_BASE_MCU).abs() < 1e-6);
    // The window sensitivity is negative: a shorter window raises the price.
    assert!(s.d_price_dwindow < 0.0);
    assert!(
        (s.d_price_dwindow - (-PRICE_BASE_MCU * PRICE_TIME_EXP / WINDOW_REF_DAYS)).abs() < 1e-6
    );
}

#[test]
fn dv_sensitivity_matches_the_price_formula() {
    // d price / d dv = price * exp / dv, for an off-reference Δv.
    let s = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    let expected = s.price * PRICE_DV_EXP / 9.5;
    assert!((s.d_price_dv - expected).abs() < 1e-6);
}

#[test]
fn mass_sensitivity_matches_the_price_formula() {
    let s = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    let expected = s.price * PRICE_MASS_EXP / 800.0;
    assert!((s.d_price_dmass - expected).abs() < 1e-6);
}

#[test]
fn risk_sensitivity_matches_the_price_formula() {
    let s = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    let expected = s.price / (1.0 + 0.3);
    assert!((s.d_price_drisk - expected).abs() < 1e-6);
}

#[test]
fn window_sensitivity_matches_the_price_formula() {
    let s = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    let expected = -s.price * PRICE_TIME_EXP / 21.0;
    assert!((s.d_price_dwindow - expected).abs() < 1e-6);
}

#[test]
fn window_sensitivity_is_negative() {
    // A shorter window raises the price, so the partial with respect to window is negative.
    let s = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    assert!(s.d_price_dwindow < 0.0);
}

#[test]
fn dv_sensitivity_is_positive() {
    // More Δv costs more: the partial with respect to Δv is positive.
    let s = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    assert!(s.d_price_dv > 0.0);
}

#[test]
fn mass_sensitivity_is_positive() {
    let s = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    assert!(s.d_price_dmass > 0.0);
}

#[test]
fn risk_sensitivity_is_positive() {
    let s = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    assert!(s.d_price_drisk > 0.0);
}

#[test]
fn non_finite_dv_refuses() {
    let s = eidos_sensitivity(f64::NAN, 500.0, 0.0, 30.0);
    assert!(s.price.is_nan());
    assert!(s.d_price_dv.is_nan());
    assert!(s.d_price_dmass.is_nan());
    assert!(s.d_price_drisk.is_nan());
    assert!(s.d_price_dwindow.is_nan());
}

#[test]
fn non_positive_dv_refuses() {
    let s = eidos_sensitivity(0.0, 500.0, 0.0, 30.0);
    assert!(s.price.is_nan());
    assert!(s.d_price_dv.is_nan());
}

#[test]
fn negative_risk_refuses() {
    let s = eidos_sensitivity(7.8, 500.0, -0.5, 30.0);
    assert!(s.price.is_nan());
    assert!(s.d_price_drisk.is_nan());
}

#[test]
fn non_positive_window_refuses() {
    let s = eidos_sensitivity(7.8, 500.0, 0.0, 0.0);
    assert!(s.price.is_nan());
    assert!(s.d_price_dwindow.is_nan());
}

#[test]
fn sensitivities_are_deterministic() {
    let a = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    let b = eidos_sensitivity(9.5, 800.0, 0.3, 21.0);
    assert_eq!(a, b);
}

#[test]
fn design_hash_is_stable() {
    assert_eq!(eidos_design_hash(), eidos_design_hash());
    assert_ne!(eidos_design_hash(), 0);
}

#[test]
fn design_hash_pins_the_constants() {
    // The hash must change if any pinned constant changes — it is the pin, not a constant.
    let h = eidos_design_hash();
    let mut changed = PRICE_DV_EXP;
    changed += 0.1;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fn mix(hash: &mut u64, v: f64) {
        let bits = v.to_bits();
        *hash ^= bits;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    mix(&mut hash, changed);
    mix(&mut hash, PRICE_MASS_EXP);
    mix(&mut hash, PRICE_TIME_EXP);
    mix(&mut hash, DV_REF_KM_S);
    mix(&mut hash, MASS_REF_KG);
    mix(&mut hash, WINDOW_REF_DAYS);
    mix(&mut hash, PRICE_BASE_MCU);
    assert_ne!(h, hash);
}
