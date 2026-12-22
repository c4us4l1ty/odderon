//! The Sun from its mass and initial composition: a zero-age main-sequence model, then steps of burning,
//! diffusion, convective mixing and structure up to the present age.
//!
//! What is chosen rather than derived: the initial helium and metal fractions and the mixing length, which every
//! standard solar model tunes to the Sun's luminosity, radius and surface `Z/X` (see [`calibrate`]).

use alloc::vec::Vec;

use crate::burning::Abundance;
use crate::diffusion::{velocities, Gradients};
use crate::star::Shell;
use crate::structure::{History, Physics, Star, StructureError, SOLAR_MASS_G, SOLAR_RADIUS_CM};
use helicity_dmath::{exp, fabs, fmax, ln, sqrt, PI};

/// One Julian year, s.
pub const YEAR_S: f64 = 3.155_76e7;
/// The age of the solar system, yr (calcium–aluminium inclusions, Connelly et al. 2012).
pub const SOLAR_AGE_YR: f64 = 4.567e9;
/// Time spent contracting before the zero-age main sequence, yr (not modelled).
pub const PRE_MAIN_SEQUENCE_YR: f64 = 4.0e7;
/// The present surface `Z/X` of Grevesse & Sauval (1998).
pub const GS98_SURFACE_Z_OVER_X: f64 = 0.0231;
/// How long the zero-age model has burnt its mixture, yr.
const ZERO_AGE_BURN_YR: f64 = 1.0e7;
/// ³He mass fraction on the zero-age main sequence: protosolar ³He plus burnt deuterium (Geiss & Gloeckler 2003).
const INITIAL_HE3: f64 = 7.6e-5;

/// The three tuned numbers.
#[derive(Clone, Copy, Debug)]
pub struct Initial {
    /// Initial helium mass fraction.
    pub y: f64,
    /// Initial metal mass fraction.
    pub z: f64,
    /// Mixing length in pressure scale heights.
    pub alpha: f64,
}

/// Mesh and time resolution.
#[derive(Clone, Copy, Debug)]
pub struct Resolution {
    /// Mesh points.
    pub points: usize,
    /// The first step, yr.
    pub first_step_yr: f64,
    /// Each step is this many times the last, up to `max_step_yr`.
    pub growth: f64,
    /// The longest step, yr.
    pub max_step_yr: f64,
}

impl Resolution {
    /// Fine enough that halving every step and doubling the mesh moves L and the fluxes by well under 1 %.
    pub const STANDARD: Resolution = Resolution {
        points: 700,
        first_step_yr: 1.0e6,
        growth: 1.6,
        max_step_yr: 3.0e8,
    };
}

/// The Sun as evolved.
#[derive(Clone)]
pub struct Sun {
    /// The present-day model.
    pub star: Star,
    /// Time steps taken.
    pub steps: usize,
    /// The initial conditions it grew from.
    pub initial: Initial,
}

impl Sun {
    /// Luminosity, `L☉`.
    pub fn luminosity(&self) -> f64 {
        self.star.luminosity()
    }

    /// Radius, `R☉`.
    pub fn radius(&self) -> f64 {
        self.star.radius_cm() / SOLAR_RADIUS_CM
    }

    /// Surface mass fractions of hydrogen, helium and metals.
    pub fn surface(&self) -> (f64, f64, f64) {
        let a = self.star.abundance[self.star.abundance.len() - 1];
        (a.h1, a.he3 + a.he4, a.z())
    }

    /// The radius at the base of the convective envelope, in units of the stellar radius.
    pub fn convection_zone_base(&self) -> f64 {
        let star = &self.star;
        let base = envelope_base(star);
        let r = |k: usize| exp(star.ln_r[k]);
        if base == 0 || base + 1 >= star.q.len() {
            return r(base) / star.radius_cm();
        }
        // Where ∇rad − ∇ad crosses zero between the midpoints either side.
        let (below, above) = (star.excess[base - 1], star.excess[base]);
        let mid_below = 0.5 * (r(base - 1) + r(base));
        let mid_above = 0.5 * (r(base) + r(base + 1));
        let f = fmax(-below, 0.0) / fmax(above - below, 1.0e-30);
        (mid_below + f * (mid_above - mid_below)) / star.radius_cm()
    }

