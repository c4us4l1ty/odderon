//! The propagation boundary
//!
//! `web/index.html` used to draw its satellite by solving Kepler's equation in JavaScript and returning
//! a position. That stand-in was labelled as one -- in three separate comments -- and it survived every
//! check in the repository, because every check asked whether the page *rendered*, and the stand-in
//! rendered beautifully. What it could not do is be a *state*: it returned `[x, y, z]` and no velocity,
//! so the page had nothing it could advance across an idle gap. A render-on-demand renderer that cannot
//! answer "where is it now" without re-deriving from elements is a renderer whose orbit is a guess about
//! the last time it looked.
//!
//! These exports are the real kernel. `tools/check-orbit.mjs` fails the build if the page grows a local
//! solver again, and runs the exports below against the same physical invariants the native test in
//! `crates/helicity-astro/tests/reference-orbit.rs` checks.

use crate::scene::{state_at, A_KM};

/// Orbital period of the reference ellipse in seconds, calculated by the kernel's Kepler law.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_period_s() -> f64 {
    helicity_astro::period(A_KM, helicity_astro::mu::EARTH)
}

/// Three-dimensional separation between two propagated orbit states, in kilometres.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_phase_separation_km(t1_s: f64, t2_s: f64) -> f64 {
    let first = state_at(t1_s).r;
    let second = state_at(t2_s).r;
    (second - first).norm()
}

/// Geocentric distance of the propagated state, in kilometres.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_radius_km(dt: f64) -> f64 {
    state_at(dt).r.norm()
}

/// Altitude above the kernel's Earth reference radius, in kilometres.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_altitude_km(dt: f64) -> f64 {
    orbit_radius_km(dt) - helicity_astro::radius::EARTH
}

/// Speed of the propagated state, in kilometres per second.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_speed_km_s(dt: f64) -> f64 {
    state_at(dt).v.norm()
}

/// Specific orbital energy of the propagated state, in km²/s².
#[unsafe(no_mangle)]
pub extern "C" fn orbit_specific_energy_km2_s2(dt: f64) -> f64 {
    state_at(dt).specific_energy(helicity_astro::mu::EARTH)
}

/// CRPS of a caller-predicted orbital period interval, whose bounds are in minutes.
///
/// The achieved period remains a kernel reading. A non-finite, reversed, or zero-width interval is refused by the
/// mission scoring law as NaN; the page must not replace that refusal with a made-up score.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_period_crps_minutes(predicted_lo: f64, predicted_hi: f64) -> f64 {
    helicity_astro::mission::crps(
        predicted_lo * 60.0,
        predicted_hi * 60.0,
        orbit_period_s(),
    )
}

/// `x` of the satellite position at `dt` seconds past the reference epoch, in km.
///
/// **Why six scalar exports instead of one function filling a buffer.** This is a `no_std` cdylib with
/// no allocator, so it cannot return a slice. The alternative -- `orbit_state(out_ptr: *mut f64, dt)` --
/// needs `unsafe` pointer writes in the ABI crate, and this crate's `unsafe` allowance exists for
/// `#[unsafe(no_mangle)]` alone: handing a symbol to the linker, not dereferencing a caller's memory.
/// Six calls across the boundary cost tens of nanoseconds, which is nothing next to the shader this
/// feeds, and it leaves the module a pure function of `dt` with no hidden state.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_state_x(dt: f64) -> f64 {
    state_at(dt).r.x
}

/// `y` of the satellite position, km. See [`crate::propagation::orbit_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn orbit_state_y(dt: f64) -> f64 {
    state_at(dt).r.y
}

/// `z` of the satellite position, km. See [`crate::propagation::orbit_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn orbit_state_z(dt: f64) -> f64 {
    state_at(dt).r.z
}

/// `x` of the satellite velocity, km/s. See [`crate::propagation::orbit_state_x`].
///
/// The velocity is the export whose absence defined the old stub's defect, and the one a resumed frame
/// needs: position alone cannot be advanced without re-deriving from elements and re-solving.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_velocity_x(dt: f64) -> f64 {
    state_at(dt).v.x
}

/// `y` of the satellite velocity, km/s. See [`crate::propagation::orbit_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn orbit_velocity_y(dt: f64) -> f64 {
    state_at(dt).v.y
}

/// `z` of the satellite velocity, km/s. See [`crate::propagation::orbit_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn orbit_velocity_z(dt: f64) -> f64 {
    state_at(dt).v.z
}
