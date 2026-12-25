//! Dynamics: bodies, a law, and a step that can be replayed and audited.
//!
//! The integrator is a symplectic leapfrog — half a kick, a drift, half a kick — because the question B1 asks is
//! not "where is the planet" but "does the book still balance after 10⁴ orbits". A symplectic scheme has no
//! secular energy drift: the error oscillates around the true value with an amplitude of order `dt²`, which is a
//! property a test can state honestly (`docs/IMPLEMENTATION.md` §5).
//!
//! Three claims are enforced here rather than described:
//!
//! * A law that cannot move the momentum book cannot accelerate anything: [`System::new`] refuses it, so
//!   "this law is conservative" is not a comment.
//! * The energy book opens at the energy the law assigns to the initial configuration, so a drift is measured
//!   against the truth rather than against the first step's rounding.
//! * A replay is bit-identical: [`System::fingerprint`] hashes the state's bits — and the step count — not its
//!   decimals. The law's parameters and the data revision sit outside this crate; a replay bundle carries those.
//!
//! Nothing here is softened and nothing is clamped. Coincident bodies produce an infinite acceleration, which
//! shows up as a non-finite drift and a failing audit — the propagator does not pretend to have survived it.

use helicity_dmath::{fabs, sqrt};

use crate::ledger::{Audit, Books, Ledger, Refusal};

/// One body: a mass, where it is, and where it is going.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Mass, in the caller's units.
    pub mass: f64,
    /// Position, in the caller's units.
    pub position: [f64; 3],
    /// Velocity, in the caller's units.
    pub velocity: [f64; 3],
}

impl Body {
    /// A body, in whatever consistent system of units the caller is using.
    pub const fn at(mass: f64, position: [f64; 3], velocity: [f64; 3]) -> Body {
        Body {
            mass,
            position,
            velocity,
        }
    }

    /// Kinetic energy, `½mv²`.
    pub fn kinetic(&self) -> f64 {
        let v = self.velocity;
        0.5 * self.mass * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    }
}

/// What a law must declare before it may move a book.
pub trait Law {
    /// Its name, for the ledger and for the closure report.
    const ID: &'static str;

    /// The books it may move. A propagator refuses a law that cannot move momentum, because a law that cannot
    /// move momentum cannot accelerate anything.
    const MOVES: Books;

    /// Add this law's acceleration to every body in `out`.
    ///
    /// `out` arrives zeroed. A law that adds nothing is a law that does nothing, which is allowed.
    fn accumulate(&self, bodies: &[Body], out: &mut [[f64; 3]]);

    /// The energy this law assigns to a configuration, so the energy book can open at the truth.
    fn energy(&self, bodies: &[Body]) -> f64;
}

/// The distance between two points.
///
/// The loop is over the three coordinate axes, and the axis index *is* the physics: iterators would hide which
/// component is which. Scoped allowance, as in `helicity-astro/src/integrate.rs`.
#[allow(clippy::needless_range_loop)]
fn separation(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    let mut r2 = 0.0;
    for k in 0..3 {
        let d = b[k] - a[k];
        r2 += d * d;
    }
    sqrt(r2)
}

/// Newtonian gravity: `a_i = Σ_j G m_j (r_j − r_i) / |r_j − r_i|³`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewtonianGravity {
    /// The gravitational constant, in the caller's units. `helicity-units` carries the measured value; this
    /// crate stays unit-agnostic on purpose, so that a caller can run in AU and days or in metres and seconds.
    pub g: f64,
}

impl Law for NewtonianGravity {
    const ID: &'static str = "gravity.newton";
    const MOVES: Books = Books::MOMENTUM;

