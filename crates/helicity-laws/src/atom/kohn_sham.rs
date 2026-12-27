//! Self-consistent Kohn–Sham atoms in the spherical approximation.
//!
//! The density and spin density are averaged over angles, so every shell `(n, l)` sees radial potentials
//! `V̄ ± B`. Four treatments share one loop:
//!
//! * non-relativistic, unpolarised — one Schrödinger orbital per shell;
//! * non-relativistic, spin-polarised — one per spin;
//! * Dirac, unpolarised — one per `j = l ± ½`, occupied in proportion to the degeneracies;
//! * Dirac, spin-polarised — for each `m_j`, the Hamiltonian with the exchange field `βΣ_z B` is diagonalised in the
//!   span of the Dirac orbitals of both `j` solved in `V̄ + B` and in `V̄ − B`. The span contains the exact
//!   spin-unrestricted solution when `c → ∞` and the exact Dirac solution when `B = 0`, so spin–orbit coupling and
//!   exchange splitting are treated together from LS to jj coupling.
//!
//! Within a shell the electrons fill the lowest of those states. Which shells hold how many electrons is the
//! caller's choice; the occupation search that will sit beside this (ground by total energy) is not here yet.

use super::grid::Grid;
use super::radial::{self, Equation, Orbital, RadialError};
use crate::linalg::{solve as solve_linear, symmetric_eigen, Square};
use crate::xc::{self, Functional, Point};
use alloc::vec;
use alloc::vec::Vec;
use helicity_dmath::{exp, fabs, fmax, sqrt, PI};
use helicity_units::constants::ALPHA_INV;

/// Linear mixing fraction, also the damping applied to the extrapolated residual.
const MIX: f64 = 0.35;
/// Potentials kept for extrapolation.
const HISTORY: usize = 8;
/// Self-consistency iterations before giving up.
const MAX_ITERATIONS: usize = 320;

/// One candidate state of a `m_j` block: energy `⟨2m_j⟩`, and its combination of basis spinors.
type Candidate = (f64, i32, Vec<(usize, f64)>);

/// A subshell and the number of electrons in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    /// Principal quantum number.
    pub n: u32,
    /// Orbital angular momentum.
    pub l: u32,
    /// Electrons, at most `4l + 2`; fractions average over configurations.
    pub electrons: f64,
}

/// Whether the one-electron equation is Schrödinger's or Dirac's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Relativity {
    /// Non-relativistic.
    None,
    /// Dirac equation with light speed in atomic units.
    Dirac {
        /// `1/α` for nature.
        light_speed: f64,
    },
}

/// The approximation to solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Method {
    /// Exchange–correlation functional.
    pub functional: Functional,
    /// Kinematics.
    pub relativity: Relativity,
    /// Whether the two spins may differ.
    pub spin_polarised: bool,
}

/// One eigenstate of the self-consistent potential.
#[derive(Clone, Copy, Debug)]
pub struct Level {
    /// Principal quantum number.
    pub n: u32,
    /// Orbital angular momentum.
    pub l: u32,
    /// Hartree.
    pub energy: f64,
    /// Electrons in this state.
    pub electrons: f64,
    /// `2j` for unpolarised Dirac levels, `2m_j` for polarised ones, `±1` for a non-relativistic spin, else 0.
    pub quantum: i32,
    /// `⟨r⟩`, bohr.
    pub mean_radius: f64,
}

/// The self-consistent screening potential and exchange field, reusable as a starting guess.
#[derive(Clone, Debug)]
pub struct Field {
    /// Hartree plus spin-averaged exchange–correlation potential.
    pub screening: Vec<f64>,
    /// Half the difference of the spin potentials.
    pub splitting: Vec<f64>,
}

impl Field {
    /// The field packed as `screening ++ splitting`, the mixer's working layout.
    fn from_flat(flat: Vec<f64>, n: usize) -> Self {
        Self {
            screening: flat[..n].to_vec(),
            splitting: flat[n..].to_vec(),
        }
    }
}

/// A converged atom.
#[derive(Clone, Debug)]
pub struct Solution {
    /// Total energy, hartree.
    pub energy: f64,
    /// Occupied states.
    pub levels: Vec<Level>,
    /// Self-consistency iterations used.
    pub iterations: usize,
    /// The converged potential.
    pub field: Field,
    /// Electron density `n(r)`, per bohr³.
    pub density: Vec<f64>,
}

/// Why no atom was returned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AtomError {
    /// A requested shell is not bound.
    Unbound {
        /// Principal quantum number.
        n: u32,
        /// Orbital angular momentum.
        l: u32,
    },
    /// The self-consistent iteration or an eigenvalue search did not settle.
    NotConverged {
        /// Density-weighted potential residual, hartree.
        residual: f64,
    },
    /// The request is outside what the solver is defined for.
    Unsupported(&'static str),
}

/// A logarithmic mesh suited to atoms up to `z`.
pub fn mesh(z: u32) -> Grid {
    let z = if z == 0 { 1 } else { z };
    Grid::new(1e-6 / z as f64, 70.0, 0.008)
}

/// Angle-averaged densities times `4πr²`, and their radial derivatives.
struct Density {
    u: Vec<f64>,
    du: Vec<f64>,
    m: Vec<f64>,
    dm: Vec<f64>,
}

impl Density {
    fn zeros(n: usize) -> Self {
        Self {
            u: vec![0.0; n],
            du: vec![0.0; n],
            m: vec![0.0; n],
            dm: vec![0.0; n],
        }
    }
}

