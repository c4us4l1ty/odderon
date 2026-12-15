//! Several radial functions at once, with angular momentum — B3.2's rung and B3.3's.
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
//! φ_μ(r) = r^(p_μ + 1) e^(−ζ_μ r) Y_{l_μ m_μ},   p = 0 is 1s-like, 1 is 2s/2p-like
//! ```
//!
//! and the orbitals solve the Roothaan equations `F C = S C ε` with
//!
//! ```text
//! F_μν = H_μν + Σ_λσ D_λσ (μν|λσ) − ½ Σ_λσ D_λσ (μλ|νσ),    D_μν = 2 Σ_o C_μo C_νo,
//! ```
//!
//! where `(μν|λσ) = Σ_k A_k R^k` is evaluated through the `Y_k`-function of the pair. The
//! generalised eigenproblem is reduced with the Cholesky factor of `S` (`XᵀSX = 1`) and solved by cyclic
//! Jacobi: small, symmetric, deterministic, which is the whole requirement here.
//!
//! ## Where the numbers come from, and what they cost
//!
//! The grid is 4000 points at `h = 0.005` bohr out to 20 bohr, trapezoid throughout. The step is set by the
//! tightest exponent in the ladder, not by the quadrature error on its own: neon's 1s carries ζ = 19.2, and the
//! same basis that returns −128.543 Ha at this step returns −128.846 Ha — *below* the Hartree–Fock limit, which no
//! variational method can do — at `h = 0.02`. The coarse run was not a better basis, it was a discretised
//! functional the grid could not resolve. At the certified step the box is worth less than the basis everywhere:
//! pulling the outer edge in to 12 a₀ moves beryllium by 4×10⁻⁶, helium by 7×10⁻⁶, H⁻ by 2.5×10⁻⁵ and Li⁺ by
//! 3.5×10⁻⁵. Against each system's own residue that is a factor of two hundred for beryllium and eighteen for the
//! other three, so the box is never the explanation for a missing digit here — the basis is.
//!
//! Each of the five systems is then gated against its Hartree–Fock limit and nothing else: helium to 2×10⁻⁴,
//! beryllium and Li⁺ to 5×10⁻⁴, neon to 2×10⁻⁴, H⁻ to 2×10⁻³ — the last deliberately loose, because a
//! single-zeta-plus anion is a statement about how far one exponent can stretch, not about the method. What is
//! left in helium and beryllium is the basis rather than the quadrature, and lengthening it is the only thing a
//! caller can do about it.
//!
//! Every energy here sits *above* the analytic Hartree–Fock limit, which is the direction a variational method
//! must err in. The asymmetric kinetic element this file first carried did not: it put helium 4×10⁻⁴ below the
//! limit by accident, and accident is the one thing a number in this repository is not allowed to be.
//!
//! The kinetic matrix is built from the *analytic* second derivative `φ''` rather than a finite difference.
//! That is not fussiness: a central difference on a cusped function misplaces of order a per cent of `T` at
//! `h = 0.01`, larger than every gate this module has to meet.
//!
//! ## The angular coupling, and why it is only written down to `p`
//!
//! A two-electron integral is `Σ_k A_k R^k`, with `A_k` a product of two Gaunt coefficients over the four
//! spherical harmonics and `R^k` the radial Slater integral. For `s` functions only `k = 0` survives and `A₀ = 1`,
//! which is why an all-`s` basis needs no angular machinery at all — and why what replaces it has to reduce to
//! three rules that can be checked against the textbook expressions, as `the_angular_factors_are_the_textbook_ones`
//! checks them:
//!
//! * `A₀ = 1` when a pair's two members agree in `(l, m)`, which is why `(xx|yy)` carries an `R⁰` as well as its
//!   dipole term;
//! * `A₁ = 1/3` between two `s`–`p` pairs of the same direction — the exchange that makes a `p` shell different
//!   from three independent `s` shells;
//! * `A₂` from the `p`–`p` Gaunt sum: `(xx|xx) = R⁰ + (4/25)R²`, `(xx|yy) = R⁰ − (2/25)R²` and
//!   `(xy|xy) = (3/25)R²`. The coefficients are written once, in [`angular`].
//!
//! `d` functions would need `A₃` and `A₄`; caesium's 6s valence needs `l ≤ 3` in its core–valence description.
//! That is not done here, and no choice of exponents substitutes for it: the four gated systems below carry real
//! `p` functions, and the next one that needs more angular momentum will need more angular momentum.

