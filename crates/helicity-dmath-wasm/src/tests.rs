//! The ABI's own gates: every export answers, refuses, or refuses loudly, and the numbers it returns are the
//! kernel's numbers.

use crate::propagation::{
    orbit_altitude_km, orbit_period_crps_minutes, orbit_period_s, orbit_phase_separation_km,
    orbit_specific_energy_km2_s2, orbit_speed_km_s,
};
use crate::thermal::room_temperature_from_k;

// The ABI is a contract a host can violate with a single bad number, and two of the values it can
// send are not "large" but *non-finite*, which is a different failure: it is not an out-of-range
// reading that a clamp should absorb, it is a reading with no meaning at all. These tests pin the
// mapping so a future refactor cannot silently invert it.
//
// Written without float methods (`.abs()`, `.min()`, ...) because `ci/kernel-policy.sh` R1 scans this
// whole file for host transcendentals and would reject the test module along with the kernel.

/// Within a tolerance, either way. `a - b` and `b - a` rather than a method call.
fn near(a: f64, b: f64) -> bool {
    (a - b) < 1e-9 && (b - a) < 1e-9
}

#[test]
fn infinite_elapsed_means_fully_settled_not_the_start() {
    // The defect this test exists for: the old code sent every non-finite `elapsed_s` to 0.0, so
    // "infinitely long ago" and "just now" returned the SAME answer -- the start temperature, for a
    // call whose whole meaning is how far along the trajectory the room is.
    //
    // The trajectory is asymptotic, so the two-hour cap is close to but not exactly the settled
    // temperature; the property that matters is that Infinity reads like a very long time, not like
    // the start. Compare it against the same call at 1e9 s (finite, clamps to the cap) and against
    // the start temperature it must no longer equal.
    let at_infinity = room_temperature_from_k(1, 300.0, f64::INFINITY);
    let at_huge_finite = room_temperature_from_k(1, 300.0, 1e9);
    let at_zero = room_temperature_from_k(1, 300.0, 0.0);
    assert!(
        near(at_infinity, at_huge_finite),
        "Infinity ({at_infinity}) must clamp to the cap like a finite time ({at_huge_finite})"
    );
    assert!(
        at_infinity - at_zero > 10.0,
        "Infinity returned the start ({at_infinity}); the clamp inverted the meaning"
    );
}

#[test]
fn nan_elapsed_means_no_time_elapsed() {
    // NaN has no reading, so it floors to zero rather than to the cap. The point is that NaN and
    // Infinity must NOT collapse onto the same answer: that collapse is exactly what the bug did.
    let at_nan = room_temperature_from_k(1, 300.0, f64::NAN);
    let at_zero = room_temperature_from_k(1, 300.0, 0.0);
    assert!(
        near(at_nan, at_zero),
        "NaN elapsed should read as zero time"
    );
    assert!(
        at_nan - 300.0 < 1e-6 && 300.0 - at_nan < 1e-6,
        "NaN elapsed returned {at_nan}, expected the start"
    );
}

#[test]
fn large_finite_and_negative_elapsed_clamp() {
    // 1e9 is finite, so it clamps to the two-hour cap; the cap is short of the asymptote, so this
    // asserts the cap is reached, not that the asymptote is.
    let at_cap = room_temperature_from_k(1, 300.0, 7200.0);
    let big = room_temperature_from_k(1, 300.0, 1e9);
    assert!(near(big, at_cap), "1e9 s should clamp to the two-hour cap");
    // Negative time is clamped to zero, not inverted.
    let neg = room_temperature_from_k(1, 300.0, -1.0);
    let zero = room_temperature_from_k(1, 300.0, 0.0);
    assert!(near(neg, zero), "negative elapsed should read as zero time");
}

#[test]
fn orbital_observations_and_proper_score_are_kernel_owned() {
    let period = orbit_period_s();
    assert!((9_000.0..=11_000.0).contains(&period));

    let periapsis_altitude = orbit_altitude_km(0.0);
    let apoapsis_altitude = orbit_altitude_km(period * 0.5);
    assert!(periapsis_altitude > 0.0);
    assert!(apoapsis_altitude - periapsis_altitude > 5_000.0);
    assert!(orbit_phase_separation_km(0.0, period) < 1e-3);
    assert!(orbit_phase_separation_km(0.0, period * 0.5) > 10_000.0);
    assert!(orbit_speed_km_s(0.0) > orbit_speed_km_s(period * 0.5));
    assert!(near(
        orbit_specific_energy_km2_s2(0.0),
        orbit_specific_energy_km2_s2(period)
    ));

    let inside = orbit_period_crps_minutes(period / 60.0 - 0.5, period / 60.0 + 0.5);
    let outside = orbit_period_crps_minutes(30.0, 60.0);
    assert!(inside.is_finite() && inside > 0.0 && inside < 1.0);
    assert!(outside.is_finite() && outside > inside);
    assert!(orbit_period_crps_minutes(60.0, 60.0).is_nan());
}

#[test]
fn non_finite_start_falls_back_to_the_previous_resting_temperature() {
    // A host that has no better number than NaN or infinity must not be forced to invent a
    // temperature: it starts from the state the room was already in.
    let from_nan = room_temperature_from_k(1, f64::NAN, 600.0);
    let from_inf = room_temperature_from_k(1, f64::INFINITY, 600.0);
    assert!(
        from_nan.is_finite() && from_nan > 0.0,
        "NaN from_k produced {from_nan}"
    );
    assert!(
        near(from_nan, from_inf),
        "NaN and Inf from_k must agree on the fallback"
    );
}
