//! The product theorem, the Hermite coefficients `E_t^{ij}`, and the per-axis coefficients of a pair.
//!
//! Every two-centre integral in the module tree begins here: the product of two Gaussians is one Gaussian at `P`,
//! and the polynomial factors travel as Hermite coefficients `E_t^{ij}` in the single index the recursions use.

use helicity_dmath::exp;

use super::{Primitive, MAX_L, MAX_T};

/// The product theorem, as `(P, γ, K)` — the centre, the exponent and the overlap exponential of the merged pair.
#[allow(clippy::needless_range_loop)] // the index is the Cartesian axis
pub(super) fn product(a: &Primitive, b: &Primitive) -> ([f64; 3], f64, f64) {
    let gamma = a.alpha + b.alpha;
    let mut p = [0.0; 3];
    let mut separation = 0.0;
    for axis in 0..3 {
        p[axis] = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
        let d = a.centre[axis] - b.centre[axis];
        separation += d * d;
    }
    (p, gamma, exp(-a.alpha * b.alpha / gamma * separation))
}

/// The Hermite coefficients `E_t^{ij}` for `t = 0 … i+j`, written into `out[0 ..=(i+j)]`.
///
/// Filled by total power, so that every right-hand side is already known: the row `a + b` needs only rows of
/// smaller total, and within the recurrence the `i` direction is used when `a > 0` and the `j` direction when the
/// power can only come from `b`. `pa` and `pb` are `P_x − A_x` and `P_x − B_x`.
pub fn hermite(i: u32, j: u32, pa: f64, pb: f64, gamma: f64, out: &mut [f64]) {
    let largest = if i > j { i } else { j };
    assert!(
        i as usize <= MAX_L && j as usize <= MAX_L,
        "angular momentum {} exceeds the compiled table",
        largest
    );
    let mut table = [[[0.0f64; MAX_T + 1]; MAX_L + 1]; MAX_L + 1];
    table[0][0][0] = 1.0;
    for a in 0..=(i as usize) {
        for b in 0..=(j as usize) {
            if a == 0 && b == 0 {
                continue;
            }
            for t in 0..=(a + b) {
                let mut value = 0.0;
                if a > 0 {
                    if t >= 1 {
                        value += table[a - 1][b][t - 1] / (2.0 * gamma);
                    }
                    value += pa * table[a - 1][b][t];
                    if t < a - 1 + b {
                        value += (t + 1) as f64 * table[a - 1][b][t + 1];
                    }
                } else {
                    if t >= 1 {
                        value += table[a][b - 1][t - 1] / (2.0 * gamma);
                    }
                    value += pb * table[a][b - 1][t];
                    if t < a + b - 1 {
                        value += (t + 1) as f64 * table[a][b - 1][t + 1];
                    }
                }
                table[a][b][t] = value;
            }
        }
    }
    let count = (i + j) as usize + 1;
    out[..count].copy_from_slice(&table[i as usize][j as usize][..count]);
}

/// The Hermite coefficients of one axis of a pair, and how many there are.
pub(super) fn axis_hermite(
    a: &Primitive,
    b: &Primitive,
    p: &[f64; 3],
    gamma: f64,
    axis: usize,
) -> ([f64; MAX_T + 1], usize) {
    let mut e = [0.0; MAX_T + 1];
    let la = a.powers()[axis];
    let lb = b.powers()[axis];
    hermite(
        la,
        lb,
        p[axis] - a.centre[axis],
        p[axis] - b.centre[axis],
        gamma,
        &mut e,
    );
    (e, (la + lb) as usize + 1)
}
