//! Element diffusion (gravitational settling and thermal diffusion) from Burgers' equations for a fully ionized
//! plasma of hydrogen, helium, one representative metal (oxygen) and electrons, as in Thoul, Bahcall & Loeb,
//! *ApJ* **421**, 828 (1994).

use crate::eos::{A_H1, A_HE4, E_SQUARED, K_B_ERG, M_U_G};
use helicity_dmath::{exp, fabs, fmax, ln, pow, sqrt, PI};

/// Atomic weights and charges: H, He, O, e⁻.
const A: [f64; 4] = [A_H1, A_HE4, 15.994_915, 5.485_799_090_65e-4];
const Z: [f64; 4] = [1.0, 2.0, 8.0, -1.0];
/// Pure-Coulomb Burgers coefficients.
const ZIJ: f64 = 0.6;
const ZIJ1: f64 = 1.3;
const ZIJ2: f64 = 2.0;

/// Where the velocities are wanted.
#[derive(Clone, Copy, Debug)]
pub struct Gradients {
    /// Density, g cm⁻³.
    pub rho: f64,
    /// Temperature, K.
    pub t: f64,
    /// Mass fractions of H, He and the metals.
    pub x: [f64; 3],
    /// `∂ln ρ/∂r`, cm⁻¹.
    pub dln_rho: f64,
    /// `∂ln T/∂r`, cm⁻¹.
    pub dln_t: f64,
    /// `∂ln X_i/∂r` of H, He and metals, cm⁻¹.
    pub dln_x: [f64; 3],
}

/// Diffusion velocities of H, He and metals relative to the centre of mass, cm s⁻¹ (positive outwards).
pub fn velocities(g: &Gradients) -> [f64; 3] {
    let mut n = [0.0; 4];
    let mut dln_n = [0.0; 4];
    let mut electron_gradient = 0.0;
    for i in 0..3 {
        n[i] = g.rho * fmax(g.x[i], 1.0e-12) / (A[i] * M_U_G);
        dln_n[i] = g.dln_rho + g.dln_x[i];
        n[3] += Z[i] * n[i];
        electron_gradient += Z[i] * n[i] * dln_n[i];
    }
    dln_n[3] = electron_gradient / n[3];
    let kt = K_B_ERG * g.t;
    let ions = n[0] + n[1] + n[2];
    let charges: f64 = (0..4).map(|i| n[i] * Z[i] * Z[i]).sum();
    let debye = sqrt(kt / (4.0 * PI * E_SQUARED * charges));
    let spacing = pow(3.0 / (4.0 * PI * ions), 1.0 / 3.0);
    let screen = fmax(debye, spacing);
    // Friction coefficients (the Coulomb logarithm of Iben & MacDonald as fitted by Thoul et al.).
    let mut k = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            let zz = fabs(Z[i] * Z[j]) * E_SQUARED;
            let ln_lambda = 0.812_45 * ln(1.0 + 0.187_69 * exp(1.2 * ln(4.0 * kt * screen / zz)));
            let reduced = A[i] * A[j] / (A[i] + A[j]) * M_U_G;
            k[i][j] =
                4.0 * sqrt(2.0 * PI) / 3.0 * n[i] * n[j] * zz * zz * ln_lambda * sqrt(reduced)
                    / (kt * sqrt(kt));
        }
    }
    // Unknowns: w[0..4], r[0..4], eE.
    let mut m = [[0.0; 10]; 9];
    let mut pressure_gradient = 0.0;
    let mut mass_density = 0.0;
    for i in 0..4 {
        pressure_gradient += n[i] * kt * (dln_n[i] + g.dln_t);
        mass_density += n[i] * A[i] * M_U_G;
    }
    // Momentum for the ions (the electron equation follows from the others and charge neutrality).
    for s in 0..3 {
        let row = &mut m[s];
        for t in 0..4 {
            if t == s {
                continue;
            }
            let (ms, mt) = (A[s], A[t]);
            row[t] += k[s][t];
            row[s] -= k[s][t];
            row[4 + s] += k[s][t] * ZIJ * mt / (ms + mt);
            row[4 + t] -= k[s][t] * ZIJ * ms / (ms + mt);
        }
        row[8] = n[s] * Z[s];
        row[9] = n[s] * kt * (dln_n[s] + g.dln_t)
            - n[s] * A[s] * M_U_G / mass_density * pressure_gradient;
    }
    // Heat flow for every species.
    for s in 0..4 {
        let row = &mut m[3 + s];
        let ms = A[s];
        row[4 + s] -= 0.4 * k[s][s] * ZIJ2;
        for t in 0..4 {
            if t == s {
                continue;
            }
            let mt = A[t];
            let sum = ms + mt;
            // Onsager: the transpose of the momentum equation's heat-flux terms, so these signs are its own.
            row[s] += 2.5 * k[s][t] * ZIJ * mt / sum;
            row[t] -= 2.5 * k[s][t] * ZIJ * mt / sum;
            row[4 + s] -=
                k[s][t] / (sum * sum) * (3.0 * ms * ms + mt * mt * ZIJ1 + 0.8 * ms * mt * ZIJ2);
            row[4 + t] += k[s][t] * ms * mt / (sum * sum) * (3.0 + ZIJ1 - 0.8 * ZIJ2);
        }
        row[9] = 2.5 * n[s] * kt * g.dln_t;
    }
    // No mass flow, no current.
    for i in 0..4 {
        m[7][i] = n[i] * A[i];
        m[8][i] = n[i] * Z[i];
    }
    let w = solve(m);
    [w[0], w[1], w[2]]
}