/// Everything a shell needs from one iteration.
struct Problem<'a> {
    grid: &'a Grid,
    z: f64,
    method: Method,
    /// Total spin-averaged potential, nucleus included.
    average: Vec<f64>,
    up: Vec<f64>,
    down: Vec<f64>,
    splitting: &'a [f64],
}

/// Previous eigenvalues, so later iterations start next to the answer.
struct Memory(Vec<(u32, i32, u8, f64)>);

impl Memory {
    fn get(&self, n: u32, kappa: i32, spin: u8) -> Option<f64> {
        self.0
            .iter()
            .find(|e| e.0 == n && e.1 == kappa && e.2 == spin)
            .map(|e| e.3)
    }
    fn put(&mut self, n: u32, kappa: i32, spin: u8, energy: f64) {
        match self
            .0
            .iter_mut()
            .find(|e| e.0 == n && e.1 == kappa && e.2 == spin)
        {
            Some(e) => e.3 = energy,
            None => self.0.push((n, kappa, spin, energy)),
        }
    }
}

impl Problem<'_> {
    fn orbital(
        &self,
        shell: &Shell,
        kappa: i32,
        spin: u8,
        memory: &mut Memory,
    ) -> Result<Orbital, RadialError> {
        let potential = match spin {
            1 => &self.up,
            2 => &self.down,
            _ => &self.average,
        };
        let equation = match self.method.relativity {
            Relativity::None => Equation::Schrodinger { l: shell.l },
            Relativity::Dirac { light_speed } => Equation::Dirac {
                kappa,
                c: light_speed,
            },
        };
        let nodes = (shell.n - shell.l - 1) as usize;
        let guess = memory.get(shell.n, kappa, spin);
        let orbital = radial::solve(self.grid, potential, self.z, equation, nodes, guess)?;
        memory.put(shell.n, kappa, spin, orbital.energy);
        Ok(orbital)
    }

    /// Add `electrons` in a single radial orbital with spin weight `sigma`.
    fn deposit(&self, orbital: &Orbital, electrons: f64, sigma: f64, into: &mut Density) -> f64 {
        let mut weight = vec![0.0; self.grid.len()];
        for (i, w) in weight.iter_mut().enumerate() {
            let (p, q) = (orbital.p[i], orbital.q[i]);
            let u = p * p + q * q;
            let du = 2.0 * (p * orbital.dp[i] + q * orbital.dq[i]);
            into.u[i] += electrons * u;
            into.du[i] += electrons * du;
            into.m[i] += sigma * electrons * u;
            into.dm[i] += sigma * electrons * du;
            *w = u * self.grid.r[i];
        }
        self.grid.integrate(&weight)
    }

    /// Solve one shell, add its density, and return its band energy.
    fn shell(
        &self,
        shell: &Shell,
        memory: &mut Memory,
        into: &mut Density,
        levels: &mut Vec<Level>,
    ) -> Result<f64, AtomError> {
        let unbound = |e| match e {
            RadialError::Unbound => AtomError::Unbound {
                n: shell.n,
                l: shell.l,
            },
            RadialError::NotConverged => AtomError::NotConverged {
                residual: f64::INFINITY,
            },
        };
        let l = shell.l as i32;
        let capacity = (4 * shell.l + 2) as f64;
        let mut band = 0.0;
        match (self.method.relativity, self.method.spin_polarised) {
            (Relativity::None, false) => {
                let orbital = self.orbital(shell, 0, 0, memory).map_err(unbound)?;
                let radius = self.deposit(&orbital, shell.electrons, 0.0, into);
                band += shell.electrons * orbital.energy;
                levels.push(level(shell, orbital.energy, shell.electrons, 0, radius));
            }
            (Relativity::None, true) => {
                let up = self.orbital(shell, 0, 1, memory).map_err(unbound)?;
                let down = self.orbital(shell, 0, 2, memory).ok();
                let half = capacity / 2.0;
                let mut remaining = shell.electrons;
                let down_first = down.as_ref().is_some_and(|d| d.energy < up.energy);
                let mut order = [(Some(&up), 1.0), (down.as_ref(), -1.0)];
                if down_first {
                    order.swap(0, 1);
                }
                for (orbital, sigma) in order {
                    let take = helicity_dmath::fmin(remaining, half);
                    if take <= 0.0 {
                        break;
                    }
                    let orbital = orbital.ok_or(AtomError::Unbound {
                        n: shell.n,
                        l: shell.l,
                    })?;
                    remaining -= take;
                    let radius = self.deposit(orbital, take, sigma, into);
                    band += take * orbital.energy;
                    levels.push(level(shell, orbital.energy, take, sigma as i32, radius));
                }
            }
            (Relativity::Dirac { .. }, false) => {
                for (kappa, degeneracy) in [(l, 2 * l), (-l - 1, 2 * l + 2)] {
                    if degeneracy == 0 {
                        continue;
                    }
                    let electrons = shell.electrons * degeneracy as f64 / capacity;
                    let orbital = self.orbital(shell, kappa, 0, memory).map_err(unbound)?;
                    let radius = self.deposit(&orbital, electrons, 0.0, into);
                    band += electrons * orbital.energy;
                    levels.push(level(
                        shell,
                        orbital.energy,
                        electrons,
                        degeneracy - 1,
                        radius,
                    ));
                }
            }
            (Relativity::Dirac { .. }, true) => {
                band += self.second_variation(shell, memory, into, levels)?;
            }
        }
        Ok(band)
    }

    fn second_variation(
        &self,
        shell: &Shell,
        memory: &mut Memory,
        into: &mut Density,
        levels: &mut Vec<Level>,
    ) -> Result<f64, AtomError> {
        let l = shell.l as i32;
        let n_points = self.grid.len();
        // Orthonormal radial pairs for each j: the orbitals of both spin potentials, the second one orthogonalised.
        let mut basis: Vec<Spinor> = Vec::new();
        // Whether each basis function is its pair's first (the spin-up orbital itself) rather than
        // the orthogonalised opposite-spin difference; the selection below reads it.
        let mut first_basis: Vec<bool> = Vec::new();
        for kappa in [l, -l - 1] {
            if kappa == 0 {
                continue;
            }
            let mut found: Vec<(Orbital, f64)> = Vec::new();
            for spin in [1u8, 2u8] {
                if let Ok(orbital) = self.orbital(shell, kappa, spin, memory) {
                    let sign = if spin == 1 { 1.0 } else { -1.0 };
                    found.push((orbital, sign));
                }
            }
            if found.is_empty() {
                return Err(AtomError::Unbound {
                    n: shell.n,
                    l: shell.l,
                });
            }
            let raw: Vec<Spinor> = found.iter().map(|(o, _)| Spinor::from(o, kappa)).collect();
            // ⟨a|h(V̄)|b⟩ from each orbital's own eigen-equation, symmetrised.
            let matrix = |i: usize, j: usize| -> (f64, f64) {
                let (a, b) = (&found[i], &found[j]);
                let overlap = self.radial_integral(|k| a.0.p[k] * b.0.p[k] + a.0.q[k] * b.0.q[k]);
                let shift = self.radial_integral(|k| {
                    -(a.1 + b.1) * self.splitting[k] * (a.0.p[k] * b.0.p[k] + a.0.q[k] * b.0.q[k])
                });
                (overlap, 0.5 * ((a.0.energy + b.0.energy) * overlap + shift))
            };
            let (s00, h00) = matrix(0, 0);
            let norm0 = 1.0 / sqrt(s00);
            let mut first = raw[0].scaled(norm0);
            first.energy = h00 * norm0 * norm0;
            if raw.len() == 2 {
                let (s01, h01) = matrix(0, 1);
                let (s11, h11) = matrix(1, 1);
                let overlap = s01 * norm0;
                let residual = s11 - overlap * overlap;
                // Include the orthogonalised difference function only when the two spin orbitals
                // differ enough for it to be numerically meaningful. At residuals of order 1e-7
                // the 1/sqrt(residual) amplification of their tiny difference injects an
                // ill-conditioned soft direction into the density response, and the SCF cycles at
                // a ~1e-4 hartree residual instead of converging: Ho and Er stall there for the
                // full iteration cap under every mixer tried (plain damping at any step to 2000
                // iterations included), while excluding residuals <= 1e-6 converges in 13-15
                // iterations. The excluded shells (3s-4p at those fields, residuals 2e-8 to
                // 1e-6) lose a difference-function component of amplitude at most 1e-3, a measured
                // energy cost of 2.5e-4 hartree or less (Dy; Tm 2.4e-5).
                //
                // The threshold stands at 1e-5, not 1e-6 (2026-12-27, Dy under LB94+Dirac): the
                // 4p kappa=-2 residual pins at ~1e-6 there and crosses a 1e-6 threshold 23 times
                // in 320 iterations, flipping a difference function in and out of the basis until
                // the SCF cycles at 7.5e-4 hartree for the full cap; the 4d pair at 4e-6..1e-5
                // stalls the LSDA cold cation by constant inclusion. At 1e-5 both converge (25
                // and 13 iterations) and the LSDA neutral Dy energy moves by only +7.7e-5
                // hartree. Physical spin splittings (5s, 5p, 4f, 6s) sit at residuals >= 1.5e-4,
                // so 1e-5 excludes only the near-degenerate cluster.
                if residual > 1e-5 {
                    let norm1 = 1.0 / sqrt(residual);
                    let mut second = raw[1].clone();
                    second.add(-overlap, &first);
                    let mut second = second.scaled(norm1);
                    second.energy = (h11 - 2.0 * overlap * h01 * norm0
                        + overlap * overlap * first.energy)
                        * norm1
                        * norm1;
                    first.coupling = (h01 * norm0 - overlap * first.energy) * norm1;
                    basis.push(first);
                    first_basis.push(true);
                    basis.push(second);
                    first_basis.push(false);
                    continue;
                }
            }
            basis.push(first);
            first_basis.push(true);
        }

        // Diagonalise in each m_j block; the lowest one (stretched) or two states are the shell's.
        let mut states: Vec<Candidate> = Vec::new();
        let top = 2 * l + 1;
        let mut twice_m = -top;
        while twice_m <= top {
            let m = twice_m as f64 / 2.0;
            let magnitude = if twice_m < 0 { -twice_m } else { twice_m };
            let block: Vec<usize> = (0..basis.len())
                .filter(|&i| {
                    let k = basis[i].kappa;
                    let j2 = 2 * k.unsigned_abs() as i32 - 1;
                    magnitude <= j2
                })
                .collect();
            let size = block.len();
            let mut h = Square::zeros(size);
            for (a, &i) in block.iter().enumerate() {
                for (b, &j) in block.iter().enumerate() {
                    let (x, y) = (&basis[i], &basis[j]);
                    let mut element = 0.0;
                    if x.kappa == y.kappa {
                        element = if i == j {
                            x.energy
                        } else {
                            basis[if i < j { i } else { j }].coupling
                        };
                    }
                    let large = spin_element(x.kappa, y.kappa, m);
                    let small = if x.kappa == y.kappa {
                        spin_element(-x.kappa, -y.kappa, m)
                    } else {
                        0.0
                    };
                    element += self.radial_integral(|k| {
                        self.splitting[k] * (large * x.p[k] * y.p[k] - small * x.q[k] * y.q[k])
                    });
                    h.set(a, b, element);
                }
            }
            let (values, vectors) = symmetric_eigen(&h);
            let physical = if magnitude == top { 1 } else { 2 };
            let keep = if physical < size { physical } else { size };
            // The physical states are not reliably the lowest Ritz values. The orthogonalised
            // opposite-spin function is the normalised difference of the two spin orbitals, a
            // derivative-direction function carrying admixtures of the neighbouring radial states:
            // its Ritz value can fall below the physical one (Rg 6s in the 5f13 6d9 7s2 7p1 field
            // of 2026-12-27: second-function Ritz -6.76 hartree against the 6s -5.13, the difference
            // function holding 42% 5s character), and occupying it displaces the true state. The
            // shell's states are instead the Ritz states dominated by the first basis functions,
            // one per j allowed in the block, so rank by that weight and let energy break ties.
            let first_weight = |s: usize| -> f64 {
                block
                    .iter()
                    .enumerate()
                    .map(|(a, &i)| {
                        if first_basis[i] {
                            let c = vectors.get(a, s);
                            c * c
                        } else {
                            0.0
                        }
                    })
                    .sum()
            };
            let mut ranked: Vec<usize> = (0..size).collect();
            ranked.sort_by(|&a, &b| {
                first_weight(b)
                    .total_cmp(&first_weight(a))
                    .then_with(|| values[a].total_cmp(&values[b]))
            });
            for &s in ranked.iter().take(keep) {
                let energy = values[s];
                let combination = block
                    .iter()
                    .enumerate()
                    .map(|(a, &i)| (i, vectors.get(a, s)))
                    .collect();
                states.push((energy, twice_m, combination));
            }
            twice_m += 2;
        }
        states.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut remaining = shell.electrons;
        let mut band = 0.0;
        for (energy, twice_m, combination) in states {
            let electrons = helicity_dmath::fmin(remaining, 1.0);
            if electrons <= 1e-12 {
                break;
            }
            remaining -= electrons;
            band += electrons * energy;
            let m = twice_m as f64 / 2.0;
            // Radial amplitudes for each κ.
            let mut mixed: Vec<Spinor> = Vec::new();
            for (i, c) in combination {
                let part = &basis[i];
                match mixed.iter_mut().find(|s| s.kappa == part.kappa) {
                    Some(s) => s.add(c, part),
                    None => mixed.push(part.scaled(c)),
                }
            }
            let mut radius = vec![0.0; n_points];
            for x in &mixed {
                let small = spin_element(-x.kappa, -x.kappa, m);
                let large = spin_element(x.kappa, x.kappa, m);
                for (k, w) in radius.iter_mut().enumerate() {
                    let (p, q, dp, dq) = (x.p[k], x.q[k], x.dp[k], x.dq[k]);
                    into.u[k] += electrons * (p * p + q * q);
                    into.du[k] += 2.0 * electrons * (p * dp + q * dq);
                    into.m[k] += electrons * (large * p * p - small * q * q);
                    into.dm[k] += 2.0 * electrons * (large * p * dp - small * q * dq);
                    *w += (p * p + q * q) * self.grid.r[k];
                }
            }
            if let [x, y] = &mixed[..] {
                let cross = spin_element(x.kappa, y.kappa, m);
                for k in 0..n_points {
                    into.m[k] += 2.0 * electrons * cross * x.p[k] * y.p[k];
                    into.dm[k] += 2.0 * electrons * cross * (x.dp[k] * y.p[k] + x.p[k] * y.dp[k]);
                }
            }
            let radius = self.grid.integrate(&radius);
            levels.push(level(shell, energy, electrons, twice_m, radius));
        }
        Ok(band)
    }

    fn radial_integral(&self, f: impl Fn(usize) -> f64) -> f64 {
        let values: Vec<f64> = (0..self.grid.len()).map(f).collect();
        self.grid.integrate(&values)
    }
}

