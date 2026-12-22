//! M5, the surface: sunlight in, heat conducted through the ground, temperature out, Planck radiation out.
//!
//! One column of regolith, explicit finite volume, with a radiating surface node solved by Newton's method.
//! Lunar properties: Hayne et al. (JGR Planets 122, 2371, 2017), as implemented in `phayne/heat1d` (MIT).
//!
//! Three resolutions that agree on what they share — the energy budget:
//! 1. far: [`equilibrium_temperature_k`], a whole body's disk average from [`Regolith::bond_albedo`], O(1);
//! 2. near: one [`Cycle`], the periodic steady state of a column, tabulated once and looked up thereafter;
//! 3. local: the column itself, stepped in time.

use crate::star::STEFAN_BOLTZMANN;
use helicity_dmath::{acos, cos, exp, fmax, fmin, ipow, ln, sin, sqrt, PI};
use helicity_units::constants::{C, H, K_B};

/// Cells below the surface node; 4 mm thick at the top, each 15% thicker than the one above (1.7 m in all).
pub const LAYERS: usize = 30;
/// Surface samples kept per period.
pub const SAMPLES: usize = 96;
/// The lunar solar day, s.
pub const LUNAR_DAY_S: f64 = 29.530_59 * 86_400.0;

/// Depth-dependent regolith.
#[derive(Clone, Copy, Debug)]
pub struct Regolith {
    /// Density at the surface and at depth, kg m⁻³.
    pub density: (f64, f64),
    /// Solid conductivity at the surface and at depth, W m⁻¹ K⁻¹.
    pub conductivity: (f64, f64),
    /// e-folding depth of both transitions, m.
    pub scale_m: f64,
    /// Radiative conductivity parameter χ: `K = K_c (1 + χ (T/350)³)`.
    pub chi: f64,
    /// Albedo `A(i) = A₀ + a (i/45°)³ + b (i/90°)⁸` at incidence `i`: `(A₀, a, b)`.
    pub albedo: (f64, f64, f64),
    /// Infrared emissivity.
    pub emissivity: f64,
    /// Internal heat flow, W m⁻².
    pub geothermal_w_m2: f64,
}

/// The global lunar regolith of Hayne et al. 2017.
pub const LUNAR: Regolith = Regolith {
    density: (1100.0, 1800.0),
    conductivity: (7.4e-4, 3.4e-3),
    scale_m: 0.07,
    chi: 2.7,
    albedo: (0.12, 0.06, 0.25),
    emissivity: 0.95,
    geothermal_w_m2: 0.018,
};

/// Lunar regolith heat capacity, J kg⁻¹ K⁻¹ (Hemingway et al. 1973; Ledlow et al. 1992).
pub fn heat_capacity(t: f64) -> f64 {
    -3.6125 + t * (2.7431 + t * (2.3616e-3 + t * (-1.234e-5 + t * 8.9093e-9)))
}

impl Regolith {
    /// Density at depth `z`.
    pub fn density_at(&self, z: f64) -> f64 {
        let (top, deep) = self.density;
        deep - (deep - top) * exp(-z / self.scale_m)
    }

    /// Conductivity at depth `z` and temperature `t`.
    pub fn conductivity_at(&self, z: f64, t: f64) -> f64 {
        let (top, deep) = self.conductivity;
        let (rho_top, rho_deep) = self.density;
        let solid = deep - (deep - top) * (rho_deep - self.density_at(z)) / (rho_deep - rho_top);
        solid * (1.0 + self.chi * ipow(t / 350.0, 3))
    }

    /// Albedo at incidence angle `i` (radians).
    pub fn albedo_at(&self, i: f64) -> f64 {
        let (a0, a, b) = self.albedo;
        fmin(
            a0 + a * ipow(i / (PI / 4.0), 3) + b * ipow(i / (PI / 2.0), 8),
            1.0,
        )
    }

    /// The fraction of sunlight a whole lit hemisphere reflects: `2∫₀^{π/2} A(i) cos i sin i di`.
    pub fn bond_albedo(&self) -> f64 {
        const N: usize = 200;
        let h = PI / 2.0 / N as f64;
        (0..N)
            .map(|k| {
                let i = h * (k as f64 + 0.5);
                2.0 * self.albedo_at(i) * cos(i) * sin(i) * h
            })
            .sum()
    }
}

/// The far resolution: the temperature at which a fast rotator's disk average radiates what it absorbs.
pub fn equilibrium_temperature_k(irradiance_w_m2: f64, albedo: f64, emissivity: f64) -> f64 {
    sqrt(sqrt(
        (1.0 - albedo) * irradiance_w_m2 / (4.0 * emissivity * STEFAN_BOLTZMANN),
    ))
}

