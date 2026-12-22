//! Deterministic fixed-step integration of a point-mass vehicle through the bounded Earth atmosphere.
//!
//! This joins the physical force laws in [`crate::vehicle`] to a time-evolving state. Thrust magnitude is
//! constant while propellant remains; mass flow follows specific impulse. The thrust direction is fixed in
//! the inertial frame for this first model. The integration refuses to continue outside the standard
//! atmosphere's altitude domain rather than switching the vehicle to an undocumented vacuum model.
//!
//! It is not a six-degree-of-freedom solver: there is no attitude, steering law, staging, wind, elasticity,
//! or impact event resolution. The state is a point mass with translational dynamics; a caller should keep
//! steps inside the declared atmosphere and above the surface.

use helicity_dmath::is_finite;

use crate::{
    aerodynamics::earth_geometric_altitude_m, atmosphere::standard_atmosphere,
    propulsion::mass_flow_kg_s, vehicle::earth_vehicle_acceleration_km_s2, State, Vec3,
};

/// Immutable physical parameters for a single-engine, fixed-direction Earth vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarthVehicle {
    /// Dry vehicle mass, kg; excludes propellant.
    pub dry_mass_kg: f64,
    /// Constant engine thrust while the engine is burning, N.
    pub thrust_n: f64,
    /// Engine specific impulse, s.
    pub specific_impulse_s: f64,
    /// Fixed inertial thrust direction. Its magnitude is normalized by the force law.
    pub thrust_direction: Vec3,
    /// Vehicle drag coefficient, dimensionless.
    pub drag_coefficient: f64,
    /// Vehicle reference drag area, m².
    pub reference_area_m2: f64,
}

/// Translational state of a vehicle at one elapsed mission time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightState {
    /// Geocentric inertial position (km) and velocity (km/s).
    pub state: State,
    /// Remaining propellant, kg.
    pub propellant_mass_kg: f64,
    /// Elapsed time since the caller's launch epoch, seconds.
    pub elapsed_s: f64,
}

/// A propagated flight endpoint and the fixed integration step count used to reach it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightAdvance {
    /// Vehicle state at the end of the requested interval.
    pub flight: FlightState,
    /// Number of accepted classical RK4 substeps.
    pub steps: u32,
}

#[derive(Clone, Copy)]
struct Derivative {
    position_km_s: Vec3,
    velocity_km_s2: Vec3,
}

