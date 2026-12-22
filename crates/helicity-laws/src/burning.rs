//! Hydrogen burning inside an evolving star: tabulated `⟨σv⟩` for the channels of [`crate::fusion`], the energy
//! they release, and the composition change over a time step (extrapolated backward Euler, so fast nuclei sit at
//! equilibrium however long the step).

use alloc::vec::Vec;

use crate::eos::{Mass, A_H1, A_HE3, A_HE4, GS98_METALS, M_U_G};
use crate::fusion::{self, Channel};
use crate::star::{self, Shell};
use helicity_dmath::{exp, fmax, ln, sqrt};
use helicity_units::constants::ATOMIC_MASS_UNIT;
use helicity_units::isotope::{C12, C13, N14, N15, O16};

/// Mass fractions of the nuclei the network follows; `rest` is every other metal.
#[derive(Clone, Copy, Debug, Default)]
pub struct Abundance {
    /// ¹H.
    pub h1: f64,
    /// ³He.
    pub he3: f64,
    /// ⁴He.
    pub he4: f64,
    /// ¹²C.
    pub c12: f64,
    /// ¹³C.
    pub c13: f64,
    /// ¹⁴N.
    pub n14: f64,
    /// ¹⁵N.
    pub n15: f64,
    /// ¹⁶O.
    pub o16: f64,
    /// Every other metal.
    pub rest: f64,
}

/// Terrestrial isotopic shares by mass of carbon, nitrogen and oxygen (IUPAC).
const C12_SHARE: f64 = 0.988_4;
const N14_SHARE: f64 = 0.996_1;
const O16_SHARE: f64 = 0.997_3;

/// Nuclei, electrons and `Z(Z+1)` per gram of the metals that are not C, N or O, in moles.
const fn rest_moments() -> (f64, f64, f64) {
    let (mut mass, mut nuclei, mut electrons, mut charges) = (0.0, 0.0, 0.0, 0.0);
    let mut i = 3;
    while i < GS98_METALS.len() {
        let (z, a, x) = GS98_METALS[i];
        mass += x;
        nuclei += x / a;
        electrons += z * x / a;
        charges += z * (z + 1.0) * x / a;
        i += 1;
    }
    (nuclei / mass, electrons / mass, charges / mass)
}

impl Abundance {
    /// Hydrogen `h`, ³He `he3`, ⁴He `he4` and metals `z` in the GS98 mixture.
    pub fn solar_mixture(h: f64, he3: f64, he4: f64, z: f64) -> Self {
        let c = z * GS98_METALS[0].2;
        let n = z * GS98_METALS[1].2;
        let o = z * GS98_METALS[2].2;
        Self {
            h1: h,
            he3,
            he4,
            c12: c * C12_SHARE,
            c13: c * (1.0 - C12_SHARE),
            n14: n * N14_SHARE,
            n15: n * (1.0 - N14_SHARE),
            o16: o * O16_SHARE,
            rest: z - c - n - o * O16_SHARE,
        }
    }

    /// The metal mass fraction.
    pub fn z(&self) -> f64 {
        self.c12 + self.c13 + self.n14 + self.n15 + self.o16 + self.rest
    }

    /// The composition the equation of state sees.
    pub fn mass(&self) -> Mass {
        Mass {
            h: self.h1,
            he3: self.he3,
            he4: self.he4,
            z: self.z(),
        }
    }

    /// Every mass fraction scaled so that they sum to one.
    pub fn normalize(&mut self) {
        let total = self.h1 + self.he3 + self.he4 + self.z();
        let k = 1.0 / total;
        for x in [
            &mut self.h1,
            &mut self.he3,
            &mut self.he4,
            &mut self.c12,
            &mut self.c13,
            &mut self.n14,
            &mut self.n15,
            &mut self.o16,
            &mut self.rest,
        ] {
            *x *= k;
        }
    }

