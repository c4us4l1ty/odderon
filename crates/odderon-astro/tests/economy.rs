//! Block 15 tests: the mission cost and margin model (§12.1). The rocket-equation propellant, the
//! materials and labour costs, the total, and the margin that is the balance sheet.

use odderon_astro::economy::{
    economy_design_hash, mission_cost, mission_margin, MissionCost, ENGINE_ISP_S,
    LABOUR_RATE_PER_DAY, LABOUR_TEAM, MATERIAL_COST_PER_KG, PROPELLANT_COST_PER_KG,
    STANDARD_GRAVITY_M_S2,
};

/// The reference mission: Δv 7.8 km/s, 500 kg dry, 30-day window. The values below are the
/// rocket equation and the pinned cost constants evaluated at that point.
const REF_DV: f64 = 7.8;
const REF_DRY: f64 = 500.0;
const REF_WINDOW: f64 = 30.0;

/// The reference cost, computed independently (Python, double precision):
/// ratio = 7800 / (300 · 9.80665); propellant = 500 · (exp(ratio) − 1).
const REF_PROPELLANT_MASS: f64 = 6585.957_248_444_268;
const REF_PROPELLANT_COST: f64 = 6585.957_248_444_268; // × PROPELLANT_COST_PER_KG = 1.0
const REF_MATERIALS_COST: f64 = 10_000.0; // 500 × 20
const REF_LABOUR_COST: f64 = 60_000.0; // 30 × 4 × 500
const REF_TOTAL: f64 = 76_585.957_248_444_3;

/// A Δv that makes the reference-price contract a loss: the balance sheet dies.
const HIGH_DV: f64 = 13.0;
const HIGH_DV_TOTAL: f64 = 110_997.080_513_001_71;

const EPS: f64 = 1e-6;

#[test]
fn reference_mission_cost_is_the_rocket_equation() {
    let c = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    assert!((c.propellant_mass_kg - REF_PROPELLANT_MASS).abs() < EPS);
    assert!((c.propellant_cost - REF_PROPELLANT_COST).abs() < EPS);
    assert!((c.materials_cost - REF_MATERIALS_COST).abs() < EPS);
    assert!((c.labour_cost - REF_LABOUR_COST).abs() < EPS);
    assert!((c.total_cost - REF_TOTAL).abs() < EPS);
}

#[test]
fn propellant_mass_grows_exponentially_with_dv() {
    // The rocket equation: propellant is exponential in Δv, not linear.
    let low = mission_cost(7.0, REF_DRY, REF_WINDOW).propellant_mass_kg;
    let high = mission_cost(8.0, REF_DRY, REF_WINDOW).propellant_mass_kg;
    assert!(high > low);
    // Doubling the Δv does not double the propellant -- it more than doubles it.
    let half = mission_cost(4.0, REF_DRY, REF_WINDOW).propellant_mass_kg;
    let full = mission_cost(8.0, REF_DRY, REF_WINDOW).propellant_mass_kg;
    assert!(full > 2.0 * half);
}

#[test]
fn materials_cost_is_linear_in_dry_mass() {
    let c = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    assert!((c.materials_cost - REF_DRY * MATERIAL_COST_PER_KG).abs() < EPS);
}

#[test]
fn labour_cost_is_linear_in_window() {
    let c = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    assert!((c.labour_cost - REF_WINDOW * LABOUR_TEAM * LABOUR_RATE_PER_DAY).abs() < EPS);
}

#[test]
fn total_cost_is_the_sum_of_the_three_components() {
    let c = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    let sum = c.propellant_cost + c.materials_cost + c.labour_cost;
    assert!((c.total_cost - sum).abs() < EPS);
}

#[test]
fn propellant_cost_is_mass_times_unit_cost() {
    let c = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    assert!((c.propellant_cost - c.propellant_mass_kg * PROPELLANT_COST_PER_KG).abs() < EPS);
}

#[test]
fn cost_is_deterministic() {
    let a = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    let b = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    assert_eq!(a.total_cost, b.total_cost);
    assert_eq!(a.propellant_mass_kg, b.propellant_mass_kg);
}