/// Advance a vehicle through atmospheric flight for `dt_s` using classical fourth-order Runge–Kutta.
///
/// The caller owns the requested maximum step; the integrator additionally shortens a step at the exact
/// propellant-depletion time, so constant thrust never continues after burnout. The mass flow is constant
/// during a burn, while the acceleration uses the changing mass at each RK stage. Drag is evaluated from
/// the velocity relative to Earth's co-rotating atmosphere at every stage.
///
/// `None` means invalid physical inputs, an invalid state, failure to sample the bounded atmosphere, or
/// an integration interval that exceeds the hard work limit. No partial endpoint is returned on refusal.
pub fn advance_earth_flight(
    vehicle: EarthVehicle,
    initial: FlightState,
    dt_s: f64,
    max_step_s: f64,
) -> Option<FlightAdvance> {
    if !valid_vehicle(vehicle)
        || !valid_flight_state(initial, vehicle)
        || !is_finite(dt_s)
        || dt_s < 0.0
        || !is_finite(max_step_s)
        || max_step_s <= 0.0
    {
        return None;
    }
    if dt_s == 0.0 {
        return Some(FlightAdvance {
            flight: initial,
            steps: 0,
        });
    }

    const MAX_STEPS: u32 = 1_000_000;
    let mass_flow = mass_flow_kg_s(vehicle.thrust_n, vehicle.specific_impulse_s)?;
    let mut flight = initial;
    let mut remaining_s = dt_s;
    let mut steps = 0u32;

    while remaining_s > 0.0 {
        if steps >= MAX_STEPS {
            return None;
        }
        let burning = flight.propellant_mass_kg > 0.0 && mass_flow > 0.0;
        let mut step_s = if remaining_s < max_step_s {
            remaining_s
        } else {
            max_step_s
        };
        if burning {
            let burn_remaining_s = flight.propellant_mass_kg / mass_flow;
            if burn_remaining_s < step_s {
                step_s = burn_remaining_s;
            }
        }
        if !is_finite(step_s) || step_s <= 0.0 {
            return None;
        }

        let propellant = flight.propellant_mass_kg;
        let dry_mass = vehicle.dry_mass_kg;
        let k1 = derivative(vehicle, flight.state, dry_mass + propellant, burning)?;
        let half = step_s * 0.5;
        let state2 = advance_state(flight.state, k1, half);
        let propellant2 = if burning {
            propellant - mass_flow * half
        } else {
            propellant
        };
        let k2 = derivative(vehicle, state2, dry_mass + propellant2, burning)?;
        let state3 = advance_state(flight.state, k2, half);
        let propellant3 = if burning {
            propellant - mass_flow * half
        } else {
            propellant
        };
        let k3 = derivative(vehicle, state3, dry_mass + propellant3, burning)?;
        let state4 = advance_state(flight.state, k3, step_s);
        let propellant4 = if burning {
            propellant - mass_flow * step_s
        } else {
            propellant
        };
        let k4 = derivative(vehicle, state4, dry_mass + propellant4, burning)?;

        flight.state = State::new(
            weighted_sum(
                flight.state.r,
                k1.position_km_s,
                k2.position_km_s,
                k3.position_km_s,
                k4.position_km_s,
                step_s,
            ),
            weighted_sum(
                flight.state.v,
                k1.velocity_km_s2,
                k2.velocity_km_s2,
                k3.velocity_km_s2,
                k4.velocity_km_s2,
                step_s,
            ),
        );
        flight.propellant_mass_kg = if burning {
            let remaining_propellant = propellant - mass_flow * step_s;
            if remaining_propellant <= 1e-12 * propellant {
                0.0
            } else {
                remaining_propellant
            }
        } else {
            propellant
        };
        flight.elapsed_s += step_s;
        remaining_s -= step_s;
        if remaining_s < 1e-12 * dt_s {
            remaining_s = 0.0;
        }
        steps += 1;
    }

    if valid_flight_state(flight, vehicle) {
        Some(FlightAdvance { flight, steps })
    } else {
        None
    }
}

fn valid_vehicle(vehicle: EarthVehicle) -> bool {
    is_finite(vehicle.dry_mass_kg)
        && vehicle.dry_mass_kg > 0.0
        && is_finite(vehicle.thrust_n)
        && vehicle.thrust_n >= 0.0
        && is_finite(vehicle.specific_impulse_s)
        && vehicle.specific_impulse_s > 0.0
        && is_finite(vehicle.thrust_direction.x)
        && is_finite(vehicle.thrust_direction.y)
        && is_finite(vehicle.thrust_direction.z)
        && is_finite(vehicle.drag_coefficient)
        && vehicle.drag_coefficient >= 0.0
        && is_finite(vehicle.reference_area_m2)
        && vehicle.reference_area_m2 >= 0.0
        && (vehicle.thrust_n == 0.0 || vehicle.thrust_direction.norm() > 0.0)
}

fn valid_flight_state(flight: FlightState, vehicle: EarthVehicle) -> bool {
    let altitude_m = earth_geometric_altitude_m(flight.state.r);
    is_finite(flight.state.r.x)
        && is_finite(flight.state.r.y)
        && is_finite(flight.state.r.z)
        && altitude_m.is_some_and(|altitude| standard_atmosphere(altitude).is_some())
        && is_finite(flight.state.v.x)
        && is_finite(flight.state.v.y)
        && is_finite(flight.state.v.z)
        && is_finite(flight.propellant_mass_kg)
        && flight.propellant_mass_kg >= 0.0
        && is_finite(flight.elapsed_s)
        && flight.elapsed_s >= 0.0
        && is_finite(vehicle.dry_mass_kg + flight.propellant_mass_kg)
}

fn derivative(
    vehicle: EarthVehicle,
    state: State,
    mass_kg: f64,
    burning: bool,
) -> Option<Derivative> {
    if !is_finite(mass_kg) || mass_kg <= 0.0 {
        return None;
    }
    let thrust_n = if burning { vehicle.thrust_n } else { 0.0 };
    let acceleration = earth_vehicle_acceleration_km_s2(
        state.r,
        state.v,
        mass_kg,
        thrust_n,
        vehicle.thrust_direction,
        vehicle.drag_coefficient,
        vehicle.reference_area_m2,
    )?;
    Some(Derivative {
        position_km_s: state.v,
        velocity_km_s2: acceleration,
    })
}

