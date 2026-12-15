//! Pass prediction: *when* will the observer see it, and *for how long?*
//!
//! ## Why this is the rung after look angles
//!
//! [`crate::observe::look_at`] answers "is it visible **now**". A pass prediction is a **forecast**, and a
//! forecast is the first thing in this project that can be wrong in a way the player notices days later. A
//! ground station told that a pass starts at 14:31:20 that hears nothing at 14:31:20 does not wonder about
//! the ellipsoid; it concludes the tool is broken. So this module is built around the ways a search
//! *returns a confident wrong answer* — the failure mode the previous attempt in this project died of
//! (`BUILD-PLAN.md` §0, Fact 2).
//!
//! ## The four ways a pass search lies
//!
//! **1. The scan steps over the pass.** A LEO pass can be 44 s long; a scan with a 120 s step is the
//! obvious thing to write and it reports *no pass* for a site that gets one. Measured: an equatorial
//! observer at 19.75° latitude under a 400 km equatorial orbit has a **64.5 s** pass, and a 120 s scan
//! returns "no pass in window" — no error, no warning, nothing to investigate. So [`next_pass`] *refuses* a
//! step it cannot justify ([`PassError::StepTooCoarse`]) instead of trusting the caller, who cannot know
//! the pass duration because that is the thing they are asking for.
//!
//! **2. The window is too short to contain a pass.** "Next pass in the next 90 minutes" sounds safe — LEO
//! periods *are* 90 minutes. It is not: the pass repeats on the **synodic** period, the beat between the
//! orbit's angular rate `n` and the body's rotation rate `ω`, and at 400 km that is `2π/(n − ω) = 5936 s`,
//! **98.9 minutes**. A 90-minute window can contain no pass at all, as a matter of geometry.
//!
//! **3. The culmination is taken from the sample grid.** Elevation is a smooth hump whose maximum is almost
//! never on a sample. Taking `max` over samples reports a maximum that is *low*, and reports its time as the
//! time of a sample — tens of seconds off. [`PassWindow::culmination`] is refined by golden section inside
//! the bracketed interval and does not depend on the step. Tested: same maximum to 1e-9 at a 10 s step and at
//! a 5 s step.
//!
//! **4. Earth's rotation applied to the satellite but not the observer.** The classic beginner error, and it
//! produces a plausible schedule minutes wrong: for a 400 km equatorial orbit, ignoring rotation puts the
//! first 10° pass at **2748 s** when it is at **2936 s** — 188 s out, on a pass only 398 s long.
//!
//! ## The bounds, and why they are derived rather than tuned
//!
//! Two numbers decide whether a search is honest, and both are geometry:
//!
//! * **Minimum pass duration.** For a circular orbit of radius `r` seen from a body of radius `R` above mask
//!   elevation `ε`, the target is up while the central angle between observer and sub-point is within
//!   `θ(ε)`, and the relative angular rate is `n − ω`. So `T_min = 2θ/(n_max − ω)`, with
//!   ```text
//!   θ = acos( (R/r) cos ε ) − ε
//!   ```
//!   Verified against a bisection on the exact elevation function to **1e-9**: 652.3949 s at the geometric
//!   horizon, 398.2311 s at a 10° mask, for 400 km. At the horizon this is the tangent angle `acos(R/r)` —
//!   the same 19.782° that puts [`crate::observe::horizon_range`] at 2294 km. One fact, two views.
//! * **Longest wait you ever have to budget for.** The relative geometry repeats on `2π/(n − ω)`, because the
//!   ground track closes after exactly one synodic period. One such period *plus* one minimum pass always
//!   contains a rise if the geometry allows one at all.
//!
//! Eccentricity is in both bounds rather than ignored: the true-anomaly rate runs from
//! `n(1−e)²/(1−e²)^{3/2}` at apoapsis to `n(1+e)²/(1−e²)^{3/2}` at periapsis, so the shortest pass uses the
//! fast end (pessimistic) and the longest wait uses the slow end (also pessimistic). Both errors point the
//! same way, which is the only reason a single pair of bounds is defensible.
//!
//! ## What this module does not do
//!
//! * **No terrain, refraction or atmosphere.** The mask elevation is the caller's, because a radio horizon
//!   is a few degrees below the geometric one and a mountain is above it. Both are inputs, not guesses.
//! * **J2 is in the search only if the body publishes it** — see below. When it does not, this reduces
//!   exactly to the two-body model that was here before, so a body with no `J2` is handled honestly rather
//!   than guessed at.
//!
//! ## The oblateness, and why a secular model belongs in a pass search
//!
//! The search used to be two-body, and this file used to say a two-body prediction is "good for a pass this
//! hour, not for a week". That is true, and it was also the whole problem: the node regresses at
//! **−5.0023°/day** at 400 km / 51.6°, so a station's pass geometry is a *different* sky after a couple of
//! passes. Measured over three days at a 30° N site, against the same search with the perturbation applied:
//! the first pass moves by **−75 s** and the tenth by **−445 s**, fitting **−149.8 s/day** linearly with a
//! maximum residual of **13.8 s**. A tenth of a day's error — the figure this file previously quoted — was
//! wrong by about a factor of two, which is what prompted measuring it rather than quoting it.
//!
//! The perturbation is the first-order secular theory of [`crate::j2`], applied **by rotating the two-body
//! position** rather than by rebuilding it from perturbed elements. Two reasons, and only the second is
//! about accuracy:
//!
//! 1. Kepler's equation stays solved in exactly one place, the universal-variable propagator, which is
//!    already validated. A second elliptic solver here would be a second thing to be wrong.
//! 2. Rotating a position cannot produce a non-physical radius, so the elevation search cannot be fed a
//!    point inside the body by a perturbation that is being applied too aggressively — the failure mode of a
//!    first-order model used outside its range.
//!
//! What this deliberately does **not** include is the short-period wobble. At 400 km the argument of latitude
//! oscillates by about 0.04° and the radius by about 5 km, which moves a rise time by a few seconds — real,
//! but far below the perturbation it sits on, and the wrong thing to model before J3/J4 exist. Rendezvous is
//! the case that needs those (`docs/CREDIBILITY.md` §3.1), and it is a separate row.

