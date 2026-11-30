//! Block 13 tests: E_par — the Pareto rating (§4.3). The hypervolume improvement a set of
//! contracts contributes to the global front.

use helicity_astro::pareto::{pareto_design_hash, pareto_summary, ParetoPoint, PARETO_MAX_POINTS};

/// A point helper: `(x, y)`, both maximised.
fn pt(x: f64, y: f64) -> ParetoPoint {
    ParetoPoint { x, y }
}

/// A reference point below every front point: `(0, 0)`.
const REF: (f64, f64) = (0.0, 0.0);

#[test]
fn empty_set_is_a_valid_zero_hypervolume() {
    let s = pareto_summary(&[], 0, REF.0, REF.1);
    assert_eq!(s.n, 0);
    assert_eq!(s.n_front, 0);
    assert!((s.hypervolume - 0.0).abs() < 1e-12);
}

#[test]
fn single_point_is_its_own_front() {
    let points = [pt(3.0, 4.0)];
    let s = pareto_summary(&points, 1, REF.0, REF.1);
    assert_eq!(s.n, 1);
    assert_eq!(s.n_front, 1);
    // A single point (3, 4) with reference (0, 0): area = 3 * 4 = 12.
    assert!((s.hypervolume - 12.0).abs() < 1e-9);
    assert!((s.contributions[0] - 12.0).abs() < 1e-9);
}

#[test]
fn two_non_dominated_points_form_a_staircase() {
    // (1, 10) and (3, 8): neither dominates the other. Reference (0, 0).
    // Sorted by x: (1, 10), (3, 8). HV = (1-0)*10 + (3-1)*8 = 10 + 16 = 26.
    let points = [pt(1.0, 10.0), pt(3.0, 8.0)];
    let s = pareto_summary(&points, 2, REF.0, REF.1);
    assert_eq!(s.n_front, 2);
    assert!((s.hypervolume - 26.0).abs() < 1e-9);
    // The marginal contribution of (1, 10): front without it is just (3, 8), HV = 3*8 = 24.
    // Contribution = 26 - 24 = 2.
    assert!((s.contributions[0] - 2.0).abs() < 1e-9);
    // The marginal contribution of (3, 8): front without it is just (1, 10), HV = 1*10 = 10.
    // Contribution = 26 - 10 = 16.
    assert!((s.contributions[1] - 16.0).abs() < 1e-9);
}

#[test]
fn dominated_point_contributes_nothing() {
    // (1, 1) is dominated by (3, 4): 3 >= 1 and 4 >= 1, strictly better on both.
    // The front is just (3, 4), HV = 3 * 4 = 12. The dominated point contributes 0.
    let points = [pt(1.0, 1.0), pt(3.0, 4.0)];
    let s = pareto_summary(&points, 2, REF.0, REF.1);
    assert_eq!(s.n, 2);
    assert_eq!(s.n_front, 1);
    assert!((s.hypervolume - 12.0).abs() < 1e-9);
    assert!((s.contributions[0] - 0.0).abs() < 1e-12);
    // The marginal contribution of (3, 4): without it, the set is just (1, 1), HV = 1*1 = 1.
    // Contribution = 12 - 1 = 11.
    assert!((s.contributions[1] - 11.0).abs() < 1e-9);
}

#[test]
fn equal_point_does_not_dominate() {
    // Two identical points: neither dominates the other (no strict inequality). Both are on the
    // front. The front is {(3, 4)} (one copy after dedup is not done — both are non-dominated).
    // HV = 3 * 4 = 12 (the staircase is a single step).
    let points = [pt(3.0, 4.0), pt(3.0, 4.0)];
    let s = pareto_summary(&points, 2, REF.0, REF.1);
    assert_eq!(s.n_front, 2);
    assert!((s.hypervolume - 12.0).abs() < 1e-9);
}

#[test]
fn three_point_staircase() {
    // (1, 10), (3, 8), (5, 6): all non-dominated.
    // HV = (1-0)*10 + (3-1)*8 + (5-3)*6 = 10 + 16 + 12 = 38.
    let points = [pt(1.0, 10.0), pt(3.0, 8.0), pt(5.0, 6.0)];
    let s = pareto_summary(&points, 3, REF.0, REF.1);
    assert_eq!(s.n_front, 3);
    assert!((s.hypervolume - 38.0).abs() < 1e-9);
}

