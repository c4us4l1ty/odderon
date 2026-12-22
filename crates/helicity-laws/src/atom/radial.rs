//! Bound states of one electron in a central potential, by shooting on the logarithmic mesh.
//!
//! The Schrödinger and Dirac radial equations are both traceless first-order pairs `(P, Q)′ = A(E, r)·(P, Q)`, so
//! one integrator serves both. The implicit fifth-order Adams–Moulton step is solved exactly (the system is
//! linear), the solution is integrated outward from the nucleus and inward from the forbidden region, and the
//! eigenvalue is bracketed by node count and then refined by first-order perturbation theory on the mismatch at
//! the outermost classical turning point.

use super::grid::Grid;
use alloc::vec;
use alloc::vec::Vec;
use helicity_dmath::{exp, fabs, fmax, fmin, ln, sqrt};

/// Decay exponent beyond the turning point at which the inward integration starts.
const TAIL: f64 = 45.0;
/// Trial energies before the search is abandoned.
const ITERATIONS: usize = 200;
/// Binding energies below this (hartree) cannot be told apart from the continuum on a finite mesh.
const SHALLOWEST: f64 = 1e-5;

/// The radial wave equation to solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Equation {
    /// Non-relativistic, angular momentum `l`.
    Schrodinger {
        /// Orbital angular momentum.
        l: u32,
    },
    /// Dirac, relativistic quantum number `κ` and light speed `c` in atomic units.
    Dirac {
        /// `−(l+1)` for `j = l+½`, `l` for `j = l−½`.
        kappa: i32,
        /// Speed of light, `1/α` for the physical value.
        c: f64,
    },
}

impl Equation {
    /// Orbital angular momentum of the large component.
    pub fn l(&self) -> u32 {
        match *self {
            Equation::Schrodinger { l } => l,
            Equation::Dirac { kappa, .. } => {
                if kappa < 0 {
                    (-kappa - 1) as u32
                } else {
                    kappa as u32
                }
            }
        }
    }

    /// The matrix `A` as `[a, b, c, d]` in `P′ = aP + bQ`, `Q′ = cP + dQ`.
    #[inline]
    fn matrix(&self, r: f64, v: f64, e: f64) -> [f64; 4] {
        match *self {
            Equation::Schrodinger { l } => {
                let centrifugal = (l * (l + 1)) as f64 / (2.0 * r * r);
                [1.0 / r, 2.0, centrifugal + v - e, -1.0 / r]
            }
            Equation::Dirac { kappa, c } => {
                let k = kappa as f64 / r;
                let w = (e - v) / c;
                [-k, 2.0 * c + w, -w, k]
            }
        }
    }
}

/// A normalised bound state. For Dirac, `∫(P² + Q²) dr = 1`; for Schrödinger, `∫P² dr = 1` and `Q` is zero.
#[derive(Clone, Debug)]
pub struct Orbital {
    /// Eigenvalue, hartree (rest energy excluded).
    pub energy: f64,
    /// Large component `P = r·g`.
    pub p: Vec<f64>,
    /// Small component `Q = r·f`.
    pub q: Vec<f64>,
    /// `dP/dr`.
    pub dp: Vec<f64>,
    /// `dQ/dr`.
    pub dq: Vec<f64>,
}

/// Why no orbital was returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadialError {
    /// The potential holds no bound state with the requested nodes.
    Unbound,
    /// The eigenvalue search did not settle.
    NotConverged,
}

