//! The five books, driven by the real propagators — M0's gate.
//!
//! `docs/PHYSICS.md` §3.3: *every law declares what it moves; the books are checked every step in f64.*
//! `helicity-state` can show that for its own symplectic step. This file shows it for the **astronomical**
//! propagators — the closed-form Kepler f/g solution and the adaptive Dormand–Prince 5(4) under J2+J3+J4 —
//! so the machinery that conserves in the toy problem is the machinery that conserves an orbit.
//!
//! # What is actually new here
//!
//! `tests/zonal.rs` already asserts that the integrator conserves `v²/2 − μ/r + U_J2 + U_J3 + U_J4` to
//! 1e−9 over three days, and that the *two-body* energy is emphatically **not** conserved under that field.
//! This file does not re-assert those numbers. It asserts something the battery cannot: that the
//! conservation claim survives a **change of bookkeeper**. The ledger holds a deposited energy, the
//! propagator moves a state, and the audit compares them; if the ledger's arithmetic, its sign convention
//! or its compensation were wrong, every row of `zonal.rs` would still pass and the world would still be
//! lying about what it conserved.
//!
//! One number this file deliberately does **not** use: the `< 50 m over 7 days at LEO` figure. It is not
//! an energy bound — it is `zonal.rs`'s agreement between the same integration run at `1e−11` and at
//! `1e−13` — and quoting it as conservation evidence is a mistake that has already been made once in
//! `README.md` and corrected twice.
//!
//! # The two gates, and where each bound comes from
//!
//! * **Closed form.** The bound is not invented here: `tests/edge-cases.rs` gates one full period at
//!   `ENERGY_TOL_STANDARD = 1e−12` km²/s² *absolute*. The audit is relative, so the gate is that
//!   number divided by `|h₀|` — the same criterion, expressed in the units the ledger reports.
//! * **Integrator.** `tests/zonal.rs` gates three days under the full zonal field at `1e−9` relative.
//!   The gate below is that number, unchanged.
//!
//! Each gate is asserted in both directions: a run that must pass, and a run that must fail. A gate with
//! no failing case is decoration (the lesson `docs/BLOCKS.md` B2.2 records for the KL test).
//!
//! # Every step, or every endpoint?
//!
//! The integrator now reports: `integrate_zonal_observed` calls a closure at each **accepted** step, so the
//! books are audited at every step the integrator takes — 24 points became a few thousand, and the phrase
//! "checked every step" is now literally true for the zonal field.
//!
//! The closed-form propagator has no steps to check: it evaluates one closed expression, so one period is one
//! audit. That is a property of the method, not a gap in the gate, and the two cases are tested separately
//! rather than described as if they were the same thing.

use helicity_astro::integrate::{integrate_zonal_observed, potential_zonal};
use helicity_astro::j2::{EARTH_J2, EARTH_J3, EARTH_J4};
use helicity_astro::*;
use helicity_dmath::{fabs, sqrt};
use helicity_state::{Books, Ledger};

const MU: f64 = mu::EARTH;
const RE: f64 = radius::EARTH;

/// Reference tolerance for the integrator, matching `tests/zonal.rs`.
const REL_TOL: f64 = 1e-12;

/// The books a conservative law is granted: energy, and nothing else.
///
/// This is the interesting half of `Books`. A law that is granted `ENERGY` alone cannot pay for a leak out
/// of the momentum or the open book, so a propagator that quietly dissipates has nowhere to hide it.
const CONSERVATIVE: Books = Books::ENERGY;

/// Build a state at periapsis, periapsis on +X, the orbit inclined about X.
///
/// Constructed directly, like `tests/zonal.rs`, so that the reference does not share a code path with the
/// element conversion it is checking.
fn at_periapsis(a: f64, e: f64, inclination: f64) -> State {
    let rp = a * (1.0 - e);
    let vp = sqrt(MU * (1.0 + e) / rp);
    State::new(
        Vec3::new(rp, 0.0, 0.0),
        Vec3::new(0.0, vp * cos_rad(inclination), vp * sin_rad(inclination)),
    )
}

