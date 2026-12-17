//! The two potential integrals — the nuclear attraction and the electron repulsion — from one series.
//!
//! Both are the same differentiated Boys function at a different seed and a different prefactor, which is why they
//! share a file: a reader who understands one has understood the other.

use helicity_dmath::{sqrt, PI};

use super::product::{axis_hermite, product};
use super::series::Series;
use super::{Primitive, MAX_T};

/// `−Z ∫ a b / |r − C|`, for any two primitives.
///
/// The product theorem merges the pair into one centre, so the integral is `Σ_{tuv} E_t E_u E_v R_{tuv}` with
/// `R_{tuv} = (∂/∂P_x)^t(∂/∂P_y)^u(∂/∂P_z)^v (2π/γ)F₀(γ|P−C|²)` — the same [`Series`] the two-electron integral
/// uses, at a different seed. At `s` this is `(2π/γ)F₀` and nothing else, which is B3.11a's closed form.
#[allow(clippy::needless_range_loop)] // the indices are Hermite indices into arrays built here
pub fn nuclear(a: &Primitive, b: &Primitive, charge: f64, c: [f64; 3]) -> f64 {
    let (p, gamma, k) = product(a, b);
    let w = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
    let t = gamma * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]);
    let (ex, nx) = axis_hermite(a, b, &p, gamma, 0);
    let (ey, ny) = axis_hermite(a, b, &p, gamma, 1);
    let (ez, nz) = axis_hermite(a, b, &p, gamma, 2);
    let mut total = 0.0;
    for tx in 0..nx {
        for ty in 0..ny {
            for tz in 0..nz {
                let coefficient = ex[tx] * ey[ty] * ez[tz];
                if coefficient == 0.0 {
                    continue;
                }
                let mut series = Series::seed(2.0 * PI / gamma);
                for _ in 0..tx {
                    series = series.differentiate(0, gamma);
                }
                for _ in 0..ty {
                    series = series.differentiate(1, gamma);
                }
                for _ in 0..tz {
                    series = series.differentiate(2, gamma);
                }
                total += coefficient * series.evaluate(w, t);
            }
        }
    }
    -charge * a.norm() * b.norm() * k * total
}

/// `∂/∂C_axis` of [`nuclear`]: the derivative with respect to the *nucleus*, not to the pair.
///
/// This is the other half of a nuclear gradient and the one that is easy to leave out. `∂/∂A` moves the charge cloud;
/// `∂/∂C` moves the point it is attracted to, and the two are different integrals. Forgetting this one is not a
/// rounding error — it is the Hellmann–Feynman force on the nucleus, which is the largest term for a contracted
/// basis and is exactly zero for the basis-derivative part at a symmetric geometry.
///
/// It costs one more differentiation of the same [`Series`], because `C` enters only through `W = P − C` and
/// `∂/∂C = −∂/∂P`. That identity is the whole implementation, and it is the reason no new recurrence was written
/// for it.
#[allow(clippy::needless_range_loop)] // the indices are Hermite indices into arrays built here
pub fn nuclear_centre_derivative(
    a: &Primitive,
    b: &Primitive,
    charge: f64,
    c: [f64; 3],
    axis: usize,
) -> f64 {
    let (p, gamma, k) = product(a, b);
    let w = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
    let t = gamma * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]);
    let (ex, nx) = axis_hermite(a, b, &p, gamma, 0);
    let (ey, ny) = axis_hermite(a, b, &p, gamma, 1);
    let (ez, nz) = axis_hermite(a, b, &p, gamma, 2);
    let mut total = 0.0;
    for tx in 0..nx {
        for ty in 0..ny {
            for tz in 0..nz {
                let coefficient = ex[tx] * ey[ty] * ez[tz];
                if coefficient == 0.0 {
                    continue;
                }
                let mut series = Series::seed(2.0 * PI / gamma);
                for _ in 0..tx {
                    series = series.differentiate(0, gamma);
                }
                for _ in 0..ty {
                    series = series.differentiate(1, gamma);
                }
                for _ in 0..tz {
                    series = series.differentiate(2, gamma);
                }
                // `∂/∂C_axis = −∂/∂P_axis`, and the two minus signs (this one and the one in `nuclear`'s leading
                // −charge) cancel, which is why the charge comes out positive here.
                let differentiated = series.differentiate(axis, gamma);
                total += coefficient * differentiated.evaluate(w, t);
            }
        }
    }
    charge * a.norm() * b.norm() * k * total
}