//! ## What this module still does not do
//!
//! * **No eclipse or illumination.** Whether the satellite is sunlit is a lighting question, not a geometry
//!   one, and it belongs with the ephemeris.
//! * **No J3 or J4.** The secular rates here are first order in `J2` only. That is the right model for a
//!   catalogue of coasting bodies and the wrong one for a rendezvous, which needs the full field through an
//!   integrator — `docs/CREDIBILITY.md` §3.1, row "J2 + J3 + J4 propagation". The integrator itself
//!   (`integrate_zonal` in `integrate.rs`) is implemented and cross-checked; this module's pass prediction
//!   still uses the J2-secular rates, which is the appropriate model for its catalogue use case.
//!
//! ## Where the code is
//!
//! * this file — the vocabulary: [`PassWindow`] (what a pass is), [`PassError`] (why the search refuses),
//!   and the slack both guards are compared against.
//! * `window` — the two closed-form bounds, [`minimum_pass_seconds`] and
//!   [`guaranteed_scan_window_seconds`], and the geometry they are built from.
//! * `search` — the scan and its refinement: [`next_pass`], [`next_pass_exact_geometry`], and the elevation
//!   function the inner loop calls.

mod search;
mod window;

pub use search::{next_pass, next_pass_exact_geometry};
pub use window::{central_half_angle, guaranteed_scan_window_seconds, minimum_pass_seconds};

