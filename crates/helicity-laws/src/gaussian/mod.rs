//! Cartesian Gaussians: the basis the many-centre solver is built on — B3.11a.
//!
//! Every two-centre integral in this crate so far came from Slater functions in prolate spheroidal coordinates,
//! and the reason is that hydrogen has an exact `exp(−ζr)` answer to compare against. Nothing else in chemistry
//! does: water, benzene and NaCl need *many* centres, and the coordinate system that fits many centres is none —
//! there is no prolate spheroidal frame with three foci. The basis that survives many centres is the Cartesian
//! Gaussian,
//!
//! ```text
//! g(r) = N (x − X)^i (y − Y)^j (z − Z)^k exp(−α |r − R|²),
//! ```
//!
//! because of one theorem: the product of two Gaussians on different centres is one Gaussian on a point between
//! them,
//!
//! ```text
//! exp(−α|r−A|²) exp(−β|r−B|²) = K exp(−γ|r−P|²),   γ = α+β,   P = (αA + βB)/γ,   K = exp(−αβ|A−B|²/γ),
//! ```
//!
//! which turns every integral over two centres into an integral over one. The polynomial factors ride along: a
//! product `(x−A)^i (x−B)^j` is expanded about `P` in Hermite Gaussians `Λ_t = (∂/∂P_x)^t exp(−γ|r−P|²)`, and the
//! coefficients `E_t^{ij}` of that expansion are what every integral in this file is made of.
//!
//! ## The coefficients, and not the polynomial
//!
//! `E_t^{ij}` are built by one three-term recurrence and every integral is then a dot product over them:
//!
//! ```text
//! E_t^{i+1,j} = (1/2γ) E_{t−1}^{i,j} + (P_x − A_x) E_t^{i,j} + (t+1) E_{t+1}^{i,j},
//! ```
//!
//! which is the statement `(x − A) = (x − P) + (P − A)` written in the Hermite basis. The `1/2γ` is a Hermite
//! Gaussian's width and the `(t+1)` is its derivative's; the mirror image in `j` uses `P_x − B_x` instead.
//!
//! ## Boys' function, and why it is here
//!
//! The nuclear attraction needs `F_m(t) = ∫₀¹ u^{2m} exp(−t u²) du`, which `core` does not have. The gate is its
//! own definition by Gauss–Legendre, which knows nothing about any recursion: the power series below `t = 6`,
//! where it does not cancel, and above it `F_0` from the error function's continued fraction plus the upward
//! recursion `F_{m+1} = [(2m+1)F_m − e^{−t}]/(2t)`. The boundary is where two error budgets cross — the series
//! loses `e^t`, and the recursion is stable only while `2t > 2m+1` — and it was measured rather than guessed:
//! worst case over `m ≤ 6` and `t ≤ 10⁴` is **2.7e−13**, and the gate holds the shipped code to 5e−13.
//!
//! ## One series behind the angular one- and two-electron integrals
//!
//! The Coulomb potential of a Gaussian pair is `(2π/γ)F₀(γ|P−C|²)`, and every angular integral here is a
//! *derivative* of it: the nuclear attraction is `Σ E_t E_u E_v (∂/∂P)^{tuv}` of it, and the two-electron integral
//! is the same operator against the pair `cd`'s Hermite expansion,
//!
//! ```text
//! ∫∫ Λ_t(r₁−P)Λ_τ(r₂−Q)/r₁₂ = 2π^{5/2}/(γρ√(γ+ρ)) · (∂/∂P)^t (∂/∂Q)^τ F₀(T),   T = γρ|P−Q|²/(γ+ρ),
//! ```
//!
//! with `∂/∂Q = −∂/∂P` — which is where the ket's sign comes from. [`Series`] holds one derivative as a list of
//! `coef · F_m · W^p` terms, so the order is data and there is one routine to get right rather than a formula per
//! angular momentum.
//!
//! That design is not tidiness, it is the fix for a real bug. B3.11a's prototype folded `W_x` from the Boys
//! derivative into the coefficient *and* raised the power by one — double-counting it — and returned
//! `(p_x^A|1/r_C|s_B) = −0.1948` where two oracles said `−0.1091`. No `s` gate could see it, because at `s` that
//! term is multiplied by zero. The gates that catch it are the angular ones, against a spherical quadrature about
//! the nucleus and, for `(ab|cd)`, against the `s`–`s` potential integrated over a Cartesian grid.
//!
//! ## Where things are
//!
//! This is a module tree rather than one file because it carries six subjects that a reader should not have to
//! separate by hand:
//!
//! * [`Primitive`] and [`normalisation`] — the function and the constant that makes its self-overlap one.
//! * `boys` — the Boys function, the only special function in the basis.
//! * `product` — the product theorem and the Hermite coefficients `E_t^{ij}` on one axis.
//! * [`overlap`] and [`kinetic`] — the one-electron integrals that need no potential.
//! * `series` — one differentiated Boys function, held as a list of terms.
//! * [`nuclear`] and [`eri`] — the two potential integrals, both that one series against a different seed.

use helicity_dmath::{pow, sqrt, PI};

mod boys;
mod one_electron;
mod potential;
mod product;
mod series;

pub use boys::boys;
pub use one_electron::{dipole, gradient_overlap, kinetic, overlap};
pub use potential::{eri, nuclear, nuclear_centre_derivative};
pub use product::hermite;

