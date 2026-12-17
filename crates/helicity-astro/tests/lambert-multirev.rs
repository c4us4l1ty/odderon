use helicity_astro::lambert::{
    lambert, lambert_minimum_time, lambert_rev, lambert_solutions, Branch, LambertError, Transfer,
};
use helicity_astro::{propagate, State, Vec3};

const MU: f64 = 1.0;
const R1: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const R2: Vec3 = Vec3::new(0.4, 1.1, 0.2);
const BRANCHES: [Branch; 2] = [Branch::Left, Branch::Right];

fn bits(v: Vec3) -> [u64; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

fn rel(actual: Vec3, expected: Vec3) -> f64 {
    (actual - expected).norm() / expected.norm()
}

fn min_time(r2: Vec3, n: u32) -> f64 {
    lambert_minimum_time(R1, r2, MU, n).unwrap()
}

fn solve(r2: Vec3, dt: f64, n: u32, branch: Branch) -> Transfer {
    lambert_rev(R1, r2, dt, MU, n, branch).unwrap()
}

#[test]
fn zero_rev_is_bitwise_legacy() {
    let old = lambert(R1, R2, 1.5, MU);
    assert!(!old.unconverged);
    let new = solve(R2, 1.5, 0, Branch::Left);
    assert_eq!(bits(old.v1), bits(new.v1));
    assert_eq!(bits(old.v2), bits(new.v2));
    assert_eq!(old.iterations, new.iterations);
    assert_eq!(old.residual.to_bits(), new.residual.to_bits());
}

fn check_propagation(r2: Vec3, dt: f64, t: Transfer) {
    let p = propagate(&State::new(R1, t.v1), dt, MU);
    assert!(!p.unconverged, "{p:?}");
    assert!(rel(p.state.r, r2) < 1e-8, "{p:?}, {t:?}");
    assert!(rel(p.state.v, t.v2) < 1e-8, "{p:?}, {t:?}");
}

#[test]
fn both_branches_propagate_to_target() {
    for n in [1, 2, 4, 7] {
        let dt = 1.2 * min_time(R2, n);
        for branch in BRANCHES {
            check_propagation(R2, dt, solve(R2, dt, n, branch));
        }
    }
}

#[test]
fn minimum_time_rises_and_branches_coalesce() {
    let mut previous = 0.0;
    for n in 1..=5 {
        let dt = min_time(R2, n);
        assert!(dt > previous);
        previous = dt;
        let below = f64::from_bits(dt.to_bits() - 1);
        for branch in BRANCHES {
            assert_eq!(
                lambert_rev(R1, R2, below, MU, n, branch).unwrap_err(),
                LambertError::BelowMinimumTime
            );
        }
        let left = solve(R2, dt, n, Branch::Left);
        let right = solve(R2, dt, n, Branch::Right);
        assert_eq!(bits(left.v1), bits(right.v1));
        assert_eq!(bits(left.v2), bits(right.v2));
        check_propagation(R2, dt, left);
    }
}

#[test]
fn each_antipodal_branch_has_endpoint_reflection_symmetry() {
    let r2 = R1 * -1.0;
    let dt = 1.2 * min_time(r2, 2);
    let mut radial = [0.0; 2];
    for (i, branch) in BRANCHES.into_iter().enumerate() {
        let t = solve(r2, dt, 2, branch);
        radial[i] = t.v1.dot(R1);
        // Equal radii give opposite local radial speeds and equal local tangential speeds.
        // This relates endpoints within each branch: the time curve is not even in x,
        // so reversing radial speed does not map one branch to the other at fixed time.
        assert!(rel(t.v2, R1 * (2.0 * radial[i]) - t.v1) < 1e-12);
        check_propagation(r2, dt, t);
    }
    assert!(radial[0] > radial[1]);
}

#[test]
fn arrival_velocity_closes_kepler_time_with_requested_turns() {
    for n in [1, 3, 6] {
        let dt = 1.3 * min_time(R2, n);
        for branch in BRANCHES {
            let v = solve(R2, dt, n, branch).v2;
            // Reconstruct mean anomalies using the arrival state's ellipse, not Lambert's x.
            let h = R2.cross(v);
            let ev = v.cross(h) * (1.0 / MU) - R2.unit();
            let e = ev.norm();
            assert!(e > 0.0 && e < 1.0);
            let p = ev.unit();
            let q = h.unit().cross(p);
            let a = 1.0 / (2.0 / R2.norm() - v.dot(v) / MU);
            let mean = |r: Vec3| {
                let sin_e = r.dot(q) / (a * (1.0 - e * e).sqrt());
                let cos_e = r.dot(p) / a + e;
                sin_e.atan2(cos_e) - e * sin_e
            };
            let tau = std::f64::consts::TAU;
            let phase = (mean(R2) - mean(R1)).rem_euclid(tau);
            let recovered = (phase + tau * f64::from(n)) * (a * a * a / MU).sqrt();
            assert!(
                (recovered / dt - 1.0).abs() < 1e-8,
                "{n} {branch:?}: {recovered} vs {dt}"
            );
        }
    }
}

#[test]
fn requests_are_bitwise_independent_of_order() {
    let dt = 1.2 * min_time(R2, 4);
    let snapshot = |n, branch| {
        let t = solve(R2, dt, n, branch);
        (
            bits(t.v1),
            bits(t.v2),
            t.residual.to_bits(),
            t.iterations,
            t.revolutions,
            t.branch,
        )
    };
    let left = snapshot(4, Branch::Left);
    let right = snapshot(1, Branch::Right);
    assert_eq!(right, snapshot(1, Branch::Right));
    assert_eq!(left, snapshot(4, Branch::Left));
}

#[test]
fn nonfinite_inputs_are_refused() {
    let bad = Vec3::new(f64::NAN, 0.0, 0.0);
    for (r1, r2, dt, mu) in [
        (bad, R2, 20.0, MU),
        (R1, bad, 20.0, MU),
        (R1, R2, f64::INFINITY, MU),
        (R1, R2, 20.0, f64::NAN),
    ] {
        assert_eq!(
            lambert_rev(r1, r2, dt, mu, 1, Branch::Left).unwrap_err(),
            LambertError::InvalidInput
        );
    }
}

#[test]
fn nonpositive_time_is_refused() {
    for dt in [0.0, -1.0] {
        assert_eq!(
            lambert_rev(R1, R2, dt, MU, 1, Branch::Left).unwrap_err(),
            LambertError::InvalidInput
        );
    }
}

#[test]
fn coincident_endpoints_are_refused() {
    assert_eq!(
        lambert_rev(R1, R1, 20.0, MU, 1, Branch::Left).unwrap_err(),
        LambertError::InvalidInput
    );
}

#[test]
fn infeasible_revolution_count_is_refused() {
    assert_eq!(
        lambert_rev(R1, R2, 20.0, MU, u32::MAX, Branch::Left).unwrap_err(),
        LambertError::BelowMinimumTime
    );
}

#[test]
fn same_ray_without_an_orbital_plane_is_refused() {
    assert_eq!(
        lambert_rev(R1, R1 * 2.0, 20.0, MU, 1, Branch::Left).unwrap_err(),
        LambertError::UnsupportedGeometry
    );
}

#[test]
fn enumeration_is_ordered_and_counts_a_double_root_once() {
    let (solutions, count) = lambert_solutions(R1, R2, min_time(R2, 2), MU).unwrap();
    assert_eq!(count, 4);
    let labels = solutions[..count].iter().map(|solution| {
        let t = solution.unwrap();
        (t.revolutions, t.branch)
    });
    assert!(labels.eq([
        (0, Branch::Left),
        (1, Branch::Left),
        (1, Branch::Right),
        (2, Branch::Left)
    ]));
    assert!(solutions[count..].iter().all(Option::is_none));
}

#[test]
fn enumeration_refuses_overflow() {
    assert_eq!(
        lambert_solutions(R1, R2, min_time(R2, 9), MU).unwrap_err(),
        LambertError::CapacityExceeded
    );
}
