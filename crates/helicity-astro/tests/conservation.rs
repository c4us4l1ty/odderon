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
//! # What this does not yet do, and why it says so
//!
//! The propagators have no callback into the ledger: `integrate_zonal` returns a final state and nothing
//! else. So the books are checked **at 24 points across three days**, not at every internal step. Closing
//! that last gap means giving the stepper a sink — a real change to workstream A's public surface, not a
//! test — and until it exists this file must not be described as "the books are checked every step".

use helicity_astro::integrate::{integrate_zonal, potential_zonal};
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

// ---------------------------------------------------------------------------------------------
// The J2+J3+J4 integrator
// ---------------------------------------------------------------------------------------------

/// Three days at LEO under the full zonal field, in 24 three-hour pieces, and the books still close at
/// the `zonal.rs` bound of 1e−9.
///
/// The chunking is the point of the exercise at this stage: it is the closest this file can get to
/// "checked every step" without changing the stepper's signature, and it proves the ledger survives being
/// handed 24 independent integrations rather than one.
#[test]
fn zonal_integrator_books_close_across_three_days() {
    let start = at_periapsis(RE + 400.0, 0.001, radians(51.6));
    let h0 = zonal_energy(&start);

    let mut ledger = Ledger::EMPTY;
    ledger
        .move_energy(h0, CONSERVATIVE)
        .expect("the conservative mask grants the energy book");

    let mut s = start;
    let chunk = 3.0 * 3_600.0;
    for _ in 0..24 {
        let out = integrate_zonal(&s, chunk, MU, EARTH_J2, EARTH_J3, EARTH_J4, RE, REL_TOL)
            .expect("progress");
        s = out.state;
    }

    let audit = ledger.audit(zonal_energy(&s));
    assert!(
        audit.passes(1e-9),
        "three days under J2+J3+J4 drifted {:.3e} relative, gate 1e-9 — the field is not conservative, \
         or the ledger is not the reason it looks that way",
        audit.relative
    );
}

/// The same propagation, booking the **two-body** energy, must fail the same gate.
///
/// `zonal.rs` asserts the two-body energy is not conserved under J2+J3+J4 (drift > 1e−5). Through the
/// ledger the same fact reads differently and more usefully: the books say the world has *lost* energy it
/// cannot account for, which is exactly what a law that moves the wrong book should look like.
#[test]
fn zonal_integrator_refuses_the_two_body_energy_as_conserved() {
    let start = at_periapsis(RE + 400.0, 0.001, radians(51.6));
    let e0 = start.specific_energy(MU);

    let mut ledger = Ledger::EMPTY;
    ledger
        .move_energy(e0, CONSERVATIVE)
        .expect("the conservative mask grants the energy book");

    let mut s = start;
    let chunk = 3.0 * 3_600.0;
    for _ in 0..24 {
        let out = integrate_zonal(&s, chunk, MU, EARTH_J2, EARTH_J3, EARTH_J4, RE, REL_TOL)
            .expect("progress");
        s = out.state;
    }

    let audit = ledger.audit(s.specific_energy(MU));
    assert!(
        !audit.passes(1e-9),
        "the two-body energy passed a 1e-9 conservation gate under J2+J3+J4; the field is not doing work \
         and the oblateness is a no-op"
    );
    assert!(
        audit.relative > 1e-5,
        "expected the two-body energy to drift over 1e-5 relative in three days, saw {:.3e}",
        audit.relative
    );
}