    /// The model as the SI shells [`crate::star`] and [`crate::neutrino`] burn and watch.
    pub fn shells(&self) -> Vec<Shell> {
        let star = &self.star;
        let r_total = star.radius_cm();
        (0..star.q.len())
            .map(|k| {
                let t = exp(star.ln_t[k]);
                let mut shell = star.abundance[k].shell(star.rho[k], t);
                shell.r_m = exp(star.ln_r[k]) * 0.01;
                shell.r_frac = exp(star.ln_r[k]) / r_total;
                shell.enclosed_mass_kg = star.q[k] * star.mass_g * 1.0e-3;
                shell.pressure_pa = exp(star.ln_p[k]) * 0.1;
                shell
            })
            .collect()
    }
}

/// A homogeneous star in thermal equilibrium.
///
/// # Errors
///
/// [`StructureError`] if the structure does not converge.
pub fn zams(physics: &Physics, initial: Initial, points: usize) -> Result<Star, StructureError> {
    let x = 1.0 - initial.y - initial.z;
    let abundance = Abundance::solar_mixture(x, INITIAL_HE3, initial.y - INITIAL_HE3, initial.z);
    let mut star = Star::guess(points, SOLAR_MASS_G, 0.9 * SOLAR_RADIUS_CM, 0.75, abundance);
    let mut burnt = star.abundance.clone();
    // ³He reaches equilibrium in the core within a few million years: burn the initial mixture that long, at the
    // structure it makes, until the two agree.
    for _ in 0..3 {
        star.abundance = burnt;
        star.solve(physics, None, 200)?;
        burnt = alloc::vec![abundance; points];
        for (k, a) in burnt.iter_mut().enumerate() {
            physics
                .rates
                .burn(star.rho[k], exp(star.ln_t[k]), a, ZERO_AGE_BURN_YR * YEAR_S);
        }
        let mut mixed = star.clone();
        mixed.abundance = burnt;
        mix(&mut mixed);
        burnt = mixed.abundance;
    }
    Ok(star)
}

/// Evolve the Sun from the zero-age main sequence to the present.
///
/// # Errors
///
/// [`StructureError`] if any step's structure does not converge.
pub fn evolve(
    physics: &Physics,
    initial: Initial,
    resolution: &Resolution,
) -> Result<Sun, StructureError> {
    let mut star = zams(physics, initial, resolution.points)?;
    let age = (SOLAR_AGE_YR - PRE_MAIN_SEQUENCE_YR) * YEAR_S;
    let mut time = 0.0;
    let mut dt = resolution.first_step_yr * YEAR_S;
    let mut steps = 0;
    while time < age * (1.0 - 1.0e-12) {
        let left = age - time;
        let step = if left < 1.5 * dt { left } else { dt };
        let predicted = advance(physics, &star, &star, step)?;
        star = advance(physics, &star, &predicted, step)?;
        time += step;
        steps += 1;
        dt = fmax(dt, step);
        dt = helicity_dmath::fmin(dt * resolution.growth, resolution.max_step_yr * YEAR_S);
    }
    Ok(Sun {
        star,
        steps,
        initial,
    })
}

/// One step: composition from `old`, burnt at the mean of the two states, diffused and mixed, then the structure
/// solved with the gravitational energy released since `old`.
fn advance(physics: &Physics, old: &Star, trial: &Star, dt: f64) -> Result<Star, StructureError> {
    let mut next = trial.clone();
    next.abundance = old.abundance.clone();
    for k in 0..next.q.len() {
        let rho = sqrt(old.rho[k] * trial.rho[k]);
        let t = exp(0.5 * (old.ln_t[k] + trial.ln_t[k]));
        physics.rates.burn(rho, t, &mut next.abundance[k], dt);
    }
    diffuse(&mut next, dt);
    mix(&mut next);
    let he3: Vec<f64> = old.abundance.iter().map(|a| a.he3).collect();
    let history = History {
        ln_p: &old.ln_p,
        ln_t: &old.ln_t,
        he3: &he3,
        dt_s: dt,
    };
    next.solve(physics, Some(&history), 60)?;
    Ok(next)
}

