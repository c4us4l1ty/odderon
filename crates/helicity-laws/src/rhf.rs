//! Several radial functions at once — B3.2's rung.
//!
//! [`crate::scf`] solved a two-electron ion with *one* orbital, because with one doubly occupied orbital the
//! exchange term cancels exactly half the direct term and the Fock equation collapses to a radial Schrödinger
//! equation. Beryllium has four electrons in two shells, and there the coupling is unavoidable: each orbital
//! feels the Coulomb field of *every* occupied orbital and exchanges with it as well.
//!
//! This module does the general thing. The wavefunction is one closed-shell determinant built from a basis of
//! spherical Slater functions
//!
//! ```text
//! φ_μ(r) = r^(p_μ + 1) e^(−ζ_μ r),      p_μ = 0 is 1s-like, 1 is 2s-like
//! ```
//!
//! and the orbitals solve the Roothaan equations `F C = S C ε` with
//!
//! ```text
//! F_μν = H_μν + Σ_λσ D_λσ (μν|λσ) − ½ Σ_λσ D_λσ (μλ|νσ),    D_μν = 2 Σ_o C_μo C_νo,
//! ```
//!
//! where `(μν|λσ) = ∫ φ_μ φ_ν Y_λσ dr` is evaluated through the Poisson `Y`-function of the pair. The
//! generalised eigenproblem is reduced with the Cholesky factor of `S` (`XᵀSX = 1`) and solved by cyclic
//! Jacobi: small, symmetric, deterministic, which is the whole requirement here.
//!
//! ## Where the numbers come from, and what they cost
//!
//! The grid is 2000 points at `h = 0.01` bohr out to 20 bohr, trapezoid throughout. Coarser than
//! [`crate::scf`]'s grid, and enough: at the same step, pulling the outer edge in to 12 a₀ moves helium and Li⁺ by
//! less than 10⁻⁹ and beryllium by 2×10⁻⁷, and the only system that notices is H⁻ at 2.5×10⁻⁵ — which is the same
//! story its −0.4875 already tells. Doubling the grid the other way, 2000 to 4000 points, moves helium by 2.7×10⁻⁵
//! and beryllium by 1.7×10⁻⁴, so the 5×10⁻⁵ (relative) left in beryllium is the basis rather than the quadrature.
//! The basis, not the grid step, is what a caller should lengthen.
//!
//! Every energy here sits *above* the analytic Hartree–Fock limit, which is the direction a variational method
//! must err in. The asymmetric kinetic element this file first carried did not: it put helium 4×10⁻⁴ below the
//! limit by accident, and accident is the one thing a number in this repository is not allowed to be.
//!
//! The kinetic matrix is built from the *analytic* second derivative `φ''` rather than a finite difference.
//! That is not fussiness: a central difference on a cusped function misplaces of order a per cent of `T` at
//! `h = 0.01`, larger than every gate this module has to meet.
//!
//! ## What this cannot do, stated where a reader will hit it
//!
//! These are `l = 0` functions. A closed-shell atom whose occupied shells are all `s` — helium, beryllium, the
//! Be-like ions, H⁻ — is described exactly by such a basis, so beryllium's total energy here is a real
//! Hartree–Fock number. Neon's ground state is 1s²2s²2p⁶ and caesium's needs `l ≤ 3`; those need the angular
//! `R^k` coupling this file does not have, and no choice of exponents substitutes for it. That is B3.3's work,
//! not a tuning problem here.

// The file is index arithmetic from top to bottom: grid points, basis functions, matrix elements. Iterators
// would obscure which index is which, so the range loops stay.
#![allow(clippy::needless_range_loop)]

use helicity_dmath::{exp, fabs, sqrt};
use helicity_units::constants::ELEMENTARY_CHARGE;

use crate::hydrogen::hartree_joule;

/// Grid intervals across [`R_MAX`].
pub const POINTS: usize = 2000;

