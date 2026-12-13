//! Two-qubit states as real density matrices, and the Born rule on them.
//!
//! Everything in this file is real. A singlet measured in the x–z plane never needs a complex amplitude, and a
//! real 4×4 matrix is something a reader can check by hand — which is the point of writing the density operator
//! out instead of quoting `E(a, b) = −a·b` and measuring *that*.
//!
//! The test suite holds the two against each other: the matrix, traced against projectors, must reproduce the
//! closed-form correlation of the singlet to machine precision. If the algebra in here were wrong, the Bell rows
//! in `helicity-closure` would still print a number, and that number would be the closed form it was supposed to
//! be checking.

use helicity_dmath::{cos, sin, sqrt};

/// A two-qubit density matrix in the basis `|00⟩, |01⟩, |10⟩, |11⟩`.
#[derive(Clone, Copy, Debug)]
pub struct Density {
    m: [[f64; 4]; 4],
}

impl Density {
    /// `|ψ⟩⟨ψ|` from four real amplitudes.
    pub fn pure(amp: [f64; 4]) -> Density {
        let mut m = [[0.0; 4]; 4];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = amp[i] * amp[j];
            }
        }
        Density { m }
    }

    /// The singlet `(|01⟩ − |10⟩)/√2`.
    pub fn singlet() -> Density {
        let r = 1.0 / sqrt(2.0);
        Density::pure([0.0, r, -r, 0.0])
    }

    /// `v·ρ + (1 − v)·I/4`: the state after it loses coherence, with `v` the fraction that survives.
    ///
    /// A real experiment does not have a `v` knob; it has a visibility it measures. The knob is how the model says
    /// what it thinks a visibility *is*.
    pub fn with_visibility(&self, v: f64) -> Density {
        let mut m = [[0.0; 4]; 4];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let mixed = if i == j { 0.25 } else { 0.0 };
                *cell = v * self.m[i][j] + (1.0 - v) * mixed;
            }
        }
        Density { m }
    }

    /// `Tr(ρ²)`: 1 for a pure state, 1/4 for the maximally mixed one.
    pub fn purity(&self) -> f64 {
        let mut acc = 0.0;
        for (i, row) in self.m.iter().enumerate() {
            for (j, cell) in row.iter().enumerate() {
                // ρ is real and symmetric, so Tr(ρ²) = Σ ρᵢⱼ ρⱼᵢ = Σ ρᵢⱼ².
                acc += cell * self.m[j][i];
            }
        }
        acc
    }

    /// `Tr(ρ Π)`, the Born rule, for spin `sa` along `a` and `sb` along `b`.
    #[allow(clippy::needless_range_loop)] // four Kronecker indices, not an iteration over a collection
    pub fn probability(&self, a: f64, sa: f64, b: f64, sb: f64) -> f64 {
        let pa = projector(a, sa);
        let pb = projector(b, sb);
        let mut acc = 0.0;
        for i in 0..2 {
            for j in 0..2 {
                for ka in 0..2 {
                    for kb in 0..2 {
                        acc += self.m[2 * i + ka][2 * j + kb] * pa[i][j] * pb[ka][kb];
                    }
                }
            }
        }
        acc
    }
}

/// `(I ± s·n·σ)/2` with `n = (sin θ, 0, cos θ)`: the projector for spin `s = ±1` along the x–z direction `θ`.
fn projector(theta: f64, s: f64) -> [[f64; 2]; 2] {
    let c = cos(theta);
    let sn = sin(theta);
    [
        [0.5 * (1.0 + s * c), 0.5 * s * sn],
        [0.5 * s * sn, 0.5 * (1.0 - s * c)],
    ]
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::f64::consts::PI;

    use helicity_dmath::fabs;

    use super::*;

    #[test]
    #[allow(clippy::needless_range_loop)] // 2x2 index algebra
    fn the_projectors_are_idempotent_and_complete() {
        // Π² = Π and Π₊ + Π₋ = I, checked on the matrices rather than assumed.
        let p = projector(0.3, 1.0);
        let q = projector(0.3, -1.0);
        for i in 0..2 {
            for j in 0..2 {
                let mut sum = 0.0;
                for k in 0..2 {
                    sum += p[i][k] * p[k][j];
                }
                assert!(fabs(sum - p[i][j]) < 1e-15);
                let identity = if i == j { 1.0 } else { 0.0 };
                assert!(fabs(p[i][j] + q[i][j] - identity) < 1e-15);
            }
        }
    }

    #[test]
    fn the_singlet_is_pure() {
        assert!(fabs(Density::singlet().purity() - 1.0) < 1e-14);
    }

    #[test]
    fn the_mixed_state_is_maximally_mixed() {
        // v = 0 must be I/4, whose purity is 1/4 and whose correlation is zero in every direction.
        let rho = Density::singlet().with_visibility(0.0);
        assert!(fabs(rho.purity() - 0.25) < 1e-15);
        for theta in [0.0, 0.4, 1.1, 2.7] {
            let e = rho.probability(0.0, 1.0, theta, 1.0) + rho.probability(0.0, -1.0, theta, -1.0)
                - rho.probability(0.0, 1.0, theta, -1.0)
                - rho.probability(0.0, -1.0, theta, 1.0);
            assert!(fabs(e) < 1e-15);
        }
    }

    #[test]
    fn the_born_rule_reproduces_the_correlation_of_the_singlet() {
        // The oracle: for the singlet, E(a, b) = −cos(a − b). The matrix must say the same thing, and this test is
        // the only place the closed form appears.
        let rho = Density::singlet();
        let mut worst = 0.0;
        let mut theta = 0.0;
        while theta < PI {
            let a = 0.3;
            let e = rho.probability(a, 1.0, theta, 1.0) + rho.probability(a, -1.0, theta, -1.0)
                - rho.probability(a, 1.0, theta, -1.0)
                - rho.probability(a, -1.0, theta, 1.0);
            let want = -cos(a - theta);
            if fabs(e - want) > worst {
                worst = fabs(e - want);
            }
            theta += 0.05;
        }
        assert!(worst < 1e-14, "worst {:e}", worst);
    }

    #[test]
    fn every_probability_is_probable() {
        let rho = Density::singlet();
        let mut total = 0.0;
        for sa in [1.0, -1.0] {
            for sb in [1.0, -1.0] {
                let p = rho.probability(0.2, sa, 1.9, sb);
                assert!(p >= -1e-16, "p {}", p);
                total += p;
            }
        }
        assert!(fabs(total - 1.0) < 1e-15);
    }
}