/// The per-axis convolution `c[n] = Σ_τ E_a[n−τ]·(−1)^τ·E_b[τ]`, which is what the two-electron integral needs
/// because `∂/∂Q = −∂/∂P` and the ket's Hermite index therefore arrives with a sign.
#[allow(clippy::needless_range_loop)] // `n` is an exponent of the convolution, not an iterator position
fn convolve(first: &[f64], second: &[f64], len: usize) -> [f64; MAX_T + 1] {
    let mut out = [0.0; MAX_T + 1];
    for n in 0..len {
        let mut sum = 0.0;
        for tau in 0..=n {
            let sign = if tau % 2 == 0 { 1.0 } else { -1.0 };
            sum += first[n - tau] * sign * second[tau];
        }
        out[n] = sum;
    }
    out
}

/// `(ab|cd) = ∫∫ a(r₁)b(r₁) (1/r₁₂) c(r₂)d(r₂) dr₁ dr₂`, for any four primitives on any four centres.
///
/// McMurchie–Davidson in the form this file can check: the pair `ab` merges into `P` with exponent `γ`, the pair
/// `cd` into `Q` with exponent `ρ`, and the interaction of two Hermite Gaussians is
///
/// ```text
/// ∫∫ Λ_t(r₁−P)Λ_τ(r₂−Q)/r₁₂ = 2π^{5/2}/(γρ√(γ+ρ)) · (∂/∂P)^t (∂/∂Q)^τ F₀(T),   T = γρ|P−Q|²/(γ+ρ),
/// ```
///
/// so with `∂/∂Q = −∂/∂P` the whole integral is one [`Series`] at `k = γρ/(γ+ρ)`, summed against the convolved
/// coefficients. The `s`–`s` case is the closed form this is gated against.
#[allow(clippy::needless_range_loop)] // the indices are Hermite indices into arrays built here
pub fn eri(a: &Primitive, b: &Primitive, c: &Primitive, d: &Primitive) -> f64 {
    let (p, gamma, k1) = product(a, b);
    let (q, rho, k2) = product(c, d);
    let w = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let k = gamma * rho / (gamma + rho);
    let t = k * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]);
    let (exa, nxa) = axis_hermite(a, b, &p, gamma, 0);
    let (eya, nya) = axis_hermite(a, b, &p, gamma, 1);
    let (eza, nza) = axis_hermite(a, b, &p, gamma, 2);
    let (exc, nxc) = axis_hermite(c, d, &q, rho, 0);
    let (eyc, nyc) = axis_hermite(c, d, &q, rho, 1);
    let (ezc, nzc) = axis_hermite(c, d, &q, rho, 2);
    let cx = convolve(&exa, &exc, nxa + nxc - 1);
    let cy = convolve(&eya, &eyc, nya + nyc - 1);
    let cz = convolve(&eza, &ezc, nza + nzc - 1);
    let mut total = 0.0;
    for px in 0..(nxa + nxc - 1) {
        for py in 0..(nya + nyc - 1) {
            for pz in 0..(nza + nzc - 1) {
                let coefficient = cx[px] * cy[py] * cz[pz];
                if coefficient == 0.0 {
                    continue;
                }
                let mut series = Series::seed(1.0);
                for _ in 0..px {
                    series = series.differentiate(0, k);
                }
                for _ in 0..py {
                    series = series.differentiate(1, k);
                }
                for _ in 0..pz {
                    series = series.differentiate(2, k);
                }
                total += coefficient * series.evaluate(w, t);
            }
        }
    }
    let prefactor = 2.0 * PI * PI * sqrt(PI) / (gamma * rho * sqrt(gamma + rho));
    prefactor * k1 * k2 * a.norm() * b.norm() * c.norm() * d.norm() * total
}