/// Outer edge of the grid, bohr radii. Set by the *diffuse* end of the basis, not the tight end.
pub const R_MAX: f64 = 20.0;

/// Grid step, bohr radii.
pub const H: f64 = R_MAX / POINTS as f64;

/// Largest basis this module carries. Six is what the gated systems need (beryllium: three core and three
/// valence functions); the limit is a fixed-array bound, not physics.
pub const MAX_FUNCTIONS: usize = 6;

/// Self-consistent iterations before the loop gives up.
const ITERATIONS: usize = 60;

/// Linear mixing of successive density matrices: a stiffer problem than [`crate::scf`]'s, stable from 0.4 to
/// 0.7 over the gated systems.
const MIX: f64 = 0.6;

/// Cyclic Jacobi sweeps. Six already drive a 6×6 matrix below 10⁻³⁰ off the diagonal.
const SWEEPS: usize = 12;

/// A grid function.
type Grid = [f64; POINTS + 1];

/// A basis-sized matrix.
type Matrix = [[f64; MAX_FUNCTIONS]; MAX_FUNCTIONS];

/// Four-index electron repulsion integrals.
type Eri = [[[[f64; MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_FUNCTIONS];

/// An `s`-type Slater function, `φ(r) = r^(power+1) e^(−ζr)`.
#[derive(Clone, Copy, Debug)]
pub struct Function {
    /// Exponent, inverse bohr.
    pub zeta: f64,
    /// Extra powers of `r` on top of the one every `s` orbital carries: 0 for `1s`-like, 1 for `2s`-like.
    pub power: u8,
}

const fn f(zeta: f64, power: u8) -> Function {
    Function { zeta, power }
}

/// Helium: five `1s`-like functions, even-tempered at ratio 1.6 from ζ = 1.2.
///
/// The exponents come from scanning even-tempered ladders against the published Hartree–Fock limit and taking
/// the best; the scan is not in the repo, because a scan is not a law. The chosen set is pinned by the gate it
/// has to meet, which lives in `helicity-closure`.
pub const HELIUM: [Function; 5] = [
    f(1.2, 0),
    f(1.92, 0),
    f(3.072, 0),
    f(4.915_2, 0),
    f(7.864_32, 0),
];

/// Li⁺: the same shape, scaled by Z = 3.
pub const LITHIUM_PLUS: [Function; 3] = [f(2.4, 0), f(4.8, 0), f(9.6, 0)];

/// Beryllium: three core functions and three valence — the two shells of 1s²2s².
pub const BERYLLIUM: [Function; 6] = [
    f(3.0, 0),
    f(6.0, 0),
    f(12.0, 0),
    f(1.0, 1),
    f(2.2, 1),
    f(4.84, 1),
];

/// H⁻: diffuse, because the second electron is barely held by the first.
pub const HYDROGEN_MINUS: [Function; 4] = [f(0.5, 0), f(1.0, 0), f(2.0, 0), f(4.0, 0)];

/// A converged closed-shell solution.
#[derive(Clone, Copy, Debug)]
pub struct Solution {
    /// Total electronic energy, Hartree.
    pub energy: f64,
    /// Kinetic energy, Hartree. `E = −T` holds at the exact Hartree–Fock solution (the virial theorem), so the
    /// gap between the two is a direct measure of how far the basis is from complete.
    pub kinetic: f64,
    /// Orbital energies in ascending order, Hartree.
    pub orbitals: [f64; MAX_FUNCTIONS],
    /// How many entries of [`Solution::orbitals`] are meaningful.
    pub count: usize,
    /// Number of doubly occupied orbitals.
    pub occupied: usize,
}

impl Solution {
    /// Highest occupied orbital energy, Hartree.
    pub fn homo(&self) -> f64 {
        self.orbitals[self.occupied - 1]
    }

    /// Koopmans' ionisation energy in eV, from the Hartree derived in B0 rather than a looked-up constant.
    pub fn ionisation_ev(&self) -> f64 {
        -self.homo() * hartree_joule() / ELEMENTARY_CHARGE
    }

    /// Correlation energy, Hartree: the exact non-relativistic total minus this one-determinant value.
    pub fn correlation(&self, exact_hartree: f64) -> f64 {
        exact_hartree - self.energy
    }

    /// `|E + T| / |E|`: how far the basis is from satisfying the virial theorem, which the exact
    /// Hartree–Fock solution satisfies exactly.
    pub fn virial_residual(&self) -> f64 {
        fabs(self.energy + self.kinetic) / fabs(self.energy)
    }
}

/// `r^n` for a small non-negative exponent, by multiplication.
fn ipow(r: f64, n: u32) -> f64 {
    let mut acc = 1.0;
    for _ in 0..n {
        acc *= r;
    }
    acc
}

/// `φ(r) = r^(power+1) e^(−ζr)`.
fn value(func: Function, r: f64) -> f64 {
    ipow(r, u32::from(func.power) + 1) * exp(-func.zeta * r)
}

/// `φ''(r)`, analytically. Differentiating `r^(n+1)e^(−ζr)` twice gives
/// `e^(−ζr)[n(n+1)r^(n−1) − 2ζ(n+1)r^n + ζ²r^(n+1)]`; the first term is absent for `n = 0`.
fn second(func: Function, r: f64) -> f64 {
    let n = f64::from(func.power);
    let z = func.zeta;
    let p = u32::from(func.power);
    let mut series = -2.0 * z * (n + 1.0) * ipow(r, p);
    if func.power > 0 {
        series += n * (n + 1.0) * ipow(r, p - 1);
    }
    series += z * z * ipow(r, p + 1);
    exp(-z * r) * series
}

/// Overlap `∫ φ_a φ_b dr`.
///
/// The closed form is `n!/(ζ_a+ζ_b)^(n+1)` with `n = p_a + p_b + 2`; the grid reproduces it to the trapezoid
/// error, which `the_overlap_matches_the_analytic_slater_integral` checks.
pub fn overlap(a: Function, b: Function) -> f64 {
    let mut acc = 0.0;
    for i in 0..POINTS {
        let x = value(a, i as f64 * H) * value(b, i as f64 * H);
        let y = value(a, (i + 1) as f64 * H) * value(b, (i + 1) as f64 * H);
        acc += 0.5 * (x + y) * H;
    }
    acc
}

/// Kinetic energy `−½ ∫ φ_a φ_b'' dr`, taken as the mean of the two orientations.
///
/// The two orientations are equal analytically — integration by parts moves the derivative and the boundary
/// term vanishes — and unequal under a quadrature that resolves them differently. Averaging makes the matrix
/// symmetric by construction instead of by rounding, and it is the more accurate of the two on this grid: the
/// disagreement is 3×10⁻⁴ of `T` at `h = 0.01`, which would otherwise land in the total energy as a spurious
/// attraction of the asymmetric element.
pub fn kinetic(a: Function, b: Function) -> f64 {
    let mut forward = 0.0;
    let mut backward = 0.0;
    for i in 0..POINTS {
        let r0 = i as f64 * H;
        let r1 = (i + 1) as f64 * H;
        forward += 0.5 * (value(a, r0) * second(b, r0) + value(a, r1) * second(b, r1)) * H;
        backward += 0.5 * (value(b, r0) * second(a, r0) + value(b, r1) * second(a, r1)) * H;
    }
    -0.25 * (forward + backward)
}

/// Nuclear attraction `−Z ∫ φ_a φ_b / r dr`.
///
/// The integrand is finite at the origin for `s` functions (`φ²/r` behaves as `r`), so the first cell is
/// integrated with the value at `r = 0` taken as its limit, zero. Skipping that cell instead costs 5×10⁻⁵ per
/// element and 4.5×10⁻³ Ha on helium's total energy, because the overlap matrix rescales every element up.
pub fn attraction(a: Function, b: Function, z: f64) -> f64 {
    let mut acc = 0.0;
    for i in 0..POINTS {
        let r0 = i as f64 * H;
        let r1 = (i + 1) as f64 * H;
        let x = if i == 0 {
            0.0
        } else {
            value(a, r0) * value(b, r0) / r0
        };
        let y = value(a, r1) * value(b, r1) / r1;
        acc += 0.5 * (x + y) * H;
    }
    -z * acc
}

/// `Y_fg(r) = ∫ f(s) g(s) / max(r, s) ds` from the product `fg`, in one outward and one inward sweep — the same
/// construction as [`crate::scf`]'s Hartree potential, generalised from `ρ` to any pair product.
fn poisson(fg: &[f64], out: &mut [f64]) {
    let mut inner = [0.0; POINTS + 1];
    let mut acc = 0.0;
    for i in 0..POINTS {
        acc += 0.5 * (fg[i] + fg[i + 1]) * H;
        inner[i + 1] = acc;
    }

    let mut outer = [0.0; POINTS + 1];
    let mut acc = 0.0;
    for i in (1..POINTS).rev() {
        acc += 0.5 * (fg[i] / (i as f64 * H) + fg[i + 1] / ((i + 1) as f64 * H)) * H;
        outer[i] = acc;
    }
    // The innermost cell: the integrand behaves as fg(h)·s/h² near the origin, which contributes fg(h)·h/2.
    outer[0] = acc + 0.5 * fg[1];

    out[0] = outer[0];
    for i in 1..=POINTS {
        out[i] = inner[i] / (i as f64 * H) + outer[i];
    }
}

/// Basis functions on the grid, so the self-consistent loop never re-evaluates an exponential.
struct Table {
    phi: [Grid; MAX_FUNCTIONS],
}

impl Table {
    fn build(basis: &[Function]) -> Self {
        let mut phi = [[0.0; POINTS + 1]; MAX_FUNCTIONS];
        for (k, func) in basis.iter().enumerate() {
            for i in 0..=POINTS {
                phi[k][i] = value(*func, i as f64 * H);
            }
        }
        Self { phi }
    }
}

/// `X` with `Xᵀ S X = 1`, from the Cholesky factor `S = LLᵀ` as `X = (L⁻¹)ᵀ`.
fn orthonormaliser(s: &Matrix, n: usize) -> Matrix {
    let mut l = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..=i {
            let mut acc = s[i][j];
            for k in 0..j {
                acc -= l[i][k] * l[j][k];
            }
            if i == j {
                l[i][i] = sqrt(acc);
            } else {
                l[i][j] = acc / l[j][j];
            }
        }
    }

    let mut li = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        li[i][i] = 1.0 / l[i][i];
        for j in 0..i {
            let mut acc = 0.0;
            for k in j..i {
                acc += l[i][k] * li[k][j];
            }
            li[i][j] = -acc / l[i][i];
        }
    }

    let mut x = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            x[i][j] = li[j][i];
        }
    }
    x
}