/// The largest angular momentum any single Cartesian axis may carry. `6` covers `f` functions with room to spare,
/// and it is a compile-time bound so the tables below live on the stack with no allocation.
pub(super) const MAX_L: usize = 6;

/// The largest Hermite index the tables hold: `i + j` with both at [`MAX_L`].
pub(super) const MAX_T: usize = 2 * MAX_L;

/// `(2n−1)!!`, the odd double factorial, with `(−1)!! = 1` for `n = 0`.
fn odd_double_factorial(n: u32) -> f64 {
    let mut acc = 1.0;
    let mut k = 2 * n;
    while k > 1 {
        acc *= (k - 1) as f64;
        k -= 2;
    }
    acc
}

/// A Cartesian Gaussian primitive, normalised to unit self-overlap:
/// `N (x−X)^i (y−Y)^j (z−Z)^k exp(−α|r−R|²)`.
#[derive(Clone, Copy, Debug)]
pub struct Primitive {
    pub centre: [f64; 3],
    pub alpha: f64,
    pub i: u32,
    pub j: u32,
    pub k: u32,
}

impl Primitive {
    /// An `s` primitive.
    pub const fn s(centre: [f64; 3], alpha: f64) -> Self {
        Self {
            centre,
            alpha,
            i: 0,
            j: 0,
            k: 0,
        }
    }

    /// The `p` primitive along `axis` (`0`, `1`, `2` for `x`, `y`, `z`).
    pub const fn p(centre: [f64; 3], alpha: f64, axis: u8) -> Self {
        Self {
            centre,
            alpha,
            i: if axis == 0 { 1 } else { 0 },
            j: if axis == 1 { 1 } else { 0 },
            k: if axis == 2 { 1 } else { 0 },
        }
    }

    /// The `component`th Cartesian function of angular momentum `angular`, on `centre` with exponent `alpha`.
    ///
    /// The order is fixed here and nowhere else: `s` is one function, `p` is `x, y, z`, and `d` is
    /// `xx, yy, zz, xy, xz, yz` — the six Cartesian quadratics, which is the set an `spd` shell's file describes
    /// when it says `function_type: gto` and does not say *pure*. Nothing outside this function needs to know the
    /// order, and no file prescribes it: a molecular result is invariant under any fixed permutation of the basis
    /// functions, so the order is a convention and this is the one place it lives.
    ///
    /// # Panics
    ///
    /// If `component` is not below [`components`] of `angular`, or if `angular` is above `2`.
    pub fn component(centre: [f64; 3], alpha: f64, angular: u8, component: usize) -> Self {
        let (i, j, k) = match (angular, component) {
            (0, _) => (0, 0, 0),
            (1, 0) => (1, 0, 0),
            (1, 1) => (0, 1, 0),
            (1, 2) => (0, 0, 1),
            (2, 0) => (2, 0, 0),
            (2, 1) => (0, 2, 0),
            (2, 2) => (0, 0, 2),
            (2, 3) => (1, 1, 0),
            (2, 4) => (1, 0, 1),
            (2, 5) => (0, 1, 1),
            (3, 0) => (3, 0, 0),
            (3, 1) => (0, 3, 0),
            (3, 2) => (0, 0, 3),
            (3, 3) => (2, 1, 0),
            (3, 4) => (2, 0, 1),
            (3, 5) => (1, 2, 0),
            (3, 6) => (0, 2, 1),
            (3, 7) => (1, 0, 2),
            (3, 8) => (0, 1, 2),
            (3, 9) => (1, 1, 1),
            _ => panic!("no Cartesian component {component} of angular momentum {angular}"),
        };
        Self {
            centre,
            alpha,
            i,
            j,
            k,
        }
    }

    /// The total angular momentum `i + j + k`.
    pub fn angular(&self) -> u32 {
        self.i + self.j + self.k
    }

    /// The powers of the three Cartesian factors, as an array.
    fn powers(&self) -> [u32; 3] {
        [self.i, self.j, self.k]
    }

    /// The normalisation constant of `(x−X)^i (y−Y)^j (z−Z)^k exp(−α|r−R|²)`:
    ///
    /// ```text
    /// N = (2α/π)^{3/4} (4α)^{(i+j+k)/2} / √[(2i−1)!! (2j−1)!! (2k−1)!!].
    /// ```
    pub fn norm(&self) -> f64 {
        normalisation(self.i, self.j, self.k, self.alpha)
    }
}

/// How many Cartesian functions an angular momentum spans: `1` for `s`, `3` for `p`, `6` for `d`, `10` for `f`.
///
/// `6`, not `5`: these are the Cartesian quadratics, and the honest name for the fifth-and-sixth is the
/// *contamination* — the combination `xx + yy + zz` is angular momentum zero wearing a `d` label. A file that
/// means the five pure `d` functions of a correlation-consistent set is a different object and is refused at the
/// boundary rather than read as six.
pub const fn components(angular: u8) -> usize {
    match angular {
        0 => 1,
        1 => 3,
        2 => 6,
        _ => 10,
    }
}

/// The normalisation constant of a primitive with powers `i j k` and exponent `alpha`; see [`Primitive::norm`].
pub fn normalisation(i: u32, j: u32, k: u32, alpha: f64) -> f64 {
    let angular = (i + j + k) as f64;
    pow(2.0 * alpha / PI, 0.75) * pow(4.0 * alpha, 0.5 * angular)
        / sqrt(odd_double_factorial(i) * odd_double_factorial(j) * odd_double_factorial(k))
}

#[cfg(test)]
mod tests;
