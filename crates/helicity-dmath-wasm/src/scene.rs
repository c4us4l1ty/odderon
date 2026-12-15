//! The fixtures several modules are drawn against: the reference orbit, its states, the launch parameters.
//!
//! These sat at the top of the one file this crate used to be, where they read as part of the propagation
//! boundary. They are not that: they are the scene the other subjects stand in.

/// The reference orbit, in elements: `a = 9800 km`, `e = 0.30`, inclined 0.55 rad, starting at
/// periapsis.
///
/// The page drew exactly this orbit before, so wiring the boundary changes where the numbers come from
/// without changing what is on screen. Values are plain constants rather than a derived `Elements` so
/// that [`semi_latus_rectum`] is the single place the `a(1-e²)` relation is written.
pub(crate) const A_KM: f64 = 9800.0;

pub(crate) const ECC: f64 = 0.30;

pub(crate) const INC_RAD: f64 = 0.55;

/// `p = a(1 - e²)` — the semi-latus rectum, which is the form `Elements` stores.
///
/// Written once, here, because the kernel's `Elements` takes `p` and not `a`: two places computing
/// `a(1-e²)` is two places that can disagree, and a disagreement there is a silently different orbit.
pub(crate) fn semi_latus_rectum() -> f64 {
    A_KM * (1.0 - ECC * ECC)
}

/// The reference orbit as a state vector at `dt = 0`.
///
/// Built through the kernel's own `Elements::to_state`, not from a hand-written `(r, v)` pair. A
/// hand-written pair can be internally inconsistent -- a position off the conic, or a velocity that does
/// not satisfy vis-viva -- and the inconsistency would then be propagated faithfully and blamed on the
/// propagator. The native test `reference-orbit.rs` asserts the resulting speed against
/// `sqrt(mu(2/r - 1/a))` and the position against the periapsis radius, so "consistent" is checked rather
/// than intended.
pub(crate) fn reference_state() -> helicity_astro::State {
    let elements = helicity_astro::Elements {
        p: semi_latus_rectum(),
        e: ECC,
        i: INC_RAD,
        raan: 0.0,
        argp: 0.0,
        nu: 0.0, // start at periapsis
        degeneracy: helicity_astro::Degeneracy::default(),
    };
    elements.to_state(helicity_astro::mu::EARTH)
}

/// Propagate the reference orbit by `dt` seconds.
///
/// The one place `propagate` is called, so the eight accessors below cannot describe different orbits.
pub(crate) fn state_at(dt: f64) -> helicity_astro::State {
    helicity_astro::propagate(&reference_state(), dt, helicity_astro::mu::EARTH).state
}

/// Build a [`LaunchParams`] from the four scalar launch inputs the page authors.
///
/// The single place the four ABI arguments become a kernel struct, so the eight accessors below cannot
/// describe four different launches.
pub(crate) fn launch_params(
    lat: f64,
    az: f64,
    el: f64,
    v: f64,
) -> helicity_astro::rocket::LaunchParams {
    helicity_astro::rocket::LaunchParams {
        latitude_rad: lat,
        azimuth_rad: az,
        elevation_rad: el,
        burnout_velocity_km_s: v,
    }
}

/// One-way light time between two positions in the same inertial frame, seconds.
///
/// The primitive the whole comms link rests on: Euclidean distance divided by the exact, defined speed
/// of light. Returns `NaN` when the distance is not strictly positive and finite (NaN/infinite input,
/// or two coincident positions) -- a refusal, not a delay.
#[unsafe(no_mangle)]
pub extern "C" fn light_time_s(fx: f64, fy: f64, fz: f64, tx: f64, ty: f64, tz: f64) -> f64 {
    let from = helicity_astro::Vec3::new(fx, fy, fz);
    let to = helicity_astro::Vec3::new(tx, ty, tz);
    match helicity_astro::lighttime::light_time_s(from, to) {
        Some(t) => t,
        None => f64::NAN,
    }
}