    /// The nuclear network's shell at density `rho` (g cm⁻³) and temperature `t`, SI number densities.
    pub fn shell(&self, rho: f64, t: f64) -> Shell {
        let unit = rho * 1000.0 / ATOMIC_MASS_UNIT.value();
        let mut shell = Shell {
            t_k: t,
            rho: rho * 1000.0,
            ..Shell::default()
        };
        let mut add = |x: f64, z: f64, a: f64| {
            let n = unit * x / a;
            shell.ions += n;
            shell.electrons += n * z;
            shell.charge_sum += n * z * (z + 1.0);
            n
        };
        shell.h1 = add(self.h1, 1.0, A_H1);
        shell.he3 = add(self.he3, 2.0, A_HE3);
        shell.he4 = add(self.he4, 2.0, A_HE4);
        shell.c12 = add(self.c12, 6.0, C12);
        shell.c13 = add(self.c13, 6.0, C13.value());
        shell.n14 = add(self.n14, 7.0, N14.value());
        shell.n15 = add(self.n15, 7.0, N15.value());
        shell.o16 = add(self.o16, 8.0, O16.value());
        let (nuclei, electrons, charges) = rest_moments();
        let grams = unit * self.rest;
        shell.ions += grams * nuclei;
        shell.electrons += grams * electrons;
        shell.charge_sum += grams * charges;
        shell
    }
}

const CHANNELS: [Channel; 10] = [
    fusion::PP,
    fusion::HE3_HE3,
    fusion::HE3_HE4,
    fusion::HEP,
    fusion::BE7_P,
    fusion::C12_P,
    fusion::C13_P,
    fusion::N14_P,
    fusion::N15_PA,
    fusion::O16_P,
];

/// Temperatures below this burn nothing worth counting, K.
pub const IGNITION_K: f64 = 2.0e6;
const TABLE_POINTS: usize = 3000;
const TABLE_TOP_K: f64 = 6.0e7;

/// `ln ⟨σv⟩` of every channel on a uniform grid in `ln T`.
pub struct RateTable {
    rows: Vec<[f64; 10]>,
    start: f64,
    step: f64,
}

impl Default for RateTable {
    fn default() -> Self {
        Self::new()
    }
}

impl RateTable {
    /// Integrate every Gamow peak once.
    pub fn new() -> Self {
        let start = ln(IGNITION_K * 0.9);
        let step = (ln(TABLE_TOP_K) - start) / (TABLE_POINTS - 1) as f64;
        let rows = (0..TABLE_POINTS)
            .map(|i| {
                let t = exp(start + step * i as f64);
                CHANNELS.map(|c| ln(fmax(c.sigma_v(t), 1.0e-300)))
            })
            .collect();
        Self { rows, start, step }
    }

    /// Every channel's unscreened ⟨σv⟩ at `t`, m³ s⁻¹ (zero below [`IGNITION_K`]).
    pub fn at(&self, t: f64) -> [f64; 10] {
        if t < IGNITION_K {
            return [0.0; 10];
        }
        let s = (ln(t) - self.start) / self.step;
        let i = core::cmp::min(s as usize, TABLE_POINTS - 2);
        let f = s - i as f64;
        let (a, b) = (&self.rows[i], &self.rows[i + 1]);
        let mut out = [0.0; 10];
        for k in 0..10 {
            out[k] = exp(a[k] + f * (b[k] - a[k]));
        }
        out
    }

    fn lookup(values: &[f64; 10], channel: &Channel) -> f64 {
        CHANNELS
            .iter()
            .position(|c| c.m1_u == channel.m1_u && c.m2_u == channel.m2_u)
            .map_or_else(|| 0.0, |i| values[i])
    }

    /// The energy released and kept (neutrinos removed), erg g⁻¹ s⁻¹.
    pub fn energy(&self, rho: f64, t: f64, abundance: &Abundance) -> f64 {
        if t < IGNITION_K {
            return 0.0;
        }
        let values = self.at(t);
        let shell = abundance.shell(rho, t);
        let rates = star::rates_at(&shell, shell.he3, |c| Self::lookup(&values, c));
        let (pp, cno) = star::heat_w_m3(&rates);
        (pp + cno) / shell.rho * 1.0e4
    }