/// A radial pair of definite `κ`, with its diagonal energy and its coupling to the next basis function.
#[derive(Clone)]
struct Spinor {
    kappa: i32,
    p: Vec<f64>,
    q: Vec<f64>,
    dp: Vec<f64>,
    dq: Vec<f64>,
    energy: f64,
    coupling: f64,
}

impl Spinor {
    fn from(orbital: &Orbital, kappa: i32) -> Self {
        Self {
            kappa,
            p: orbital.p.clone(),
            q: orbital.q.clone(),
            dp: orbital.dp.clone(),
            dq: orbital.dq.clone(),
            energy: orbital.energy,
            coupling: 0.0,
        }
    }

    fn scaled(&self, c: f64) -> Self {
        let scale = |v: &[f64]| v.iter().map(|x| c * x).collect();
        Self {
            kappa: self.kappa,
            p: scale(&self.p),
            q: scale(&self.q),
            dp: scale(&self.dp),
            dq: scale(&self.dq),
            energy: self.energy,
            coupling: self.coupling,
        }
    }

    fn add(&mut self, c: f64, other: &Self) {
        let pairs = [
            (&mut self.p, &other.p),
            (&mut self.q, &other.q),
            (&mut self.dp, &other.dp),
            (&mut self.dq, &other.dq),
        ];
        for (into, from) in pairs {
            for (a, b) in into.iter_mut().zip(from) {
                *a += c * b;
            }
        }
    }
}