    #[allow(clippy::needless_range_loop)]
    fn accumulate(&self, bodies: &[Body], out: &mut [[f64; 3]]) {
        let n = bodies.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let mut d = [0.0; 3];
                let mut r2 = 0.0;
                for k in 0..3 {
                    d[k] = bodies[j].position[k] - bodies[i].position[k];
                    r2 += d[k] * d[k];
                }
                let s = self.g / (r2 * sqrt(r2));
                for k in 0..3 {
                    out[i][k] += s * bodies[j].mass * d[k];
                    out[j][k] -= s * bodies[i].mass * d[k];
                }
            }
        }
    }

    #[allow(clippy::needless_range_loop)]
    fn energy(&self, bodies: &[Body]) -> f64 {
        let mut sum = 0.0;
        for b in bodies {
            sum += b.kinetic();
        }
        let n = bodies.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let r = separation(&bodies[i].position, &bodies[j].position);
                sum -= self.g * bodies[i].mass * bodies[j].mass / r;
            }
        }
        sum
    }
}

/// What one step reports: the energy the system actually has, and how far it has drifted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepReport {
    /// Total energy after the step, in the law's units.
    pub energy: f64,
    /// The drift since the first step, as the ledger's scale-aware residual: `2(E − E₀) / (|E₀| + |E|)`, so a
    /// system whose energy crosses zero (a parabolic orbit, E₀ = 0) reads a finite residual, not NaN.
    pub drift: f64,
}

/// A vector conservation check between the state at construction and the current state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VectorAudit {
    /// The initial vector quantity.
    pub initial: [f64; 3],
    /// The current vector quantity.
    pub current: [f64; 3],
    /// Vector residual divided by the mean magnitude scale; zero when both vectors are zero.
    pub relative: f64,
}

impl VectorAudit {
    /// Whether the vector closes to a caller-selected relative tolerance.
    pub fn passes(&self, gate: f64) -> bool {
        self.relative <= gate
    }
}

/// Bodies, a book, and a count of steps.
#[derive(Clone, Copy, Debug)]
pub struct System<const N: usize> {
    bodies: [Body; N],
    energy_at_start: f64,
    momentum_at_start: [f64; 3],
    angular_momentum_at_start: [f64; 3],
    steps: u64,
    ledger: Ledger,
}

fn total_momentum<const N: usize>(bodies: &[Body; N]) -> [f64; 3] {
    let mut total = [0.0; 3];
    for body in bodies {
        for (axis, component) in total.iter_mut().enumerate() {
            *component += body.mass * body.velocity[axis];
        }
    }
    total
}

fn total_angular_momentum<const N: usize>(bodies: &[Body; N]) -> [f64; 3] {
    let mut total = [0.0; 3];
    for body in bodies {
        let [x, y, z] = body.position;
        let [vx, vy, vz] = body.velocity;
        total[0] += body.mass * (y * vz - z * vy);
        total[1] += body.mass * (z * vx - x * vz);
        total[2] += body.mass * (x * vy - y * vx);
    }
    total
}

fn vector_audit(initial: [f64; 3], current: [f64; 3]) -> VectorAudit {
    let dx = current[0] - initial[0];
    let dy = current[1] - initial[1];
    let dz = current[2] - initial[2];
    let residual = sqrt(dx * dx + dy * dy + dz * dz);
    let initial_norm =
        sqrt(initial[0] * initial[0] + initial[1] * initial[1] + initial[2] * initial[2]);
    let current_norm =
        sqrt(current[0] * current[0] + current[1] * current[1] + current[2] * current[2]);
    let scale = initial_norm + current_norm;
    VectorAudit {
        initial,
        current,
        relative: if scale > 0.0 {
            2.0 * residual / scale
        } else {
            0.0
        },
    }
}

