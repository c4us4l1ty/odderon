//! The two potential integrals — the nuclear attraction and the electron repulsion — from one series.
//!
//! Both are the same differentiated Boys function at a different seed and a different prefactor, which is why they
//! share a file: a reader who understands one has understood the other.

use helicity_dmath::{exp, sqrt, PI};

use super::boys::boys;
use super::product::{axis_hermite, product};
use super::series::Series;
use super::{Primitive, MAX_T};

/// `F_m(t)` for `m = 0..=max_m` at the one `t` an integral evaluation differentiates at.
///
/// The entries are [`boys`]'s own values, by construction: below `t = 6` each is a direct call, and at and
/// above it the table starts from `boys(0, t)` — the continued-fraction value — and steps with the same
/// recurrence `boys` itself steps with, so no entry differs from the corresponding call by a rounding. One
/// evaluation differentiates at one `t` over dozens of Hermite triples, each carrying a term list whose every
/// term asks for a Boys value at that `t`; the table is computed once per evaluation instead of once per term.
/// The largest order any caller here differentiates to is seventy-five (two `f` pairs, twenty-five per axis),
/// and the workspace takes more than twice that.
fn boys_upto(t: f64, max_m: u32) -> [f64; 160] {
    debug_assert!(
        max_m < 160,
        "the Boys table holds 160 orders and {max_m} were asked"
    );
    let mut table = [0.0; 160];
    if t >= 6.0 {
        table[0] = boys(0, t);
        let damped = exp(-t);
        for m in 0..max_m {
            table[(m + 1) as usize] = ((2 * m + 1) as f64 * table[m as usize] - damped) / (2.0 * t);
        }
    } else {
        for m in 0..=max_m {
            table[m as usize] = boys(m, t);
        }
    }
    table
}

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
    // The differentiation chains are walked once each — `series_x` advances one `x` step per `tx`, and the
    // `y` and `z` chains restart from it — so a triple's list is the seed differentiated `tx`, then `ty`, then
    // `tz` times exactly as a per-triple rebuild would leave it, at a fraction of the rebuilds. A zero axis
    // coefficient still skips its whole plane of triples, as the per-triple product check did.
    let boys_values = boys_upto(t, (nx + ny + nz - 3) as u32);
    let mut total = 0.0;
    let mut series_x = Series::seed(2.0 * PI / gamma);
    for tx in 0..nx {
        if ex[tx] != 0.0 {
            let mut series_xy = series_x.clone();
            for ty in 0..ny {
                if ey[ty] != 0.0 {
                    let mut series = series_xy.clone();
                    for tz in 0..nz {
                        if ez[tz] != 0.0 {
                            let coefficient = ex[tx] * ey[ty] * ez[tz];
                            total += coefficient * series.evaluate_with(w, &boys_values);
                        }
                        if tz + 1 < nz {
                            series = series.differentiate(2, gamma);
                        }
                    }
                }
                if ty + 1 < ny {
                    series_xy = series_xy.differentiate(1, gamma);
                }
            }
        }
        if tx + 1 < nx {
            series_x = series_x.differentiate(0, gamma);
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
    // The chains are walked once each, as in [`nuclear`]; the extra order here is the `axis` differentiation
    // every retained triple ends with, which is why the table reaches one order further.
    let boys_values = boys_upto(t, (nx + ny + nz - 2) as u32);
    let mut total = 0.0;
    let mut series_x = Series::seed(2.0 * PI / gamma);
    for tx in 0..nx {
        if ex[tx] != 0.0 {
            let mut series_xy = series_x.clone();
            for ty in 0..ny {
                if ey[ty] != 0.0 {
                    let mut series = series_xy.clone();
                    for tz in 0..nz {
                        if ez[tz] != 0.0 {
                            let coefficient = ex[tx] * ey[ty] * ez[tz];
                            // `∂/∂C_axis = −∂/∂P_axis`, and the two minus signs (this one and the one in
                            // `nuclear`'s leading −charge) cancel, which is why the charge comes out
                            // positive here.
                            let differentiated = series.differentiate(axis, gamma);
                            total += coefficient * differentiated.evaluate_with(w, &boys_values);
                        }
                        if tz + 1 < nz {
                            series = series.differentiate(2, gamma);
                        }
                    }
                }
                if ty + 1 < ny {
                    series_xy = series_xy.differentiate(1, gamma);
                }
            }
        }
        if tx + 1 < nx {
            series_x = series_x.differentiate(0, gamma);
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
    // The chains are walked once each, as in [`nuclear`].
    let boys_values = boys_upto(t, (nxa + nxc + nya + nyc + nza + nzc - 6) as u32);
    let mut total = 0.0;
    let mut series_x = Series::seed(1.0);
    for px in 0..(nxa + nxc - 1) {
        if cx[px] != 0.0 {
            let mut series_xy = series_x.clone();
            for py in 0..(nya + nyc - 1) {
                if cy[py] != 0.0 {
                    let mut series = series_xy.clone();
                    for pz in 0..(nza + nzc - 1) {
                        if cz[pz] != 0.0 {
                            let coefficient = cx[px] * cy[py] * cz[pz];
                            total += coefficient * series.evaluate_with(w, &boys_values);
                        }
                        if pz + 1 < (nza + nzc - 1) {
                            series = series.differentiate(2, k);
                        }
                    }
                }
                if py + 1 < (nya + nyc - 1) {
                    series_xy = series_xy.differentiate(1, k);
                }
            }
        }
        if px + 1 < (nxa + nxc - 1) {
            series_x = series_x.differentiate(0, k);
        }
    }
    let prefactor = 2.0 * PI * PI * sqrt(PI) / (gamma * rho * sqrt(gamma + rho));
    prefactor * k1 * k2 * a.norm() * b.norm() * c.norm() * d.norm() * total
}