/// `⟨χ_κm|σ_z|χ_κ'm⟩` for `κ' = κ` or `κ' = −κ−1`.
fn spin_element(kappa: i32, other: i32, m: f64) -> f64 {
    let k = kappa as f64 + 0.5;
    if kappa == other {
        -m / k
    } else {
        -sqrt(fmax(1.0 - (m / k) * (m / k), 0.0))
    }
}

fn level(shell: &Shell, energy: f64, electrons: f64, quantum: i32, mean_radius: f64) -> Level {
    Level {
        n: shell.n,
        l: shell.l,
        energy,
        electrons,
        quantum,
        mean_radius,
    }
}

/// The analytic Thomas–Fermi screening used to start the iteration, with a unit-charge tail.
fn thomas_fermi(grid: &Grid, z: f64, electrons: f64) -> Field {
    const A: f64 = 0.728_064_237_1;
    const B: f64 = -0.543_079_469_3;
    const G: f64 = 0.361_216_312_1;
    let scale = exp(helicity_dmath::ln(128.0 * z / (9.0 * PI * PI)) / 3.0);
    let tail = z - electrons + 1.0;
    let screening = grid
        .r
        .iter()
        .map(|&r| {
            let x = r * scale;
            let s = sqrt(x);
            let f = 1.0 + A * s + B * x * exp(-G * s);
            let effective = fmax(z * f * f * exp(-2.0 * A * s), tail);
            (z - effective) / r
        })
        .collect();
    // A small seed favouring spin up; it vanishes again wherever the shells are closed.
    let splitting = grid.r.iter().map(|&r| -0.02 * exp(-0.5 * r)).collect();
    Field {
        screening,
        splitting,
    }
}

