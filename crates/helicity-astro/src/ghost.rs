//! The Ghost Run: one counterfactual, played back against the real flight.
//!
//! [`crate::rocket`] answers "what does this launch do" — a pure function of the authored launch
//! parameters. The Ghost Run (`GAME-DESIGN-BIBLE.md` §6.3) is the next question the pedagogy
//! machine asks: *what would the flight have done if exactly one input had been different?* The
//! bible calls it "nearly free once the kernel is deterministic and replayable", and it is: a
//! counterfactual is the same pure trajectory function called with one input changed.
//!
//! ## What the kernel owns
//!
//! The kernel owns the **counterfactual semantics**: which single input changed, the counterfactual
//! flight that follows, and the **deltas** between it and the real flight. The page holds no
//! trajectory model of its own — it reads the counterfactual flight and the deltas from here, and
//! renders the counterfactual trajectory by re-calling [`crate::rocket::rocket_state_at`] with the
//! counterfactual parameters, the same export the real trajectory already uses. A verifier who
//! re-derives the counterfactual from the same `(real, change)` triple gets the same flight and the
//! same deltas on every platform, every run.
//!
//! ## The one-input rule
//!
//! A Ghost Run changes **exactly one** of the four launch inputs. [`ghost_run`] takes the real
//! parameters and a [`GhostChange`] naming the input and its new value, builds the counterfactual
//! parameters by replacing that one input, and computes both flights. "Only the input you changed"
//! is therefore a kernel property rather than a page convention: the three inputs that were not
//! named are copied through unchanged, and a test pins that the counterfactual differs from the
//! real flight in exactly the field the change named.
//!
//! ## The deltas
//!
//! Each delta is `counterfactual − real`, and the subtraction is NaN-safe by IEEE-754: a reading
//! that does not apply to one of the two flights (for example impact time when the counterfactual
//! is orbital and has no impact) yields `NaN`, never a made-up difference. A `NaN` delta means "this
//! change does not produce a comparable difference in this reading" — a refusal, the same
//! discipline [`crate::rocket`] and every other module uses. A delta is never a number the page
//! computed locally.
//!
//! ## What is modelled, and what is not
//!
//! The counterfactual uses the **same** rocket model as the real flight: two-body Kepler, no
//! atmosphere, Earth a point mass. That is the point. The Ghost Run is a *counterfactual of the
//! model the player is already flying*, so the delta is the effect of the single input within that
//! model. It is not a more accurate prediction of the real flight; it is the same flight under one
//! changed input, which is what makes the side-by-side comparison honest rather than a second,
//! drifted copy of the physics.
//!
//! A change whose new value makes the counterfactual degenerate — non-finite, a non-positive
//! burnout velocity, or an elevation outside `[0, π/2]` — is refused by [`crate::rocket`]'s own
//! degeneracy guard, so the counterfactual flight is `Refused` with `NaN` readings and every delta
//! is `NaN`. The ghost module adds no second degeneracy rule: it delegates to the rocket module's, so
//! a counterfactual is refused for exactly the same reasons a real launch is.

use crate::rocket::{rocket_flight, LaunchParams, RocketFlight};

/// Which of the four launch inputs a Ghost Run changes.
///
/// The code is the stable identifier the ABI carries. Stable because a verifier keys on it and a
/// renamed code is a different counterfactual contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GhostInput {
    /// The launch site latitude, radians.
    Latitude,
    /// The launch azimuth, radians.
    Azimuth,
    /// The launch elevation, radians.
    Elevation,
    /// The burnout velocity, km/s.
    BurnoutVelocity,
}

impl GhostInput {
    /// The stable code carried across the ABI.
    pub fn code(self) -> u8 {
        match self {
            GhostInput::Latitude => 0,
            GhostInput::Azimuth => 1,
            GhostInput::Elevation => 2,
            GhostInput::BurnoutVelocity => 3,
        }
    }

    /// Reconstruct from a code. `None` for a code this kernel does not know — a future input added
    /// by an older page must not silently become a `Latitude` change.
    pub fn from_code(code: u8) -> Option<GhostInput> {
        match code {
            0 => Some(GhostInput::Latitude),
            1 => Some(GhostInput::Azimuth),
            2 => Some(GhostInput::Elevation),
            3 => Some(GhostInput::BurnoutVelocity),
            _ => None,
        }
    }