fn advance_state(state: State, derivative: Derivative, step_s: f64) -> State {
    State::new(
        state.r + derivative.position_km_s * step_s,
        state.v + derivative.velocity_km_s2 * step_s,
    )
}

fn weighted_sum(initial: Vec3, k1: Vec3, k2: Vec3, k3: Vec3, k4: Vec3, step_s: f64) -> Vec3 {
    initial + (k1 + k2 * 2.0 + k3 * 2.0 + k4) * (step_s / 6.0)
}

#[cfg(test)]
mod tests {
    use super::{advance_earth_flight, EarthVehicle, FlightState};
    use crate::{
        aerodynamics::{co_rotating_atmosphere_velocity_km_s, EARTH_ROTATION_RAD_S},
        radius, State, Vec3,
    };

    fn vehicle(thrust_n: f64, propellant_mass_kg: f64) -> (EarthVehicle, FlightState) {
        let position = Vec3::new(radius::EARTH, 0.0, 0.0);
        let velocity = co_rotating_atmosphere_velocity_km_s(position, EARTH_ROTATION_RAD_S)
            .expect("surface air velocity");
        (
            EarthVehicle {
                dry_mass_kg: 100.0,
                thrust_n,
                specific_impulse_s: 300.0,
                thrust_direction: Vec3::new(1.0, 0.0, 0.0),
                drag_coefficient: 0.0,
                reference_area_m2: 1.0,
            },
            FlightState {
                state: State::new(position, velocity),
                propellant_mass_kg,
                elapsed_s: 0.0,
            },
        )
    }

    #[test]
    fn powered_step_increases_outward_speed_and_consumes_propellant() {
        let (vehicle, initial) = vehicle(2_000.0, 10.0);
        let result = advance_earth_flight(vehicle, initial, 1.0, 0.01).expect("valid ascent step");
        assert!(result.flight.state.v.x > initial.state.v.x);
        assert!(result.flight.state.r.x > initial.state.r.x);
        assert!(result.flight.propellant_mass_kg < initial.propellant_mass_kg);
        assert_eq!(result.steps, 100);
    }

    #[test]
    fn fourth_order_step_refinement_converges_and_replays_deterministically() {
        let (vehicle, initial) = vehicle(2_000.0, 10.0);
        let coarse = advance_earth_flight(vehicle, initial, 1.0, 0.1).expect("coarse flight");
        let fine = advance_earth_flight(vehicle, initial, 1.0, 0.05).expect("refined flight");
        let replay = advance_earth_flight(vehicle, initial, 1.0, 0.1).expect("replay");
        assert_eq!(coarse, replay);
        assert!((coarse.flight.state.r - fine.flight.state.r).norm() < 1e-7);
        assert!((coarse.flight.state.v - fine.flight.state.v).norm() < 1e-9);
    }

    #[test]
    fn burn_cutoff_is_aligned_and_thrust_does_not_continue_after_depletion() {
        let thrust_n = 20_000.0;
        let propellant_mass_kg = thrust_n / (300.0 * 9.80665);
        let (vehicle, initial) = vehicle(thrust_n, propellant_mass_kg);
        let burnout = advance_earth_flight(vehicle, initial, 1.0, 0.25).expect("one-second burn");
        assert_eq!(burnout.flight.propellant_mass_kg, 0.0);
        let after_burn = advance_earth_flight(vehicle, burnout.flight, 1.0, 0.25)
            .expect("coast after propellant depletion");
        let coast_engine = EarthVehicle {
            thrust_n: 0.0,
            ..vehicle
        };
        let explicit_coast = advance_earth_flight(coast_engine, burnout.flight, 1.0, 0.25)
            .expect("explicit zero-thrust coast");
        assert_eq!(after_burn, explicit_coast);
        assert!(after_burn.flight.elapsed_s >= 2.0 - 1e-12);
        assert!(burnout.steps >= 4);
        assert!(after_burn.flight.state.v.x > initial.state.v.x);
    }

    #[test]
    fn refuses_bad_steps_and_out_of_domain_flight() {
        let (vehicle, initial) = vehicle(0.0, 0.0);
        assert!(advance_earth_flight(vehicle, initial, -1.0, 0.1).is_none());
        assert!(advance_earth_flight(vehicle, initial, 1.0, 0.0).is_none());
        assert!(advance_earth_flight(vehicle, initial, 1_000_000.0, 0.1).is_none());
    }
}