/// The bound state with `nodes` radial nodes in the potential `v` (hartree, including the nucleus of charge `z`).
pub fn solve(
    grid: &Grid,
    v: &[f64],
    z: f64,
    equation: Equation,
    nodes: usize,
    guess: Option<f64>,
) -> Result<Orbital, RadialError> {
    let n = grid.len();
    // Nothing lies below the hydrogenic ground state of the bare nucleus.
    let mut lo = match equation {
        Equation::Schrodinger { .. } => -0.6 * z * z - 1.0,
        Equation::Dirac { c, .. } => {
            let za = fmin(z / c, 0.999);
            1.1 * c * c * (sqrt(1.0 - za * za) - 1.0) - 1.0
        }
    };
    let mut hi = 0.0;
    let mut energy = match guess {
        Some(g) if g > lo && g < hi => g,
        _ => 0.5 * lo,
    };
    let l = equation.l();
    let centrifugal = (l * (l + 1)) as f64;
    let mut y = vec![[0.0f64; 2]; n];
    for _ in 0..ITERATIONS {
        let barrier = |i: usize| v[i] + centrifugal / (2.0 * grid.r[i] * grid.r[i]) - energy;
        let turn = (0..n).rev().find(|&i| barrier(i) < 0.0);
        let Some(turn) = turn else {
            lo = energy;
            energy = bisect(lo, hi);
            continue;
        };
        let m = turn.clamp(8, n - 8);
        let mut end = m;
        let mut decay = 0.0;
        while end < n - 4 && decay < TAIL {
            let k = 2.0 * barrier(end);
            if k > 0.0 {
                decay += sqrt(k) * grid.r[end] * grid.h;
            }
            end += 1;
        }

        outward(grid, v, z, equation, energy, m, &mut y);
        let matched = y[m];
        let mut count = sign_changes(&y[..=m]);
        inward(grid, v, equation, energy, m, end, &mut y);
        let inner = y[m];
        count += sign_changes(&y[m..=end]);
        if count != nodes {
            if count > nodes {
                hi = energy;
            } else {
                lo = energy;
            }
            if hi > -1e-7 && lo > -1e-6 {
                return Err(RadialError::Unbound);
            }
            energy = bisect(lo, hi);
            continue;
        }

        // Scale the inward branch so that P is continuous; the jump left in Q measures the energy error.
        if inner[0] == 0.0 {
            return Err(RadialError::NotConverged);
        }
        let scale = matched[0] / inner[0];
        for value in y[m + 1..=end].iter_mut() {
            value[0] *= scale;
            value[1] *= scale;
        }
        let q_in = inner[1] * scale;
        let mut density = vec![0.0; n];
        let small = matches!(equation, Equation::Dirac { .. });
        // The inward pass overwrote the point m only; restore the outward value there.
        y[m] = matched;
        for i in 0..=end {
            let q2 = if small { y[i][1] * y[i][1] } else { 0.0 };
            density[i] = y[i][0] * y[i][0] + q2;
        }
        let norm = grid.integrate(&density);
        let speed = match equation {
            Equation::Schrodinger { .. } => 1.0,
            Equation::Dirac { c, .. } => c,
        };
        let shift = speed * matched[0] * (matched[1] - q_in) / norm;
        if shift > 0.0 {
            lo = energy;
        } else {
            hi = energy;
        }
        if fabs(shift) <= 1e-11 * fmax(fabs(energy), 1.0) {
            return bound(finish(grid, v, equation, energy + shift, &y, end, norm));
        }
        let next = energy + shift;
        energy = if next > lo && next < hi {
            next
        } else {
            bisect(lo, hi)
        };
        if hi - lo <= 1e-13 * fmax(fabs(lo), 1.0) {
            return bound(finish(grid, v, equation, energy, &y, end, norm));
        }
    }
    Err(if hi > -1e-4 {
        RadialError::Unbound
    } else {
        RadialError::NotConverged
    })
}

fn bound(orbital: Orbital) -> Result<Orbital, RadialError> {
    if orbital.energy < -SHALLOWEST {
        Ok(orbital)
    } else {
        Err(RadialError::Unbound)
    }
}

/// Bisect in the logarithm of the binding energy, which spans many decades.
fn bisect(lo: f64, hi: f64) -> f64 {
    if hi < 0.0 {
        -sqrt(lo * hi)
    } else {
        0.25 * lo
    }
}

fn sign_changes(y: &[[f64; 2]]) -> usize {
    y.windows(2)
        .filter(|w| (w[0][0] < 0.0) != (w[1][0] < 0.0))
        .count()
}

/// One implicit Adams–Moulton step of `dy/dx = r·A·y`, `x = ln r`, with `past` the three earlier derivatives.
#[inline]
fn step(y: [f64; 2], past: &[[f64; 2]; 4], a: [f64; 4], r: f64, h: f64) -> [f64; 2] {
    const W: [f64; 4] = [646.0 / 720.0, -264.0 / 720.0, 106.0 / 720.0, -19.0 / 720.0];
    let mut rhs = y;
    for (w, f) in W.iter().zip(past) {
        rhs[0] += h * w * f[0];
        rhs[1] += h * w * f[1];
    }
    let k = h * (251.0 / 720.0) * r;
    let (m00, m01, m10, m11) = (1.0 - k * a[0], -k * a[1], -k * a[2], 1.0 - k * a[3]);
    let inverse = 1.0 / (m00 * m11 - m01 * m10);
    [
        (m11 * rhs[0] - m01 * rhs[1]) * inverse,
        (m00 * rhs[1] - m10 * rhs[0]) * inverse,
    ]
}