    /// The number of launch inputs a Ghost Run can change.
    pub const fn count() -> u8 {
        4
    }

    /// Apply the change to a copy of the real parameters, returning the counterfactual parameters.
    ///
    /// The three inputs this change does not name are copied through unchanged — that is the
    /// one-input rule, made a single kernel operation rather than four call sites that could drift.
    fn apply(self, real: &LaunchParams, value: f64) -> LaunchParams {
        let mut cf = *real;
        match self {
            GhostInput::Latitude => cf.latitude_rad = value,
            GhostInput::Azimuth => cf.azimuth_rad = value,
            GhostInput::Elevation => cf.elevation_rad = value,
            GhostInput::BurnoutVelocity => cf.burnout_velocity_km_s = value,
        }
        cf
    }
}

/// A single-input change: which input, and its new value in kernel units.
///
/// The value is in the same units [`LaunchParams`] uses — radians for the three angles, km/s for
/// the burnout velocity. The page converts from the units the player edits (degrees) at the ABI
/// boundary, the same conversion it applies to the real parameters.
#[derive(Clone, Copy, Debug)]
pub struct GhostChange {
    /// The input to change.
    pub input: GhostInput,
    /// The new value, in kernel units.
    pub value: f64,
}

/// The counterfactual flight and the deltas against the real flight.
///
/// The counterfactual is the flight the changed parameters produce; the deltas are
/// `counterfactual − real` for each surface-relative reading. A delta is `NaN` when either flight
/// does not define the reading — a refusal, not a fabricated difference.
#[derive(Clone, Copy, Debug)]
pub struct GhostRun {
    /// The flight the changed parameters produce.
    pub counterfactual: RocketFlight,
    /// Counterfactual apogee minus real apogee, km. `NaN` if either apogee is undefined.
    pub apogee_delta_km: f64,
    /// Counterfactual time-to-apogee minus real, s. `NaN` if either is undefined.
    pub time_to_apogee_delta_s: f64,
    /// Counterfactual impact time minus real, s. `NaN` if either impact is undefined.
    pub impact_delta_s: f64,
    /// Counterfactual range minus real, km. `NaN` if either range is undefined.
    pub range_delta_km: f64,
}

/// Compute the Ghost Run for a real launch and a single-input change.
///
/// Builds the counterfactual parameters by replacing the one named input (the other three are
/// copied through), computes both flights with [`rocket_flight`], and returns the counterfactual
/// flight together with the per-reading deltas.
///
/// This is a pure function of `(real, change)`: the same inputs produce the same counterfactual and
/// the same deltas on every platform, every run. That is the replay claim, and it is what makes a
/// Ghost Run a verifiable counterfactual rather than a page-side animation.
///
/// A change whose new value makes the counterfactual degenerate is refused by [`rocket_flight`]:
/// the counterfactual is `Refused` with `NaN` readings and every delta is `NaN`. A `NaN` value in
/// the change is refused the same way — it makes the counterfactual parameters non-finite.
pub fn ghost_run(real: &LaunchParams, change: &GhostChange) -> GhostRun {
    let cf_params = change.input.apply(real, change.value);
    let real_flight = rocket_flight(real);
    let cf_flight = rocket_flight(&cf_params);
    GhostRun {
        counterfactual: cf_flight,
        // IEEE-754 subtraction is NaN-safe: a NaN on either side yields NaN, which is the honest
        // "this reading does not apply to one of the two flights" rather than a made-up difference.
        apogee_delta_km: cf_flight.apogee_km - real_flight.apogee_km,
        time_to_apogee_delta_s: cf_flight.time_to_apogee_s - real_flight.time_to_apogee_s,
        impact_delta_s: cf_flight.impact_time_s - real_flight.impact_time_s,
        range_delta_km: cf_flight.range_km - real_flight.range_km,
    }
}

/// Build the counterfactual launch parameters for a change.
///
/// This is the single place the one-input rule is applied, exposed so a caller that needs the
/// counterfactual parameters themselves — to sample the counterfactual trajectory with
/// [`crate::rocket::rocket_state_at`], for example — gets exactly the parameters [`ghost_run`]
/// used. The three inputs the change does not name are copied through unchanged.
///
/// A pure function of `(real, change)`: the same inputs produce the same counterfactual parameters
/// on every platform, every run.
pub fn ghost_params(real: &LaunchParams, change: &GhostChange) -> LaunchParams {
    change.input.apply(real, change.value)
}

