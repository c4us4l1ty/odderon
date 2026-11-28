//! Eidos — the lens (§4.5). The analytic sensitivity of the economy to each of its inputs.
//!
//! §4.5: "Eidos is not a tooltip. Because every model is analytic, the kernel can produce
//! sensitivities on demand. Hovering anything answers: *what happens if this changes, and by how
//! much?*" The sensitivities are *analytic partial derivatives* — closed-form, exact, and free —
//! because the sim is not a black box. They are the accessibility mechanism that replaces
//! difficulty settings: a player who does not know the model can see, immediately and locally, how
//! each input moves the outcome.
//!
//! The target is the contract price (§12.1), the economy's pure scalar function:
//!
//! ```text
//! price = PRICE_BASE * (dv / DV_REF)^PRICE_DV_EXP
//!              * (mass / MASS_REF)^PRICE_MASS_EXP
//!              * (1 + risk)
//!              * (WINDOW_REF / window)^PRICE_TIME_EXP
//! ```
//!
//! Every term is a power or a linear factor, so every partial derivative is exact. The kernel
//! returns the price and its four partials with respect to Δv, mass, risk, and window. A refusal
//! is a refusal — the same rule `contract_price` follows: a non-finite or non-positive input (or a
//! negative risk) yields `NaN` everywhere, never a number, because a sensitivity of a contract
//! that does not exist is not a number.
//!
//! These are the *exact* partials, not finite differences: a finite difference would be an
//! approximation that the page could compute itself, defeating the point. The kernel computes them
//! analytically so the answer is the kernel's, recomputable from the verified replay, and exact.

use crate::mission::{
    contract_price, DV_REF_KM_S, MASS_REF_KG, PRICE_BASE_MCU, PRICE_DV_EXP, PRICE_MASS_EXP,
    PRICE_TIME_EXP, WINDOW_REF_DAYS,
};
use odderon_dmath::is_finite;

/// The analytic sensitivity of the contract price to each of its four inputs (§4.5, §12.1).
///
/// `price` is the contract price itself. The four `d_price_d_*` fields are the exact partial
/// derivatives of the price with respect to that input, holding the others fixed:
///
/// * `d_price_dv` — the price sensitivity to the Δv budget, km/s.
/// * `d_price_dmass` — the price sensitivity to the payload mass, kg.
/// * `d_price_drisk` — the price sensitivity to the risk multiplier.
/// * `d_price_dwindow` — the price sensitivity to the mission window, days.
///
/// Every field is `NaN` if the contract is refused (a non-finite or non-positive input, or a
/// negative risk) — a sensitivity of a contract that does not exist is not a number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EidosSensitivity {
    /// The contract price itself.
    pub price: f64,
    /// The exact partial derivative of the price with respect to the Δv budget, km/s.
    pub d_price_dv: f64,
    /// The exact partial derivative of the price with respect to the payload mass, kg.
    pub d_price_dmass: f64,
    /// The exact partial derivative of the price with respect to the risk multiplier.
    pub d_price_drisk: f64,
    /// The exact partial derivative of the price with respect to the mission window, days.
    pub d_price_dwindow: f64,
}

impl EidosSensitivity {
    /// A refused sensitivity: every field is `NaN`. A contract that does not exist has no
    /// sensitivities.
    fn refused() -> Self {
        Self {
            price: f64::NAN,
            d_price_dv: f64::NAN,
            d_price_dmass: f64::NAN,
            d_price_drisk: f64::NAN,
            d_price_dwindow: f64::NAN,
        }
    }
}

/// The analytic sensitivity of the contract price, §4.5.
///
/// Computes the price via [`contract_price`] and its four exact partial derivatives. The partials
/// are derived analytically from the price formula:
///
/// ```text
/// d price / d dv     = price * PRICE_DV_EXP     / dv          (power rule)
/// d price / d mass   = price * PRICE_MASS_EXP   / mass        (power rule)
/// d price / d risk   = price / (1 + risk)                      (linear factor)
/// d price / d window = price * (-PRICE_TIME_EXP) / window     (inverse power)
/// ```
///
/// `NaN` (a refusal) if any input is non-finite, if `dv`, `mass`, or `window` is non-positive, or
/// if `risk` is negative — the same refusal [`contract_price`] makes, so the price and its
/// sensitivities never disagree. A valid contract returns the price and all four partials.
///
/// The partials are exact, not finite differences: they are the closed-form derivatives of the
/// same formula the price uses, so they are the kernel's answer, recomputable from the replay, and
/// correct to the last bit — the property §4.5 demands of Eidos.
pub fn eidos_sensitivity(
    dv_km_s: f64,
    mass_kg: f64,
    risk: f64,
    window_days: f64,
) -> EidosSensitivity {
    if !is_finite(dv_km_s)
        || !is_finite(mass_kg)
        || !is_finite(risk)
        || !is_finite(window_days)
        || dv_km_s <= 0.0
        || mass_kg <= 0.0
        || window_days <= 0.0
        || risk < 0.0
    {
        return EidosSensitivity::refused();
    }
    let price = contract_price(dv_km_s, mass_kg, risk, window_days);
    // Exact partials of the price formula. Each is the price times the exponent divided by the
    // input (power rule), or the price divided by the linear factor, or the price times the
    // negative exponent divided by the window (inverse power). No transcendental: the price is
    // already computed, and the factors are the pinned exponents.
    let d_price_dv = price * PRICE_DV_EXP / dv_km_s;
    let d_price_dmass = price * PRICE_MASS_EXP / mass_kg;
    let d_price_drisk = price / (1.0 + risk);
    let d_price_dwindow = -price * PRICE_TIME_EXP / window_days;
    EidosSensitivity {
        price,
        d_price_dv,
        d_price_dmass,
        d_price_drisk,
        d_price_dwindow,
    }
}

/// The design hash of the Eidos constants: the pinned exponents and references the sensitivities
/// are built from. Mixed with the price constants so the sensitivities are pinned to the same
/// economy the price is. A sensitivity computed under a different constant set has a different hash.
/// FNV-1a, the project's standard.
pub fn eidos_design_hash() -> u64 {
    fn mix(hash: &mut u64, v: f64) {
        let bits = v.to_bits();
        *hash ^= bits;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    mix(&mut hash, PRICE_DV_EXP);
    mix(&mut hash, PRICE_MASS_EXP);
    mix(&mut hash, PRICE_TIME_EXP);
    mix(&mut hash, DV_REF_KM_S);
    mix(&mut hash, MASS_REF_KG);
    mix(&mut hash, WINDOW_REF_DAYS);
    mix(&mut hash, PRICE_BASE_MCU);
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
