//! Stellar structure from mass and composition: hydrostatic equilibrium, mass conservation, energy generation and
//! transport (radiative, or mixing-length convection) on a Lagrangian mesh, solved by Newton–Raphson relaxation
//! (Henyey's method). The surface is an Eddington photosphere, `P = (2/3) g/κ` at `T = T_eff`.
//!
//! Variables at each mesh point: `ln r` (cm), `ln P`, `ln T` and `l = L/L☉`, all in cgs.

use alloc::vec::Vec;

use crate::burning::{Abundance, RateTable};
use crate::eos::{self, State, K_B_ERG, M_U_G, RADIATION_A};
use crate::opacity::Opacity;
use helicity_dmath::{exp, fabs, fmax, fmin, ln, pow, sqrt, PI};
use helicity_units::constants::{C, G};

/// The nominal solar mass parameter `GM☉` (IAU 2015), m³ s⁻².
pub const GM_SUN: f64 = 1.327_124_4e20;
/// Newton's constant, cm³ g⁻¹ s⁻².
pub const G_CGS: f64 = G.value() * 1.0e3;
/// The solar mass, g (`GM☉/G`).
pub const SOLAR_MASS_G: f64 = GM_SUN / G.value() * 1.0e3;
/// The IAU 2015 nominal solar luminosity, erg s⁻¹.
pub const SOLAR_LUMINOSITY_ERG: f64 = 3.828e33;
/// The IAU 2015 nominal solar radius, cm.
pub const SOLAR_RADIUS_CM: f64 = 6.957e10;
const SIGMA_CGS: f64 = 5.670_374_419e-5;
const C_CM: f64 = C * 100.0;

/// The physics a structure is solved with.
pub struct Physics<'a> {
    /// Radiative opacities.
    pub opacity: &'a Opacity,
    /// Nuclear reaction rates.
    pub rates: &'a RateTable,
    /// The mixing length in pressure scale heights.
    pub alpha: f64,
}

/// A star on its mesh.
#[derive(Clone)]
pub struct Star {
    /// Total mass, g.
    pub mass_g: f64,
    /// Mass fraction inside each point.
    pub q: Vec<f64>,
    /// `1 − q`, kept separately so the surface layers keep their precision.
    pub u: Vec<f64>,
    /// `ln r`.
    pub ln_r: Vec<f64>,
    /// `ln P`.
    pub ln_p: Vec<f64>,
    /// `ln T`.
    pub ln_t: Vec<f64>,
    /// `L/L☉`.
    pub l: Vec<f64>,
    /// Density, g cm⁻³ (from the last solve).
    pub rho: Vec<f64>,
    /// Composition at each point.
    pub abundance: Vec<Abundance>,
    /// `∇_rad − ∇_ad` between each pair of points (from the last solve): positive where convective.
    pub excess: Vec<f64>,
}

/// The previous model, for the gravitational energy and the ³He of a time step.
pub struct History<'a> {
    /// `ln P` one step ago.
    pub ln_p: &'a [f64],
    /// `ln T` one step ago.
    pub ln_t: &'a [f64],
    /// ³He mass fraction one step ago.
    pub he3: &'a [f64],
    /// The step, s.
    pub dt_s: f64,
}

/// ³He in a model without a history relaxes over this long, s (10⁷ yr).
const ZERO_AGE_HE3_S: f64 = 3.155_76e14;

/// Why a structure could not be solved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StructureError {
    /// Newton's method did not converge; the last correction.
    NoConvergence(f64),
    /// A residual became non-finite.
    NotFinite,
}

#[derive(Clone, Copy, Default)]
struct Point {
    rho: f64,
    chi_rho: f64,
    delta: f64,
    eps: f64,
    eps_p: f64,
    eps_t: f64,
}