/// The energy the full zonal field conserves: two-body plus `U_J2 + U_J3 + U_J4`.
///
/// The comment in `integrate::field` is emphatic about this and the emphasis is earned: the two-body value
/// alone oscillates by ~2e−3 relative at LEO, so booking it is the single most likely way to produce a
/// confident failure that looks like an integrator bug.
fn zonal_energy(s: &State) -> f64 {
    s.specific_energy(MU) + potential_zonal(s.r, MU, EARTH_J2, EARTH_J3, EARTH_J4, RE)
}

fn radians(deg: f64) -> f64 {
    deg * core::f64::consts::PI / 180.0
}

/// The absolute energy bound `tests/edge-cases.rs` publishes, for a given eccentricity.
///
/// Near-parabolic orbits run `χ` to 1e4 and beyond, so the rounding error in the f/g reconstruction grows
/// with it and the published bound widens from 1e−12 to 1e−6 km²/s². Restating their selector here rather
/// than tightening it is the whole point: a gate stricter than the propagation it checks fails correct code.
fn published_energy_tol(e: f64) -> f64 {
    if e >= 0.9 {
        1e-6
    } else {
        1e-12
    }
}

// ---------------------------------------------------------------------------------------------
// The closed-form propagator
// ---------------------------------------------------------------------------------------------

/// One full period, four orbits: the books close, and to the bound `edge-cases.rs` already publishes.
///
/// The deposit is the law declaring what it holds, not a change: a conservative field moves no energy into
/// or out of the book, so the book stays at `h₀` for the whole period and the audit measures the
/// propagator's rounding error against it.
#[test]
fn closed_form_books_close_across_a_period() {
    let cases = [
        (7_000.0, 0.0, 0.0, "LEO circular, equatorial"),
        (7_000.0, 0.3, 51.6, "LEO, e = 0.3, ISS inclination"),
        (26_560.0, 0.74, 63.4, "GPS, Molniya-like"),
        (7_000.0, 0.9, 28.5, "LEO, e = 0.9 (near-singular boundary)"),
    ];

    for (a, e, i_deg, label) in cases {
        let s0 = at_periapsis(a, e, radians(i_deg));
        let h0 = s0.specific_energy(MU);

        let mut ledger = Ledger::EMPTY;
        ledger
            .move_energy(h0, CONSERVATIVE)
            .expect("the conservative mask grants the energy book");
        assert!(
            fabs(ledger.energy() - h0) <= 1e-15 * fabs(h0),
            "{label}: the deposit is not the deposit"
        );

        let out = propagate(&s0, period(a, MU), MU);
        assert!(!out.unconverged, "{label}: the propagator did not converge");

        let h1 = out.state.specific_energy(MU);
        let audit = ledger.audit(h1);

        // `edge-cases.rs` gates the *absolute* drift. The audit is relative; dividing their bound by |h₀|
        // expresses the same criterion in the ledger's units, so a disagreement between the two forms
        // would be a disagreement about arithmetic, not about physics.
        let gate = published_energy_tol(e) / fabs(h0);
        assert!(
            audit.passes(gate),
            "{label}: books drifted {:.3e} relative, gate {:.3e} (absolute drift {:.3e} km²/s²)",
            audit.relative,
            gate,
            fabs(audit.booked - audit.measured)
        );
    }
}

/// The same run, booking against a reference mass that is 1 ppm heavy, must **fail** the same gate.
///
/// This is the killing test for the closed-form case. A gate that only ever passes cannot distinguish a
/// correct propagator from a ledger that returns zero, and the most plausible wrong ledger here is one
/// that uses a rounded `GM` while the propagator uses the exact one.
#[test]
fn closed_form_books_catch_a_reference_mass_a_ppm_heavy() {
    let s0 = at_periapsis(7_000.0, 0.3, radians(51.6));
    let h0 = s0.specific_energy(MU);

    let mut ledger = Ledger::EMPTY;
    ledger
        .move_energy(h0, CONSERVATIVE)
        .expect("the conservative mask grants the energy book");

    let out = propagate(&s0, period(7_000.0, MU), MU);

    // The state is untouched; only the bookkeeper's mass is wrong. A ledger that could not see this would
    // be reporting rounding error it never computed.
    let h1_wrong = 0.5 * out.state.v.dot(out.state.v) - MU * (1.0 + 1e-6) / out.state.r.norm();
    let audit = ledger.audit(h1_wrong);

    let gate = published_energy_tol(0.3) / fabs(h0);
    assert!(
        !audit.passes(gate),
        "a reference mass 1 ppm heavy passed a 1e-12 gate; the audit is not measuring what it claims"
    );
    assert!(
        audit.relative > 1e-7,
        "expected the 1 ppm error to show as at least 1e-7 relative, saw {:.3e}",
        audit.relative
    );
}