/// Temperatures of one column: `[0]` the surface node, `[1..=LAYERS]` the cells.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    /// Kelvin.
    pub t: [f64; LAYERS + 1],
    thickness: [f64; LAYERS + 1],
    depth: [f64; LAYERS + 1],
    /// Downward heat flux below each node in the last step, W m⁻², and the resistance it crossed, K m² W⁻¹.
    down: [f64; LAYERS + 1],
    resistance: [f64; LAYERS + 1],
}

impl Column {
    /// A column at a uniform temperature.
    pub fn new(t: f64) -> Column {
        let mut thickness = [0.0; LAYERS + 1];
        let mut depth = [0.0; LAYERS + 1];
        let mut top = 0.0;
        let mut dz = 0.004;
        for i in 1..=LAYERS {
            thickness[i] = dz;
            depth[i] = top + 0.5 * dz;
            top += dz;
            dz *= 1.15;
        }
        Column {
            t: [t; LAYERS + 1],
            thickness,
            depth,
            down: [0.0; LAYERS + 1],
            resistance: [0.0; LAYERS + 1],
        }
    }

    /// Advance by `dt` seconds with `absorbed` W m⁻² falling on the surface; returns the W m⁻² radiated.
    /// Stable for `dt` below about 1000 s with lunar properties.
    pub fn step(&mut self, ground: &Regolith, absorbed: f64, dt: f64) -> f64 {
        let mut k = [0.0; LAYERS + 1];
        for (i, k) in k.iter_mut().enumerate().skip(1) {
            *k = ground.conductivity_at(self.depth[i], self.t[i]);
        }
        for i in 1..LAYERS {
            self.resistance[i] =
                0.5 * (self.thickness[i] / k[i] + self.thickness[i + 1] / k[i + 1]);
            self.down[i] = (self.t[i] - self.t[i + 1]) / self.resistance[i];
        }
        // Surface: εσT⁴ + G (T − T₁) = absorbed.
        let g = k[1] / (0.5 * self.thickness[1]);
        let es = ground.emissivity * STEFAN_BOLTZMANN;
        let mut ts = self.t[0];
        for _ in 0..30 {
            let f = es * ts * ts * ts * ts + g * (ts - self.t[1]) - absorbed;
            let change = f / (4.0 * es * ts * ts * ts + g);
            ts -= change;
            if change < 1.0e-6 && change > -1.0e-6 {
                break;
            }
        }
        self.t[0] = ts;
        self.down[0] = g * (ts - self.t[1]);
        self.down[LAYERS] = -ground.geothermal_w_m2;
        for i in 1..=LAYERS {
            let capacity =
                ground.density_at(self.depth[i]) * heat_capacity(self.t[i]) * self.thickness[i];
            self.t[i] += dt * (self.down[i - 1] - self.down[i]) / capacity;
        }
        es * ts * ts * ts * ts
    }
}

/// The periodic steady state of a column: the near resolution.
#[derive(Clone, Copy, Debug)]
pub struct Cycle {
    /// Surface temperature at phase `k / SAMPLES` from local midnight, K.
    pub surface_k: [f64; SAMPLES],
    /// Mean sunlight absorbed over the period, W m⁻².
    pub absorbed_w_m2: f64,
    /// Mean infrared emitted over the period, W m⁻².
    pub emitted_w_m2: f64,
    /// Mean temperature over the period at each node (`[0]` the surface), K.
    pub mean_k: [f64; LAYERS + 1],
    depth: [f64; LAYERS + 1],
}

impl Cycle {
    /// Surface temperature at time `t_s` after local midnight, linearly interpolated.
    pub fn temperature_at(&self, t_s: f64, period_s: f64) -> f64 {
        let phase = t_s / period_s;
        let x = (phase - floor(phase)) * SAMPLES as f64;
        let i = x as usize % SAMPLES;
        let f = x - floor(x);
        self.surface_k[i] + f * (self.surface_k[(i + 1) % SAMPLES] - self.surface_k[i])
    }

    /// The period's mean temperature at depth `z_m`, linear between nodes: what a room dug there would sit at.
    pub fn mean_at_depth(&self, z_m: f64) -> f64 {
        let i = (1..LAYERS)
            .find(|&i| self.depth[i] >= z_m)
            .unwrap_or(LAYERS);
        let (above, below) = (self.depth[i - 1], self.depth[i]);
        let f = fmin(fmax((z_m - above) / (below - above), 0.0), 1.0);
        self.mean_k[i - 1] + f * (self.mean_k[i] - self.mean_k[i - 1])
    }