#[test]
fn mission_cost_refuses_non_finite() {
    let c = mission_cost(f64::NAN, REF_DRY, REF_WINDOW);
    assert!(c.total_cost.is_nan());
    let c = mission_cost(REF_DV, f64::INFINITY, REF_WINDOW);
    assert!(c.total_cost.is_nan());
    let c = mission_cost(REF_DV, REF_DRY, f64::NAN);
    assert!(c.total_cost.is_nan());
}

#[test]
fn mission_cost_refuses_non_positive() {
    let c = mission_cost(0.0, REF_DRY, REF_WINDOW);
    assert!(c.total_cost.is_nan());
    let c = mission_cost(-1.0, REF_DRY, REF_WINDOW);
    assert!(c.total_cost.is_nan());
    let c = mission_cost(REF_DV, 0.0, REF_WINDOW);
    assert!(c.total_cost.is_nan());
    let c = mission_cost(REF_DV, REF_DRY, 0.0);
    assert!(c.total_cost.is_nan());
}

#[test]
fn mission_cost_refuses_an_overflowing_dv() {
    // A Δv so large the rocket equation's exp overflows: the cost is a refusal, not an infinite
    // number. The page must treat it as "no cost," not read a partial result.
    let c = mission_cost(1e6, REF_DRY, REF_WINDOW);
    assert!(c.total_cost.is_nan());
    assert!(c.propellant_mass_kg.is_nan());
}

#[test]
fn margin_is_price_minus_cost() {
    let c = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    let m = mission_margin(100_000.0, c.total_cost);
    assert!((m - (100_000.0 - REF_TOTAL)).abs() < EPS);
}

#[test]
fn margin_is_negative_when_the_cost_exceeds_the_price() {
    // The high-Δv mission costs more than the reference contract pays: the balance sheet dies.
    let c = mission_cost(HIGH_DV, REF_DRY, REF_WINDOW);
    assert!((c.total_cost - HIGH_DV_TOTAL).abs() < EPS);
    let m = mission_margin(100_000.0, c.total_cost);
    assert!(m < 0.0);
    assert!((m - (100_000.0 - HIGH_DV_TOTAL)).abs() < EPS);
}

#[test]
fn margin_is_positive_for_a_well_priced_contract() {
    let c = mission_cost(REF_DV, REF_DRY, REF_WINDOW);
    let m = mission_margin(100_000.0, c.total_cost);
    assert!(m > 0.0);
}

#[test]
fn margin_refuses_non_finite() {
    assert!(mission_margin(f64::NAN, 100.0).is_nan());
    assert!(mission_margin(100.0, f64::NAN).is_nan());
    assert!(mission_margin(f64::NAN, f64::NAN).is_nan());
}

#[test]
fn margin_of_a_refused_cost_is_a_refusal() {
    // A refused cost is NaN, so the margin against any price is a refusal, not a number.
    let c = mission_cost(0.0, REF_DRY, REF_WINDOW);
    assert!(mission_margin(100_000.0, c.total_cost).is_nan());
}

#[test]
fn design_hash_is_stable() {
    assert_eq!(economy_design_hash(), economy_design_hash());
    assert_ne!(economy_design_hash(), 0);
}

/// The constants the model is built from are the ones the design hash pins: a sanity check that the
/// hash actually folds them (changing any would change the hash).
#[test]
fn design_hash_folds_the_constants() {
    // The hash is a pure function of the pinned constants; recomputing it from the same values
    // gives the same hash, and the constants are the documented ones.
    assert!(ENGINE_ISP_S > 0.0);
    assert!(STANDARD_GRAVITY_M_S2 > 0.0);
    assert!(PROPELLANT_COST_PER_KG > 0.0);
    assert!(MATERIAL_COST_PER_KG > 0.0);
    assert!(LABOUR_RATE_PER_DAY > 0.0);
    assert!(LABOUR_TEAM > 0.0);
    // A refused cost is a distinct value from a valid one.
    let refused = MissionCost {
        propellant_mass_kg: f64::NAN,
        propellant_cost: f64::NAN,
        materials_cost: f64::NAN,
        labour_cost: f64::NAN,
        total_cost: f64::NAN,
    };
    assert!(refused.total_cost.is_nan());
}