/// The deterministic design hash of the Ghost Run module's constants.
///
/// Folds in the number of launch inputs a Ghost Run can change and the number of deltas it reports,
/// so a replay bundle or an Akashi entry can detect a stale Ghost Run kernel. A pure function: the
/// same kernel produces the same hash on every platform, every run.
pub fn ghost_design_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: f64| {
        let bits = v.to_bits();
        hash ^= bits;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(GhostInput::count() as f64);
    mix(4.0); // the four deltas a GhostRun reports
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rocket::LaunchParams;
    use helicity_dmath::{fabs, PI};

    /// A real launch that reaches space: a suborbital flight with a comfortable apogee.
    fn real() -> LaunchParams {
        LaunchParams {
            latitude_rad: 0.0,
            azimuth_rad: 0.0,
            elevation_rad: PI / 3.0, // 60 degrees
            burnout_velocity_km_s: 3.0,
        }
    }

    #[test]
    fn ghost_input_codes_are_stable() {
        assert_eq!(GhostInput::Latitude.code(), 0);
        assert_eq!(GhostInput::Azimuth.code(), 1);
        assert_eq!(GhostInput::Elevation.code(), 2);
        assert_eq!(GhostInput::BurnoutVelocity.code(), 3);
    }

    #[test]
    fn ghost_input_round_trips() {
        for &code in &[0u8, 1, 2, 3] {
            let input = GhostInput::from_code(code).unwrap();
            assert_eq!(input.code(), code);
        }
        assert!(GhostInput::from_code(4).is_none());
        assert!(GhostInput::from_code(200).is_none());
    }

    #[test]
    fn changing_burnout_velocity_raises_apogee() {
        let run = ghost_run(
            &real(),
            &GhostChange {
                input: GhostInput::BurnoutVelocity,
                value: 4.0,
            },
        );
        // More burnout velocity means a higher apogee, and the delta is positive.
        assert!(run.counterfactual.apogee_km > run_real_apogee());
        assert!(run.apogee_delta_km > 0.0);
        // The verdict is unchanged: both flights are suborbital.
        assert_eq!(
            run.counterfactual.verdict,
            crate::rocket::RocketVerdict::Suborbital
        );
    }

    fn run_real_apogee() -> f64 {
        rocket_flight(&real()).apogee_km
    }

    #[test]
    fn only_the_changed_input_differs() {
        // The one-input rule: a velocity change leaves the three angles untouched.
        let real_p = real();
        let run = ghost_run(
            &real_p,
            &GhostChange {
                input: GhostInput::BurnoutVelocity,
                value: 4.0,
            },
        );
        // Rebuild the counterfactual params the way the kernel does and confirm the angles match
        // the real ones exactly, while the velocity is the new value.
        let cf = GhostInput::BurnoutVelocity.apply(&real_p, 4.0);
        assert_eq!(cf.latitude_rad, real_p.latitude_rad);
        assert_eq!(cf.azimuth_rad, real_p.azimuth_rad);
        assert_eq!(cf.elevation_rad, real_p.elevation_rad);
        assert_eq!(cf.burnout_velocity_km_s, 4.0);
        // And the counterfactual flight reflects the changed velocity, not a mixed-up parameter.
        assert!(run.counterfactual.apogee_km > real_p_apogee(real_p));
    }

    fn real_p_apogee(p: LaunchParams) -> f64 {
        rocket_flight(&p).apogee_km
    }

    #[test]
    fn ghost_params_matches_the_counterfactual_ghost_run_uses() {
        // The parameters ghost_params returns are exactly the ones ghost_run differenced against,
        // so a caller sampling the trajectory with them and a caller reading the deltas agree.
        let real_p = real();
        let change = GhostChange {
            input: GhostInput::Elevation,
            value: PI / 4.0,
        };
        let params = ghost_params(&real_p, &change);
        // Only elevation changed; the other three are the real values.
        assert_eq!(params.latitude_rad, real_p.latitude_rad);
        assert_eq!(params.azimuth_rad, real_p.azimuth_rad);
        assert_eq!(params.burnout_velocity_km_s, real_p.burnout_velocity_km_s);
        assert_eq!(params.elevation_rad, PI / 4.0);
        // And the flight from those parameters is the counterfactual flight ghost_run reports.
        let run = ghost_run(&real_p, &change);
        assert_eq!(
            rocket_flight(&params).apogee_km,
            run.counterfactual.apogee_km
        );
    }

    #[test]
    fn changing_elevation_changes_the_apogee_and_range() {
        let run = ghost_run(
            &real(),
            &GhostChange {
                input: GhostInput::Elevation,
                value: PI / 2.0, // straight up
            },
        );
        // A vertical launch has zero range and a different apogee from the 60-degree launch.
        assert_eq!(run.counterfactual.range_km, 0.0);
        assert!(fabs(run.range_delta_km - (0.0 - rocket_flight(&real()).range_km)) < 1e-9);
    }

    #[test]
    fn changing_azimuth_rotates_the_flight_without_changing_the_readings() {
        let real_p = real();
        let run = ghost_run(
            &real_p,
            &GhostChange {
                input: GhostInput::Azimuth,
                value: PI / 2.0, // east instead of north
            },
        );
        // Azimuth is a direction in the launch frame. On a point-mass spherical Earth the orbit's
        // shape depends only on the velocity magnitude and elevation, so azimuth changes *where*
        // the flight goes, not how high or how far: the apogee and range magnitudes are unchanged.
        assert!(
            fabs(run.apogee_delta_km) < 1e-9,
            "azimuth must not change the apogee"
        );
        assert!(
            fabs(run.range_delta_km) < 1e-9,
            "azimuth must not change the range magnitude"
        );
        // But the trajectory itself does move: the counterfactual rocket is in a different place at
        // the same time than the real one. The Ghost Run is honest about this -- the yellow path is
        // where the rocket would have gone, even though the scalar readings are identical.
        let t = rocket_flight(&real_p).time_to_apogee_s;
        let cf_params = GhostInput::Azimuth.apply(&real_p, PI / 2.0);
        let real_state = crate::rocket::rocket_state_at(&real_p, t);
        let cf_state = crate::rocket::rocket_state_at(&cf_params, t);
        assert!(
            fabs(real_state.r.x - cf_state.r.x) > 1.0
                || fabs(real_state.r.y - cf_state.r.y) > 1.0
                || fabs(real_state.r.z - cf_state.r.z) > 1.0,
            "azimuth must move the trajectory even though the readings are unchanged"
        );
    }

    #[test]
    fn changing_latitude_moves_the_launch_without_changing_the_readings() {
        let real_p = real();
        let run = ghost_run(
            &real_p,
            &GhostChange {
                input: GhostInput::Latitude,
                value: PI / 6.0, // 30 degrees north
            },
        );
        // Latitude moves the launch point around the Earth, but the orbit's shape (energy and
        // angular-momentum magnitude) is independent of where on the spherical Earth it starts, so
        // the apogee and range magnitudes are unchanged. What moves is the ground track.
        assert!(
            fabs(run.apogee_delta_km) < 1e-9,
            "latitude must not change the apogee"
        );
        assert!(
            fabs(run.range_delta_km) < 1e-9,
            "latitude must not change the range magnitude"
        );
        // The trajectory still differs -- the launch site moved, so the counterfactual rocket is in
        // a different place at the same time.
        let t = rocket_flight(&real_p).time_to_apogee_s;
        let cf_params = GhostInput::Latitude.apply(&real_p, PI / 6.0);
        let real_state = crate::rocket::rocket_state_at(&real_p, t);
        let cf_state = crate::rocket::rocket_state_at(&cf_params, t);
        assert!(
            fabs(real_state.r.x - cf_state.r.x) > 1.0
                || fabs(real_state.r.y - cf_state.r.y) > 1.0
                || fabs(real_state.r.z - cf_state.r.z) > 1.0,
            "latitude must move the trajectory even though the readings are unchanged"
        );
    }

    #[test]
    fn ghost_run_is_deterministic() {
        let change = GhostChange {
            input: GhostInput::BurnoutVelocity,
            value: 3.5,
        };
        let a = ghost_run(&real(), &change);
        let b = ghost_run(&real(), &change);
        assert_eq!(a.counterfactual.apogee_km, b.counterfactual.apogee_km);
        assert_eq!(
            a.counterfactual.impact_time_s,
            b.counterfactual.impact_time_s
        );
        assert_eq!(a.apogee_delta_km, b.apogee_delta_km);
        assert_eq!(a.impact_delta_s, b.impact_delta_s);
        assert_eq!(a.range_delta_km, b.range_delta_km);
    }

    #[test]
    fn a_degenerate_change_is_refused() {
        // A non-positive burnout velocity makes the counterfactual degenerate.
        let run = ghost_run(
            &real(),
            &GhostChange {
                input: GhostInput::BurnoutVelocity,
                value: -1.0,
            },
        );
        assert_eq!(
            run.counterfactual.verdict,
            crate::rocket::RocketVerdict::Refused
        );
        assert!(run.counterfactual.apogee_km.is_nan());
        // Every delta is NaN: the counterfactual has no readings to difference against.
        assert!(run.apogee_delta_km.is_nan());
        assert!(run.impact_delta_s.is_nan());
        assert!(run.range_delta_km.is_nan());
    }

    #[test]
    fn a_nan_change_value_is_refused() {
        let run = ghost_run(
            &real(),
            &GhostChange {
                input: GhostInput::Elevation,
                value: f64::NAN,
            },
        );
        assert_eq!(
            run.counterfactual.verdict,
            crate::rocket::RocketVerdict::Refused
        );
        assert!(run.apogee_delta_km.is_nan());
    }

    #[test]
    fn an_elevation_out_of_its_domain_is_refused() {
        // Elevation above vertical is outside the rocket module's documented domain.
        let run = ghost_run(
            &real(),
            &GhostChange {
                input: GhostInput::Elevation,
                value: PI,
            },
        );
        assert_eq!(
            run.counterfactual.verdict,
            crate::rocket::RocketVerdict::Refused
        );
        assert!(run.apogee_delta_km.is_nan());
    }

    #[test]
    fn an_orbital_counterfactual_has_nan_impact_delta() {
        // Orbit is reached by a near-horizontal launch near circular velocity (~7.91 km/s at the
        // surface). A 60-degree elevation cannot reach orbit with any single velocity change -- it
        // would jump straight to escape -- so this test uses a horizontal suborbital launch and
        // changes only the burnout velocity up past circular.
        let real_p = LaunchParams {
            latitude_rad: 0.0,
            azimuth_rad: 0.0,
            elevation_rad: 0.0,         // horizontal
            burnout_velocity_km_s: 7.0, // below circular: suborbital
        };
        assert_eq!(
            rocket_flight(&real_p).verdict,
            crate::rocket::RocketVerdict::Suborbital
        );
        let run = ghost_run(
            &real_p,
            &GhostChange {
                input: GhostInput::BurnoutVelocity,
                value: 8.5, // above circular: orbital
            },
        );
        assert_eq!(
            run.counterfactual.verdict,
            crate::rocket::RocketVerdict::Orbital
        );
        // The real flight is suborbital (impact defined); the counterfactual is orbital (impact
        // NaN), so the impact delta is NaN -- a refusal, not a made-up number.
        assert!(run.counterfactual.impact_time_s.is_nan());
        assert!(run.impact_delta_s.is_nan());
        // The apogee, however, is defined for both, so its delta is a real number.
        assert!(run.apogee_delta_km.is_finite());
        // The range, like impact, is undefined for the orbital counterfactual.
        assert!(run.range_delta_km.is_nan());
    }

    #[test]
    fn the_delta_is_counterfactual_minus_real() {
        let real_flight = rocket_flight(&real());
        let run = ghost_run(
            &real(),
            &GhostChange {
                input: GhostInput::BurnoutVelocity,
                value: 4.0,
            },
        );
        assert!(
            fabs(run.apogee_delta_km - (run.counterfactual.apogee_km - real_flight.apogee_km))
                < 1e-12
        );
        assert!(
            fabs(
                run.impact_delta_s - (run.counterfactual.impact_time_s - real_flight.impact_time_s)
            ) < 1e-12
        );
        assert!(
            fabs(run.range_delta_km - (run.counterfactual.range_km - real_flight.range_km)) < 1e-12
        );
    }

    #[test]
    fn design_hash_is_deterministic_and_nonzero() {
        let h1 = ghost_design_hash();
        let h2 = ghost_design_hash();
        assert_eq!(h1, h2, "design hash must be deterministic");
        assert_ne!(h1, 0, "design hash must be nonzero");
    }
}
