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

use alloc::boxed::Box;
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

/// Largest basis this module carries. Nine is what a first-row atom carries in a split-valence basis — three
/// `s` shells and two `sp` shells, arriving as one component plus three — so eighteen holds the first-row
/// diatomics (N₂, CO, F₂) at 6-31G, twenty-seven holds the first triatomic of the ten, CO₂'s 9 C + 2×9 O,
/// thirty-six holds benzene's 6×5 C + 6×1 H in STO-3G, forty-two holds NaCl's split row (9 Na + 3×2 H-ward
/// shells... nine Na plus twenty-one Cl), and sixty-six holds benzene's 6-31G row (6×9 C + 6×2 H) — the
/// last molecule of the ten. The limit is a fixed-array bound, not physics. The packed ERI the bound
/// implies grows as PAIRS² — 1.1 MB at twenty-seven, 3.5 MB at thirty-six, 39.1 MB at sixty-six — so the
/// gradient and field walks keep assembling per term and never hold a whole
/// [`Integrals`](crate::gaussian_rhf::Integrals) in a nested frame.
pub const MAX_FUNCTIONS: usize = 66;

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

/// A basis-sized matrix. Public because a periodic Fock matrix is one: the assemblies below are shared between
/// engines and a caller that holds the result has to be able to name its type.
pub type Matrix = [[f64; MAX_FUNCTIONS]; MAX_FUNCTIONS];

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

/// `X` with `Xᵀ S X = 1` on the kept subspace, by the spectral decomposition: `S = UΛUᵀ` from [`jacobi`],
/// columns `u_k/√λ_k` for the eigenvalues above `tol` times the largest, nothing for the rest. The second
/// return is the kept count `m`; columns `m .. n` of `X` are zero.
///
/// [`orthonormaliser`]'s Cholesky factorisation refuses every overlap that is not numerically positive
/// definite, which is the right refusal where a collapsed pivot means two functions are the same function.
/// A *lattice* overlap can be indefinite for a different reason: the Bloch sum is truncated, and a diffuse
/// shell's tail cut at the image box leaves eigenvalues near zero whose sign is the truncation's, not the
/// function's (on Au+H the exact Bloch spectrum has four eigenvalues at ~1e-7 against a largest of ~29,
/// and a four-shell truncation puts the smallest at −6e-5). Keeping such a direction hands the solve a
/// `1/√λ` amplification of a direction the basis barely contains — a spurious level thousands of hartree
/// deep or high, at the mercy of a sign — while dropping it costs a subspace no density could occupy
/// without coefficients of order `1/√λ` in functions that cancel. The caller states how many electrons
/// the kept subspace must hold, and refuses the cell when it cannot.
pub(crate) fn canonical_orthonormaliser(s: &Matrix, n: usize, tol: f64) -> (Matrix, usize) {
    let mut x = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    if n == 0 {
        return (x, 0);
    }
    let mut work = *s;
    let mut vectors = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let values = jacobi(&mut work, n, &mut vectors);
    let threshold = tol * values[n - 1];
    let mut kept = 0;
    for col in 0..n {
        if values[col] > threshold && values[col] > 0.0 {
            let scale = 1.0 / sqrt(values[col]);
            for row in 0..n {
                x[row][kept] = vectors[row][col] * scale;
            }
            kept += 1;
        }
    }
    (x, kept)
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

/// [`solve_generalised`] on the first `m` columns of a rectangular `X` (`Xᵀ S X = 1` on those columns):
/// `m` eigenvalues ascending, `c`'s first `m` columns the coefficients, the rest zero. Reduces to
/// `solve_generalised` when `X` is square unitary-equivalent — but with a rectangular transform the
/// caller reads the eigenvectors as *vectors in the full basis*, and `m` of them, so an occupied count
/// the kept subspace cannot hold is the caller's to refuse.
pub(crate) fn solve_generalised_subspace(
    fock: &Matrix,
    x: &Matrix,
    n: usize,
    m: usize,
) -> ([f64; MAX_FUNCTIONS], Matrix) {
    let mut reduced = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..m {
        for j in 0..m {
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
    let values = jacobi(&mut reduced, m, &mut vectors);

    let mut c = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for o in 0..m {
            let mut acc = 0.0;
            for p in 0..m {
                acc += x[i][p] * vectors[p][o];
            }
            c[i][o] = acc;
        }
    }
    (values, c)
}

/// `X (Xᵀ E X) Xᵀ` over the kept columns of `X`: the error matrix `E` with its dropped-direction blocks
/// removed and the rest embedded back into the full basis. A subspace solve sees only the kept block of
/// every Fock matrix it is handed, so an extrapolation driven by the full `E` chases components no density
/// in the subspace can answer — see [`projected_stationarity`].
pub(crate) fn project_error(error: &Matrix, x: &Matrix, n: usize, m: usize) -> Matrix {
    let mut projected = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..m {
        for j in 0..m {
            let mut acc = 0.0;
            for p in 0..n {
                let mut inner = 0.0;
                for q in 0..n {
                    inner += error[p][q] * x[q][j];
                }
                acc += x[p][i] * inner;
            }
            projected[i][j] = acc;
        }
    }
    let mut embedded = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            let mut acc = 0.0;
            for p in 0..m {
                for q in 0..m {
                    acc += x[i][p] * projected[p][q] * x[j][q];
                }
            }
            embedded[i][j] = acc;
        }
    }
    embedded
}