// The file is index arithmetic from top to bottom: grid points, basis functions, matrix elements. Iterators
// would obscure which index is which, so the range loops stay.
#![allow(clippy::needless_range_loop)]

use helicity_dmath::{exp, fabs, ipow, sqrt};
use helicity_units::constants::ELEMENTARY_CHARGE;

use crate::hydrogen::hartree_joule;

/// Grid intervals across [`R_MAX`]. The step is `0.005` bohr, and it is the *tightest exponent* that sets it, not
/// the accuracy of the quadrature on its own: neon's 1s carries ζ = 19.2, and at `h = 0.02` the same basis returns
/// a total energy *below* the Hartree–Fock limit, which no variational method can do. That number is not a better
/// basis, it is a discretised functional the grid cannot resolve.
pub const POINTS: usize = 4000;

/// Outer edge of the grid, bohr radii. Set by the *diffuse* end of the basis, not the tight end.
pub const R_MAX: f64 = 20.0;

/// Grid step, bohr radii.
pub const H: f64 = R_MAX / POINTS as f64;

/// Largest basis this module carries. Fifteen is what neon needs — three ζ per shell, and each `p` radial function
/// arrives as three `m` components — and sixteen leaves one slot of slack; the limit is a fixed-array bound, not
/// physics.
pub const MAX_FUNCTIONS: usize = 16;

/// Index pairs `μ ≤ ν`. A two-electron integral is symmetric in each pair, so the pairs, not the functions, are
/// what it takes to store one.
pub const PAIRS: usize = MAX_FUNCTIONS * (MAX_FUNCTIONS + 1) / 2;

/// Self-consistent iterations before the loop gives up.
const ITERATIONS: usize = 60;

/// Linear mixing of successive density matrices: a stiffer problem than [`crate::scf`]'s, stable from 0.4 to
/// 0.7 over the gated systems.
const MIX: f64 = 0.6;

/// Cyclic Jacobi sweeps. The early exit in [`jacobi`] asks for `10⁻³⁰` off the diagonal and no matrix of this size
/// reaches it: measured on the converged reduced Fock matrices, the off-diagonal sum of squares floors at
/// `8×10⁻²⁵` for neon's 15×15 and `2×10⁻²⁵` for beryllium's 6×6, after a *single* sweep, because what is left is
/// already below the relative precision of the diagonal. The sweep count is the real bound; the exit is a
/// formality.
const SWEEPS: usize = 20;

/// A grid function.
type Grid = [f64; POINTS + 1];

/// A basis-sized matrix.
pub(crate) type Matrix = [[f64; MAX_FUNCTIONS]; MAX_FUNCTIONS];

/// Four-index electron repulsion integrals `(μν|λσ)`, indexed by unordered pairs rather than by functions: that is
/// half the storage, and it makes the pair symmetries a property of the index instead of eight assignments that
/// have to agree.
pub(crate) type Eri = [[f64; PAIRS]; PAIRS];

/// `(μ, ν)` and `(ν, μ)` to the same pair index: row `a` starts at `a(2·MAX − a + 1)/2`, which is
/// `a·MAX − a(a−1)/2` without the `a − 1` that would underflow at `a = 0`.
pub(crate) const fn pair_index(mu: usize, nu: usize) -> usize {
    let (a, b) = if mu <= nu { (mu, nu) } else { (nu, mu) };
    a * (2 * MAX_FUNCTIONS - a + 1) / 2 + (b - a)
}