impl<const N: usize> System<N> {
    /// A system, with the energy book opened at what the law says the energy is.
    ///
    /// Refuses a law that does not declare the momentum book: such a law cannot accelerate a body, so accepting
    /// it would mean the propagator was doing physics the law had not been granted.
    pub fn new<L: Law>(law: &L, bodies: [Body; N]) -> Result<System<N>, Refusal> {
        if !L::MOVES.contains(Books::MOMENTUM) {
            return Err(Refusal::NotInMask(Books::MOMENTUM));
        }
        let e0 = law.energy(&bodies);
        let momentum_at_start = total_momentum(&bodies);
        let angular_momentum_at_start = total_angular_momentum(&bodies);
        let mut ledger = Ledger::EMPTY;
        ledger.move_energy(e0, Books::ENERGY)?;
        Ok(System {
            bodies,
            energy_at_start: e0,
            momentum_at_start,
            angular_momentum_at_start,
            steps: 0,
            ledger,
        })
    }

    /// The bodies, as they stand.
    pub fn bodies(&self) -> &[Body; N] {
        &self.bodies
    }

    /// Steps taken so far. Part of the state, so a replay can be compared step for step.
    pub const fn steps(&self) -> u64 {
        self.steps
    }

    /// Total linear momentum.
    #[allow(clippy::needless_range_loop)]
    pub fn momentum(&self) -> [f64; 3] {
        let mut p = [0.0; 3];
        for b in &self.bodies {
            for k in 0..3 {
                p[k] += b.mass * b.velocity[k];
            }
        }
        p
    }

    /// Total angular momentum about the coordinate origin.
    pub fn angular_momentum(&self) -> [f64; 3] {
        total_angular_momentum(&self.bodies)
    }

    /// Compare current linear momentum with the value at construction.
    pub fn momentum_audit(&self) -> VectorAudit {
        vector_audit(self.momentum_at_start, self.momentum())
    }

    /// Compare current angular momentum with the value at construction.
    pub fn angular_momentum_audit(&self) -> VectorAudit {
        vector_audit(self.angular_momentum_at_start, self.angular_momentum())
    }

    /// The books' verdict against the energy the law measures now.
    pub fn audit<L: Law>(&self, law: &L) -> Audit {
        self.ledger.audit(law.energy(&self.bodies))
    }

    /// One symplectic leapfrog step: half a kick, a drift, half a kick.
    #[allow(clippy::needless_range_loop)]
    pub fn step<L: Law>(&mut self, law: &L, dt: f64) -> StepReport {
        let mut a = [[0.0; 3]; N];
        law.accumulate(&self.bodies, &mut a);
        for i in 0..N {
            for k in 0..3 {
                self.bodies[i].velocity[k] += 0.5 * dt * a[i][k];
            }
        }
        for i in 0..N {
            for k in 0..3 {
                self.bodies[i].position[k] += dt * self.bodies[i].velocity[k];
            }
        }
        let mut half = [[0.0; 3]; N];
        law.accumulate(&self.bodies, &mut half);
        for i in 0..N {
            for k in 0..3 {
                self.bodies[i].velocity[k] += 0.5 * dt * half[i][k];
            }
        }
        self.steps += 1;
        let energy = law.energy(&self.bodies);
        let scale = fabs(self.energy_at_start) + fabs(energy);
        let drift = if scale > 0.0 {
            2.0 * (energy - self.energy_at_start) / scale
        } else {
            0.0
        };
        StepReport { energy, drift }
    }

    /// A bit-exact fingerprint of the state, so a replay is compared without a tolerance.
    ///
    /// Two execution histories that arrive at the same body state at different step counts are different
    /// trajectories; the step count is mixed in so the fingerprint is the identity of the run as reached,
    /// not of the bodies alone. What it still does not identify — and cannot, from this crate — is the law
    /// instance, its parameters, or the data revision: a replay bundle has to carry those itself.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in &self.bodies {
            for k in 0..3 {
                h = mix(h, b.position[k].to_bits());
                h = mix(h, b.velocity[k].to_bits());
            }
            h = mix(h, b.mass.to_bits());
        }
        h = mix(h, self.steps);
        h
    }
}