/// `max |Xᵀ E X|` over the kept columns of `X`: the stationarity a subspace solution can reach. At a
/// subspace solution the full-space commutator `F D S − S D F` does not vanish — it is
/// `2(R CᵀS − S C Rᵀ)` with `R` the leakage of `F C` out of the kept subspace, the coupling to directions
/// the basis was judged not to contain — while its projection `Xᵀ(FDS − SDF)X` is zero by construction of
/// the solve. Certifying against the full-space number would report every dropped-direction cell
/// unconverged at its own solution, forever.
pub(crate) fn projected_stationarity(error: &Matrix, x: &Matrix, n: usize, m: usize) -> f64 {
    let mut worst = 0.0;
    for i in 0..m {
        for j in 0..m {
            let mut acc = 0.0;
            for p in 0..n {
                let mut inner = 0.0;
                for q in 0..n {
                    inner += error[p][q] * x[q][j];
                }
                acc += x[p][i] * inner;
            }
            let deviation = fabs(acc);
            if deviation > worst {
                worst = deviation;
            }
        }
    }
    worst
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
/// A heap-allocated, zero-initialised `T` whose zeros never pass through the stack. `Box::new_zeroed`
/// would do, but it is stable only since 1.92 and this tree's toolchain contract is 1.83 — so the job
/// goes to `alloc_zeroed`, stable since 1.0, which asks the allocator for all-zero bytes directly. At
/// the sixty-six-function bound the array-literal alternative is a 39–151 MB stack temporary, and the
/// stack is where test threads go to die.
pub(crate) fn zeroed_box<T>() -> Box<T> {
    let layout = core::alloc::Layout::new::<T>();
    // SAFETY: the global allocator returns either null or a live, well-aligned region of
    // `size_of::<T>()` bytes, all zero. `T` here is always an array of `f64` or of `(f64, f64)` pairs
    // (an `Eri`, a TDA transform box, a mesh's boxed density or levels), for which the all-zero bit
    // pattern is a valid value, so the pointer names an initialised `T` and `Box::from_raw` owns it
    // with exactly the layout it was allocated at.
    let pointer = unsafe { alloc::alloc::alloc_zeroed(layout) as *mut T };
    assert!(!pointer.is_null(), "the zeroed allocation failed");
    unsafe { Box::from_raw(pointer) }
}

/// The sum over `k` runs over the multipoles the pair `(λ, σ)` can carry — `k = 1` for `s`–`p`, `k = 0` and
/// `k = 2` for `p`–`p` — and [`angular`] returns zero for every `k` the other pair cannot, so a pair-indexed
/// loop does the work of the full table without ever assembling it.
fn integrals(phi: &[Grid; MAX_FUNCTIONS], basis: &[Function], n: usize) -> Box<Eri> {
    // Boxed: at twenty-seven functions the packed tensor is 1.1 MB, and the mean-field ladder's frames
    // nest — a test thread's stack does not carry that.
    let mut eri: alloc::boxed::Box<Eri> = zeroed_box();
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

/// Unrestricted Fock matrix: Coulomb from both spins, exchange only with the matching spin density.
pub(crate) fn fock_unrestricted(
    eri: &Eri,
    h: &Matrix,
    density_total: &Matrix,
    density_spin: &Matrix,
    n: usize,
) -> Matrix {
    let mut f = *h;
    for mu in 0..n {
        for nu in 0..n {
            let mut direct = 0.0;
            let mut exchange = 0.0;
            let pq = pair_index(mu, nu);
            for lambda in 0..n {
                for sigma in 0..n {
                    direct += density_total[lambda][sigma] * eri[pq][pair_index(lambda, sigma)];
                    exchange += density_spin[lambda][sigma]
                        * eri[pair_index(mu, lambda)][pair_index(nu, sigma)];
                }
            }
            f[mu][nu] += direct - exchange;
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

/// A spherical, fractionally occupied Hartree–Fock average for an atom with an open subshell.
///
/// Unlike [`solve`], this is a spherical average-of-configuration state over degenerate `m` orbitals. Spin is
/// maximized within a partially filled shell (Hund's first rule); this does not resolve term energies or spin–orbit
/// structure.
#[derive(Clone, Copy, Debug)]
pub struct AverageSolution {
    /// Total energy, Hartree, for the spin-resolved average-of-configuration state.
    pub energy: f64,
    /// Alpha-spin orbital energies in ascending order, Hartree.
    pub alpha_orbitals: [f64; MAX_FUNCTIONS],
    /// Beta-spin orbital energies in ascending order, Hartree.
    pub beta_orbitals: [f64; MAX_FUNCTIONS],
    /// Alpha-spin populations in `[0, 1]`.
    pub alpha_occupations: [f64; MAX_FUNCTIONS],
    /// Beta-spin populations in `[0, 1]`.
    pub beta_occupations: [f64; MAX_FUNCTIONS],
    /// Number of basis functions / orbitals represented.
    pub count: usize,
    /// Neutral or ionic electron count used to build the ensemble.
    pub electrons: usize,
    /// SCF iterations performed.
    pub iterations: u16,
    /// Whether the energy and both spin densities met the convergence gates.
    pub converged: bool,
}

impl AverageSolution {
    /// Highest occupied spin-orbital eigenvalue, Hartree.
    pub fn homo(&self) -> f64 {
        let mut highest = f64::NEG_INFINITY;
        for i in 0..self.count {
            if self.alpha_occupations[i] > 0.0 && self.alpha_orbitals[i] > highest {
                highest = self.alpha_orbitals[i];
            }
            if self.beta_occupations[i] > 0.0 && self.beta_orbitals[i] > highest {
                highest = self.beta_orbitals[i];
            }
        }
        highest
    }

    /// Koopmans ionisation estimate, eV. This is not a relaxed total-energy difference.
    pub fn ionisation_ev(&self) -> f64 {
        -self.homo() * hartree_joule() / ELEMENTARY_CHARGE
    }
}

/// Solve a spherical average-of-configuration atom, distributing partial occupations over degenerate orbitals.
///
/// The unrestricted spin densities avoid the one-electron self-interaction of a spin-restricted fractional
/// ensemble. Open subshell populations are equally shared over degenerate `m` orbitals within each spin channel;
/// this is a spherical average, not a single determinant, and it does not resolve term energies or spin–orbit
/// structure. `nelec` must not exceed twice the basis size, and the basis must contain complete angular multiplets
/// for any partially filled shell if spherical symmetry is wanted.
pub fn solve_average(z: f64, nelec: usize, basis: &[Function]) -> AverageSolution {
    const MAX_ITERATIONS: usize = 1000;
    const DENSITY_MIX: f64 = 0.2;
    const DEGENERACY_TOLERANCE: f64 = 1e-8;

    let n = basis.len();
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    assert!(nelec > 0, "average atom requires at least one electron");
    assert!(
        nelec <= 2 * n,
        "occupation {} exceeds basis capacity",
        nelec
    );

    // Boxed: 36 × 4001 doubles is 1.15 MB, and the frames below it nest — a test thread's stack does
    // not carry that (see the boxed ERIs for the same lesson at the same scale).
    let mut phi = alloc::boxed::Box::new([[0.0; POINTS + 1]; MAX_FUNCTIONS]);
    tabulate(&mut phi, basis);
    let eri = integrals(&phi, basis, n);
    let mut s = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut h = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..=i {
            let ov = overlap(basis[i], basis[j]);
            let tk = kinetic(basis[i], basis[j]);
            let vn = attraction(basis[i], basis[j], z);
            s[i][j] = ov;
            s[j][i] = ov;
            h[i][j] = tk + vn;
            h[j][i] = h[i][j];
        }
    }
    let x = orthonormaliser(&s, n);
    let mut density_alpha = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut density_beta = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut previous = f64::INFINITY;
    let mut converged = false;
    let mut iterations = 0_u16;
    for iteration in 0..MAX_ITERATIONS {
        let density_total = add_densities(&density_alpha, &density_beta, n);
        let f_alpha = fock_unrestricted(&eri, &h, &density_total, &density_alpha, n);
        let f_beta = fock_unrestricted(&eri, &h, &density_total, &density_beta, n);
        let (eps_alpha, c_alpha) = solve_generalised(&f_alpha, &x, n);
        let (eps_beta, c_beta) = solve_generalised(&f_beta, &x, n);
        let (occ_alpha, occ_beta) =
            average_spin_occupations(&eps_alpha, &eps_beta, n, nelec, DEGENERACY_TOLERANCE);
        let next_alpha = orbital_density(&c_alpha, &occ_alpha, n);
        let next_beta = orbital_density(&c_beta, &occ_beta, n);
        let mut density_change = 0.0;
        for i in 0..n {
            for j in 0..n {
                let mixed_alpha =
                    DENSITY_MIX * next_alpha[i][j] + (1.0 - DENSITY_MIX) * density_alpha[i][j];
                let mixed_beta =
                    DENSITY_MIX * next_beta[i][j] + (1.0 - DENSITY_MIX) * density_beta[i][j];
                let alpha_change = fabs(mixed_alpha - density_alpha[i][j]);
                let beta_change = fabs(mixed_beta - density_beta[i][j]);
                if alpha_change > density_change {
                    density_change = alpha_change;
                }
                if beta_change > density_change {
                    density_change = beta_change;
                }
                density_alpha[i][j] = mixed_alpha;
                density_beta[i][j] = mixed_beta;
            }
        }
        let energy = unrestricted_total(&h, &f_alpha, &f_beta, &density_alpha, &density_beta, n);
        iterations = (iteration + 1) as u16;
        if fabs(energy - previous) < 1e-10 && density_change < 1e-8 {
            converged = true;
            break;
        }
        previous = energy;
    }

    let density_total = add_densities(&density_alpha, &density_beta, n);
    let f_alpha = fock_unrestricted(&eri, &h, &density_total, &density_alpha, n);
    let f_beta = fock_unrestricted(&eri, &h, &density_total, &density_beta, n);
    let (alpha_orbitals, _) = solve_generalised(&f_alpha, &x, n);
    let (beta_orbitals, _) = solve_generalised(&f_beta, &x, n);
    let (alpha_occupations, beta_occupations) = average_spin_occupations(
        &alpha_orbitals,
        &beta_orbitals,
        n,
        nelec,
        DEGENERACY_TOLERANCE,
    );
    AverageSolution {
        energy: unrestricted_total(&h, &f_alpha, &f_beta, &density_alpha, &density_beta, n),
        alpha_orbitals,
        beta_orbitals,
        alpha_occupations,
        beta_occupations,
        count: n,
        electrons: nelec,
        iterations,
        converged,
    }
}

fn add_densities(alpha: &Matrix, beta: &Matrix, n: usize) -> Matrix {
    let mut total = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            total[i][j] = alpha[i][j] + beta[i][j];
        }
    }
    total
}

fn orbital_density(coefficients: &Matrix, occupations: &[f64; MAX_FUNCTIONS], n: usize) -> Matrix {
    let mut density = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            for orbital in 0..n {
                density[i][j] +=
                    occupations[orbital] * coefficients[i][orbital] * coefficients[j][orbital];
            }
        }
    }
    density
}