    /// Hottest sample.
    pub fn max_k(&self) -> f64 {
        self.surface_k.iter().fold(0.0, |a, &b| fmax(a, b))
    }

    /// Coldest sample.
    pub fn min_k(&self) -> f64 {
        self.surface_k
            .iter()
            .fold(f64::INFINITY, |a, &b| fmin(a, b))
    }
}

/// `⌊x⌋` for the phases here (|x| well inside `i64`).
fn floor(x: f64) -> f64 {
    let t = x as i64 as f64;
    if t > x {
        t - 1.0
    } else {
        t
    }
}

/// Sunlight absorbed at phase `phase` (0 = midnight) at latitude `latitude` (radians), Sun on the equator.
pub fn absorbed_w_m2(ground: &Regolith, irradiance: f64, latitude: f64, phase: f64) -> f64 {
    let mu = cos(latitude) * cos(2.0 * PI * (phase - 0.5));
    if mu <= 0.0 {
        return 0.0;
    }
    (1.0 - ground.albedo_at(acos(fmin(mu, 1.0)))) * irradiance * mu
}

/// Run a column for `periods` rotations from `start_k` and record the last one. `steps` per period is rounded up
/// to a multiple of [`SAMPLES`]; keep the resulting time step below the stability limit of [`Column::step`].
///
/// Layers below a few centimetres take years to settle, far more periods than is worth stepping. After each period
/// (from the third) they are moved to where the period's mean fluxes say they belong: in the periodic steady state
/// the mean downward flux across every depth is minus the internal heat flow.
pub fn diurnal_cycle(
    ground: &Regolith,
    irradiance: f64,
    latitude: f64,
    period_s: f64,
    start_k: f64,
    periods: usize,
    steps: usize,
) -> Cycle {
    let mut column = Column::new(start_k);
    // A whole number of steps per sample, at least one, so that sample `k` is taken at phase `k / SAMPLES`.
    let per_sample = if steps > SAMPLES {
        steps.div_ceil(SAMPLES)
    } else {
        1
    };
    let steps = per_sample * SAMPLES;
    let dt = period_s / steps as f64;
    let mut cycle = Cycle {
        surface_k: [0.0; SAMPLES],
        absorbed_w_m2: 0.0,
        emitted_w_m2: 0.0,
        mean_k: [0.0; LAYERS + 1],
        depth: column.depth,
    };
    for period in 0..periods {
        let last = period + 1 == periods;
        let mut down = [0.0; LAYERS + 1];
        let mut resistance = [0.0; LAYERS + 1];
        for n in 0..steps {
            let absorbed = absorbed_w_m2(ground, irradiance, latitude, n as f64 / steps as f64);
            let emitted = column.step(ground, absorbed, dt);
            for i in 0..=LAYERS {
                down[i] += column.down[i] / steps as f64;
                resistance[i] += column.resistance[i] / steps as f64;
            }
            if last {
                cycle.absorbed_w_m2 += absorbed / steps as f64;
                cycle.emitted_w_m2 += emitted / steps as f64;
                for (mean, t) in cycle.mean_k.iter_mut().zip(column.t) {
                    *mean += t / steps as f64;
                }
                if n % per_sample == 0 {
                    cycle.surface_k[n / per_sample] = column.t[0];
                }
            }
        }
        if period >= 2 && !last {
            let mut shift = 0.0;
            for j in 2..=LAYERS {
                if column.depth[j - 1] > 0.1 {
                    shift += (down[j - 1] + ground.geothermal_w_m2) * resistance[j - 1];
                }
                column.t[j] += shift;
            }
        }
    }
    cycle
}

/// Blackbody spectral radiance `B_λ(T)`, W m⁻³ sr⁻¹.
pub fn planck_radiance(t: f64, wavelength_m: f64) -> f64 {
    let x = H * C / (wavelength_m * K_B * t);
    2.0 * H * C * C / ipow(wavelength_m, 5) / (exp(x) - 1.0)
}

/// The temperature whose blackbody radiance at `wavelength_m` is `radiance`.
pub fn brightness_temperature_k(radiance: f64, wavelength_m: f64) -> f64 {
    let a = 2.0 * H * C * C / ipow(wavelength_m, 5);
    H * C / (wavelength_m * K_B * ln(1.0 + a / radiance))
}