/// The mass of the cell around each point, g.
fn cells(star: &Star) -> Vec<f64> {
    let n = star.q.len();
    let mut mass = alloc::vec![0.0; n];
    mass[0] = star.q[0] * star.mass_g;
    for k in 0..n - 1 {
        let half = 0.5 * star.interval_mass(k);
        mass[k] += half;
        mass[k + 1] += half;
    }
    mass
}

/// The lowest point of the convective envelope (the top point if there is none).
fn envelope_base(star: &Star) -> usize {
    let n = star.q.len();
    let mut k = 0;
    while k < n - 1 {
        if star.q[k] > 0.6 && star.excess[k] > 0.0 {
            let mut end = k;
            let mut mass = 0.0;
            while end < n - 1 && star.excess[end] > 0.0 {
                mass += star.interval_mass(end);
                end += 1;
            }
            if mass > 0.5 * star.mass_g * star.u[k] {
                return k;
            }
            k = end;
        } else {
            k += 1;
        }
    }
    n - 1
}

/// Homogenize every convective region (and everything above the base of the envelope).
fn mix(star: &mut Star) {
    let n = star.q.len();
    let mass = cells(star);
    let base = envelope_base(star);
    let mut k = 0;
    while k < base {
        if star.excess[k] > 0.0 {
            let mut end = k;
            while end < base && star.excess[end] > 0.0 {
                end += 1;
            }
            average(&mut star.abundance[k..=end], &mass[k..=end]);
            k = end + 1;
        } else {
            k += 1;
        }
    }
    average(&mut star.abundance[base..n], &mass[base..n]);
}

fn average(cells: &mut [Abundance], mass: &[f64]) {
    let mut total = [0.0; 9];
    let mut weight = 0.0;
    for (a, &m) in cells.iter().zip(mass) {
        let values = [
            a.h1, a.he3, a.he4, a.c12, a.c13, a.n14, a.n15, a.o16, a.rest,
        ];
        for (t, v) in total.iter_mut().zip(values) {
            *t += m * v;
        }
        weight += m;
    }
    let [h1, he3, he4, c12, c13, n14, n15, o16, rest] = total.map(|t| t / weight);
    let mixed = Abundance {
        h1,
        he3,
        he4,
        c12,
        c13,
        n14,
        n15,
        o16,
        rest,
    };
    cells.fill(mixed);
}

