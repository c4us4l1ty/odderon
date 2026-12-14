//! Two-electron atoms, solved self-consistently — B3's first rung.
//!
//! One spatial orbital, doubly occupied: for that case the Fock operator's exchange term cancels exactly half the
//! direct term, so the self-consistent potential is just the full Hartree potential of the orbital,
//!
//! ```text
//! [-½ d²/dr² + V_H(r) - Z/r] P = ε P,   V_H(r) = ∫ P(s)² / max(r, s) ds
//! ```
//!
//! and the total energy is `E = 2ε − J` with `J = (11|11)`. Everything here is that one equation iterated to
//! convergence: Coulomb potential, self-consistent screening, nothing else.
//!
//! ## What is hard about it, said plainly
//!
//! The outward integration is a mixture of two solutions, `A e^{−κr} + B e^{+κr}` with `κ = √(−2ε)`. The bound
//! state is the one with `B = 0`, and bisection in the energy drives `B` through zero. By `r = 10` bohr the
//! amplification of `B` is `e^{2κr}` — 10¹¹ for helium arithmetic and 10²⁰ for Li⁺ — which is what makes this such
//! a sharp eigenvalue condition, and also what turns every rounding error into tail pollution.
//!
//! That sign has to be read *somewhere*, and where it is read is the whole game. An earlier version of this file
//! stopped the integration at `2κr = 12` and bisected on `P = 0` there. That is not a boundary condition of the
//! problem — it is an infinite wall at an arbitrary radius — and it displaced hydrogen's exact −0.5 Ha by
//! 2.6×10⁻³, an order of magnitude more than the error it was supposed to be trading against. The sign is read at
//! the outer edge of the grid now, where the condition is the physical one, and `the_hydrogen_atom_is_exact` holds
//! the solver to the analytic answer so that a wall cannot come back unannounced.
//!
//! ## What it costs, and what it misses
//!
//! The grid is 4000 points at `h = 0.0025` bohr with four Runge–Kutta sub-steps inside every cell, and the
//! eigenvalue converges to about 10⁻⁵ relative: helium lands 8×10⁻⁶ from the analytic Hartree–Fock limit and Li⁺
//! 1.5×10⁻⁵. What is left is the amplified rounding of the integration itself, and it has no preferred sign — a
//! boundary-value solve carries no variational floor, so the number may sit on either side of the exact one.
//!
//! What the method cannot reach at all is correlation: one determinant gives −2.8617 Ha for helium against an
//! exact −2.9037, and that 1.14 eV is the whole of B3's remaining problem. The closure report *measures* that gap
//! rather than naming it and moving on.

use helicity_dmath::{exp, fabs, sqrt};
use helicity_units::constants::ELEMENTARY_CHARGE;

use crate::hydrogen::hartree_joule;

/// Grid intervals across [`R_MAX`].
pub const POINTS: usize = 4000;

/// Outer edge of the grid, bohr radii. The 1s amplitude at 10 a₀ is below 10⁻⁶ for both ions here, and the
/// charge beyond it contributes below 10⁻¹² to the norm.
pub const R_MAX: f64 = 10.0;

/// Grid step, bohr radii.
pub const H: f64 = R_MAX / POINTS as f64;

/// Bisections per eigenvalue solve: the bracket is two Hartree wide, so 45 steps resolve it to 6×10⁻¹⁴.
const BISECTIONS: usize = 45;

/// Self-consistent iterations.
const ITERATIONS: usize = 40;

/// Linear mixing of successive densities. Below ~0.5 the iteration crawls; above ~0.8 it oscillates.
const MIX: f64 = 0.6;

/// Runge–Kutta sub-steps per grid cell. Four of them put the integration's own error below the grid's, which takes
/// helium's eigenvalue from 3×10⁻⁴ (one step per cell) to 2×10⁻⁵.
const SUBSTEPS: usize = 4;

/// A converged two-electron solution.
#[derive(Clone, Copy, Debug)]
pub struct Solution {
    /// Orbital energy, Hartree.
    pub epsilon: f64,
    /// Total electronic energy, Hartree.
    pub energy: f64,
    /// The two-electron repulsion `J = (11|11)`, Hartree.
    pub repulsion: f64,
}