/// The same four orbits, with the **angular** book gated as well as the energy book.
///
/// Angular momentum is the conserved vector a central field actually has: a fixed primary makes linear momentum a
/// statement about the system rather than the orbit, while `r × v` is unchanged by any central force. The ledger
/// could not hold it until 2026-12-15 — the book had a getter and no mover — so this is the first time the claim
/// has been checkable, and the gates mirror the energy ones: 1e−11 relative, widening for the near-parabolic case
/// whose f/g reconstruction is where the rounding lives.
#[test]
fn closed_form_books_close_the_angular_book_across_a_period() {
    let cases = [
        (7_000.0, 0.0, 0.0, "LEO circular, equatorial"),
        (7_000.0, 0.3, 51.6, "LEO, e = 0.3, ISS inclination"),
        (26_560.0, 0.74, 63.4, "GPS, Molniya-like"),
        (7_000.0, 0.9, 28.5, "LEO, e = 0.9 (near-singular boundary)"),
    ];

    for (a, e, i_deg, label) in cases {
        let s0 = at_periapsis(a, e, radians(i_deg));
        let h0 = s0.angular_momentum();

        let mut ledger = Ledger::EMPTY;
        for (axis, component) in [h0.x, h0.y, h0.z].iter().enumerate() {
            ledger
                .move_angular(axis, *component, Books::ANGULAR)
                .expect("the angular mask grants the angular book");
        }

        let out = propagate(&s0, period(a, MU), MU);
        let h1 = out.state.angular_momentum();
        let audit = ledger.audit_angular([h1.x, h1.y, h1.z]);

        let gate = if e >= 0.9 { 1e-6 } else { 1e-11 };
        assert!(
            audit.passes(gate),
            "{label}: angular books drifted {:.3e}, gate {gate:.1e} (|h| {:.3e} km²/s)",
            audit.relative,
            audit.measured
        );
    }
}

// ---------------------------------------------------------------------------------------------
// The J2+J3+J4 integrator
// ---------------------------------------------------------------------------------------------

/// Three days at LEO under the full zonal field, audited at **every accepted step**.
///
/// The bound is `zonal.rs`' 1e−9 over the same three days, unchanged. What is new is the granularity: the
/// audit runs inside the stepper's observer, so a step that leaks is caught at the step that leaked it rather
/// than at the end of the run, where a later step could have cancelled it.
#[test]
fn zonal_integrator_books_close_at_every_accepted_step() {
    let start = at_periapsis(RE + 400.0, 0.001, radians(51.6));
    let h0 = zonal_energy(&start);

    let mut ledger = Ledger::EMPTY;
    ledger
        .move_energy(h0, CONSERVATIVE)
        .expect("the conservative mask grants the energy book");

    let mut seen = 0u32;
    let mut worst: f64 = 0.0;
    let out = integrate_zonal_observed(
        &start,
        3.0 * 86_400.0,
        MU,
        EARTH_J2,
        EARTH_J3,
        EARTH_J4,
        RE,
        REL_TOL,
        |s| {
            seen += 1;
            let audit = ledger.audit(zonal_energy(s));
            if audit.relative > worst {
                worst = audit.relative;
            }
        },
    )
    .expect("progress");

    // The observer saw exactly one state per accepted step: the audited count is the integrator's own count,
    // so this test cannot pass by observing fewer steps than were taken.
    assert_eq!(
        seen, out.accepted,
        "observed {seen} states for {} steps",
        out.accepted
    );
    assert!(
        seen > 100,
        "only {seen} steps in three days; the audit is not sampling much"
    );

    assert!(
        worst <= 1e-9,
        "worst step drifted {worst:.3e}, gate 1e-9 — the field is not conservative at the step that leaked \
         (checked over {seen} accepted steps)"
    );
}