#[test]
fn reference_bounds_the_hypervolume() {
    // With reference (0, 0), (3, 4) gives HV = 12. With reference (2, 0), only x > 2 counts,
    // so the strip is (3-2) * 4 = 4. The reference is the floor.
    let points = [pt(3.0, 4.0)];
    let s = pareto_summary(&points, 1, 2.0, 0.0);
    assert!((s.hypervolume - 4.0).abs() < 1e-9);
}

#[test]
fn point_below_reference_contributes_nothing() {
    // A point with x <= rx clears no area: (1, 10) with reference (2, 0) contributes nothing.
    let points = [pt(1.0, 10.0)];
    let s = pareto_summary(&points, 1, 2.0, 0.0);
    assert!((s.hypervolume - 0.0).abs() < 1e-12);
    assert!((s.contributions[0] - 0.0).abs() < 1e-12);
}

#[test]
fn non_finite_point_refuses() {
    let points = [pt(f64::NAN, 4.0), pt(3.0, 4.0)];
    let s = pareto_summary(&points, 2, REF.0, REF.1);
    assert!(s.hypervolume.is_nan());
    assert!(s.contributions[0].is_nan());
    assert!(s.contributions[1].is_nan());
}

#[test]
fn non_finite_reference_refuses() {
    let points = [pt(3.0, 4.0)];
    let s = pareto_summary(&points, 1, f64::NAN, 0.0);
    assert!(s.hypervolume.is_nan());
}

#[test]
fn over_cap_refuses() {
    let points = [pt(0.0, 0.0); PARETO_MAX_POINTS + 1];
    let s = pareto_summary(&points, PARETO_MAX_POINTS + 1, REF.0, REF.1);
    assert!(s.hypervolume.is_nan());
}

#[test]
fn contributions_are_non_negative() {
    // No contribution can be negative: removing a point cannot increase the front's hypervolume.
    let points = [pt(1.0, 10.0), pt(3.0, 8.0), pt(2.0, 1.0), pt(5.0, 6.0)];
    let s = pareto_summary(&points, 4, REF.0, REF.1);
    for c in s.contributions.iter().take(4) {
        assert!(*c >= 0.0, "contribution is negative");
    }
}

#[test]
fn three_point_contributions_are_correct() {
    // (1, 10), (3, 8), (5, 6), all on the front. Total HV = 38.
    // Contribution of (1, 10): without it, front is (3, 8),(5, 6), HV = 3*8 + 2*6 = 36. Contrib = 2.
    // Contribution of (3, 8): without it, front is (1, 10),(5, 6), HV = 1*10 + 4*6 = 34. Contrib = 4.
    // Contribution of (5, 6): without it, front is (1, 10),(3, 8), HV = 1*10 + 2*8 = 26. Contrib = 12.
    // The sum of leave-one-out contributions does not equal the total (contributions overlap);
    // what matters is that each is the exact area that point alone adds.
    let points = [pt(1.0, 10.0), pt(3.0, 8.0), pt(5.0, 6.0)];
    let s = pareto_summary(&points, 3, REF.0, REF.1);
    assert!((s.contributions[0] - 2.0).abs() < 1e-9);
    assert!((s.contributions[1] - 4.0).abs() < 1e-9);
    assert!((s.contributions[2] - 12.0).abs() < 1e-9);
}

#[test]
fn summary_is_deterministic() {
    let points = [pt(1.0, 10.0), pt(3.0, 8.0), pt(5.0, 6.0)];
    let a = pareto_summary(&points, 3, REF.0, REF.1);
    let b = pareto_summary(&points, 3, REF.0, REF.1);
    assert_eq!(a, b);
}

#[test]
fn design_hash_is_stable() {
    assert_eq!(pareto_design_hash(), pareto_design_hash());
    assert_ne!(pareto_design_hash(), 0);
}