    /// ³He after `dt` seconds starting from `before`, at the conditions given: a backward Euler step of
    /// `dn/dt = pp − ⟨33⟩n² − (⟨34⟩ n₄ + ⟨hep⟩ n_H) n`. Where ³He is short-lived this is its equilibrium at the
    /// end of the step, which is what the structure there must see. ⁴He takes up the difference.
    pub fn settle_he3(&self, rho: f64, t: f64, abundance: &mut Abundance, before: f64, dt: f64) {
        if t < IGNITION_K {
            return;
        }
        let values = self.at(t);
        let shell = abundance.shell(rho, t);
        let k = |i: usize| {
            values[i] * fusion::screening(CHANNELS[i].z1, CHANNELS[i].z2, shell.charge_sum, t)
        };
        let per_fraction = rho * 1000.0 / (A_HE3 * M_U_G * 1.0e-3);
        let production =
            0.5 * shell.h1 * shell.h1 * k(0) * (1.0 + fusion::pep_over_pp(shell.electrons, t));
        let a = k(1);
        let b = shell.he4 * k(2) + shell.h1 * k(3) + 1.0 / dt;
        let c = production + before * per_fraction / dt;
        let n = 2.0 * c / (b + sqrt(b * b + 4.0 * a * c));
        let he3 = n / per_fraction;
        abundance.he4 -= he3 - abundance.he3;
        abundance.he3 = he3;
    }

    /// Burn `abundance` at fixed `rho` (g cm⁻³) and `t` for `dt` seconds.
    pub fn burn(&self, rho: f64, t: f64, abundance: &mut Abundance, dt: f64) {
        if t < IGNITION_K {
            return;
        }
        let values = self.at(t);
        let start = abundance.shell(rho, t);
        let mut k = [0.0; 10];
        for (i, c) in CHANNELS.iter().enumerate() {
            k[i] = values[i] * fusion::screening(c.z1, c.z2, start.charge_sum, t);
        }
        let pep = fusion::pep_over_pp(start.electrons, t);
        let rho_si = rho * 1000.0;
        let m_u = M_U_G * 1.0e-3;
        let masses = [
            A_H1,
            A_HE3,
            A_HE4,
            C12,
            C13.value(),
            N14.value(),
            N15.value(),
            O16.value(),
        ];
        let derivative = |x: &[f64; 8]| {
            let mut n = [0.0; 8];
            for i in 0..8 {
                n[i] = rho_si * fmax(x[i], 0.0) / (masses[i] * m_u);
            }
            let [h, he3, he4, c12, c13, n14, n15, o16] = n;
            let pp = 0.5 * h * h * k[0] * (1.0 + pep);
            let r33 = 0.5 * he3 * he3 * k[1];
            let r34 = he3 * he4 * k[2];
            let hep = he3 * h * k[3];
            let [c, c3, nn, n5, o] = [
                c12 * h * k[5],
                c13 * h * k[6],
                n14 * h * k[7],
                n15 * h * k[8],
                o16 * h * k[9],
            ];
            let dn = [
                -3.0 * pp + 2.0 * r33 - r34 - hep - c - c3 - nn - n5 - 2.0 * o,
                pp - 2.0 * r33 - r34 - hep,
                r33 + r34 + hep + n5 + o,
                -c + n5,
                c - c3,
                c3 - nn + o,
                nn - n5,
                -o,
            ];
            let mut out = [0.0; 8];
            for i in 0..8 {
                out[i] = dn[i] * masses[i] * m_u / rho_si;
            }
            out
        };
        let a = *abundance;
        let mut x = [a.h1, a.he3, a.he4, a.c12, a.c13, a.n14, a.n15, a.o16];
        // Backward Euler, Richardson-extrapolated to second order. Both steps conserve nucleons exactly, so the
        // combination does too.
        const SUBSTEPS: usize = 4;
        let h = dt / SUBSTEPS as f64;
        for _ in 0..SUBSTEPS {
            let coarse = backward_euler(x, h, &derivative);
            let half = backward_euler(x, 0.5 * h, &derivative);
            let fine = backward_euler(half, 0.5 * h, &derivative);
            for i in 0..8 {
                x[i] = 2.0 * fine[i] - coarse[i];
            }
        }
        let [h1, he3, he4, c12, c13, n14, n15, o16] = x;
        *abundance = Abundance {
            h1,
            he3,
            he4,
            c12,
            c13,
            n14,
            n15,
            o16,
            rest: a.rest,
        };
        abundance.normalize();
    }
}