/// Potential of the density, and the Hartree plus exchange–correlation energy.
fn potential(grid: &Grid, method: Method, density: &Density) -> (Field, f64) {
    let n = grid.len();
    let over_r: Vec<f64> = (0..n).map(|i| density.u[i] / grid.r[i]).collect();
    let inside = grid.cumulative(&density.u);
    let outer = grid.cumulative(&over_r);
    let total_outer = outer[n - 1];
    let hartree: Vec<f64> = (0..n)
        .map(|i| inside[i] / grid.r[i] + total_outer - outer[i])
        .collect();

    let light_speed = match method.relativity {
        Relativity::Dirac { light_speed } => light_speed,
        Relativity::None => ALPHA_INV.value(),
    };
    let mut energy = vec![0.0; n];
    let (mut v_up, mut v_down) = (vec![0.0; n], vec![0.0; n]);
    let (mut h_up, mut h_down) = (vec![0.0; n], vec![0.0; n]);
    for i in 0..n {
        let r = grid.r[i];
        let area = 4.0 * PI * r * r;
        let rho = density.u[i] / area;
        let mu = density.m[i] / area;
        let d_rho = density.du[i] / area - 2.0 * rho / r;
        let d_mu = density.dm[i] / area - 2.0 * mu / r;
        let (up, down, d_up, d_down) = if method.spin_polarised {
            (
                fmax(0.5 * (rho + mu), 0.0),
                fmax(0.5 * (rho - mu), 0.0),
                0.5 * (d_rho + d_mu),
                0.5 * (d_rho - d_mu),
            )
        } else {
            (0.5 * rho, 0.5 * rho, 0.5 * d_rho, 0.5 * d_rho)
        };
        let point = Point {
            up,
            down,
            uu: d_up * d_up,
            ud: d_up * d_down,
            dd: d_down * d_down,
        };
        let (e, d) = xc::potential(method.functional, 1.0, light_speed, point);
        energy[i] = e * area + 0.5 * hartree[i] * density.u[i];
        v_up[i] = d[0];
        v_down[i] = d[1];
        if method.functional == Functional::Lb94 {
            let correction = xc::lb94_correction(rho, d_rho, r);
            v_up[i] += correction;
            v_down[i] += correction;
        }
        h_up[i] = (2.0 * d[2] * d_up + d[3] * d_down) * r * r;
        h_down[i] = (2.0 * d[4] * d_down + d[3] * d_up) * r * r;
    }
    if method.functional.uses_gradient() {
        for (v, h) in [(&mut v_up, &h_up), (&mut v_down, &h_down)] {
            let divergence = grid.derivative(h);
            for i in 0..n {
                v[i] -= divergence[i] / (grid.r[i] * grid.r[i]);
            }
        }
    }
    let screening = (0..n)
        .map(|i| hartree[i] + 0.5 * (v_up[i] + v_down[i]))
        .collect();
    let splitting = (0..n)
        .map(|i| {
            if method.spin_polarised {
                0.5 * (v_up[i] - v_down[i])
            } else {
                0.0
            }
        })
        .collect();
    (
        Field {
            screening,
            splitting,
        },
        grid.integrate(&energy),
    )
}

/// Pulay extrapolation of the potential from the stored inputs and residuals.
struct Mixer {
    inputs: Vec<Vec<f64>>,
    residuals: Vec<Vec<f64>>,
    weight: Vec<f64>,
}