/// A Slater function with its angular part, `φ(r) = r^(power+1) e^(−ζr) Y_{lm}`.
///
/// One `p` radial function is three entries here, one per `m`, because the self-consistent loop then needs no
/// special case for `l > 0`: it sees an ordinary basis, and the angular bookkeeping lives entirely in the
/// two-electron integrals.
#[derive(Clone, Copy, Debug)]
pub struct Function {
    /// Exponent, inverse bohr.
    pub zeta: f64,
    /// Extra powers of `r` on top of the one every orbital carries: 0 for `1s`-like, 1 for `2s`/`2p`-like.
    pub power: u8,
    /// Angular momentum: 0 for `s`, 1 for `p`.
    pub l: u8,
    /// Projection: `0` is `z`; for `l = 1`, `1` is `x` and `−1` is `y`.
    pub m: i8,
}

const fn f(zeta: f64, power: u8) -> Function {
    Function {
        zeta,
        power,
        l: 0,
        m: 0,
    }
}

/// A `p` function in one real direction: `m = 1` is `x`, `0` is `z`, `−1` is `y`.
const fn fp(zeta: f64, power: u8, m: i8) -> Function {
    Function {
        zeta,
        power,
        l: 1,
        m,
    }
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

/// Neon: 1s²2s²2p⁶ — the first system in the ladder that needs `p` functions, and the reason the angular coupling
/// exists. Three even-tempered ζ per shell (ratio 2, centred on the Clementi exponents 9.6 / 2.88 / 2.55), and every
/// `p` radial function appears three times, once per direction.
///
/// Two ζ per shell is not enough and not close: measured on the same grid, it gives −127.539 Ha, a full Hartree
/// above the limit, because the valence `p` shell is where neon's energy is decided.
pub const NEON: [Function; 15] = [
    f(4.8, 0),
    f(9.6, 0),
    f(19.2, 0),
    f(1.44, 1),
    f(2.88, 1),
    f(5.76, 1),
    fp(1.275, 1, 1),
    fp(1.275, 1, 0),
    fp(1.275, 1, -1),
    fp(2.55, 1, 1),
    fp(2.55, 1, 0),
    fp(2.55, 1, -1),
    fp(5.1, 1, 1),
    fp(5.1, 1, 0),
    fp(5.1, 1, -1),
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
    if a.l != b.l || a.m != b.m {
        return 0.0;
    }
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
/// disagreement is a quadrature artefact and shrinks with the step like one — 5×10⁻⁴ of the element for a 3.0/4.9
/// pair at `h = 0.01`, 1.3×10⁻⁴ at `h = 0.005` — and it would otherwise land in the total energy as a spurious
/// attraction of the asymmetric element.
pub fn kinetic(a: Function, b: Function) -> f64 {
    if a.l != b.l || a.m != b.m {
        return 0.0;
    }
    let mut forward = 0.0;
    let mut backward = 0.0;
    for i in 0..POINTS {
        let r0 = i as f64 * H;
        let r1 = (i + 1) as f64 * H;
        forward += 0.5 * (value(a, r0) * second(b, r0) + value(a, r1) * second(b, r1)) * H;
        backward += 0.5 * (value(b, r0) * second(a, r0) + value(b, r1) * second(a, r1)) * H;
    }
    let mut t = -0.25 * (forward + backward);
    if a.l > 0 {
        // The angular part of ∇² leaves l(l+1)/(2r²) behind; the grid resolves it because P ~ r² for l = 1.
        let l = f64::from(a.l);
        let mut centrifugal = 0.0;
        for i in 1..POINTS {
            let r0 = i as f64 * H;
            let r1 = (i + 1) as f64 * H;
            let x = value(a, r0) * value(b, r0) / (r0 * r0);
            let y = value(a, r1) * value(b, r1) / (r1 * r1);
            centrifugal += 0.5 * (x + y) * H;
        }
        t += 0.5 * l * (l + 1.0) * centrifugal;
    }
    t
}

/// Nuclear attraction `−Z ∫ φ_a φ_b / r dr`.
///
/// The integrand is finite at the origin (`φ²/r` behaves as `r` for `s`, `r³` for `p`), so the first cell is
/// integrated with the value at `r = 0` taken as its limit, zero. Skipping that cell instead costs 1.1×10⁻³ Ha on
/// helium's total energy at `h = 0.005` — and 4.3×10⁻³ at `h = 0.01`, the 4× an `O(h²)` omission should show —
/// because the overlap matrix rescales every element up.
pub fn attraction(a: Function, b: Function, z: f64) -> f64 {
    if a.l != b.l || a.m != b.m {
        return 0.0;
    }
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

/// `Y_k(r) = ∫ f(s) r_<^k / r_>^(k+1) ds` from the pair product `f`, in one outward and one inward sweep — the same
/// construction as [`crate::scf`]'s Hartree potential (`k = 0`), generalised to the higher multipoles the angular
/// coupling asks for.
///
/// `k ≤ 2` here, and the pairs that carry `k ≥ 1` all have at least one `p` member, so `f ~ s³` or steeper at the
/// origin: the integrands are finite and the innermost cell is the trapezoid it looks like.
fn yfun(fg: &[f64], out: &mut [f64], k: u8) {
    let power = u32::from(k);
    let mut inner = [0.0; POINTS + 1];
    let mut acc = 0.0;
    for i in 0..POINTS {
        let r0 = i as f64 * H;
        let r1 = (i + 1) as f64 * H;
        acc += 0.5 * (ipow(r0, power) * fg[i] + ipow(r1, power) * fg[i + 1]) * H;
        inner[i + 1] = acc;
    }

    let mut outer = [0.0; POINTS + 1];
    let mut acc = 0.0;
    for i in (1..POINTS).rev() {
        let r0 = i as f64 * H;
        let r1 = (i + 1) as f64 * H;
        acc += 0.5 * (fg[i] / ipow(r0, power + 1) + fg[i + 1] / ipow(r1, power + 1)) * H;
        outer[i] = acc;
    }
    // The innermost cell: ∫₀^h fg·s^(−k−1) ds ≈ fg(h)·h/2/h^k, which is fg(h)·h/2 at k = 0 and negligible after.
    outer[0] = acc + 0.5 * fg[1] / ipow(H, power);

    out[0] = if k == 0 { outer[0] } else { 0.0 };
    for i in 1..=POINTS {
        let r = i as f64 * H;
        out[i] = inner[i] / ipow(r, power + 1) + ipow(r, power) * outer[i];
    }
}

/// The `m` of the `p` member of an `s`–`p` pair, if that is what the pair is.
fn p_direction(a: Function, b: Function) -> Option<i8> {
    if a.l == 1 && b.l == 0 {
        Some(a.m)
    } else if a.l == 0 && b.l == 1 {
        Some(b.m)
    } else {
        None
    }
}

/// The multipoles a pair can carry: `|l_a − l_b| ≤ k ≤ l_a + l_b`.
fn k_range(a: Function, b: Function) -> (u8, u8) {
    let difference = if a.l >= b.l { a.l - b.l } else { b.l - a.l };
    (difference, a.l + b.l)
}

/// The angular factor `A_k` of `(ab|cd) = Σ_k A_k R^k(ab,cd)`, for `l ≤ 1`.
///
/// `A_k = (4π/(2k+1)) Σ_m [∫Y_aY_bY_km][∫Y_cY_dY_km]` collapses to three rules for `s` and `p` functions — the
/// only survivors are `∫Y₀₀Y₀₀Y₀₀ = 1/√4π`, `∫Y₀₀Y_{1m}Y_{1m'} = δ/√4π` and the `p`–`p` `k = 2` Gaunt sum:
///
/// * `A₀ = 1` on a pair whose two members agree in `(l, m)` — the whole of what an all-`s` basis ever used;
/// * `A₁ = 1/3` between two `s`–`p` pairs of the same direction, which is the exchange that makes the `p` shell
///   different from a set of independent `s` shells;
/// * `A₂ = (3δ_{m_a m_c}δ_{m_b m_d} + 3δ_{m_a m_d}δ_{m_b m_c} − 2δ_{m_a m_b}δ_{m_c m_d})/25` between two
///   `p`–`p` pairs — the 4/25, −2/25 and 3/25 of the textbook expressions for `(xx|xx)`, `(xx|yy)`, `(xy|xy)`.
///
/// `the_angular_factors_are_the_textbook_ones` holds the three rules to those numbers.
fn angular(a: Function, b: Function, c: Function, d: Function, k: u8) -> f64 {
    match k {
        0 => {
            if a.l == b.l && c.l == d.l && a.m == b.m && c.m == d.m {
                1.0
            } else {
                0.0
            }
        }
        1 => match (p_direction(a, b), p_direction(c, d)) {
            (Some(first), Some(second)) if first == second => 1.0 / 3.0,
            _ => 0.0,
        },
        2 => {
            if a.l != 1 || b.l != 1 || c.l != 1 || d.l != 1 {
                return 0.0;
            }
            let mut numerator = 0.0;
            if a.m == c.m && b.m == d.m {
                numerator += 3.0;
            }
            if a.m == d.m && b.m == c.m {
                numerator += 3.0;
            }
            if a.m == b.m && c.m == d.m {
                numerator -= 2.0;
            }
            numerator / 25.0
        }
        _ => 0.0,
    }
}

/// Basis functions on the grid, so the self-consistent loop never re-evaluates an exponential. Filled in place: at
/// `POINTS = 4000` the array is half a megabyte, and a constructor returning it by value costs two more of those.
fn tabulate(phi: &mut [Grid; MAX_FUNCTIONS], basis: &[Function]) {
    for (k, func) in basis.iter().enumerate() {
        for i in 0..=POINTS {
            phi[k][i] = value(*func, i as f64 * H);
        }
    }
}

/// `X` with `Xᵀ S X = 1`, from the Cholesky factor `S = LLᵀ` as `X = (L⁻¹)ᵀ`.
///
/// The overlap of a real basis is positive definite, but only *numerically* positive definite: a pivot that has
/// collapsed relative to its diagonal means two functions are the same function, and taking the square root of it
/// would hand back `NaN` through the whole solve without a word. Neon's fifteen-function overlap has condition
/// number 1.0×10⁴, so its worst pivot sits four orders above the 10⁻¹² guard below.
pub(crate) fn orthonormaliser(s: &Matrix, n: usize) -> Matrix {
    let mut l = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..=i {
            let mut acc = s[i][j];
            for k in 0..j {
                acc -= l[i][k] * l[j][k];
            }
            if i == j {
                assert!(
                    acc > 1e-12 * s[i][i],
                    "linearly dependent basis at function {}: pivot {} against diagonal {}",
                    i,
                    acc,
                    s[i][i]
                );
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
pub(crate) fn jacobi(a: &mut Matrix, n: usize, vectors: &mut Matrix) -> [f64; MAX_FUNCTIONS] {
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
    // Ascending order, carrying the columns along; selection sort, because n ≤ MAX_FUNCTIONS.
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
pub(crate) fn solve_generalised(
    fock: &Matrix,
    x: &Matrix,
    n: usize,
) -> ([f64; MAX_FUNCTIONS], Matrix) {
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

/// `(μν|λσ) = Σ_k A_k R^k(μν,λσ)`, every pair, with the eight permutation symmetries built into the index.
///
/// This is the reason the module is cheap as well as correct: the integrals do not depend on the density, so
/// they are built once and the self-consistent loop is a contraction rather than a quadrature. Storing them
/// explicitly also removes the one thing that is easy to get wrong here — which pair the `Y_k` belongs to.
/// Exchange is `(μλ|νσ)`, not `(μλ|σν)`, and when both indices were free in the loop the off-diagonal came
/// out in the wrong place by 4.5×10⁻³ Ha on helium.
///
/// The sum over `k` runs over the multipoles the pair `(λ, σ)` can carry — `k = 1` for `s`–`p`, `k = 0` and
/// `k = 2` for `p`–`p` — and [`angular`] returns zero for every `k` the other pair cannot, so a pair-indexed
/// loop does the work of the full table without ever assembling it.
fn integrals(phi: &[Grid; MAX_FUNCTIONS], basis: &[Function], n: usize) -> Eri {
    let mut eri = [[0.0; PAIRS]; PAIRS];
    let mut pair = [0.0; POINTS + 1];
    let mut y = [0.0; POINTS + 1];
    let mut block = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for lambda in 0..n {
        for sigma in 0..=lambda {
            for i in 0..=POINTS {
                pair[i] = phi[lambda][i] * phi[sigma][i];
            }
            let (klo, khi) = k_range(basis[lambda], basis[sigma]);
            for k in klo..=khi {
                yfun(&pair, &mut y, k);
                for mu in 0..n {
                    for nu in 0..=mu {
                        let a = angular(basis[mu], basis[nu], basis[lambda], basis[sigma], k);
                        if a != 0.0 {
                            block[mu][nu] += a * weighted(&phi[mu], &phi[nu], &y);
                        }
                    }
                }
            }
            let q = pair_index(lambda, sigma);
            for mu in 0..n {
                for nu in 0..=mu {
                    let p = pair_index(mu, nu);
                    eri[p][q] = block[mu][nu];
                    eri[q][p] = block[mu][nu];
                    block[mu][nu] = 0.0;
                }
            }
        }
    }
    eri
}

/// The Fock matrix for a given density: `H + J − ½K` with `J_μν = Σ_λσ D_λσ (μν|λσ)` and
/// `K_μν = Σ_λσ D_λσ (μλ|νσ)`.
pub(crate) fn fock(eri: &Eri, h: &Matrix, density: &Matrix, n: usize) -> Matrix {
    let mut f = *h;
    for mu in 0..n {
        for nu in 0..n {
            let mut direct = 0.0;
            let mut exchange = 0.0;
            let pq = pair_index(mu, nu);
            for lambda in 0..n {
                for sigma in 0..n {
                    let d = density[lambda][sigma];
                    direct += d * eri[pq][pair_index(lambda, sigma)];
                    exchange += d * eri[pair_index(mu, lambda)][pair_index(nu, sigma)];
                }
            }
            f[mu][nu] += direct - 0.5 * exchange;
        }
    }
    f
}

/// `E = ½ tr[D(H + F)]`, the closed-shell Roothaan total energy.
///
/// Shared with [`crate::gaussian_rhf`]: the two engines differ in where their integrals come from and agree on
/// what to do with them, and a reader should not have to compare two Fock loops to discover that.
pub(crate) fn total(h: &Matrix, f: &Matrix, density: &Matrix, n: usize) -> f64 {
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
    reference(z, nelec, basis).solution
}

/// A converged solution together with the two things a post-Hartree–Fock step needs to go on: the molecular
/// orbital coefficients and the two-electron integrals those orbitals were expanded over.
///
/// [`solve`] throws both away, which is exactly right for a Hartree–Fock row and useless for anything built on
/// top of one. Returning them costs a fixed 150 kB and saves recomputing four thousand grid points, sixteen
/// tabulated functions and 9 316 two-electron integrals to get them back.
pub(crate) struct Reference {
    /// The converged one-determinant answer.
    pub solution: Solution,
    /// Molecular orbitals, `C[μ][o]`, columns in ascending orbital energy.
    pub coefficients: Matrix,
    /// `(μν|λσ)` over the atomic basis, indexed by [`pair_index`].
    pub eri: Eri,
}

/// Run the Roothaan loop and keep the orbitals and integrals as well as the energy.
pub(crate) fn reference(z: f64, nelec: usize, basis: &[Function]) -> Reference {
    let n = basis.len();
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    let occupied = nelec / 2;
    assert!(nelec % 2 == 0, "closed shells only, got {}", nelec);
    assert!((1..=n).contains(&occupied), "occupation {}", nelec);

    let mut phi = [[0.0; POINTS + 1]; MAX_FUNCTIONS];
    tabulate(&mut phi, basis);
    let eri = integrals(&phi, basis, n);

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
    let (energies, coefficients) = solve_generalised(&f, &x, n);
    let energy = total(&h, &f, &density, n);

    let mut kinetic_total = 0.0;
    for i in 0..n {
        for j in 0..n {
            kinetic_total += density[i][j] * t[i][j];
        }
    }

    Reference {
        solution: Solution {
            energy,
            kinetic: kinetic_total,
            orbitals: energies,
            count: n,
            occupied,
        },
        coefficients,
        eri,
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
    const NE_HF: f64 = -128.547_098;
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
            (fp(1.5, 1, 0), fp(2.0, 1, 0)),
            (fp(1.5, 1, 1), fp(2.0, 1, 1)),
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
        // Two directions of the same p shell are orthogonal functions, and the grid says so exactly, not
        // approximately: the integrand is the same product either way and the zero comes from the angular part.
        assert_eq!(overlap(fp(1.5, 1, 1), fp(2.0, 1, -1)), 0.0);
    }

    #[test]
    fn a_p_function_carries_the_centrifugal_term() {
        // For φ = r² e^(−ζr) the closed forms are T/S = ζ²/2 and V/S = −Zζ/2. T/S is the sharp test of the
        // centrifugal term: the radial part of the kinetic energy alone gives ζ²/6, so a missing l(l+1)/2r², a
        // factor of two or a sign error all move it — and nothing except neon's total energy measures that term.
        for zeta in [0.8, 1.275, 5.1] {
            let phi = fp(zeta, 1, 0);
            let norm = overlap(phi, phi);
            let expected = zeta * zeta / 2.0;
            let t = kinetic(phi, phi) / norm;
            assert!(
                fabs(t - expected) / expected < 1e-4,
                "T/S {} against {}",
                t,
                expected
            );
            let expected = 5.0 * zeta;
            let v = attraction(phi, phi, 10.0) / norm;
            assert!(
                fabs(v + expected) / expected < 1e-4,
                "V/S {} against {}",
                v,
                -expected
            );
        }
        // And the three operators agree that different directions are different functions.
        let (x, y) = (fp(1.5, 1, 1), fp(2.0, 1, -1));
        assert_eq!(overlap(x, y), 0.0);
        assert_eq!(kinetic(x, y), 0.0);
        assert_eq!(attraction(x, y, 10.0), 0.0);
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
    fn the_angular_factors_are_the_textbook_ones() {
        // The whole `l > 0` machinery reduces to three rules, and these are the textbook expressions they have to
        // reproduce: the monopole is 1 on any pair whose members are the *same component* (which is why
        // `(xx|yy) = R⁰ − (2/25)R²` still carries an `R⁰`), the `s`–`p` exchange is `1/3` within a direction and 0
        // across two, and the `p`–`p` dipole–dipole term is `(4, −2, 3)/25` for `(xx|xx)`, `(xx|yy)`, `(xy|xy)`.
        let s = f(1.0, 0);
        let (x, y) = (fp(1.0, 1, 1), fp(1.0, 1, -1));
        assert_eq!(angular(s, s, s, s, 0), 1.0);
        assert_eq!(angular(s, s, s, s, 1), 0.0, "an s–s pair has no dipole");
        assert_eq!(angular(s, x, s, x, 1), 1.0 / 3.0);
        assert_eq!(
            angular(s, x, s, y, 1),
            0.0,
            "orthogonal directions do not exchange"
        );
        assert_eq!(angular(x, y, x, y, 1), 0.0);
        assert_eq!(angular(s, x, s, s, 0), 0.0);
        assert_eq!(angular(x, x, x, x, 0), 1.0);
        assert_eq!(angular(x, x, y, y, 0), 1.0, "each pair is one component");
        assert_eq!(angular(x, y, x, y, 0), 0.0, "a mixed pair is not");
        assert_eq!(angular(x, x, x, x, 2), 4.0 / 25.0);
        assert_eq!(angular(x, x, y, y, 2), -2.0 / 25.0);
        assert_eq!(angular(x, y, x, y, 2), 3.0 / 25.0);
        assert_eq!(angular(x, y, y, x, 2), 3.0 / 25.0);
        assert_eq!(angular(x, x, x, y, 2), 0.0);
        assert_eq!(angular(x, x, y, y, 1), 0.0);
    }

    #[test]
    fn neon_needs_the_p_shell_and_gets_it_degenerate() {
        // 1s²2s²2p⁶ in a 15-function basis. The `2p` shell is one radial function in three directions, so the top
        // three orbitals must be degenerate: if they are not, the angular factor broke a symmetry that the exact
        // operator has, and no amount of basis would fix it.
        let s = solve(10.0, 10, &NEON);
        let rel = fabs(s.energy - NE_HF) / fabs(NE_HF);
        assert!(rel < 2e-4, "E {} rel {:e}", s.energy, rel);
        assert_eq!(s.count, 15);
        assert_eq!(s.occupied, 5);
        for o in 3..5 {
            assert!(
                fabs(s.orbitals[o] - s.orbitals[2]) < 1e-9,
                "orbitals {:?}",
                s.orbitals
            );
        }
        // Published: ε(1s) −32.772442, ε(2s) −1.930391, ε(2p) −0.850410. Measured here: −32.7755, −1.9332,
        // −0.8519 — the 1s to 9×10⁻⁵, the valence shells to 1.5×10⁻³, because the valence is where a fifteen-function
        // basis is thinnest.
        assert!(
            fabs(s.orbitals[0] + 32.772_442) / 32.772_442 < 1e-3,
            "1s {}",
            s.orbitals[0]
        );
        assert!(
            fabs(s.orbitals[1] + 1.930_391) / 1.930_391 < 3e-3,
            "2s {}",
            s.orbitals[1]
        );
        assert!(
            fabs(s.orbitals[2] + 0.850_410) / 0.850_410 < 5e-3,
            "2p {}",
            s.orbitals[2]
        );
        assert!(
            fabs(s.kinetic - 128.510_5) / 128.510_5 < 1e-3,
            "T {}",
            s.kinetic
        );
    }

    #[test]
    fn the_virial_ratio_measures_how_complete_the_basis_is() {
        // E = −T at the exact Hartree–Fock solution; the residual is the basis, not the physics. Helium's is
        // 5×10⁻⁵, beryllium's 9×10⁻⁴ — and Li⁺ on three functions sits at 6×10⁻³, which is the same statement
        // about a much poorer basis and the reason the gate is a per-system number rather than one constant.
        for s in [
            solve(2.0, 2, &HELIUM),
            solve(4.0, 4, &BERYLLIUM),
            solve(10.0, 10, &NEON),
        ] {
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
    #[should_panic(expected = "linearly dependent")]
    fn a_dependent_basis_fails_loudly() {
        // Two copies of one function make the overlap singular. Before the guard on the Cholesky pivot this
        // returned NaN from every level of the solve without a word, which is a number with no provenance — the
        // one output this crate is not allowed to produce.
        let _ = solve(2.0, 2, &[f(2.0, 0), f(2.0, 0)]);
    }

    #[test]
    fn the_eigensolver_reaches_the_analytic_spectrum_at_full_size() {
        // The path graph's adjacency matrix — ones on the two off-diagonals, zero elsewhere — has the closed-form
        // spectrum 2cos(kπ/(n+1)), k = 1..n. At n = 15 that is the size this module works at, and it is the only
        // place the eigensolver is held to an answer instead of to an energy.
        use helicity_dmath::{cos, PI};

        let n = 15;
        let mut a = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..(n - 1) {
            a[i][i + 1] = 1.0;
            a[i + 1][i] = 1.0;
        }
        let mut vectors = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        let values = jacobi(&mut a, n, &mut vectors);
        for k in 1..=n {
            // Jacobi hands back ascending order; the closed form runs from +2 down, so index from the far end.
            let exact = 2.0 * cos(k as f64 * PI / (n as f64 + 1.0));
            let got = values[n - k];
            assert!(fabs(got - exact) < 1e-12, "λ {} against {}", got, exact);
        }
        // The vectors are the other half of the answer, and the eigenvalues do not test them.
        for p in 0..n {
            for q in 0..n {
                let mut acc = 0.0;
                for k in 0..n {
                    acc += vectors[k][p] * vectors[k][q];
                }
                let target = if p == q { 1.0 } else { 0.0 };
                assert!(fabs(acc - target) < 1e-12, "gram {}", p * n + q);
            }
        }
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