/// Solve `y = x + h f(y)` by Newton's method with a difference Jacobian.
fn backward_euler(x: [f64; 8], h: f64, f: &impl Fn(&[f64; 8]) -> [f64; 8]) -> [f64; 8] {
    let mut y = x;
    for _ in 0..30 {
        let fy = f(&y);
        let mut residual = [0.0; 8];
        for i in 0..8 {
            residual[i] = y[i] - x[i] - h * fy[i];
        }
        let mut jacobian = [[0.0; 8]; 8];
        for j in 0..8 {
            let step = fmax(helicity_dmath::fabs(y[j]) * 1.0e-7, 1.0e-14);
            let mut up = y;
            up[j] += step;
            let fu = f(&up);
            for i in 0..8 {
                jacobian[i][j] = f64::from(u8::from(i == j)) - h * (fu[i] - fy[i]) / step;
            }
        }
        let delta = solve8(jacobian, residual);
        let mut largest: f64 = 0.0;
        for i in 0..8 {
            largest = fmax(largest, helicity_dmath::fabs(delta[i]));
            y[i] -= delta[i];
        }
        if largest < 1.0e-13 {
            break;
        }
    }
    y
}

/// Gaussian elimination with partial pivoting.
fn solve8(mut a: [[f64; 8]; 8], mut b: [f64; 8]) -> [f64; 8] {
    for col in 0..8 {
        let pivot = (col..8)
            .max_by(|&i, &j| {
                helicity_dmath::fabs(a[i][col]).total_cmp(&helicity_dmath::fabs(a[j][col]))
            })
            .unwrap_or(col);
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..8 {
            let factor = a[row][col] / a[col][col];
            for k in col..8 {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = [0.0; 8];
    for row in (0..8).rev() {
        let known: f64 = a[row][row + 1..]
            .iter()
            .zip(&x[row + 1..])
            .map(|(a, x)| a * x)
            .sum();
        x[row] = (b[row] - known) / a[row][row];
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over a very long step at the solar centre ¹⁵N and ³He sit at equilibrium, ¹²C has turned into ¹⁴N, and
    /// every nucleon is still there.
    #[test]
    fn a_long_burn_reaches_equilibrium_and_conserves_mass() {
        let table = RateTable::new();
        let mut a = Abundance::solar_mixture(0.71, 3.5e-5, 0.27, 0.0188);
        let cno_before = a.c12 / 12.0 + a.c13 / 13.0 + a.n14 / 14.0 + a.n15 / 15.0 + a.o16 / 16.0;
        table.burn(150.0, 1.57e7, &mut a, 1.0e16);
        let total = a.h1 + a.he3 + a.he4 + a.z();
        assert!(helicity_dmath::fabs(total - 1.0) < 1.0e-12);
        assert!(a.c12 < 0.1 * a.n14, "{} {}", a.c12, a.n14);
        assert!(a.h1 < 0.71 && a.h1 > 0.5, "{}", a.h1);
        let cno_after = a.c12 / 12.0 + a.c13 / 13.0 + a.n14 / 14.0 + a.n15 / 15.0 + a.o16 / 16.0;
        assert!(helicity_dmath::fabs(cno_after / cno_before - 1.0) < 0.01);
    }
}