impl Mixer {
    /// Records the step and returns the extrapolated field beside the plain damped one it replaces.
    fn next(&mut self, input: Vec<f64>, residual: Vec<f64>) -> (Vec<f64>, Vec<f64>) {
        let linear: Vec<f64> = input
            .iter()
            .zip(&residual)
            .map(|(x, f)| x + MIX * f)
            .collect();
        self.inputs.push(input);
        self.residuals.push(residual);
        if self.inputs.len() > HISTORY {
            self.inputs.remove(0);
            self.residuals.remove(0);
        }
        let k = self.inputs.len();
        let dot = |a: &[f64], b: &[f64]| -> f64 {
            a.iter()
                .zip(b)
                .zip(&self.weight)
                .map(|((a, b), w)| a * b * w)
                .sum()
        };
        let mut coefficients = vec![0.0; k];
        coefficients[k - 1] = 1.0;
        if k > 2 {
            let mut system = Square::zeros(k + 1);
            let scale = 1.0 / fmax(dot(&self.residuals[k - 1], &self.residuals[k - 1]), 1e-300);
            for i in 0..k {
                for j in 0..k {
                    let v = dot(&self.residuals[i], &self.residuals[j]) * scale;
                    system.set(i, j, if i == j { v * (1.0 + 1e-10) } else { v });
                }
                system.set(i, k, 1.0);
                system.set(k, i, 1.0);
            }
            let mut rhs = vec![0.0; k + 1];
            rhs[k] = 1.0;
            if let Some(x) = solve_linear(&system, &rhs) {
                if x[..k].iter().all(|c| fabs(*c) < 50.0) {
                    coefficients.copy_from_slice(&x[..k]);
                }
            }
        }
        let len = self.inputs[0].len();
        let mut out = vec![0.0; len];
        for (c, (x, f)) in coefficients
            .iter()
            .zip(self.inputs.iter().zip(&self.residuals))
        {
            for i in 0..len {
                out[i] += c * (x[i] + MIX * f[i]);
            }
        }
        (out, linear)
    }
}

/// The one-electron problem a field defines: total potential minus the nucleus, split by spin.
fn problem<'a>(grid: &'a Grid, z: f64, method: Method, field: &'a Field) -> Problem<'a> {
    let n = grid.len();
    let average: Vec<f64> = (0..n).map(|i| field.screening[i] - z / grid.r[i]).collect();
    Problem {
        grid,
        z,
        method,
        up: (0..n).map(|i| average[i] + field.splitting[i]).collect(),
        down: (0..n).map(|i| average[i] - field.splitting[i]).collect(),
        average,
        splitting: &field.splitting,
    }
}

/// The band energies of `shell` in `field`, one per spin channel: `(up, down)`. A polarised field answers
/// each channel on its own potential; an unpolarised field (or a Dirac one, whose channels are its `j`
/// splits) answers the same number twice. `None` marks a channel the field binds no such state in. This is
/// what an occupation search reads to find an occupied state sitting above an empty one.
pub fn band_energy(
    grid: &Grid,
    z: u32,
    method: Method,
    field: &Field,
    shell: &Shell,
) -> (Option<f64>, Option<f64>) {
    if shell.n == 0 || shell.n <= shell.l || field.screening.len() != grid.len() {
        return (None, None);
    }
    let problem = problem(grid, z as f64, method, field);
    let mut memory = Memory(Vec::new());
    let solve = |kappa: i32, spin: u8, memory: &mut Memory| -> Option<f64> {
        problem
            .orbital(shell, kappa, spin, memory)
            .ok()
            .map(|orbital| orbital.energy)
    };
    match (method.relativity, method.spin_polarised) {
        (Relativity::None, true) => (solve(0, 1, &mut memory), solve(0, 2, &mut memory)),
        (Relativity::None, false) => {
            let energy = solve(0, 0, &mut memory);
            (energy, energy)
        }
        (Relativity::Dirac { .. }, _) => {
            let l = shell.l as i32;
            let branches: [i32; 2] = if l == 0 { [0, i32::MAX] } else { [l, -l - 1] };
            let mut lowest = f64::INFINITY;
            for &kappa in &branches {
                if let Some(energy) = solve(kappa, 0, &mut memory) {
                    if energy < lowest {
                        lowest = energy;
                    }
                }
            }
            let energy = if lowest < f64::INFINITY {
                Some(lowest)
            } else {
                None
            };
            (energy, energy)
        }
    }
}