/// One round of FNV-1a over a 64-bit word. Deterministic by construction: no hashing of addresses, no floats.
fn mix(hash: u64, word: u64) -> u64 {
    let h = hash ^ word;
    let h = h.wrapping_mul(0x0000_0100_0000_01b3);
    h ^ (h >> 32)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    const G_SI: f64 = 6.674_30e-11;
    const SUN: f64 = 1.988_92e30;
    const EARTH: f64 = 5.972_2e24;
    const AU: f64 = 1.495_978_707e11;

    /// A circular Sun–Earth two-body system, in SI, with zero total momentum.
    fn sun_earth() -> (System<2>, NewtonianGravity, f64) {
        let law = NewtonianGravity { g: G_SI };
        let total = SUN + EARTH;
        let r = AU;
        let v = sqrt(G_SI * total / r);
        let mu = EARTH / total;
        let x_sun = -mu * r;
        let x_earth = (1.0 - mu) * r;
        let v_sun = -mu * v;
        let v_earth = (1.0 - mu) * v;
        let sun = Body::at(SUN, [x_sun, 0.0, 0.0], [0.0, v_sun, 0.0]);
        let earth = Body::at(EARTH, [x_earth, 0.0, 0.0], [0.0, v_earth, 0.0]);
        let system = System::new(&law, [sun, earth]).expect("gravity may move momentum");
        let period = core::f64::consts::TAU * r / v;
        (system, law, period)
    }

    /// The largest relative energy drift seen over a run.
    fn worst_drift(steps_per_orbit: usize, orbits: usize) -> f64 {
        let (mut system, law, period) = sun_earth();
        let dt = period / steps_per_orbit as f64;
        let mut worst = 0.0;
        for _ in 0..steps_per_orbit * orbits {
            let report = system.step(&law, dt);
            if fabs(report.drift) > worst {
                worst = fabs(report.drift);
            }
        }
        worst
    }

    #[test]
    fn the_book_opens_at_the_initial_energy() {
        let (system, law, _period) = sun_earth();
        let audit = system.audit(&law);
        assert!(audit.passes(1e-15));
    }

    #[test]
    fn a_law_that_cannot_move_momentum_is_refused() {
        struct Inert;

        impl Law for Inert {
            const ID: &'static str = "inert";
            const MOVES: Books = Books::ENERGY;

            fn accumulate(&self, _bodies: &[Body], _out: &mut [[f64; 3]]) {}

            fn energy(&self, _bodies: &[Body]) -> f64 {
                0.0
            }
        }

        let body = Body::at(1.0, [0.0; 3], [0.0; 3]);
        let made = System::new(&Inert, [body]);
        let refused = made.unwrap_err();
        assert_eq!(refused, Refusal::NotInMask(Books::MOMENTUM));
    }

    #[test]
    fn the_drift_is_bounded_over_ten_thousand_orbits() {
        // Bounded, not zero: a symplectic scheme trades a small oscillation for the absence of a secular trend,
        // and 128 steps per orbit puts that oscillation at the 10⁻³ level (a quarter of (2π/128)²).
        let worst = worst_drift(128, 10_000);
        assert!(worst < 1e-2);
    }

    #[test]
    fn halving_the_step_reduces_the_drift_faster_than_first_order() {
        // A leapfrog's energy error is O(dt²). For this exactly circular configuration the leading term partly
        // cancels, so the observed ratios run above the textbook four; what the test asserts is the inequality
        // that matters — better than first order at both step sizes — rather than the asymptote, and it asserts
        // it twice so that one lucky ratio cannot pass it.
        let coarse = worst_drift(64, 1);
        let middle = worst_drift(128, 1);
        let fine = worst_drift(256, 1);
        assert!(coarse / middle > 3.5);
        assert!(middle / fine > 3.5);
    }

    #[test]
    fn a_replay_is_bit_identical() {
        let (mut first, law, period) = sun_earth();
        let (mut second, _, _) = sun_earth();
        let dt = period / 256.0;
        for _ in 0..1_000 {
            first.step(&law, dt);
            second.step(&law, dt);
        }
        assert_eq!(first.fingerprint(), second.fingerprint());
        assert_eq!(first.steps(), 1_000);
    }

    #[test]
    fn momentum_does_not_leak() {
        let (mut system, law, period) = sun_earth();
        let dt = period / 256.0;
        for _ in 0..1_000 {
            system.step(&law, dt);
        }
        let p = system.momentum();
        let spilled = fabs(p[0]) + fabs(p[1]) + fabs(p[2]);
        let scale = (SUN + EARTH) * 2.978_3e4;
        assert!(spilled / scale < 1e-13);
    }

    #[test]
    fn energy_and_both_momentum_vectors_close_over_one_full_period() {
        let (reference, law, period) = sun_earth();
        let mut bodies = *reference.bodies();
        let boost = [300.0, -500.0, 100.0];
        for body in &mut bodies {
            for (axis, velocity) in body.velocity.iter_mut().enumerate() {
                *velocity += boost[axis];
            }
        }
        let mut system = System::new(&law, bodies).expect("gravity may move momentum");
        let mut replay =
            System::new(&law, bodies).expect("identical replay starts from identical state");
        assert_ne!(system.momentum_audit().initial, [0.0; 3]);
        let steps_per_period = 1_024;
        let dt = period / steps_per_period as f64;
        let mut worst_energy = 0.0;
        let mut worst_momentum = 0.0;
        let mut worst_angular_momentum = 0.0;
        for _ in 0..steps_per_period {
            let report = system.step(&law, dt);
            replay.step(&law, dt);
            let momentum_residual = system.momentum_audit().relative;
            let angular_residual = system.angular_momentum_audit().relative;
            if fabs(report.drift) > worst_energy {
                worst_energy = fabs(report.drift);
            }
            if momentum_residual > worst_momentum {
                worst_momentum = momentum_residual;
            }
            if angular_residual > worst_angular_momentum {
                worst_angular_momentum = angular_residual;
            }
        }

        assert_eq!(system.steps(), steps_per_period as u64);
        assert_eq!(system.fingerprint(), replay.fingerprint());
        assert!(worst_energy < 1e-5);
        assert!(worst_momentum < 1e-12);
        assert!(worst_angular_momentum < 1e-10);
    }

    #[test]
    fn asymmetric_three_body_momentum_is_conserved_with_a_nonzero_initial_value() {
        // The two-body gate above starts at exactly zero total momentum. This one has an asymmetric geometry,
        // three unequal masses, and a common boost, so conservation is checked around a non-zero vector rather
        // than by asking whether a carefully-balanced pair stayed balanced.
        let law = NewtonianGravity { g: 1.0 };
        let boost = [0.7, -0.4, 0.2];
        let bodies = [
            Body::at(1.0, [-1.0, 0.0, 0.0], [0.0, 0.3, 0.0]),
            Body::at(2.0, [1.0, 0.0, 0.0], [0.0, -0.15, 0.0]),
            Body::at(0.5, [0.0, 1.5, 0.0], [-0.1, 0.0, 0.2]),
        ];
        let bodies = bodies.map(|mut body| {
            for (axis, velocity) in body.velocity.iter_mut().enumerate() {
                *velocity += boost[axis];
            }
            body
        });
        let mut system = System::new(&law, bodies).expect("gravity may move momentum");
        let initial = system.momentum();
        let scale = bodies
            .iter()
            .map(|body| {
                let v = body.velocity;
                body.mass * sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
            })
            .sum::<f64>();

        for _ in 0..10_000 {
            system.step(&law, 0.001);
        }

        let final_momentum = system.momentum();
        let residual = (0..3)
            .map(|axis| fabs(final_momentum[axis] - initial[axis]))
            .sum::<f64>();
        assert!(residual / scale < 1e-12, "momentum residual = {residual:e}");
    }
}