/// Aufbau-fill energy-degenerate spatial groups, maximizing spin in a partially filled group.
fn average_spin_occupations(
    alpha_energies: &[f64; MAX_FUNCTIONS],
    beta_energies: &[f64; MAX_FUNCTIONS],
    n: usize,
    nelec: usize,
    degeneracy_tolerance: f64,
) -> ([f64; MAX_FUNCTIONS], [f64; MAX_FUNCTIONS]) {
    let mut alpha = [0.0; MAX_FUNCTIONS];
    let mut beta = [0.0; MAX_FUNCTIONS];
    let mut remaining = nelec as f64;
    let mut first = 0;
    while first < n && remaining > 0.0 {
        let mean_energy = |index: usize| 0.5 * (alpha_energies[index] + beta_energies[index]);
        let base = mean_energy(first);
        let scale = if fabs(base) > 1.0 { fabs(base) } else { 1.0 };
        let mut end = first + 1;
        while end < n && fabs(mean_energy(end) - base) <= degeneracy_tolerance * scale {
            end += 1;
        }
        let group_size = (end - first) as f64;
        let in_group = if remaining < 2.0 * group_size {
            remaining
        } else {
            2.0 * group_size
        };
        // Hund filling: put one electron into each orbital with the majority spin before pairing any.
        let majority = if in_group < group_size {
            in_group
        } else {
            group_size
        };
        let minority = if in_group > group_size {
            in_group - group_size
        } else {
            0.0
        };
        for index in first..end {
            alpha[index] = majority / group_size;
            beta[index] = minority / group_size;
        }
        remaining -= in_group;
        first = end;
    }
    assert!(remaining <= 1e-10, "basis cannot hold {nelec} electrons");
    (alpha, beta)
}

