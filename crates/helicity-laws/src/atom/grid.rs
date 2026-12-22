//! The radial mesh `r_i = r_min·e^{ih}` with sixth-order quadrature and eighth-order differentiation.

use alloc::vec;
use alloc::vec::Vec;
use helicity_dmath::{exp, ln};

/// A logarithmic radial mesh, in bohr.
#[derive(Clone, Debug)]
pub struct Grid {
    /// Radii.
    pub r: Vec<f64>,
    /// Step in `ln r`.
    pub h: f64,
}

impl Grid {
    /// The mesh from `r_min` to at least `r_max` with logarithmic step `h`.
    pub fn new(r_min: f64, r_max: f64, h: f64) -> Self {
        let n = (ln(r_max / r_min) / h) as usize + 2;
        let r = (0..n).map(|i| r_min * exp(i as f64 * h)).collect();
        Self { r, h }
    }

    /// Number of points.
    pub fn len(&self) -> usize {
        self.r.len()
    }

    /// Whether the mesh is empty; it never is for a sensible range.
    pub fn is_empty(&self) -> bool {
        self.r.is_empty()
    }

    /// `∫_0^{r_i} f dr` at every point, taking `f` as constant inside the first radius.
    pub fn cumulative(&self, f: &[f64]) -> Vec<f64> {
        let n = self.len();
        let g: Vec<f64> = f.iter().zip(&self.r).map(|(f, r)| f * r).collect();
        let mut out = vec![0.0; n];
        out[0] = f[0] * self.r[0];
        for i in 0..n - 1 {
            out[i + 1] = out[i] + self.h * interval(&g, i);
        }
        out
    }

    /// `∫_0^∞ f dr`, truncated at the last radius.
    pub fn integrate(&self, f: &[f64]) -> f64 {
        let n = self.len();
        let g: Vec<f64> = f.iter().zip(&self.r).map(|(f, r)| f * r).collect();
        let mut sum = 0.0;
        for i in 0..n - 1 {
            sum += interval(&g, i);
        }
        f[0] * self.r[0] + self.h * sum
    }

    /// `df/dr` at every point.
    pub fn derivative(&self, f: &[f64]) -> Vec<f64> {
        let n = self.len();
        let mut out = vec![0.0; n];
        for (i, slot) in out.iter_mut().enumerate() {
            let dx = if i >= 4 && i + 4 < n {
                (4.0 / 5.0) * (f[i + 1] - f[i - 1]) - (1.0 / 5.0) * (f[i + 2] - f[i - 2])
                    + (4.0 / 105.0) * (f[i + 3] - f[i - 3])
                    - (1.0 / 280.0) * (f[i + 4] - f[i - 4])
            } else if i >= 2 && i + 2 < n {
                (2.0 / 3.0) * (f[i + 1] - f[i - 1]) - (1.0 / 12.0) * (f[i + 2] - f[i - 2])
            } else if i < 2 {
                (-25.0 * f[i] + 48.0 * f[i + 1] - 36.0 * f[i + 2] + 16.0 * f[i + 3]
                    - 3.0 * f[i + 4])
                    / 12.0
            } else {
                (25.0 * f[i] - 48.0 * f[i - 1] + 36.0 * f[i - 2] - 16.0 * f[i - 3] + 3.0 * f[i - 4])
                    / 12.0
            };
            *slot = dx / (self.h * self.r[i]);
        }
        out
    }
}

/// `∫_i^{i+1} g dt` for samples at unit spacing, from the quintic through six neighbouring points.
fn interval(g: &[f64], i: usize) -> f64 {
    let n = g.len();
    let w = |c: [f64; 6], at: [usize; 6]| -> f64 {
        c.iter().zip(at).map(|(c, k)| c * g[k]).sum::<f64>() / 1440.0
    };
    let ahead = |k: usize| [k, k + 1, k + 2, k + 3, k + 4, k + 5];
    let back = |k: usize| [k, k - 1, k - 2, k - 3, k - 4, k - 5];
    const FIRST: [f64; 6] = [475.0, 1427.0, -798.0, 482.0, -173.0, 27.0];
    const SECOND: [f64; 6] = [-27.0, 637.0, 1022.0, -258.0, 77.0, -11.0];
    const CENTRE: [f64; 6] = [11.0, -93.0, 802.0, 802.0, -93.0, 11.0];
    if i == 0 {
        w(FIRST, ahead(0))
    } else if i == 1 {
        w(SECOND, ahead(0))
    } else if i == n - 2 {
        w(FIRST, back(n - 1))
    } else if i == n - 3 {
        w(SECOND, back(n - 1))
    } else {
        w(CENTRE, [i - 2, i - 1, i, i + 1, i + 2, i + 3])
    }
}

#[cfg(test)]
mod tests;