impl Solution {
    /// Koopmans' ionisation energy in eV: `−ε`, converted with the Hartree energy derived in B0 from
    /// `α²m_ec²` — not a looked-up constant.
    pub fn ionisation_ev(&self) -> f64 {
        -self.epsilon * hartree_joule() / ELEMENTARY_CHARGE
    }

    /// The correlation energy, Hartree: the exact non-relativistic total minus this one-determinant value.
    pub fn correlation(&self, exact_hartree: f64) -> f64 {
        exact_hartree - self.energy
    }
}

/// Trapezoid norm of the orbital.
fn norm(p: &[f64; POINTS + 1]) -> f64 {
    let mut acc = 0.0;
    for pair in p.windows(2) {
        acc += 0.5 * (pair[0] * pair[0] + pair[1] * pair[1]) * H;
    }
    acc
}

/// `V_H(r) = ∫ P(s)²/max(r, s) ds`, by one sweep inward and one outward.
#[allow(clippy::needless_range_loop)] // the sweep needs two neighbouring grid points by index
fn hartree(p: &[f64; POINTS + 1]) -> [f64; POINTS + 1] {
    let mut inner = [0.0; POINTS + 1];
    let mut acc = 0.0;
    for (i, pair) in p.windows(2).enumerate() {
        acc += 0.5 * (pair[0] * pair[0] + pair[1] * pair[1]) * H;
        inner[i + 1] = acc;
    }

    let mut outer = [0.0; POINTS + 1];
    let mut acc = 0.0;
    for i in (1..POINTS).rev() {
        let r0 = i as f64 * H;
        let r1 = (i + 1) as f64 * H;
        acc += 0.5 * (p[i + 1] * p[i + 1] / r1 + p[i] * p[i] / r0) * H;
        outer[i] = acc;
    }
    // The innermost cell: ∫₀^h ρ/s ds ≈ ρ(h)/h · h, and ρ/s is smooth in the sense that P ≈ r near zero.
    outer[0] = acc + 0.5 * (p[1] * p[1] / H) * H;

    let mut v = [0.0; POINTS + 1];
    v[0] = outer[0];
    for i in 1..=POINTS {
        v[i] = inner[i] / (i as f64 * H) + outer[i];
    }
    v
}

/// Integrate `P'' = 2(V_H − Z/r − ε)P` outward from the origin and return the whole grid.
///
/// The start is a three-term series, `P = r + a₂r² + a₃r³` with `a₂ = −Z` and `a₃ = (Z² + V_H(0) − ε)/3`, taken at
/// `r = 4h` so that no stage of the Runge–Kutta step evaluates the potential at the origin, where `Z/r` is
/// singular. Starting at `r = h` with `a₂ = −Z` alone leaves an `O(h²)` error in the initial value, and that was
/// worth 10⁻⁴ Hartree before the third term was added.
///
/// The step is `h / SUBSTEPS` and the potential is interpolated linearly between the two grid points that bound the
/// step, because the potential is tabulated on the grid, not where the integrator wants it.
fn shoot(eps: f64, v: &[f64; POINTS + 1], z: f64) -> [f64; POINTS + 1] {
    const START: usize = 4;
    const STEP: f64 = H / SUBSTEPS as f64;
    let mut p = [0.0; POINTS + 1];
    let x0 = START as f64 * H;
    let a2 = -z;
    let a3 = (z * z + v[0] - eps) / 3.0;
    let mut u = x0 + a2 * x0 * x0 + a3 * x0 * x0 * x0;
    let mut du = 1.0 + 2.0 * a2 * x0 + 3.0 * a3 * x0 * x0;
    for (i, slot) in p.iter_mut().take(START + 1).enumerate() {
        let r = i as f64 * H;
        *slot = r + a2 * r * r + a3 * r * r * r;
    }
    let d = |xx: f64, vv: f64, uu: f64| 2.0 * (-z / xx + vv - eps) * uu;
    for i in (START + 1)..=POINTS {
        let x_end = i as f64 * H;
        let base = (i as f64 - 1.0) * H;
        let v_at = |xx: f64| v[i - 1] + ((xx - base) / H) * (v[i] - v[i - 1]);
        for k in 0..SUBSTEPS {
            let x = x_end - (SUBSTEPS - 1 - k) as f64 * STEP;
            let xm = x - 0.5 * STEP;
            let k1u = du;
            let k1d = d(x, v_at(x), u);
            let k2u = du + 0.5 * STEP * k1d;
            let k2d = d(xm, v_at(xm), u + 0.5 * STEP * k1u);
            let k3u = du + 0.5 * STEP * k2d;
            let k3d = d(xm, v_at(xm), u + 0.5 * STEP * k2u);
            let k4u = du + STEP * k3d;
            let k4d = d(x - STEP, v_at(x - STEP), u + STEP * k3u);
            u += STEP * (k1u + 2.0 * k2u + 2.0 * k3u + k4u) / 6.0;
            du += STEP * (k1d + 2.0 * k2d + 2.0 * k3d + k4d) / 6.0;
        }
        if fabs(u) > 1e60 {
            u *= 1e-60;
            du *= 1e-60;
        }
        p[i] = u;
    }
    p
}