/// Gaussian elimination with scaled partial pivoting on the augmented 9×10 system.
fn solve(mut m: [[f64; 10]; 9]) -> [f64; 9] {
    for row in &mut m {
        let scale = row[..9].iter().fold(0.0, |a, &v| fmax(a, fabs(v)));
        for v in row.iter_mut() {
            *v /= scale;
        }
    }
    for col in 0..9 {
        let pivot = (col..9)
            .max_by(|&i, &j| fabs(m[i][col]).total_cmp(&fabs(m[j][col])))
            .unwrap_or(col);
        m.swap(col, pivot);
        for row in col + 1..9 {
            let factor = m[row][col] / m[col][col];
            for k in col..10 {
                m[row][k] -= factor * m[col][k];
            }
        }
    }
    let mut x = [0.0; 9];
    for row in (0..9).rev() {
        let known: f64 = m[row][row + 1..9]
            .iter()
            .zip(&x[row + 1..])
            .map(|(a, x)| a * x)
            .sum();
        x[row] = (m[row][9] - known) / m[row][row];
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solar_interior() -> Gradients {
        Gradients {
            rho: 10.0,
            t: 8.0e6,
            x: [0.71, 0.27, 0.0188],
            dln_rho: 0.0,
            dln_t: 0.0,
            dln_x: [0.0; 3],
        }
    }

    /// The same state solved by Thoul's own routine (`THDIFF`, yrec `src/thdiff.f`, ported line by line), as ratios
    /// that do not depend on the units of the friction coefficients.
    #[test]
    fn matches_thoul_bahcall_loeb() {
        let mut g = solar_interior();
        g.dln_rho = 1.0e-10;
        let pressure = velocities(&g);
        g.dln_rho = -1.0e-10;
        g.dln_t = 1.0e-10;
        let temperature = velocities(&g);
        let thermal = [1.2045, 1.1448, 2.5450];
        for i in 0..3 {
            let ratio = temperature[i] / pressure[i];
            assert!(fabs(ratio - thermal[i]) < 1.0e-3, "species {i}: {ratio}");
        }
        assert!(fabs(pressure[1] / pressure[0] + 2.5181) < 1.0e-3);
        assert!(fabs(pressure[2] / pressure[0] + 1.6113) < 1.0e-3);
    }

    /// Under gravity alone, helium and metals sink through hydrogen.
    #[test]
    fn heavy_species_settle() {
        let mut g = solar_interior();
        g.dln_rho = -1.0e-10;
        let w = velocities(&g);
        assert!(w[0] > 0.0 && w[1] < 0.0 && w[2] < 0.0, "{w:?}");
    }

    /// A temperature gradient alone drives the highly charged species towards the heat.
    #[test]
    fn thermal_diffusion_carries_heavies_up_the_temperature_gradient() {
        let mut g = solar_interior();
        g.dln_t = 1.0e-10;
        // Uniform pressure: density falls as temperature rises.
        g.dln_rho = -1.0e-10;
        let w = velocities(&g);
        assert!(w[1] > 0.0 && w[2] > 0.0 && w[0] < 0.0, "{w:?}");
    }

    /// Concentration gradients diffuse downhill.
    #[test]
    fn hydrogen_diffuses_down_its_concentration_gradient() {
        let mut g = solar_interior();
        g.dln_x = [1.0e-10, -1.0e-10 * 0.71 / 0.27, 0.0];
        let w = velocities(&g);
        assert!(w[0] < 0.0 && w[1] > 0.0, "{w:?}");
    }
}