/// Relative slack in the two guards, dimensionless.
///
/// The guards exist to catch a step that can **step over** a pass, or a window that cannot contain one — errors
/// of factors, not of ulps. Comparing exactly would make the API hostile in a very particular way: a caller who
/// does the correct thing, computing the promised window from their own `a` and `e` and passing it back, is
/// refused because the library recomputes `a` from the state and gets a different last bit. Measured: the same
/// 400 km circular orbit yields **5936.238838696649 s** from `a = R + 400` and **5936.238838696666 s** from the
/// state's vis-viva `a`, a relative disagreement of `3e-15`. Under an exact comparison that is a refusal, and the
/// caller's only repair is to add a fudge factor — which is how a derived bound quietly becomes a magic number.
///
/// `1e-12` is a thousand ulps in relative terms, i.e. `6e-9 s` on a 5936 s window: far below anything a
/// propagation can resolve, and far above the rounding of two equivalent expressions for the same quantity.
pub(super) const GUARD_SLACK: f64 = 1e-12;

/// A predicted pass above the observer's mask elevation.
///
/// Times are **seconds past J2000**, the same epoch as the state the prediction started from, so a caller can
/// subtract the current time and get "in *N* seconds" without a conversion step that goes wrong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassWindow {
    /// Mask crossing, upward. Elevation equals the mask to within the solver's tolerance.
    pub rise: f64,
    /// Mask crossing, downward.
    pub set: f64,
    /// Time of maximum elevation, refined inside `[rise, set]`. Never a sample time.
    pub culmination: f64,
    /// Maximum elevation, degrees.
    pub max_elevation_deg: f64,
    /// Azimuth at rise, degrees clockwise from north.
    pub rise_azimuth_deg: f64,
    /// Azimuth at set, degrees clockwise from north.
    pub set_azimuth_deg: f64,
    /// Closest approach during the pass, km.
    pub min_range_km: f64,
    /// Elevations evaluated to produce this. Reported because a prediction costing ten thousand propagations
    /// has a different place in a frame budget than one costing sixty, and the caller should not have to
    /// guess which they got.
    pub elevations_evaluated: u32,
}

impl PassWindow {
    /// Duration above the mask, seconds.
    #[inline]
    pub fn duration(&self) -> f64 {
        self.set - self.rise
    }
}

/// Why a search could not be carried out at all.
///
/// The distinction between "I cannot answer honestly" and "there is no pass" is the whole point of this type.
/// [`PassError`] is the first; `Ok(None)` is the second. Collapsing them is how a tool ends up telling a
/// controller there is no pass when it simply did not look properly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PassError {
    /// The window is shorter than the guaranteed repeat period, so "no pass" would not be a finding.
    WindowTooShort {
        /// The window the geometry requires, seconds.
        least_window_s: f64,
        /// What the caller asked for.
        given_s: f64,
    },
    /// The step is longer than the shortest pass this geometry allows, so the scan can step over one.
    StepTooCoarse {
        /// Largest step that keeps the scan honest, seconds.
        greatest_step_s: f64,
        /// What the caller asked for.
        given_s: f64,
    },
    /// The target's orbit is not elliptical, or the state is degenerate, so no period exists.
    NotAnEllipticalOrbit,
    /// The relative geometry never repeats, so no finite window can be *guaranteed* to contain a pass.
    ///
    /// This is the geostationary case: `n − ω ≈ 0`, so the ground track is a point and the target either
    /// stands still above the station or stands still somewhere else. Distinct from
    /// [`PassError::NotAnEllipticalOrbit`] because the orbit here is perfectly good — what is missing is a
    /// *change* in the geometry, and the caller's repair is different (ask for a look angle, not a pass).
    GeometryNeverRepeats,
    /// The target stayed above the mask for longer than any pass this geometry can produce.
    ///
    /// A pass is bounded by `2π/(n_min − ω)`; something that has not set by then is not passing over the
    /// station, it is parked there. Reporting a "pass" with an invented end time would be worse than
    /// reporting that the question does not apply.
    PassNeverCloses,
    /// The rotation model could not produce an angle.
    RotationUnavailable,
    /// A parameter was NaN, infinite, or otherwise unusable.
    BadInput,
}