/// The mesh: `n` mass fractions, dense at the centre and logarithmic in `1 − q` towards the surface.
pub fn mesh(n: usize) -> (Vec<f64>, Vec<f64>) {
    let position = |q: f64, u: f64| 20.0 * ln(q + 1.0e-3) + 600.0 * q - 14.0 * ln(u + 1.0e-10);
    let (first, last) = (position(1.0e-7, 1.0 - 1.0e-7), position(1.0, 0.0));
    let mut q = Vec::with_capacity(n);
    let mut u = Vec::with_capacity(n);
    for i in 0..n {
        let s = first + (last - first) * i as f64 / (n - 1) as f64;
        let (qi, ui) = if i == 0 {
            (1.0e-7, 1.0 - 1.0e-7)
        } else if i == n - 1 {
            (1.0, 0.0)
        } else if s <= position(0.5, 0.5) {
            let (mut lo, mut hi) = (0.0, 0.5);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if position(mid, 1.0 - mid) < s {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            (lo, 1.0 - lo)
        } else {
            let (mut lo, mut hi) = (ln(1.0e-13), ln(0.5));
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                let um = exp(mid);
                if position(1.0 - um, um) > s {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let um = exp(lo);
            (1.0 - um, um)
        };
        q.push(qi);
        u.push(ui);
    }
    (q, u)
}

/// Lane–Emden `n = 3`: `(ξ, θ, −ξ²θ′)` samples from the centre to the surface.
fn polytrope() -> Vec<(f64, f64, f64)> {
    let h = 0.002;
    let slope = |xi: f64, theta: f64, w: f64| {
        // θ' = −w/ξ², w' = ξ² θ³
        let t = fmax(theta, 0.0);
        (
            if xi > 0.0 { -w / (xi * xi) } else { 0.0 },
            xi * xi * t * t * t,
        )
    };
    let mut out = alloc::vec![(0.0, 1.0, 0.0)];
    let (mut xi, mut theta, mut w) = (0.0, 1.0, 0.0);
    while theta > 0.0 {
        let (a1, b1) = slope(xi, theta, w);
        let (a2, b2) = slope(xi + 0.5 * h, theta + 0.5 * h * a1, w + 0.5 * h * b1);
        let (a3, b3) = slope(xi + 0.5 * h, theta + 0.5 * h * a2, w + 0.5 * h * b2);
        let (a4, b4) = slope(xi + h, theta + h * a3, w + h * b3);
        theta += h / 6.0 * (a1 + 2.0 * a2 + 2.0 * a3 + a4);
        w += h / 6.0 * (b1 + 2.0 * b2 + 2.0 * b3 + b4);
        xi += h;
        out.push((xi, fmax(theta, 0.0), w));
    }
    out
}

impl Star {
    /// A first guess: an `n = 3` polytrope of radius `r_cm` with an envelope that stays warm, luminosity `l`
    /// (in L☉) generated in the middle.
    pub fn guess(points: usize, mass_g: f64, r_cm: f64, l: f64, abundance: Abundance) -> Star {
        let (q, u) = mesh(points);
        let table = polytrope();
        let (xi1, _, w1) = table[table.len() - 1];
        let rho_c = 54.18 * mass_g / (4.0 / 3.0 * PI * r_cm * r_cm * r_cm);
        let p_c = 11.05 * G_CGS * mass_g * mass_g / (r_cm * r_cm * r_cm * r_cm);
        let mu = 1.0 / (2.0 * abundance.h1 + 0.75 * abundance.he4 + 0.5 * abundance.z());
        let t_eff = sqrt(sqrt(
            l * SOLAR_LUMINOSITY_ERG / (4.0 * PI * r_cm * r_cm * SIGMA_CGS),
        ));
        let p_ph = 1.0e5;
        let norm = 1.0 - exp(-1.0 / 0.08);
        let mut star = Star {
            mass_g,
            ln_r: Vec::with_capacity(points),
            ln_p: Vec::with_capacity(points),
            ln_t: Vec::with_capacity(points),
            l: Vec::with_capacity(points),
            rho: alloc::vec![0.0; points],
            abundance: alloc::vec![abundance; points],
            excess: alloc::vec![-1.0; points - 1],
            q,
            u,
        };
        let mut j = 1;
        for i in 0..points {
            let target = star.q[i] * w1;
            while j < table.len() - 1 && table[j].2 < target {
                j += 1;
            }
            let (a, b) = (table[j - 1], table[j]);
            let f = if b.2 > a.2 {
                fmin(fmax((target - a.2) / (b.2 - a.2), 0.0), 1.0)
            } else {
                1.0
            };
            let xi = a.0 + f * (b.0 - a.0);
            let theta = a.1 + f * (b.1 - a.1);
            let r = fmax(
                r_cm * xi / xi1,
                pow(3.0 * star.q[i] * mass_g / (4.0 * PI * rho_c), 1.0 / 3.0),
            );
            let t2 = theta * theta;
            let p_poly = p_c * t2 * t2;
            let p_surface =
                p_ph + G_CGS * mass_g * mass_g * star.u[i] / (4.0 * PI * r_cm * r_cm * r_cm * r_cm);
            let p = fmax(p_poly, p_surface);
            let t_core = p_c * mu * M_U_G / (rho_c * K_B_ERG) * theta;
            let t_envelope = t_eff * pow(p / p_ph, 0.25);
            let t = if star.q[i] > 0.9 {
                fmax(t_core, t_envelope)
            } else {
                t_core
            };
            star.ln_r.push(ln(r));
            star.ln_p.push(ln(p));
            star.ln_t.push(ln(t));
            star.l.push(l * (1.0 - exp(-star.q[i] / 0.08)) / norm);
        }
        star
    }

    /// Radius, cm.
    pub fn radius_cm(&self) -> f64 {
        exp(self.ln_r[self.ln_r.len() - 1])
    }

    /// Luminosity at the surface, in L☉.
    pub fn luminosity(&self) -> f64 {
        self.l[self.l.len() - 1]
    }

    /// The mass between points `k` and `k + 1`, g.
    pub fn interval_mass(&self, k: usize) -> f64 {
        if self.q[k] > 0.5 {
            self.mass_g * (self.u[k] - self.u[k + 1])
        } else {
            self.mass_g * (self.q[k + 1] - self.q[k])
        }
    }

    /// Relax the structure for this composition. With `history`, the gravitational energy released since the
    /// previous model joins the nuclear source. Returns the number of Newton iterations.
    ///
    /// # Errors
    ///
    /// [`StructureError`] if Newton's method does not converge in `limit` iterations.
    pub fn solve(
        &mut self,
        physics: &Physics,
        history: Option<&History>,
        limit: usize,
    ) -> Result<usize, StructureError> {
        let n = self.q.len();
        let mut points = alloc::vec![Point::default(); n];
        let mut largest = f64::INFINITY;
        for iteration in 1..=limit {
            for (k, point) in points.iter_mut().enumerate() {
                *point = self.point(k, physics, history);
                self.rho[k] = point.rho;
            }
            let mut matrix = Banded::new(4 * n, 5, 5);
            let mut rhs = alloc::vec![0.0; 4 * n];
            self.assemble(physics, &points, &mut matrix, &mut rhs);
            if rhs.iter().any(|r| !r.is_finite()) {
                return Err(StructureError::NotFinite);
            }
            let delta = matrix.solve(rhs);
            let mut ln_step: f64 = 0.0;
            let mut l_step: f64 = 0.0;
            for k in 0..n {
                ln_step = fmax(ln_step, fmax(fabs(delta[4 * k]), fabs(delta[4 * k + 1])));
                ln_step = fmax(ln_step, fabs(delta[4 * k + 2]));
                l_step = fmax(l_step, fabs(delta[4 * k + 3]));
            }
            largest = fmax(ln_step, l_step);
            if !largest.is_finite() {
                return Err(StructureError::NotFinite);
            }
            let scale = fmin(1.0, fmin(0.15 / ln_step, 0.1 / l_step));
            for k in 0..n {
                self.ln_r[k] += scale * delta[4 * k];
                self.ln_p[k] += scale * delta[4 * k + 1];
                self.ln_t[k] += scale * delta[4 * k + 2];
                self.l[k] += scale * delta[4 * k + 3];
                let p = &points[k];
                self.rho[k] *=
                    exp(scale * (delta[4 * k + 1] / p.chi_rho - p.delta * delta[4 * k + 2]));
            }
            if largest < 2.0e-6 {
                for k in 0..n {
                    let (before, tau) = self.he3_history(k, history);
                    let t = exp(self.ln_t[k]);
                    physics
                        .rates
                        .settle_he3(self.rho[k], t, &mut self.abundance[k], before, tau);
                }
                return Ok(iteration);
            }
        }
        Err(StructureError::NoConvergence(largest))
    }

    fn he3_history(&self, k: usize, history: Option<&History>) -> (f64, f64) {
        match history {
            Some(h) => (h.he3[k], h.dt_s),
            None => (self.abundance[k].he3, ZERO_AGE_HE3_S),
        }
    }

    fn point(&self, k: usize, physics: &Physics, history: Option<&History>) -> Point {
        let (p, t) = (exp(self.ln_p[k]), exp(self.ln_t[k]));
        let ab = &self.abundance[k];
        let state = eos::state(p, t, &ab.mass(), self.rho[k]);
        let (before, tau) = self.he3_history(k, history);
        // ³He is taken at the end of the step, at these conditions: implicit, so the energy it releases follows the
        // temperature the solver is finding.
        let energy = |rho: f64, t: f64| {
            let mut now = *ab;
            physics.rates.settle_he3(rho, t, &mut now, before, tau);
            physics.rates.energy(rho, t, &now)
        };
        let eps = energy(state.rho, t);
        let h = 1.0e-6;
        let mut eps_p = (energy(state.rho * (1.0 + h / state.chi_rho), t) - eps) / h;
        let mut eps_t = (energy(state.rho * (1.0 - h * state.delta), t * (1.0 + h)) - eps) / h;
        let mut total = eps;
        if let Some(before) = history {
            let (p0, t0) = (exp(before.ln_p[k]), exp(before.ln_t[k]));
            let work = state.delta / state.rho;
            total += -state.c_p * (t - t0) / before.dt_s + work * (p - p0) / before.dt_s;
            eps_t += -state.c_p * t / before.dt_s;
            eps_p += work * p / before.dt_s;
        }
        Point {
            rho: state.rho,
            chi_rho: state.chi_rho,
            delta: state.delta,
            eps: total,
            eps_p,
            eps_t,
        }
    }

    /// The temperature gradient between `k` and `k + 1`, its derivatives with respect to the midpoint
    /// `(ln r, ln P, ln T, l)`, and the superadiabatic excess.
    fn gradient(&self, k: usize, physics: &Physics, guess: f64) -> (f64, [f64; 4], f64) {
        let mid = [
            0.5 * (self.ln_r[k] + self.ln_r[k + 1]),
            0.5 * (self.ln_p[k] + self.ln_p[k + 1]),
            0.5 * (self.ln_t[k] + self.ln_t[k + 1]),
            0.5 * (self.l[k] + self.l[k + 1]),
        ];
        let q = 0.5 * (self.q[k] + self.q[k + 1]);
        let (a, b) = (&self.abundance[k], &self.abundance[k + 1]);
        let x = 0.5 * (a.h1 + b.h1);
        let z = 0.5 * (a.z() + b.z());
        let mass = eos::Mass {
            h: x,
            he3: 0.5 * (a.he3 + b.he3),
            he4: 0.5 * (a.he4 + b.he4),
            z,
        };
        let state = eos::state(exp(mid[1]), exp(mid[2]), &mass, guess);
        let at = |v: [f64; 4], s: &State| {
            let (r, p, t) = (exp(v[0]), exp(v[1]), exp(v[2]));
            let m = q * self.mass_g;
            let kappa = physics.opacity.kappa(s.rho, t, x, z);
            let t4 = t * t * t * t;
            let radiative = 3.0 * kappa * p * v[3] * SOLAR_LUMINOSITY_ERG
                / (16.0 * PI * RADIATION_A * C_CM * G_CGS * m * t4);
            if radiative <= s.grad_ad {
                (radiative, radiative - s.grad_ad)
            } else {
                let g = G_CGS * m / (r * r);
                (
                    mixing_length(radiative, s, kappa, p, t, g, physics.alpha),
                    radiative - s.grad_ad,
                )
            }
        };
        let (nabla, excess) = at(mid, &state);
        let h = 1.0e-6;
        let mut derivative = [0.0; 4];
        let envelope = mid[2] < ln(1.0e6) && excess > -0.05;
        for i in 0..4 {
            let mut v = mid;
            v[i] += h;
            let mut s = state;
            if i == 1 || i == 2 {
                if envelope {
                    s = eos::state(exp(v[1]), exp(v[2]), &mass, state.rho);
                } else if i == 1 {
                    s.rho *= 1.0 + h / state.chi_rho;
                } else {
                    s.rho *= 1.0 - h * state.delta;
                }
            }
            derivative[i] = (at(v, &s).0 - nabla) / h;
        }
        (nabla, derivative, excess)
    }

    fn assemble(
        &mut self,
        physics: &Physics,
        points: &[Point],
        matrix: &mut Banded,
        rhs: &mut [f64],
    ) {
        let n = self.q.len();
        let m = |k: usize| self.q[k] * self.mass_g;
        // Centre: r from the central density, L from the central source.
        let c = &points[0];
        let m0 = m(0);
        rhs[0] = -(self.ln_r[0] - ln(3.0 * m0 / (4.0 * PI * c.rho)) / 3.0);
        matrix.set(0, 0, 1.0);
        matrix.set(0, 1, 1.0 / (3.0 * c.chi_rho));
        matrix.set(0, 2, -c.delta / 3.0);
        rhs[1] = -(self.l[0] - m0 * c.eps / SOLAR_LUMINOSITY_ERG);
        matrix.set(1, 3, 1.0);
        matrix.set(1, 1, -m0 * c.eps_p / SOLAR_LUMINOSITY_ERG);
        matrix.set(1, 2, -m0 * c.eps_t / SOLAR_LUMINOSITY_ERG);
        // Intervals.
        let mut excess = alloc::vec![0.0; n - 1];
        for k in 0..n - 1 {
            let dm = self.interval_mass(k);
            let (a, b) = (&points[k], &points[k + 1]);
            let row = 2 + 4 * k;
            let (i, j) = (4 * k, 4 * k + 4);
            // dr³/dm = 3/4πρ, smooth at the centre where d ln r/dm is not.
            let inner = exp(3.0 * (self.ln_r[k] - self.ln_r[k + 1]));
            let shell = |rho: f64| 3.0 * dm / (8.0 * PI * exp(3.0 * self.ln_r[k + 1]) * rho);
            let (ga, gb) = (shell(a.rho), shell(b.rho));
            rhs[row] = -(1.0 - inner - ga - gb);
            matrix.set(row, i, -3.0 * inner);
            matrix.set(row, j, 3.0 * (inner + ga + gb));
            matrix.set(row, i + 1, ga / a.chi_rho);
            matrix.set(row, j + 1, gb / b.chi_rho);
            matrix.set(row, i + 2, -ga * a.delta);
            matrix.set(row, j + 2, -gb * b.delta);

            // dP/d(m^⅔) = −(3G/8π) m^{4/3}/r⁴, smooth at the centre too.
            let (ca, cb) = (pow(m(k), 1.0 / 3.0), pow(m(k + 1), 1.0 / 3.0));
            let span = dm * (ca + cb) / (ca * ca + ca * cb + cb * cb);
            let pressure_term = |root: f64, x: f64, p: f64| {
                3.0 * G_CGS * span * root * root * root * root / (16.0 * PI * exp(4.0 * x + p))
            };
            let ha = pressure_term(ca, self.ln_r[k], self.ln_p[k]);
            let hb = pressure_term(cb, self.ln_r[k + 1], self.ln_p[k + 1]);
            let dp = self.ln_p[k + 1] - self.ln_p[k];
            rhs[row + 1] = -(dp + ha + hb);
            matrix.set(row + 1, i, -4.0 * ha);
            matrix.set(row + 1, j, -4.0 * hb);
            matrix.set(row + 1, i + 1, -1.0 - ha);
            matrix.set(row + 1, j + 1, 1.0 - hb);

            let (nabla, d, over) = self.gradient(k, physics, sqrt(a.rho * b.rho));
            excess[k] = over;
            rhs[row + 2] = -(self.ln_t[k + 1] - self.ln_t[k] - nabla * dp);
            matrix.set(row + 2, i, -0.5 * d[0] * dp);
            matrix.set(row + 2, j, -0.5 * d[0] * dp);
            matrix.set(row + 2, i + 1, nabla - 0.5 * d[1] * dp);
            matrix.set(row + 2, j + 1, -nabla - 0.5 * d[1] * dp);
            matrix.set(row + 2, i + 2, -1.0 - 0.5 * d[2] * dp);
            matrix.set(row + 2, j + 2, 1.0 - 0.5 * d[2] * dp);
            matrix.set(row + 2, i + 3, -0.5 * d[3] * dp);
            matrix.set(row + 2, j + 3, -0.5 * d[3] * dp);

            let half = 0.5 * dm / SOLAR_LUMINOSITY_ERG;
            rhs[row + 3] = -(self.l[k + 1] - self.l[k] - half * (a.eps + b.eps));
            matrix.set(row + 3, i + 3, -1.0);
            matrix.set(row + 3, j + 3, 1.0);
            matrix.set(row + 3, i + 1, -half * a.eps_p);
            matrix.set(row + 3, j + 1, -half * b.eps_p);
            matrix.set(row + 3, i + 2, -half * a.eps_t);
            matrix.set(row + 3, j + 2, -half * b.eps_t);
        }
        // Surface: black-body luminosity and the Eddington photosphere.
        let last = n - 1;
        let (x, p, t) = (self.ln_r[last], self.ln_p[last], self.ln_t[last]);
        let flux = 4.0 * PI * SIGMA_CGS * exp(2.0 * x + 4.0 * t) / SOLAR_LUMINOSITY_ERG;
        let row = 4 * n - 2;
        let col = 4 * last;
        rhs[row] = -(self.l[last] - flux);
        matrix.set(row, col, -2.0 * flux);
        matrix.set(row, col + 2, -4.0 * flux);
        matrix.set(row, col + 3, 1.0);
        let top = &points[last];
        let ab = &self.abundance[last];
        let kappa = |rho: f64, t: f64| ln(physics.opacity.kappa(rho, t, ab.h1, ab.z()));
        let temperature = exp(t);
        let h = 1.0e-6;
        let k0 = kappa(top.rho, temperature);
        let kp = (kappa(top.rho * (1.0 + h / top.chi_rho), temperature) - k0) / h;
        let kt = (kappa(top.rho * (1.0 - h * top.delta), temperature * (1.0 + h)) - k0) / h;
        rhs[row + 1] = -(p - ln(2.0 * G_CGS * self.mass_g / 3.0) + 2.0 * x + k0);
        matrix.set(row + 1, col, 2.0);
        matrix.set(row + 1, col + 1, 1.0 + kp);
        matrix.set(row + 1, col + 2, kt);
        self.excess = excess;
    }
}

/// The mixing-length gradient (Böhm-Vitense; Kippenhahn & Weigert eq. 7.18) where the layer is unstable.
fn mixing_length(radiative: f64, s: &State, kappa: f64, p: f64, t: f64, g: f64, alpha: f64) -> f64 {
    let scale_height = fmin(p / (s.rho * g), sqrt(p / (G_CGS * s.rho * s.rho)));
    let length = alpha * scale_height;
    let u = 3.0 * RADIATION_A * C_CM * t * t * t
        / (s.c_p * s.rho * s.rho * kappa * length * length)
        * sqrt(8.0 * scale_height / (g * s.delta));
    let excess = radiative - s.grad_ad;
    let mut z = sqrt(u * u + excess);
    for _ in 0..100 {
        let d = z - u;
        let f = d * d * d + 8.0 * u / 9.0 * (z * z - u * u - excess);
        let slope = 3.0 * d * d + 16.0 * u * z / 9.0;
        let step = f / slope;
        z -= step;
        if fabs(step) < 1.0e-14 * z {
            break;
        }
    }
    fmin(z * z - u * u + s.grad_ad, radiative)
}

/// A banded matrix with room for the fill that partial pivoting creates.
struct Banded {
    n: usize,
    kl: usize,
    ku: usize,
    width: usize,
    data: Vec<f64>,
}

impl Banded {
    fn new(n: usize, kl: usize, ku: usize) -> Self {
        let width = 2 * kl + ku + 1;
        Self {
            n,
            kl,
            ku,
            width,
            data: alloc::vec![0.0; n * width],
        }
    }

    fn at(&self, i: usize, j: usize) -> usize {
        i * self.width + j + self.kl - i
    }

    fn set(&mut self, i: usize, j: usize, value: f64) {
        debug_assert!(j + self.kl >= i && j <= i + self.ku);
        let k = self.at(i, j);
        self.data[k] = value;
    }

    /// Gaussian elimination with partial pivoting.
    fn solve(mut self, mut b: Vec<f64>) -> Vec<f64> {
        let n = self.n;
        let reach = self.ku + self.kl;
        for col in 0..n {
            let end = core::cmp::min(col + self.kl, n - 1);
            let mut pivot = col;
            for row in col + 1..=end {
                if fabs(self.data[self.at(row, col)]) > fabs(self.data[self.at(pivot, col)]) {
                    pivot = row;
                }
            }
            let right = core::cmp::min(col + reach, n - 1);
            if pivot != col {
                for j in col..=right {
                    let (a, c) = (self.at(col, j), self.at(pivot, j));
                    self.data.swap(a, c);
                }
                b.swap(col, pivot);
            }
            let lead = self.data[self.at(col, col)];
            for row in col + 1..=end {
                let factor = self.data[self.at(row, col)] / lead;
                if factor == 0.0 {
                    continue;
                }
                for j in col..=right {
                    let value = self.data[self.at(col, j)];
                    let k = self.at(row, j);
                    self.data[k] -= factor * value;
                }
                b[row] -= factor * b[col];
            }
        }
        let mut x = alloc::vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = b[i];
            let last = core::cmp::min(i + reach, n - 1);
            for (j, &xj) in x.iter().enumerate().take(last + 1).skip(i + 1) {
                sum -= self.data[self.at(i, j)] * xj;
            }
            x[i] = sum / self.data[self.at(i, i)];
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mesh runs monotonically from the centre to the photosphere.
    #[test]
    fn the_mesh_is_monotone_and_resolves_both_ends() {
        let (q, u) = mesh(1000);
        assert!(q.windows(2).all(|w| w[1] > w[0]));
        assert!(u.windows(2).all(|w| w[1] < w[0]));
        assert_eq!((q[999], u[999]), (1.0, 0.0));
        let outer = u.iter().filter(|&&v| v < 1.0e-4).count();
        assert!(outer > 80, "{outer}");
    }

    /// The banded solver against a dense system with a known answer.
    #[test]
    fn the_banded_solver_inverts_a_pentadiagonal_system() {
        let n = 12;
        let mut matrix = Banded::new(n, 2, 2);
        let exact: Vec<f64> = (0..n).map(|i| 1.0 + 0.5 * i as f64).collect();
        let mut rhs = alloc::vec![0.0; n];
        for (i, row) in rhs.iter_mut().enumerate() {
            let first = i.saturating_sub(2);
            let last = core::cmp::min(i + 2, n - 1);
            for (j, &known) in exact.iter().enumerate().take(last + 1).skip(first) {
                // A small diagonal forces pivoting.
                let v = if i == j {
                    1.0e-3
                } else {
                    1.0 + 0.1 * (i * 3 + j) as f64
                };
                matrix.set(i, j, v);
                *row += v * known;
            }
        }
        let x = matrix.solve(rhs);
        for (got, want) in x.iter().zip(&exact) {
            assert!(helicity_dmath::fabs(got - want) < 1.0e-9, "{got} {want}");
        }
    }
}