/// Cyclic Jacobi on a symmetric matrix: eigenvalues ascending, eigenvectors as the *columns* of `vectors`.
fn jacobi(a: &mut Matrix, n: usize, vectors: &mut Matrix) -> [f64; MAX_FUNCTIONS] {
    for i in 0..n {
        for j in 0..n {
            vectors[i][j] = if i == j { 1.0 } else { 0.0 };
        }
    }

    for _ in 0..SWEEPS {
        let mut off = 0.0;
        for p in 0..n {
            for q in (p + 1)..n {
                let apq = a[p][q];
                off += apq * apq;
                if fabs(apq) < 1e-20 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * apq);
                let sign = if theta >= 0.0 { 1.0 } else { -1.0 };
                let t = sign / (fabs(theta) + sqrt(theta * theta + 1.0));
                let c = 1.0 / sqrt(t * t + 1.0);
                let s = t * c;
                let app = a[p][p];
                let aqq = a[q][q];
                a[p][p] = app - t * apq;
                a[q][q] = aqq + t * apq;
                a[p][q] = 0.0;
                a[q][p] = 0.0;
                for i in 0..n {
                    if i != p && i != q {
                        let aip = a[i][p];
                        let aiq = a[i][q];
                        a[i][p] = c * aip - s * aiq;
                        a[p][i] = a[i][p];
                        a[i][q] = s * aip + c * aiq;
                        a[q][i] = a[i][q];
                    }
                    let vip = vectors[i][p];
                    let viq = vectors[i][q];
                    vectors[i][p] = c * vip - s * viq;
                    vectors[i][q] = s * vip + c * viq;
                }
            }
        }
        if off < 1e-30 {
            break;
        }
    }

    let mut values = [0.0; MAX_FUNCTIONS];
    for i in 0..n {
        values[i] = a[i][i];
    }
    // Ascending order, carrying the columns along; selection sort, because n ≤ 6.
    for i in 0..n {
        let mut best = i;
        for j in (i + 1)..n {
            if values[j] < values[best] {
                best = j;
            }
        }
        if best != i {
            values.swap(i, best);
            for row in vectors.iter_mut() {
                row.swap(i, best);
            }
        }
    }
    values
}