/// Solve the atom with nuclear charge `z` and the given shells.
pub fn solve(
    z: u32,
    shells: &[Shell],
    method: Method,
    grid: &Grid,
    start: Option<&Field>,
) -> Result<Solution, AtomError> {
    if z == 0 || z > 120 {
        return Err(AtomError::Unsupported("nuclear charge outside 1..=120"));
    }
    for s in shells {
        if s.n <= s.l || s.l > 3 || s.electrons < 0.0 || s.electrons > (4 * s.l + 2) as f64 {
            return Err(AtomError::Unsupported("impossible or unsupported shell"));
        }
    }
    let occupied: Vec<Shell> = shells
        .iter()
        .copied()
        .filter(|s| s.electrons > 0.0)
        .collect();
    let electrons: f64 = occupied.iter().map(|s| s.electrons).sum();
    let n = grid.len();
    let z_f = z as f64;
    if occupied.is_empty() {
        return Ok(Solution {
            energy: 0.0,
            levels: Vec::new(),
            iterations: 0,
            field: thomas_fermi(grid, z_f, 0.0),
            density: vec![0.0; n],
        });
    }
    let mut field = match start {
        Some(f) if f.screening.len() == n => f.clone(),
        _ => thomas_fermi(grid, z_f, electrons),
    };
    if !method.spin_polarised {
        field.splitting = vec![0.0; n];
    } else if field.splitting.iter().all(|&b| b == 0.0) {
        field.splitting = grid.r.iter().map(|&r| -0.02 * exp(-0.5 * r)).collect();
    }
    let mut mixer = Mixer {
        inputs: Vec::new(),
        residuals: Vec::new(),
        weight: grid.r.iter().chain(&grid.r).copied().collect(),
    };
    let mut memory = Memory(Vec::new());
    let mut previous = f64::INFINITY;
    let mut residual = f64::INFINITY;
    // The last field that held every bound state, with the direction its output pointed: the base any
    // recovery step takes. An extrapolated field can poison a density without losing a state, so the
    // damped counterpart of the same step may unbind too -- recovery then halves the step instead of
    // giving up, and discards the extrapolation history that carried the poison.
    let mut salvage: Option<(Vec<f64>, Vec<f64>)> = None;
    let attempt =
        |field: &Field, memory: &mut Memory| -> Result<(Density, Vec<Level>, f64), AtomError> {
            let average: Vec<f64> = (0..n)
                .map(|i| field.screening[i] - z_f / grid.r[i])
                .collect();
            let problem = Problem {
                grid,
                z: z_f,
                method,
                up: (0..n).map(|i| average[i] + field.splitting[i]).collect(),
                down: (0..n).map(|i| average[i] - field.splitting[i]).collect(),
                average,
                splitting: &field.splitting,
            };
            let mut density = Density::zeros(n);
            let mut levels = Vec::new();
            let mut band = 0.0;
            for shell in &occupied {
                band += problem.shell(shell, memory, &mut density, &mut levels)?;
            }
            Ok((density, levels, band))
        };
    for iteration in 1..=MAX_ITERATIONS {
        let (density, levels, band) = match attempt(&field, &mut memory) {
            Ok(done) => done,
            Err(err) => {
                // An extrapolated potential that loses a bound state is not physical: step back to
                // the last field that held every state and take plain damped steps toward the output
                // that was being mixed, halving each time. The full step is the old behaviour; a
                // smaller one means the history itself was the problem, so it is discarded.
                let mut recovered = None;
                if let Some((base, direction)) = &salvage {
                    let mut scale = MIX;
                    for attempt_index in 0..4 {
                        let flat: Vec<f64> = base
                            .iter()
                            .zip(direction.iter())
                            .map(|(x, d)| x + scale * d)
                            .collect();
                        let candidate = Field::from_flat(flat, n);
                        match attempt(&candidate, &mut memory) {
                            Ok(done) => {
                                recovered = Some((candidate, done, attempt_index));
                                break;
                            }
                            Err(_) => scale *= 0.5,
                        }
                    }
                }
                match recovered {
                    Some((candidate, done, 0)) => {
                        field = candidate;
                        done
                    }
                    Some((candidate, done, _)) => {
                        field = candidate;
                        mixer = Mixer {
                            inputs: Vec::new(),
                            residuals: Vec::new(),
                            weight: grid.r.iter().chain(&grid.r).copied().collect(),
                        };
                        done
                    }
                    None => return Err(err),
                }
            }
        };
        let (output, interaction) = potential(grid, method, &density);
        let double: Vec<f64> = (0..n)
            .map(|i| field.screening[i] * density.u[i] + field.splitting[i] * density.m[i])
            .collect();
        let energy = band - grid.integrate(&double) + interaction;

        let squared: Vec<f64> = (0..n)
            .map(|i| {
                let v = output.screening[i] - field.screening[i];
                let b = output.splitting[i] - field.splitting[i];
                (v * v + b * b) * density.u[i]
            })
            .collect();
        residual = sqrt(grid.integrate(&squared) / electrons);
        if residual < 1e-7 && fabs(energy - previous) < fmax(1e-9, 1e-12 * fabs(energy)) {
            let density = (0..n)
                .map(|i| density.u[i] / (4.0 * PI * grid.r[i] * grid.r[i]))
                .collect();
            return Ok(Solution {
                energy,
                levels,
                iterations: iteration,
                field,
                density,
            });
        }
        previous = energy;

        let input: Vec<f64> = field
            .screening
            .iter()
            .chain(&field.splitting)
            .copied()
            .collect();
        let difference: Vec<f64> = output
            .screening
            .iter()
            .chain(&output.splitting)
            .zip(&input)
            .map(|(o, i)| o - i)
            .collect();
        let (mixed, _linear) = mixer.next(input.clone(), difference.clone());
        salvage = Some((input, difference));
        field = Field::from_flat(mixed, n);
    }
    Err(AtomError::NotConverged { residual })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The radon core plus the valence shells Rg's candidates differ by.
    fn rg_shells(extra: &[(u32, u32, f64)]) -> Vec<Shell> {
        let mut shells = Vec::new();
        for &(n, l, electrons) in &[
            (1, 0, 2.0),
            (2, 0, 2.0),
            (2, 1, 6.0),
            (3, 0, 2.0),
            (3, 1, 6.0),
            (3, 2, 10.0),
            (4, 0, 2.0),
            (4, 1, 6.0),
            (4, 2, 10.0),
            (4, 3, 14.0),
            (5, 0, 2.0),
            (5, 1, 6.0),
            (5, 2, 10.0),
            (6, 0, 2.0),
            (6, 1, 6.0),
        ] {
            shells.push(Shell { n, l, electrons });
        }
        for &(n, l, electrons) in extra {
            shells.push(Shell { n, l, electrons });
        }
        shells
    }

    /// Regression, 2026-12-27: in the polarised-Dirac assembly the orthogonalised opposite-spin
    /// function's Ritz value fell below the physical 6s eigenvalue in the 5f13 6d9 7s2 7p1 field
    /// (-6.76 against -5.13 hartree), and occupying it put the exotic configuration 2.35 hartree
    /// below the sane 5f14 6d9 7s2. The physical states are selected by first-basis dominance
    /// instead (see `second_variation`); here the ordering and the 6s levels are the assertions.
    #[test]
    fn polarised_dirac_keeps_the_physical_6s_state_at_rg() {
        let grid = mesh(111);
        let method = Method {
            functional: Functional::Lsda,
            relativity: Relativity::Dirac {
                light_speed: ALPHA_INV.value(),
            },
            spin_polarised: true,
        };
        let sane = solve(
            111,
            &rg_shells(&[(5, 3, 14.0), (6, 2, 9.0), (7, 0, 2.0)]),
            method,
            &grid,
            None,
        )
        .unwrap();
        let exotic = solve(
            111,
            &rg_shells(&[(5, 3, 13.0), (6, 2, 9.0), (7, 0, 2.0), (7, 1, 1.0)]),
            method,
            &grid,
            None,
        )
        .unwrap();
        assert!(
            exotic.energy > sane.energy,
            "exotic {} should sit above sane {}",
            exotic.energy,
            sane.energy
        );
        for level in exotic
            .levels
            .iter()
            .filter(|level| level.n == 6 && level.l == 0)
        {
            assert!(
                level.energy > -5.5,
                "6s level {} is the spurious difference-function state",
                level.energy
            );
        }
    }

    /// Regression, 2026-12-27: the Ho and Er neutrals cycle at a ~1e-4 hartree residual for the
    /// full iteration cap when the near-degenerate difference functions are included (see the
    /// Gram-Schmidt threshold in `second_variation`); excluded at residuals <= 1e-6 (the
    /// threshold was later raised to 1e-5 for Dy, below) they converge in 13-15 iterations.
    #[test]
    fn polarised_dirac_converges_at_holmium_and_erbium() {
        let method = Method {
            functional: Functional::Lsda,
            relativity: Relativity::Dirac {
                light_speed: ALPHA_INV.value(),
            },
            spin_polarised: true,
        };
        for (z, f_electrons) in [(67, 11.0), (68, 12.0)] {
            let grid = mesh(z);
            let mut shells = Vec::new();
            for &(n, l, electrons) in &[
                (1, 0, 2.0),
                (2, 0, 2.0),
                (2, 1, 6.0),
                (3, 0, 2.0),
                (3, 1, 6.0),
                (3, 2, 10.0),
                (4, 0, 2.0),
                (4, 1, 6.0),
                (4, 2, 10.0),
                (5, 0, 2.0),
                (5, 1, 6.0),
            ] {
                shells.push(Shell { n, l, electrons });
            }
            shells.push(Shell {
                n: 4,
                l: 3,
                electrons: f_electrons,
            });
            shells.push(Shell {
                n: 6,
                l: 0,
                electrons: 2.0,
            });
            let solution = solve(z, &shells, method, &grid, None)
                .unwrap_or_else(|e| panic!("Z={z} neutral should converge: {e:?}"));
            assert!(
                solution.iterations < 100,
                "Z={z} converged only after {} iterations",
                solution.iterations
            );
        }
    }

    /// Regression, 2026-12-27: Dy stalls for the full iteration cap in two polarised-Dirac
    /// solves whose near-degenerate residuals straddle the old 1e-6 inclusion threshold: the
    /// LB94 neutral (4p kappa=-2 pins at ~1e-6 and flips the basis 23 times in 320 iterations)
    /// and the LSDA cold cation at its aufbau 4f9 6s2 base. At the raised 1e-5 threshold both
    /// converge in tens of iterations (see the Gram-Schmidt threshold in `second_variation`).
    #[test]
    fn polarised_dirac_converges_at_dysprosium() {
        let cases = [
            (Functional::Lb94, 10.0, 2.0, "LB94 neutral"),
            (Functional::Lsda, 9.0, 2.0, "LSDA cold cation (aufbau base)"),
        ];
        for (functional, f_electrons, s_electrons, label) in cases {
            let method = Method {
                functional,
                relativity: Relativity::Dirac {
                    light_speed: ALPHA_INV.value(),
                },
                spin_polarised: true,
            };
            let grid = mesh(66);
            let mut shells = Vec::new();
            for &(n, l, electrons) in &[
                (1, 0, 2.0),
                (2, 0, 2.0),
                (2, 1, 6.0),
                (3, 0, 2.0),
                (3, 1, 6.0),
                (3, 2, 10.0),
                (4, 0, 2.0),
                (4, 1, 6.0),
                (4, 2, 10.0),
                (5, 0, 2.0),
                (5, 1, 6.0),
            ] {
                shells.push(Shell { n, l, electrons });
            }
            shells.push(Shell {
                n: 4,
                l: 3,
                electrons: f_electrons,
            });
            shells.push(Shell {
                n: 6,
                l: 0,
                electrons: s_electrons,
            });
            let solution = solve(66, &shells, method, &grid, None)
                .unwrap_or_else(|e| panic!("Dy {label} should converge: {e:?}"));
            assert!(
                solution.iterations < 100,
                "Dy {label} converged only after {} iterations",
                solution.iterations
            );
        }
    }
}