fn unrestricted_total(
    h: &Matrix,
    f_alpha: &Matrix,
    f_beta: &Matrix,
    density_alpha: &Matrix,
    density_beta: &Matrix,
    n: usize,
) -> f64 {
    let mut energy = 0.0;
    for i in 0..n {
        for j in 0..n {
            energy += density_alpha[i][j] * (h[i][j] + f_alpha[i][j]);
            energy += density_beta[i][j] * (h[i][j] + f_beta[i][j]);
        }
    }
    0.5 * energy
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
    /// `(μν|λσ)` over the atomic basis, indexed by [`pair_index`]. Boxed, never a stack local: the
    /// packed tensor is 1.1 MB at twenty-seven functions and the mean-field ladder's frames nest.
    pub eri: Box<Eri>,
}

/// Run the Roothaan loop and keep the orbitals and integrals as well as the energy.
pub(crate) fn reference(z: f64, nelec: usize, basis: &[Function]) -> Reference {
    let n = basis.len();
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    let occupied = nelec / 2;
    assert!(nelec % 2 == 0, "closed shells only, got {}", nelec);
    assert!((1..=n).contains(&occupied), "occupation {}", nelec);

    // Boxed: 36 × 4001 doubles is 1.15 MB, and the frames below it nest — a test thread's stack does
    // not carry that (see the boxed ERIs for the same lesson at the same scale).
    let mut phi = alloc::boxed::Box::new([[0.0; POINTS + 1]; MAX_FUNCTIONS]);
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
mod tests;