/// The same run observing the **two-body** energy must fail the same gate somewhere in it.
///
/// `zonal.rs` asserts the two-body energy is not conserved under J2+J3+J4 (drift > 1e−5). Observed at every
/// step the statement is stronger and harder to fake: the drift is not a final-state coincidence but a motion
/// the books can see happening, and no cancellation at the endpoint can hide it.
#[test]
fn zonal_integrator_refuses_the_two_body_energy_as_conserved() {
    let start = at_periapsis(RE + 400.0, 0.001, radians(51.6));
    let e0 = start.specific_energy(MU);

    let mut ledger = Ledger::EMPTY;
    ledger
        .move_energy(e0, CONSERVATIVE)
        .expect("the conservative mask grants the energy book");

    let mut worst: f64 = 0.0;
    integrate_zonal_observed(
        &start,
        3.0 * 86_400.0,
        MU,
        EARTH_J2,
        EARTH_J3,
        EARTH_J4,
        RE,
        REL_TOL,
        |s| {
            let audit = ledger.audit(s.specific_energy(MU));
            if audit.relative > worst {
                worst = audit.relative;
            }
        },
    )
    .expect("progress");

    assert!(
        worst > 1e-5,
        "the two-body energy never drifted past 1e-5 relative in three days (worst {worst:.3e}); the field is \
         doing no work and the oblateness is a no-op"
    );
}

/// Under the zonal field only `h_z` is conserved — J2 is axially symmetric and not spherically so.
///
/// This is the difference between a claim and a slogan. Booking the full vector under a field that rotates the
/// orbit plane would be a false claim that a scalar audit of `|h|` could nearly hide; booking `[0, 0, h_z]` says
/// exactly what the field does, and the audit then holds the model to it at every accepted step.
#[test]
fn zonal_integrator_books_the_axial_component_at_every_step() {
    let start = at_periapsis(RE + 400.0, 0.001, radians(51.6));
    let hz = start.angular_momentum().z;

    let mut ledger = Ledger::EMPTY;
    ledger
        .move_angular(2, hz, Books::ANGULAR)
        .expect("the angular mask grants the angular book");

    let mut worst: f64 = 0.0;
    let mut seen = 0u32;
    integrate_zonal_observed(
        &start,
        3.0 * 86_400.0,
        MU,
        EARTH_J2,
        EARTH_J3,
        EARTH_J4,
        RE,
        REL_TOL,
        |s| {
            seen += 1;
            let audit = ledger.audit_angular([0.0, 0.0, s.angular_momentum().z]);
            if audit.relative > worst {
                worst = audit.relative;
            }
        },
    )
    .expect("progress");

    assert!(seen > 100, "only {seen} steps observed");
    assert!(
        worst <= 1e-9,
        "the axial angular momentum drifted {worst:.3e} over {seen} steps, gate 1e-9 — J2 conserves h_z \
         exactly, so anything above rounding is a bug in the field or in the book"
    );
}

/// And the full vector must **fail** the same gate, because the field is not spherically symmetric.
///
/// Without this case the axial claim above would be untested in the direction that matters: a law could book the
/// whole vector, pass, and quietly assert a symmetry the world does not have.
#[test]
fn zonal_integrator_refuses_the_full_angular_vector() {
    let start = at_periapsis(RE + 400.0, 0.001, radians(51.6));
    let h0 = start.angular_momentum();

    let mut ledger = Ledger::EMPTY;
    for (axis, component) in [h0.x, h0.y, h0.z].iter().enumerate() {
        ledger
            .move_angular(axis, *component, Books::ANGULAR)
            .expect("the angular mask grants the angular book");
    }

    let mut worst: f64 = 0.0;
    integrate_zonal_observed(
        &start,
        3.0 * 86_400.0,
        MU,
        EARTH_J2,
        EARTH_J3,
        EARTH_J4,
        RE,
        REL_TOL,
        |s| {
            let h = s.angular_momentum();
            let audit = ledger.audit_angular([h.x, h.y, h.z]);
            if audit.relative > worst {
                worst = audit.relative;
            }
        },
    )
    .expect("progress");

    assert!(
        worst > 1e-5,
        "the full angular vector drifted only {worst:.3e} in three days under J2; the field is claiming a \
         spherical symmetry it does not have"
    );
}