/// Settling and thermal diffusion over `dt`, implicit in each species' own concentration gradient. The envelope
/// above its base is one well-mixed cell.
fn diffuse(star: &mut Star, dt: f64) {
    let base = envelope_base(star);
    if base == 0 || base >= star.q.len() {
        return;
    }
    let mut mass = cells(star);
    mass.truncate(base + 1);
    mass[base] = cells(star)[base..].iter().sum();
    let x: Vec<f64> = (0..=base).map(|k| star.abundance[k].h1).collect();
    let z: Vec<f64> = (0..=base).map(|k| star.abundance[k].z()).collect();
    // Outward flux through interface i: F = P_i + c_i (X_i − X_{i+1}).
    let mut flux = [Vec::with_capacity(base), Vec::with_capacity(base)];
    let mut implicit = [Vec::with_capacity(base), Vec::with_capacity(base)];
    for i in 0..base {
        let (r0, r1) = (exp(star.ln_r[i]), exp(star.ln_r[i + 1]));
        let dr = r1 - r0;
        let rho = sqrt(star.rho[i] * star.rho[i + 1]);
        let (a, b) = (&star.abundance[i], &star.abundance[i + 1]);
        let he = |a: &Abundance| a.he3 + a.he4;
        let mean = [
            0.5 * (a.h1 + b.h1),
            0.5 * (he(a) + he(b)),
            0.5 * (a.z() + b.z()),
        ];
        let jump = [b.h1 - a.h1, he(b) - he(a), b.z() - a.z()];
        let gradients = Gradients {
            rho,
            t: exp(0.5 * (star.ln_t[i] + star.ln_t[i + 1])),
            x: mean,
            dln_rho: (ln(star.rho[i + 1]) - ln(star.rho[i])) / dr,
            dln_t: (star.ln_t[i + 1] - star.ln_t[i]) / dr,
            dln_x: [
                jump[0] / mean[0] / dr,
                jump[1] / mean[1] / dr,
                jump[2] / mean[2] / dr,
            ],
        };
        let w = velocities(&gradients);
        let r = 0.5 * (r0 + r1);
        let g = 4.0 * PI * r * r * rho;
        // The diffusion coefficient of each species' own gradient, by perturbing it (the system is linear).
        let h = 1.0e-10;
        let mut hydrogen = gradients;
        hydrogen.dln_x[0] += h;
        hydrogen.dln_x[1] -= h * mean[0] / mean[1];
        let mut metals = gradients;
        metals.dln_x[2] += h;
        let d = [
            fmax(-(velocities(&hydrogen)[0] - w[0]) / h, 0.0),
            fmax(-(velocities(&metals)[2] - w[2]) / h, 0.0),
        ];
        for (s, (species, component)) in [(&x, 0), (&z, 2)].into_iter().enumerate() {
            let c = g * d[s] / dr;
            let explicit = g * mean[component] * w[component];
            flux[s].push(explicit + c * (species[i + 1] - species[i]));
            implicit[s].push(c);
        }
    }
    let solved: [Vec<f64>; 2] = [0, 1].map(|s| {
        let species = if s == 0 { &x } else { &z };
        tridiagonal(&mass, species, &flux[s], &implicit[s], dt)
    });
    for k in 0..star.q.len() {
        let cell = core::cmp::min(k, base);
        let a = &mut star.abundance[k];
        let (h, metals) = (solved[0][cell], solved[1][cell]);
        let scale = metals / a.z();
        a.c12 *= scale;
        a.c13 *= scale;
        a.n14 *= scale;
        a.n15 *= scale;
        a.o16 *= scale;
        a.rest *= scale;
        a.h1 = h;
        a.he4 = 1.0 - h - a.he3 - metals;
    }
}

/// Solve `μ_k (X_k − X_k⁰)/dt = F_{k−1} − F_k` with `F_i = P_i + c_i (X_i − X_{i+1})`.
fn tridiagonal(mass: &[f64], old: &[f64], p: &[f64], c: &[f64], dt: f64) -> Vec<f64> {
    let n = mass.len();
    let mut diagonal = alloc::vec![0.0; n];
    let mut rhs = alloc::vec![0.0; n];
    for k in 0..n {
        let storage = mass[k] / dt;
        let (mut d, mut b) = (storage, storage * old[k]);
        if k > 0 {
            d += c[k - 1];
            b += p[k - 1];
        }
        if k < n - 1 {
            d += c[k];
            b -= p[k];
        }
        diagonal[k] = d;
        rhs[k] = b;
    }
    // Thomas: sub- and super-diagonal are both −c.
    for k in 1..n {
        let factor = -c[k - 1] / diagonal[k - 1];
        diagonal[k] += factor * c[k - 1];
        rhs[k] -= factor * rhs[k - 1];
    }
    let mut out = alloc::vec![0.0; n];
    out[n - 1] = rhs[n - 1] / diagonal[n - 1];
    for k in (0..n - 1).rev() {
        out[k] = (rhs[k] + c[k] * out[k + 1]) / diagonal[k];
    }
    out
}