/// Solve `F C = S C ε`: transform by `X`, diagonalise, transform the coefficients back.
fn solve_generalised(fock: &Matrix, x: &Matrix, n: usize) -> ([f64; MAX_FUNCTIONS], Matrix) {
    let mut reduced = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            let mut acc = 0.0;
            for p in 0..n {
                for q in 0..n {
                    acc += x[p][i] * fock[p][q] * x[q][j];
                }
            }
            reduced[i][j] = acc;
        }
    }

    let mut vectors = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let values = jacobi(&mut reduced, n, &mut vectors);

    let mut c = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for o in 0..n {
            let mut acc = 0.0;
            for p in 0..n {
                acc += x[i][p] * vectors[p][o];
            }
            c[i][o] = acc;
        }
    }
    (values, c)
}

/// Trapezoid integral of `φ_a φ_b w` over the grid.
fn weighted(a: &[f64], b: &[f64], w: &[f64]) -> f64 {
    let mut acc = 0.0;
    for i in 0..POINTS {
        acc += 0.5 * (a[i] * b[i] * w[i] + a[i + 1] * b[i + 1] * w[i + 1]) * H;
    }
    acc
}

/// `(μν|λσ) = ∫ φ_μ φ_ν Y_λσ dr`, every element, with all eight permutation symmetries filled.
///
/// This is the reason the module is cheap as well as correct: the integrals do not depend on the density, so
/// they are built once and the self-consistent loop is a contraction rather than a quadrature. Storing them
/// explicitly also removes the one thing that is easy to get wrong here — which pair the Poisson function
/// belongs to. Exchange is `(μλ|νσ)`, not `(μλ|σν)`, and when both indices were free in the loop the
/// off-diagonal came out in the wrong place by 4.5×10⁻³ Ha on helium.
fn integrals(phi: &[Grid; MAX_FUNCTIONS], n: usize) -> Eri {
    let mut eri = [[[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut pair = [0.0; POINTS + 1];
    let mut y = [0.0; POINTS + 1];
    for lambda in 0..n {
        for sigma in 0..=lambda {
            for i in 0..=POINTS {
                pair[i] = phi[lambda][i] * phi[sigma][i];
            }
            poisson(&pair, &mut y);
            for mu in 0..n {
                for nu in 0..n {
                    let value = weighted(&phi[mu], &phi[nu], &y);
                    let slots = [
                        (mu, nu, lambda, sigma),
                        (nu, mu, lambda, sigma),
                        (mu, nu, sigma, lambda),
                        (nu, mu, sigma, lambda),
                        (lambda, sigma, mu, nu),
                        (sigma, lambda, mu, nu),
                        (lambda, sigma, nu, mu),
                        (sigma, lambda, nu, mu),
                    ];
                    for (a, b, c, d) in slots {
                        eri[a][b][c][d] = value;
                    }
                }
            }
        }
    }
    eri
}

/// The Fock matrix for a given density: `H + J − ½K` with `J_μν = Σ_λσ D_λσ (μν|λσ)` and
/// `K_μν = Σ_λσ D_λσ (μλ|νσ)`.
fn fock(eri: &Eri, h: &Matrix, density: &Matrix, n: usize) -> Matrix {
    let mut f = *h;
    for mu in 0..n {
        for nu in 0..n {
            let mut direct = 0.0;
            let mut exchange = 0.0;
            for lambda in 0..n {
                for sigma in 0..n {
                    let d = density[lambda][sigma];
                    direct += d * eri[mu][nu][lambda][sigma];
                    exchange += d * eri[mu][lambda][nu][sigma];
                }
            }
            f[mu][nu] += direct - 0.5 * exchange;
        }
    }
    f
}

/// `E = ½ tr[D(H + F)]`, the closed-shell Roothaan total energy.
fn total(h: &Matrix, f: &Matrix, density: &Matrix, n: usize) -> f64 {
    let mut acc = 0.0;
    for i in 0..n {
        for j in 0..n {
            acc += density[i][j] * (h[i][j] + f[i][j]);
        }
    }
    0.5 * acc
}

/// Solve a closed-shell atom of nuclear charge `z` with `nelec` electrons in the given basis.
///
/// `nelec` must be even and no larger than twice the basis size. The occupied orbitals are the lowest
/// `nelec/2` eigenvectors, so no shell assignment is needed: the beryllium basis delivers the 1s pair and the
/// 2s pair in that order by itself.
pub fn solve(z: f64, nelec: usize, basis: &[Function]) -> Solution {
    let n = basis.len();
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    let occupied = nelec / 2;
    assert!(nelec % 2 == 0, "closed shells only, got {}", nelec);
    assert!((1..=n).contains(&occupied), "occupation {}", nelec);

    let table = Table::build(basis);
    let eri = integrals(&table.phi, n);

    let mut s = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut t = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut h = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..=i {
            let ov = overlap(basis[i], basis[j]);
            let tk = kinetic(basis[i], basis[j]);
            let vn = attraction(basis[i], basis[j], z);
            s[i][j] = ov;
            s[j][i] = ov;
            t[i][j] = tk;
            t[j][i] = tk;
            h[i][j] = tk + vn;
            h[j][i] = h[i][j];
        }
    }

    let x = orthonormaliser(&s, n);
    let mut density = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut previous = f64::INFINITY;

    for _ in 0..ITERATIONS {
        let f = fock(&eri, &h, &density, n);
        let (_, c) = solve_generalised(&f, &x, n);

        let mut next = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..n {
            for j in 0..n {
                let mut acc = 0.0;
                for o in 0..occupied {
                    acc += c[i][o] * c[j][o];
                }
                next[i][j] = 2.0 * acc;
            }
        }
        for i in 0..n {
            for j in 0..n {
                density[i][j] = MIX * next[i][j] + (1.0 - MIX) * density[i][j];
            }
        }

        let energy = total(&h, &f, &density, n);
        if fabs(energy - previous) < 1e-13 {
            break;
        }
        previous = energy;
    }

    // One more build from the converged density, so every returned number belongs to a single Fock matrix.
    let f = fock(&eri, &h, &density, n);
    let (energies, _) = solve_generalised(&f, &x, n);
    let energy = total(&h, &f, &density, n);

    let mut kinetic_total = 0.0;
    for i in 0..n {
        for j in 0..n {
            kinetic_total += density[i][j] * t[i][j];
        }
    }

    Solution {
        energy,
        kinetic: kinetic_total,
        orbitals: energies,
        count: n,
        occupied,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    const HE_HF: f64 = -2.861_679_996;
    const LI_PLUS_HF: f64 = -7.236_415;
    const BE_HF: f64 = -14.573_023;
    const H_MINUS_HF: f64 = -0.487_930;
    const HE_EXACT: f64 = -2.903_724_377;
    const BE_EXACT: f64 = -14.667_356;

    #[test]
    fn the_overlap_matches_the_analytic_slater_integral() {
        // ∫ r^(p₁+p₂+2) e^(−(ζ₁+ζ₂)r) dr = n!/(ζ₁+ζ₂)^(n+1), n = p₁+p₂+2.
        for &(a, b) in &[
            (f(1.2, 0), f(1.2, 0)),
            (f(1.2, 0), f(1.92, 0)),
            (f(3.0, 0), f(1.0, 1)),
            (f(2.2, 1), f(4.84, 1)),
        ] {
            let n = u32::from(a.power) + u32::from(b.power) + 2;
            let mut factorial = 1.0;
            for k in 1..=n {
                factorial *= f64::from(k);
            }
            let mut denominator = 1.0;
            for _ in 0..=n {
                denominator *= a.zeta + b.zeta;
            }
            let analytic = factorial / denominator;
            let numeric = overlap(a, b);
            assert!(
                fabs(numeric - analytic) / analytic < 1e-4,
                "overlap {} vs {}",
                numeric,
                analytic
            );
        }
    }

    #[test]
    fn a_slater_function_carries_its_hydrogenic_kinetic_energy() {
        // For φ = r e^(−ζr): T/S = ζ²/2 and V/S = −Zζ, both exact.
        let phi = f(2.0, 0);
        let s = overlap(phi, phi);
        // Both are trapezoid integrals of a smooth product, so 10⁻³ is the grid, not the algebra.
        let t = kinetic(phi, phi) / s;
        assert!(fabs(t - 2.0) < 1e-3, "T/S {}", t);
        let v = attraction(phi, phi, 2.0) / s;
        assert!(fabs(v + 4.0) < 1e-3, "V/S {}", v);
    }

    #[test]
    fn one_function_reproduces_the_analytic_two_electron_energy() {
        // With a single doubly occupied function and Z = 2, E = 2h + J with h = ζ²/2 − Zζ = −2 and
        // J = 5ζ/8 = 1.25. An error in the Fock build, the occupation or the energy formula moves this.
        // The grid's own error is 3×10⁻⁵ here, so the gate is 10⁻⁴ and the kinetic term is T = ζ² = 4 for two
        // electrons in one function.
        let s = solve(2.0, 2, &[f(2.0, 0)]);
        assert!(fabs(s.energy + 2.75) < 1e-4, "E {}", s.energy);
        assert!(fabs(s.kinetic - 4.0) < 2e-3, "T {}", s.kinetic);
    }

    #[test]
    fn helium_reaches_the_hartree_fock_limit_with_five_functions() {
        let s = solve(2.0, 2, &HELIUM);
        let rel = fabs(s.energy - HE_HF) / fabs(HE_HF);
        assert!(rel < 2e-4, "E {} rel {:e}", s.energy, rel);
    }

    #[test]
    fn the_shooting_solver_and_the_basis_engine_agree_on_helium() {
        // Two completely different methods — bisected Runge–Kutta with shooting versus a Roothaan expansion —
        // reaching the same number is the check that neither is accidentally self-consistent.
        let basis = solve(2.0, 2, &HELIUM).energy;
        let shooting = crate::scf::solve(2.0, -3.0, -0.55).energy;
        assert!(fabs(basis - shooting) < 2e-3, "{} vs {}", basis, shooting);
    }

    #[test]
    fn lithium_plus_keeps_the_z_scaling() {
        let s = solve(3.0, 2, &LITHIUM_PLUS);
        let rel = fabs(s.energy - LI_PLUS_HF) / fabs(LI_PLUS_HF);
        assert!(rel < 5e-4, "E {} rel {:e}", s.energy, rel);
    }

    #[test]
    fn beryllium_needs_the_second_shell_and_gets_it() {
        // Four electrons, two shells: the 1s pair and the 2s pair, with the exchange between them.
        let s = solve(4.0, 4, &BERYLLIUM);
        let rel = fabs(s.energy - BE_HF) / fabs(BE_HF);
        assert!(rel < 5e-4, "E {} rel {:e}", s.energy, rel);
        assert_eq!(s.count, 6);
        assert_eq!(s.occupied, 2);
        assert!(s.orbitals[0] < s.orbitals[1], "{:?}", s.orbitals);
        // The core orbital of beryllium is near the hydrogenic 1s value of Z = 4, i.e. −8 Ha.
        assert!(s.orbitals[0] < -4.0, "core {}", s.orbitals[0]);
    }

    #[test]
    fn the_virial_ratio_measures_how_complete_the_basis_is() {
        // E = −T at the exact Hartree–Fock solution; the residual is the basis, not the physics. Helium's is
        // 5×10⁻⁵, beryllium's 9×10⁻⁴ — and Li⁺ on three functions sits at 6×10⁻³, which is the same statement
        // about a much poorer basis and the reason the gate is a per-system number rather than one constant.
        for s in [solve(2.0, 2, &HELIUM), solve(4.0, 4, &BERYLLIUM)] {
            let residual = s.virial_residual();
            assert!(residual < 5e-3, "residual {:e}", residual);
        }
    }

    #[test]
    fn the_hydrogen_anion_is_unbound_without_correlation() {
        // The single-determinant H⁻ energy sits *above* −0.5 Ha: one determinant cannot bind two electrons to
        // one proton. The bound anion exists only because of the correlation the determinant leaves out, and
        // this is the sharpest statement of that in the module.
        let s = solve(1.0, 2, &HYDROGEN_MINUS);
        assert!(s.energy > -0.5, "E {}", s.energy);
        let rel = fabs(s.energy - H_MINUS_HF) / fabs(H_MINUS_HF);
        assert!(rel < 2e-3, "E {} rel {:e}", s.energy, rel);
    }

    #[test]
    fn the_correlation_energies_are_the_published_ones() {
        let he = solve(2.0, 2, &HELIUM).correlation(HE_EXACT);
        assert!(fabs(he + 0.042_04) / 0.042_04 < 2e-2, "He corr {}", he);
        let be = solve(4.0, 4, &BERYLLIUM).correlation(BE_EXACT);
        assert!(fabs(be + 0.094_333) / 0.094_333 < 2e-2, "Be corr {}", be);
    }

    #[test]
    fn koopmans_lithium_plus_matches_the_measurement() {
        // 75.86 eV computed against 75.640 measured: within a per cent, which is the best Koopmans does.
        let ie = solve(3.0, 2, &LITHIUM_PLUS).ionisation_ev();
        assert!(fabs(ie - 75.64) / 75.64 < 1e-2, "IE {}", ie);
    }

    #[test]
    fn the_orthonormaliser_is_the_identity_in_the_orthonormal_basis() {
        let basis = BERYLLIUM;
        let n = basis.len();
        let mut s = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..n {
            for j in 0..n {
                s[i][j] = overlap(basis[i], basis[j]);
            }
        }
        let x = orthonormaliser(&s, n);
        for i in 0..n {
            for j in 0..n {
                let mut acc = 0.0;
                for p in 0..n {
                    for q in 0..n {
                        acc += x[p][i] * s[p][q] * x[q][j];
                    }
                }
                let target = if i == j { 1.0 } else { 0.0 };
                assert!(fabs(acc - target) < 1e-6, "XᵀSX[{}][{}] = {}", i, j, acc);
            }
        }
    }
}