/// The eigenvalue: bisect on the sign of `P` at the outer edge of the grid.
///
/// Out there the decaying branch has died and the sign of `P` is the sign of `B`, the coefficient the bound state
/// sets to zero. Reading it at the grid's edge keeps that condition exact; a node forced at an interior radius
/// would be a wall, which is a different problem with a different answer.
fn eigenvalue(v: &[f64; POINTS + 1], z: f64, lo: f64, hi: f64) -> f64 {
    let mut a = lo;
    let mut b = hi;
    for _ in 0..BISECTIONS {
        let m = 0.5 * (a + b);
        if shoot(m, v, z)[POINTS] > 0.0 {
            a = m;
        } else {
            b = m;
        }
    }
    0.5 * (a + b)
}

/// Solve a two-electron ion of nuclear charge `z`, bisecting each eigenvalue inside `[lo, hi]`.
///
/// The bracket must hold exactly one bound state: helium's 1s at −0.918 with 2s near −0.2 wants something like
/// `(−3, −0.55)`, and lithium's at −2.79 wants `(−7, −1.5)`.
pub fn solve(z: f64, lo: f64, hi: f64) -> Solution {
    let mut p = [0.0; POINTS + 1];
    let c = 2.0 * z * sqrt(z);
    for (i, slot) in p.iter_mut().enumerate() {
        let r = i as f64 * H;
        *slot = c * r * exp(-z * r);
    }
    let n = norm(&p);
    for slot in p.iter_mut() {
        *slot /= sqrt(n);
    }

    let mut v = hartree(&p);
    let mut eps = eigenvalue(&v, z, lo, hi);
    for _ in 0..ITERATIONS {
        let mut next = shoot(eps, &v, z);
        let n = norm(&next);
        for slot in next.iter_mut() {
            *slot /= sqrt(n);
        }
        for (slot, new) in p.iter_mut().zip(next.iter()) {
            *slot = MIX * new + (1.0 - MIX) * *slot;
        }
        let n = norm(&p);
        for slot in p.iter_mut() {
            *slot /= sqrt(n);
        }
        v = hartree(&p);
        eps = eigenvalue(&v, z, lo, hi);
    }

    let mut p = shoot(eps, &v, z);
    let n = norm(&p);
    for slot in p.iter_mut() {
        *slot /= sqrt(n);
    }
    let v = hartree(&p);

    let mut repulsion = 0.0;
    for (i, pair) in p.windows(2).enumerate() {
        let a = pair[0] * pair[0] * v[i];
        let b = pair[1] * pair[1] * v[i + 1];
        repulsion += 0.5 * (a + b) * H;
    }

    Solution {
        epsilon: eps,
        energy: 2.0 * eps - repulsion,
        repulsion,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    const HE_HF: f64 = -2.861_679_996;
    const HE_EXACT: f64 = -2.903_724_377;
    const LI_PLUS_HF: f64 = -7.236_415;

    fn helium() -> Solution {
        solve(2.0, -3.0, -0.55)
    }

    #[test]
    fn helium_reaches_the_hartree_fock_limit() {
        let s = helium();
        let rel = fabs(s.energy - HE_HF) / fabs(HE_HF);
        // 8e-6 measured; the gate is an order of magnitude above it, and it was 2.5e-4 while the solver read its
        // boundary condition off an infinite wall at 2κr = 12 instead of off the edge of the grid.
        assert!(rel < 1e-4, "E {} rel {:e}", s.energy, rel);
    }

    #[test]
    fn lithium_plus_reaches_its_limit_with_the_same_code() {
        // Same solve, Z = 3: if the Z scaling were wrong, helium would still pass and this would not.
        let s = solve(3.0, -7.0, -1.5);
        let rel = fabs(s.energy - LI_PLUS_HF) / fabs(LI_PLUS_HF);
        assert!(rel < 1e-4, "E {} rel {:e}", s.energy, rel);
    }

    #[test]
    fn the_energy_formula_closes() {
        // E = 2ε − J, checked as arithmetic on the returned numbers rather than assumed by construction.
        let s = helium();
        assert!(fabs(s.energy - (2.0 * s.epsilon - s.repulsion)) < 1e-12);
    }

    #[test]
    fn koopmans_ionisation_sits_above_the_measured_one() {
        // −ε = 24.98 eV against 24.587 measured: Koopmans' theorem overestimates here, and the 0.39 eV is the
        // correlation the determinant cannot carry. Both bounds are asserted, so a silent sign or unit error in
        // the eV conversion cannot pass as physics.
        let ie = helium().ionisation_ev();
        assert!(ie > 24.587 && ie < 25.5, "IE {}", ie);
    }

    #[test]
    fn the_correlation_energy_is_the_published_one() {
        let corr = helium().correlation(HE_EXACT);
        // Published: −0.0420440 Ha. Ours is 0.06 per cent small because the HF energy is 8e-6 relative high; the
        // whole of the rest of the gap is correlation, which is the point.
        let rel = fabs(corr - (-0.042_044)) / 0.042_044;
        assert!(rel < 1e-3, "corr {} rel {:e}", corr, rel);
    }

    #[test]
    fn the_hydrogen_atom_is_exact() {
        // V_H switched off leaves the hydrogenic equation, whose 1s energy is −Z²/2 with nothing approximate about
        // it. Any boundary condition other than the physical one fails here: the wall at 2κr = 12 gave −1.99741.
        let zeros = [0.0; POINTS + 1];
        let eps = eigenvalue(&zeros, 2.0, -4.0, -0.1);
        let rel = fabs(eps + 2.0) / 2.0;
        assert!(rel < 1e-4, "eps {} rel {:e}", eps, rel);
    }

    #[test]
    fn the_hartree_potential_reproduces_a_known_mean_inverse_radius() {
        // For a hydrogenic 1s with charge Z, <1/r> = Z exactly, and V_H(0) is exactly that average. This is the
        // quadrature held to a number it did not choose.
        for z in [1.0, 2.0, 3.0] {
            let mut p = [0.0; POINTS + 1];
            let c = 2.0 * z * sqrt(z);
            for (i, slot) in p.iter_mut().enumerate() {
                let r = i as f64 * H;
                *slot = c * r * exp(-z * r);
            }
            let v = hartree(&p);
            let rel = fabs(v[0] - z) / z;
            assert!(rel < 1e-4, "z {} V(0) {} rel {:e}", z, v[0], rel);
        }
    }

    #[test]
    fn the_hartree_potential_tends_to_one_over_r() {
        // Neutral is a lie here (this is an ion), but the *shape* is not: beyond the density, V_H ~ 1/r because
        // the whole orbital has been swept past. Checked at two radii so a constant error cannot pass.
        let mut p = [0.0; POINTS + 1];
        for (i, slot) in p.iter_mut().enumerate() {
            let r = i as f64 * H;
            *slot = 2.0 * 2.0 * sqrt(2.0) * r * exp(-2.0 * r);
        }
        let v = hartree(&p);
        for at in [5.0, 7.0] {
            let i = (at / H) as usize;
            let want = 1.0 / (i as f64 * H);
            let rel = fabs(v[i] - want) / want;
            assert!(
                rel < 1e-4,
                "r {} v {} want {} rel {:e}",
                at,
                v[i],
                want,
                rel
            );
        }
    }
}