/// What [`calibrate`] tunes the model to.
#[derive(Clone, Copy, Debug)]
pub struct Targets {
    /// `L/L☉`.
    pub luminosity: f64,
    /// `R/R☉`.
    pub radius: f64,
    /// Surface `Z/X`.
    pub z_over_x: f64,
}

impl Targets {
    /// The present Sun.
    pub const SUN: Targets = Targets {
        luminosity: 1.0,
        radius: 1.0,
        z_over_x: GS98_SURFACE_Z_OVER_X,
    };

    fn miss(&self, sun: &Sun) -> [f64; 3] {
        let (x, _, z) = sun.surface();
        [
            ln(sun.luminosity() / self.luminosity),
            ln(sun.radius() / self.radius),
            ln(z / x / self.z_over_x),
        ]
    }
}

/// How closely [`calibrate`] meets `L`, `R` and `Z/X`, relative. The last is loose because the envelope's base moves
/// in mesh steps (noise of 2×10⁻⁴), far inside the few per cent the measurement itself is known to.
pub const TOLERANCES: [f64; 3] = [2.0e-5, 2.0e-5, 1.0e-3];

/// Tune `(Y, ln Z, α)` by Broyden's method, from `first` and the rough derivatives of a solar model, until every
/// target is met to [`TOLERANCES`]. Returns the model and the number of evolutions run.
///
/// # Errors
///
/// [`StructureError`] if a model fails to converge or the tuning does not reach [`TOLERANCES`] in 20 evolutions.
pub fn calibrate(
    physics: &mut Physics,
    targets: &Targets,
    first: Initial,
    resolution: &Resolution,
) -> Result<(Sun, usize), StructureError> {
    // Rough ∂(ln L, ln R, ln Z/X) / ∂(Y, ln Z, α) for a solar model. Broyden's update corrects them, so they
    // change how many evolutions the tuning takes, not where it ends.
    let mut jacobian = [[8.0, -0.4, 0.0], [2.0, -0.05, -0.15], [0.5, 1.02, 0.0]];
    let mut p = [first.y, ln(first.z), first.alpha];
    let mut run = |p: [f64; 3]| {
        let initial = Initial {
            y: p[0],
            z: exp(p[1]),
            alpha: p[2],
        };
        physics.alpha = initial.alpha;
        evolve(physics, initial, resolution)
    };
    let mut sun = run(p)?;
    let mut miss = targets.miss(&sun);
    for evolutions in 1..20 {
        if miss.iter().zip(TOLERANCES).all(|(&m, t)| fabs(m) < t) {
            return Ok((sun, evolutions));
        }
        let step = solve3(jacobian, miss);
        let mut next = p;
        for i in 0..3 {
            next[i] -= step[i];
        }
        sun = run(next)?;
        let new_miss = targets.miss(&sun);
        // Broyden's rank-one update: J += (Δf − J Δp) Δpᵀ / (Δpᵀ Δp).
        let dp = [next[0] - p[0], next[1] - p[1], next[2] - p[2]];
        let norm = dp.iter().map(|v| v * v).sum::<f64>();
        for i in 0..3 {
            let predicted: f64 = (0..3).map(|j| jacobian[i][j] * dp[j]).sum();
            let error = new_miss[i] - miss[i] - predicted;
            for (entry, step) in jacobian[i].iter_mut().zip(dp) {
                *entry += error * step / norm;
            }
        }
        p = next;
        miss = new_miss;
    }
    Err(StructureError::NoConvergence(
        miss.iter().fold(0.0, |a, &m| fmax(a, fabs(m))),
    ))
}

/// Cramer's rule.
fn solve3(a: [[f64; 3]; 3], b: [f64; 3]) -> [f64; 3] {
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(a);
    let mut out = [0.0; 3];
    for (j, slot) in out.iter_mut().enumerate() {
        let mut m = a;
        for i in 0..3 {
            m[i][j] = b[i];
        }
        *slot = det(m) / d;
    }
    out
}