#[inline]
fn derivative(y: [f64; 2], a: [f64; 4], r: f64) -> [f64; 2] {
    [
        r * (a[0] * y[0] + a[1] * y[1]),
        r * (a[2] * y[0] + a[3] * y[1]),
    ]
}

/// Regular solution from the nucleus to index `m`.
fn outward(
    grid: &Grid,
    v: &[f64],
    z: f64,
    equation: Equation,
    energy: f64,
    m: usize,
    y: &mut [[f64; 2]],
) {
    let r = &grid.r;
    let start = |i: usize| -> [f64; 2] {
        match equation {
            Equation::Schrodinger { l } => {
                let p = exp((l + 1) as f64 * ln(r[i] / r[0]));
                [p, p * l as f64 / (2.0 * r[i])]
            }
            Equation::Dirac { kappa, c } => {
                let za = z / c;
                let gamma = sqrt((kappa * kappa) as f64 - za * za);
                let power = exp(gamma * ln(r[i] / r[0]));
                // Whichever component leads, written so that γ ∓ κ never cancels.
                if kappa < 0 {
                    [power, -power * za / (gamma - kappa as f64)]
                } else {
                    [power * za / (gamma + kappa as f64), power]
                }
            }
        }
    };
    let mut past = [[0.0; 2]; 4];
    for i in 0..4 {
        y[i] = start(i);
        past[3 - i] = derivative(y[i], equation.matrix(r[i], v[i], energy), r[i]);
    }
    for i in 4..=m {
        let a = equation.matrix(r[i], v[i], energy);
        y[i] = step(y[i - 1], &past, a, r[i], grid.h);
        past = [derivative(y[i], a, r[i]), past[0], past[1], past[2]];
    }
}

/// Decaying solution from index `end` back to `m`.
fn inward(
    grid: &Grid,
    v: &[f64],
    equation: Equation,
    energy: f64,
    m: usize,
    end: usize,
    y: &mut [[f64; 2]],
) {
    let r = &grid.r;
    // `end ≤ len − 4`, so the four starting points fit.
    let first = end;
    let l = equation.l();
    let k2 = 2.0 * (v[first] + (l * (l + 1)) as f64 / (2.0 * r[first] * r[first]) - energy);
    let lambda = sqrt(fmax(k2, -2.0 * energy));
    let ratio = match equation {
        Equation::Schrodinger { .. } => -(lambda + 1.0 / r[first]) / 2.0,
        Equation::Dirac { kappa, c } => {
            (kappa as f64 / r[first] - lambda) / (2.0 * c + (energy - v[first]) / c)
        }
    };
    let mut past = [[0.0; 2]; 4];
    for k in (0..4).rev() {
        let i = first + k;
        let p = exp(-lambda * (r[i] - r[first]));
        y[i] = [p, p * ratio];
        past[k] = derivative(y[i], equation.matrix(r[i], v[i], energy), r[i]);
    }
    for i in (m..first).rev() {
        let a = equation.matrix(r[i], v[i], energy);
        y[i] = step(y[i + 1], &past, a, r[i], -grid.h);
        past = [derivative(y[i], a, r[i]), past[0], past[1], past[2]];
    }
}

fn finish(
    grid: &Grid,
    v: &[f64],
    equation: Equation,
    energy: f64,
    y: &[[f64; 2]],
    end: usize,
    norm: f64,
) -> Orbital {
    let n = grid.len();
    let scale = 1.0 / sqrt(norm);
    let small = matches!(equation, Equation::Dirac { .. });
    let mut orbital = Orbital {
        energy,
        p: vec![0.0; n],
        q: vec![0.0; n],
        dp: vec![0.0; n],
        dq: vec![0.0; n],
    };
    for i in 0..=end {
        let (p, q) = (y[i][0] * scale, y[i][1] * scale);
        let a = equation.matrix(grid.r[i], v[i], energy);
        orbital.p[i] = p;
        orbital.dp[i] = a[0] * p + a[1] * q;
        if small {
            orbital.q[i] = q;
            orbital.dq[i] = a[2] * p + a[3] * q;
        }
    }
    orbital
}

#[cfg(test)]
mod tests;
