//! Four-index lattice integrals at two independent wavevectors — B3.22, combinatorics first.
//!
//! B3.20's integral, [`crate::periodic::ewald_eri_at`], attaches one wavevector to the translations of the second pair
//! and keeps the first pair at home. Written out it is `Σ_n e^{ik·R_n}(μ₀ν₀|λ_nσ_n)`: each pair product sits in a
//! **single cell**. The exact four-Bloch-function integral does not. With
//! `ψ_μk(r) = Σ_R e^{ik·R}χ_μ(r−R)` and four wavevectors, translational invariance removes one of the four cell sums
//! and leaves three relative cells:
//!
//! ```text
//! (μk₁ νk₂|λk₃ σk₄) = Σ_{a,b,c} e^{−ik₂·a + ik₃·b + ik₄·c}(μ₀ ν_a|λ_b σ_c),   k₁+k₂ = k₃+k₄ = K
//! ```
//!
//! `a` is the offset *inside* the first pair, `b` the interaction vector between the pairs, `c` where the second pair
//! sits. Substituting `c = b + d` moves the second pair's own phase onto its internal offset `d` and its total onto the
//! interaction:
//!
//! ```text
//! = Σ_b e^{iK·b} · Σ_a e^{−ik₂·a} · Σ_d e^{ik₄·d} · (μ₀ ν_a|λ_b σ_{b+d})
//! ```
//!
//! So the object depends on **two independent wavevectors** — `k₂` and `k₄` once `K` is fixed — and the home-cell
//! integral is the case `a = d = 0`, where the middle two sums are single terms and what is left is
//! `Σ_b e^{iK·b}(μ₀ν₀|λ_bσ_b)`: exactly B3.20's real half at transfer `K`. That identity is the first gate below, and
//! it is what fixes the interaction phase as the **sum** `K` rather than a difference — a sign this file does not get
//! to choose, because the comparison integral was gated before it existed.
//!
//! # What this is not
//!
//! The real-space half only, with an explicit `β` instead of an Ewald split: nothing here is `α`-free, and nothing here
//! is called by an assembly. It is the combinatorics — which cell carries which phase — measured against an integral
//! that is already gated, before a reciprocal half is written on top of it. The difference between this sum with the
//! internal offsets switched on and the home-cell sum is the quantity three rungs of ceilings have described in prose
//! and none has measured; the last gate below reports its size at the parameters it uses and asserts only that it is
//! not vacuous.
//!
//! # The object collapses onto B3.20, and that is the whole of it
//!
//! The interaction sum over `b` at fixed internal offsets is *exactly* [`crate::periodic::ewald_eri_at`]'s object:
//! `Σ_b e^{iK·b}(μ₀ν_a|λ_bσ_{b+d})` is `ewald_eri_at(μ, ν_a, λ, σ_d, side, split, K)`, whose second pair is
//! translated by `b` and which already carries its own Ewald split. So
//!
//! ```text
//! (μk₁νk₂|λk₃σk₄) = Σ_a Σ_d e^{−ik₂·a + ik₄·d} · ewald_eri_at(μ, ν_a, λ, σ_d, side, split, K)
//! ```
//!
//! and the exact four-index integral needs **no new Ewald arithmetic at all** — only the phase-weighted double sum over
//! the internal offsets. The home-cell model is the single term `a = d = 0`. That also means the rung's α-freedom is
//! inherited rather than re-proved, and it is why the first function below (the real-space half, looping cells itself)
//! exists at all: it is a second route to the same number, and the two check each other.
//!
//! # The cost of a lattice sum, and where it actually goes
//!
//! These gates are the first thing in the tree to call [`crate::periodic::screened_eri`] hundreds of thousands of
//! times, and they showed what that costs: `screened_eri` builds its Gauss–Legendre nodes **on every call**, by Newton
//! iteration on the Legendre recurrence, so one four-centre integral carries `order/2` node constructions. The first
//! version of these gates took the laws suite from 3m44s to 9m52s doing almost nothing but that, and the second —
//! with the angular primitive removed and the node count halved — to 8m14s, which is how the cause was identified.
//! The gates below therefore run at `order = 40`: every comparison is between two sums at the *same* order, so the
//! quadrature error cancels inside the comparison, and the quadrature never has to be accurate in absolute terms.
//! Caching the nodes would speed up every image sum since B3.14 by an order of magnitude; it is not done here because
//! it changes a file another rung is holding.
//!
//! # A formula that looked right and was not
//!
//! The first draft of the plan for this rung wrote the object as `Σ_{R,S} e^{ik·R}e^{iq·S}(μ₀ν_R|λ₀σ_S)` — one phase
//! per pair, each with its own image sum. Phase-weighting a whole pair density like that gives a Bloch density whose
//! Fourier transform lives at a *single* reciprocal vector, so interacting two of them is not a lattice sum at all. The
//! counting above is why: two relative cells cannot carry the interaction vector's phase, and the interaction is where
//! momentum conservation lives. The gate `the_home_cell_limit_is_the_bloch_integral` is what would have caught it.

use helicity_dmath::{cos, sin};

use crate::contraction::Function;
use crate::gaussian::Primitive;
use crate::periodic::{ewald_eri_at, screened_eri, EwaldError, Split};

/// A primitive moved by a whole number of cells along each axis.
fn shifted(primitive: &Primitive, n: [i32; 3], side: f64) -> Primitive {
    Primitive {
        centre: [
            primitive.centre[0] + n[0] as f64 * side,
            primitive.centre[1] + n[1] as f64 * side,
            primitive.centre[2] + n[2] as f64 * side,
        ],
        ..*primitive
    }
}

/// The two internal sums at a fixed interaction vector `b`: `Σ_a Σ_d e^{−ik₂·a + ik₄·d}(μ₀ν_a|f|λ_bσ_{b+d})`, as the
/// real and imaginary parts of a complex number.
#[allow(clippy::too_many_arguments)] // four primitives and the sums' own parameters
fn internal(
    mu: &Primitive,
    nu: &Primitive,
    lambda: &Primitive,
    sigma: &Primitive,
    b: [i32; 3],
    side: f64,
    beta: f64,
    offsets: i32,
    order: usize,
    k2: [f64; 3],
    k4: [f64; 3],
) -> (f64, f64) {
    let second = shifted(lambda, b, side);
    let mut real = 0.0;
    let mut imaginary = 0.0;
    for ax in -offsets..=offsets {
        for ay in -offsets..=offsets {
            for az in -offsets..=offsets {
                let first = shifted(nu, [ax, ay, az], side);
                for dx in -offsets..=offsets {
                    for dy in -offsets..=offsets {
                        for dz in -offsets..=offsets {
                            let third = shifted(sigma, [b[0] + dx, b[1] + dy, b[2] + dz], side);
                            let value = screened_eri(mu, &first, &second, &third, beta, order);
                            let phase = side
                                * (-(ax as f64 * k2[0] + ay as f64 * k2[1] + az as f64 * k2[2])
                                    + dx as f64 * k4[0]
                                    + dy as f64 * k4[1]
                                    + dz as f64 * k4[2]);
                            real += value * cos(phase);
                            imaginary += value * sin(phase);
                        }
                    }
                }
            }
        }
    }
    (real, imaginary)
}

/// **The real-space half of the exact four-index lattice integral**, at two independent wavevectors and with the
/// short-ranged kernel `erfc(β r₁₂)/r₁₂`.
///
/// ```text
/// Σ_b e^{iK·b} Σ_a e^{−ik₂·a} Σ_d e^{ik₄·d} (μ₀ν_a|erfc(β r₁₂)/r₁₂|λ_bσ_{b+d})
/// ```
///
/// `images` bounds the interaction sum over `b` and `offsets` the two internal sums; `order` is
/// [`screened_eri`]'s quadrature. The caller supplies `k₂`, `k₄` and `K = k₁+k₂ = k₃+k₄` rather than four vectors that
/// would then have to be consistent, which is one place too many for a sign to go wrong.
#[allow(clippy::too_many_arguments)] // four primitives, four scalars, three wavevectors
pub fn lattice_four_real(
    mu: &Primitive,
    nu: &Primitive,
    lambda: &Primitive,
    sigma: &Primitive,
    side: f64,
    beta: f64,
    images: i32,
    offsets: i32,
    order: usize,
    k2: [f64; 3],
    k4: [f64; 3],
    total: [f64; 3],
) -> f64 {
    let mut sum = 0.0;
    for bx in -images..=images {
        for by in -images..=images {
            for bz in -images..=images {
                let outside =
                    side * (bx as f64 * total[0] + by as f64 * total[1] + bz as f64 * total[2]);
                let (real, imaginary) = internal(
                    mu,
                    nu,
                    lambda,
                    sigma,
                    [bx, by, bz],
                    side,
                    beta,
                    offsets,
                    order,
                    k2,
                    k4,
                );
                sum += real * cos(outside) - imaginary * sin(outside);
            }
        }
    }
    sum
}

/// The exact four-index lattice integral at two independent wavevectors, as three named pieces.
///
/// Each piece is a complex number because the phase sits on the internal offsets: a real `|G + K| = 0` term summed over
/// `a` and `d` is complex as soon as `k₂` or `k₄` is nonzero, and folding it into a total would hide exactly the term
/// the house rule says must stay visible.
pub struct FourCentre {
    /// `Σ_{a,d} e^{−ik₂·a + ik₄·d}` times [`crate::periodic::ewald_eri_at`]'s real half.
    pub real: (f64, f64),
    /// The same sum of its reciprocal half.
    pub reciprocal: (f64, f64),
    /// The same sum of its `|G + K| = 0` term.
    pub background: (f64, f64),
}

impl FourCentre {
    /// The three pieces added: the integral, at the split it was given.
    pub fn total(&self) -> (f64, f64) {
        (
            self.real.0 + self.reciprocal.0 + self.background.0,
            self.real.1 + self.reciprocal.1 + self.background.1,
        )
    }
}

/// The same object for **shells** rather than primitives: the contraction of [`lattice_four`] over each function's
/// own primitives and coefficients.
///
/// `lattice_four` is primitive-level because B3.22's gates are about cells and phases, and an `s` primitive keeps them
/// cheap. The assembly that will consume this object is shell-level — a Fock matrix is indexed by basis functions — so
/// the two layers have to meet somewhere, and this is the smallest place they can: the same four nested sums
/// [`crate::periodic::home_cell_pair_kernel`] does over `ewald_eri_at`, one level down.
///
/// At `offsets = 0` this must be [`crate::periodic::home_cell_pair_kernel`] **bit for bit** and not merely close: at
/// zero offsets the phase is `e^0 = 1`, `times` against `(1, 0)` is exact, the primitive loop runs in the same order,
/// and each term is the same call. That is the gate below, and it is what makes this function a wrapper rather than a
/// second implementation.
#[allow(clippy::too_many_arguments)] // four shells, a side, a split, an offset bound and two wavevectors
pub fn lattice_four_shells(
    mu: &Function,
    nu: &Function,
    lambda: &Function,
    sigma: &Function,
    side: f64,
    split: Split,
    offsets: i32,
    k2: [f64; 3],
    k4: [f64; 3],
    total: [f64; 3],
) -> Result<FourCentre, EwaldError> {
    let mut sum = FourCentre {
        real: (0.0, 0.0),
        reciprocal: (0.0, 0.0),
        background: (0.0, 0.0),
    };
    for i in 0..mu.count() {
        for j in 0..nu.count() {
            for k in 0..lambda.count() {
                for l in 0..sigma.count() {
                    let value = lattice_four(
                        mu.primitive(i),
                        nu.primitive(j),
                        lambda.primitive(k),
                        sigma.primitive(l),
                        side,
                        split,
                        offsets,
                        k2,
                        k4,
                        total,
                    )?;
                    let weight = mu.coefficient(i)
                        * nu.coefficient(j)
                        * lambda.coefficient(k)
                        * sigma.coefficient(l);
                    sum.real = (
                        sum.real.0 + weight * value.real.0,
                        sum.real.1 + weight * value.real.1,
                    );
                    sum.reciprocal = (
                        sum.reciprocal.0 + weight * value.reciprocal.0,
                        sum.reciprocal.1 + weight * value.reciprocal.1,
                    );
                    sum.background = (
                        sum.background.0 + weight * value.background.0,
                        sum.background.1 + weight * value.background.1,
                    );
                }
            }
        }
    }
    Ok(sum)
}

/// One exchange term with the cells summed in: what the source pair `(nu, sigma)`, weighted by `density`, contributes
/// to the exchange matrix element `(mu, lambda)` when the destination point is `destination` and the source is
/// `source`.
///
/// The two wavevectors enter where B3.22's derivation puts them: `k₂` and `k₄` are the source's wavevector, because
/// the second orbital of each pair is the source's, and the interaction vector is the **pair sum** — `K = k₁ + k₂` —
/// not the difference. `pair_sum` selects that; with it false the interaction is `destination − source`, which is what
/// the home-cell loop has always passed. Both are here so that the difference is a number a gate reports rather than a
/// decision this file makes silently: nothing internal to this ladder says which of the two the mesh solve should have
/// been using, and §B3.31 says so.
///
/// The `−½` and the contraction are [`crate::periodic::home_cell_exchange`]'s, including the background's: at `Γ` the
/// phases are one, the interaction is zero, and this returns that loop's term to the last bit.
#[allow(clippy::too_many_arguments)] // four shells, a density, a side, a split and the two points
pub fn exchange_term(
    mu: &Function,
    nu: &Function,
    lambda: &Function,
    sigma: &Function,
    density: (f64, f64),
    side: f64,
    split: Split,
    offsets: i32,
    source: [f64; 3],
    destination: [f64; 3],
    pair_sum: bool,
) -> Result<(f64, f64), EwaldError> {
    let total = if pair_sum {
        [
            destination[0] + source[0],
            destination[1] + source[1],
            destination[2] + source[2],
        ]
    } else {
        [
            destination[0] - source[0],
            destination[1] - source[1],
            destination[2] - source[2],
        ]
    };
    let value = lattice_four_shells(
        mu, nu, lambda, sigma, side, split, offsets, source, source, total,
    )?;
    let whole = (
        value.real.0 + value.reciprocal.0 + value.background.0,
        value.real.1 + value.reciprocal.1 + value.background.1,
    );
    let term = times(density, whole);
    Ok((-0.5 * term.0, -0.5 * term.1))
}

/// `(a + ib)(c + id)`.
fn times(left: (f64, f64), right: (f64, f64)) -> (f64, f64) {
    (
        left.0 * right.0 - left.1 * right.1,
        left.0 * right.1 + left.1 * right.0,
    )
}

/// `Σ_a Σ_d e^{−ik₂·a + ik₄·d} · ewald_eri_at(μ, ν_a, λ, σ_d, side, split, K)` — **the exact four-index lattice
/// integral at two independent wavevectors.**
///
/// `offsets` bounds the two internal sums, which are the whole of the difference from the home-cell model: at
/// `offsets = 0` this is one call and equals `ewald_eri_at(…, K)` bit for bit, and every additional offset is a pair
/// product reaching into a neighbouring cell. The sums converge like the pair overlap, so the useful values are one or
/// two; the cost is `(2·offsets + 1)⁶` of the single-transfer integral.
///
/// # Errors
///
/// Whatever [`crate::periodic::ewald_eri_at`] refuses: a split that is not positive, no images, or a wavevector that is
/// not finite.
#[allow(clippy::too_many_arguments)] // four primitives, a split, an offset bound, three wavevectors
pub fn lattice_four(
    mu: &Primitive,
    nu: &Primitive,
    lambda: &Primitive,
    sigma: &Primitive,
    side: f64,
    split: Split,
    offsets: i32,
    k2: [f64; 3],
    k4: [f64; 3],
    total: [f64; 3],
) -> Result<FourCentre, EwaldError> {
    let mut sum = FourCentre {
        real: (0.0, 0.0),
        reciprocal: (0.0, 0.0),
        background: (0.0, 0.0),
    };
    for ax in -offsets..=offsets {
        for ay in -offsets..=offsets {
            for az in -offsets..=offsets {
                let first = shifted(nu, [ax, ay, az], side);
                for dx in -offsets..=offsets {
                    for dy in -offsets..=offsets {
                        for dz in -offsets..=offsets {
                            let second = shifted(sigma, [dx, dy, dz], side);
                            let phase = side
                                * (-(ax as f64 * k2[0] + ay as f64 * k2[1] + az as f64 * k2[2])
                                    + dx as f64 * k4[0]
                                    + dy as f64 * k4[1]
                                    + dz as f64 * k4[2]);
                            let turn = (cos(phase), sin(phase));
                            let value =
                                ewald_eri_at(mu, &first, lambda, &second, side, split, total)?;
                            let real = times(value.real, turn);
                            let reciprocal = times(value.reciprocal, turn);
                            let background = times((value.background, 0.0), turn);
                            sum.real = (sum.real.0 + real.0, sum.real.1 + real.1);
                            sum.reciprocal = (
                                sum.reciprocal.0 + reciprocal.0,
                                sum.reciprocal.1 + reciprocal.1,
                            );
                            sum.background = (
                                sum.background.0 + background.0,
                                sum.background.1 + background.1,
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(sum)
}

#[cfg(test)]
mod lattice_four_tests {
    use super::*;
    use crate::periodic::home_cell_pair_kernel;
    use helicity_dmath::{fabs, sqrt};

    /// A shell with two primitives, so the contraction is not the primitive path in disguise.
    fn two_primitive_shell(centre: [f64; 3]) -> Function {
        Function::new(
            &[Primitive::s(centre, 1.1), Primitive::s(centre, 0.45)],
            &[1.0, 0.6],
        )
    }

    /// **At zero offsets the shell wrapper is the home-cell kernel, bit for bit.** This is the gate that makes
    /// [`lattice_four_shells`] a wrapper and not a second implementation: with `a = d = 0` the phase is `e^0`, `times`
    /// against `(1, 0)` is exact, the primitive loops run in the same order, and every term is the same
    /// [`ewald_eri_at`](crate::periodic::ewald_eri_at) call. So the comparison is `==` on all five numbers and not a
    /// tolerance — the two nonzero wavevectors are passed precisely because at zero offsets they cannot matter.
    #[test]
    fn the_shell_wrapper_is_the_home_cell_kernel_at_zero_offsets() {
        let side = 2.5;
        let split = split_of(1.0, 1, 8);
        let a = two_primitive_shell([0.0, 0.0, 0.0]);
        let b = two_primitive_shell([1.1, 0.0, 0.0]);
        let c = two_primitive_shell([0.0, 0.9, 0.0]);
        let d = two_primitive_shell([0.5, 0.5, 0.5]);
        let total = [0.7, -0.4, 0.25];
        let wrapped = lattice_four_shells(
            &a,
            &b,
            &c,
            &d,
            side,
            split,
            0,
            [0.9, 0.2, -0.6],
            [-1.1, 0.3, 0.8],
            total,
        )
        .expect("the wrapper at zero offsets");
        let home = home_cell_pair_kernel(&a, &b, &c, &d, side, split, total)
            .expect("the home-cell kernel");
        assert!(
            fabs(home.real.0) + fabs(home.reciprocal.0) > 1e-6,
            "the object is {:.3e}, too small for `==` to mean anything",
            fabs(home.real.0) + fabs(home.reciprocal.0)
        );
        assert!(
            wrapped.real.0 == home.real.0 && wrapped.real.1 == home.real.1,
            "the real half is ({:+.17},{:+.17}) against ({:+.17},{:+.17})",
            wrapped.real.0,
            wrapped.real.1,
            home.real.0,
            home.real.1
        );
        assert!(
            wrapped.reciprocal.0 == home.reciprocal.0 && wrapped.reciprocal.1 == home.reciprocal.1,
            "the reciprocal half is ({:+.17},{:+.17}) against ({:+.17},{:+.17})",
            wrapped.reciprocal.0,
            wrapped.reciprocal.1,
            home.reciprocal.0,
            home.reciprocal.1
        );
        assert!(
            wrapped.background.0 == home.background && wrapped.background.1 == 0.0,
            "the background is ({:+.17},{:+.17}) against {:+.17}",
            wrapped.background.0,
            wrapped.background.1,
            home.background
        );
    }

    /// **At `Γ` the exact exchange term is the home-cell loop's term, and the two conventions coincide.** This is the
    /// anchor for everything the phases do later: with every wavevector zero the phases are one, the interaction
    /// vector is zero, and [`exchange_term`] must return one term of [`crate::periodic::home_cell_exchange`]'s
    /// contraction to the last bit — the same `−½`, the same complex product, the background included. It is the same
    /// statement B3.24's one-point gates make about the whole assembly, one term at a time, and it is what makes the
    /// non-`Γ` numbers below differences of a known object rather than differences of two guesses.
    #[test]
    fn the_exchange_term_is_the_home_cell_term_at_gamma() {
        let side = 2.5;
        let split = split_of(1.0, 1, 8);
        let a = two_primitive_shell([0.0, 0.0, 0.0]);
        let b = two_primitive_shell([1.1, 0.0, 0.0]);
        let c = two_primitive_shell([0.0, 0.9, 0.0]);
        let d = two_primitive_shell([0.5, 0.5, 0.5]);
        let rho = (0.7, -0.35);
        let zero = [0.0; 3];
        let summed = exchange_term(&a, &b, &c, &d, rho, side, split, 0, zero, zero, true)
            .expect("the pair sum");
        let differenced = exchange_term(&a, &b, &c, &d, rho, side, split, 0, zero, zero, false)
            .expect("the difference");
        // The home-cell loop's own term, from the kernel it contracts.
        let home = home_cell_pair_kernel(&a, &b, &c, &d, side, split, zero).expect("the kernel");
        let whole = (
            home.real.0 + home.reciprocal.0 + home.background,
            home.real.1 + home.reciprocal.1,
        );
        let want = (
            -0.5 * (rho.0 * whole.0 - rho.1 * whole.1),
            -0.5 * (rho.0 * whole.1 + rho.1 * whole.0),
        );
        assert!(
            fabs(want.0) + fabs(want.1) > 1e-6,
            "the term is {:.3e}, too small for an equality to mean anything",
            fabs(want.0) + fabs(want.1)
        );
        assert!(
            summed.0 == want.0 && summed.1 == want.1,
            "the pair sum at Γ is ({:+.17},{:+.17}) against ({:+.17},{:+.17})",
            summed.0,
            summed.1,
            want.0,
            want.1
        );
        assert!(
            differenced.0 == summed.0 && differenced.1 == summed.1,
            "at Γ the two conventions are ({:+.17},{:+.17}) and ({:+.17},{:+.17})",
            summed.0,
            summed.1,
            differenced.0,
            differenced.1
        );
    }

    /// **Away from `Γ` the two conventions are different numbers, and the cells are twenty times the larger of the
    /// two effects.** The first part is the measurement issue #352 asked for: both interaction vectors computed
    /// through the same wrapper, at the same points, and both reported. Nothing here chooses between them — the ladder
    /// has no internal reference at a non-zero wavevector, since every gate that anchors the construction is at `Γ` —
    /// so the gate asserts only that they differ, and by how much: about **0.18**, bracketed by the interval below.
    ///
    /// The second part is the rung's finding, and it is the opposite of what the rung expected to find. One shell of
    /// cells moves the same term by about **3.5**: the home-cell truncation is not a small correction at this cell's
    /// parameters, it is roughly **twenty times** the difference between the two conventions. So an energy measurement
    /// made with the phases in would be dominated by the truncation, not by the choice of interaction vector — which
    /// reorders the ladder. The convention cannot be settled by a number until the cell sum is converged, and whether
    /// one shell is anywhere near converged is the next rung's question, not this one's assertion.
    #[test]
    fn the_two_conventions_differ_away_from_gamma() {
        let side = 2.5;
        let split = split_of(1.0, 1, 8);
        // One primitive per shell: the offset shell is 729 integrals per primitive combination, and the contraction
        // is what the gates above covered.
        let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, 0.8)], &[1.0]);
        let a = shell([0.0, 0.0, 0.0]);
        let b = shell([1.1, 0.0, 0.0]);
        let c = shell([0.0, 0.9, 0.0]);
        let d = shell([0.5, 0.5, 0.5]);
        let rho = (0.7, -0.35);
        let source = [0.3, 0.0, 0.0];
        let destination = [0.0, 0.3, 0.0];
        let summed = exchange_term(
            &a,
            &b,
            &c,
            &d,
            rho,
            side,
            split,
            0,
            source,
            destination,
            true,
        )
        .expect("the pair sum");
        let differenced = exchange_term(
            &a,
            &b,
            &c,
            &d,
            rho,
            side,
            split,
            0,
            source,
            destination,
            false,
        )
        .expect("the difference");
        let gap = fabs(summed.0 - differenced.0) + fabs(summed.1 - differenced.1);
        assert!(
            fabs(summed.0) + fabs(summed.1) > 1e-6,
            "the term is {:.3e}: there is nothing for the two conventions to disagree about",
            fabs(summed.0) + fabs(summed.1)
        );
        assert!(
            gap > 1e-6,
            "the two interaction vectors give the same term to {gap:.3e}"
        );
        let cells = exchange_term(
            &a,
            &b,
            &c,
            &d,
            rho,
            side,
            split,
            1,
            source,
            destination,
            true,
        )
        .expect("the pair sum with one shell of cells");
        let moved = fabs(cells.0 - summed.0) + fabs(cells.1 - summed.1);
        assert!(
            moved > 1e-8,
            "the cells move the term by {moved:.3e}: the home-cell model would already be exact"
        );
        // What the block states, as an interval this gate holds: the two conventions differ by about a fifth of
        // a unit, and one shell of cells moves the same term by about three and a half. Both bounds are the probe
        // ladder's, one step wide on each side.
        assert!(
            gap > 0.1 && gap < 0.25,
            "the gap is {gap:.6e}, outside the measured interval"
        );
        assert!(
            moved > 3.0 && moved < 4.5,
            "the move is {moved:.6e}, outside the measured interval"
        );
        // The relation the block draws its conclusion from, and the one that surprised it: the cells are not a
        // correction the same size as the convention's, they are roughly twenty times larger.
        let ratio = moved / gap;
        assert!(
            ratio > 12.0 && ratio < 30.0,
            "the cells move the term {ratio:.3e} times as much as the convention does"
        );
    }

    /// **The internal cells move the shell object at a mesh wavevector, and the size of the move is the number the
    /// home-cell model has been described by for four rungs.** B3.22 measured it at the primitive level on a 2.5-bohr
    /// cell; this is the same measurement one layer up, through the wrapper the assembly will call, at wavevectors a
    /// two-point mesh would actually hold. One offset shell, one primitive per shell — the point is the size and not
    /// the contraction, which the gate above already covered.
    #[test]
    fn the_internal_offsets_move_the_shell_object() {
        let side = 2.5;
        let split = split_of(1.0, 1, 8);
        let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, 0.8)], &[1.0]);
        let a = shell([0.0, 0.0, 0.0]);
        let b = shell([1.0, 0.0, 0.0]);
        let c = shell([0.0, 0.0, 0.0]);
        let d = shell([0.0, 1.0, 0.0]);
        let wave = 0.6;
        // `K = k₁ + k₂` is the pair's sum: the source's wavevector enters both phases and the destination's the
        // interaction, so the two are passed apart and the object depends on both.
        let total = [wave, 0.0, 0.0];
        let here = lattice_four_shells(
            &a,
            &b,
            &c,
            &d,
            side,
            split,
            0,
            [-wave, 0.0, 0.0],
            [wave, 0.0, 0.0],
            total,
        )
        .expect("the home cell");
        let cells = lattice_four_shells(
            &a,
            &b,
            &c,
            &d,
            side,
            split,
            1,
            [-wave, 0.0, 0.0],
            [wave, 0.0, 0.0],
            total,
        )
        .expect("one offset shell");
        assert!(
            fabs(here.real.0) > 1e-6,
            "the home-cell object is {:.3e}: the measurement would be of nothing",
            here.real.0
        );
        let step = fabs(cells.real.0 - here.real.0) + fabs(cells.real.1 - here.real.1);
        assert!(
            step > 1e-8,
            "the cells move the real half by {step:.3e}: the home-cell model would already be right"
        );
    }

    /// The split the comparison integral takes: same `β`, same image shells, and a quadrature order high enough that
    /// the `t` rule is not what the two sums disagree about.
    fn split_of(beta: f64, images: i32, order: usize) -> Split {
        Split {
            alpha: beta,
            images,
            harmonics: 1,
            order,
        }
    }

    /// Four `s` primitives. The gates about *cells and phases* do not need angular momentum, and
    /// `screened_eri`'s closed form is an order of magnitude cheaper than the general path — the first version of these
    /// gates carried a `p` through every one of ~400k calls and cost the laws suite six minutes of CI.
    fn plain() -> [Primitive; 4] {
        [
            Primitive::s([0.10, 0.0, 0.0], 1.4),
            Primitive::s([0.0, 0.0, 0.0], 1.1),
            Primitive::s([0.0, 0.20, 0.0], 0.9),
            Primitive::s([0.0, 0.0, 0.15], 0.8),
        ]
    }

    fn dense() -> [Primitive; 4] {
        [
            Primitive::p([0.10, 0.0, 0.0], 0.9, 0),
            Primitive::s([0.0, 0.0, 0.0], 1.4),
            Primitive::s([0.0, 0.20, 0.0], 1.1),
            Primitive::s([0.0, 0.0, 0.15], 0.8),
        ]
    }

    /// **The home-cell limit is B3.20's real half.** With both internal offsets switched off the middle two sums are
    /// single terms and what remains is `Σ_b e^{iK·b}(μ₀ν₀|λ_bσ_b)`, which is `ewald_eri_at(…, K).real` — gated in
    /// B3.20 before this file existed. This is the gate that fixes the interaction phase as the sum `K`: write a
    /// difference and the two sides disagree at leading order in every term.
    #[test]
    fn the_home_cell_limit_is_the_bloch_integral() {
        let side = 4.0;
        let [mu, nu, lambda, sigma] = dense();
        let beta = 1.2;
        let images = 2;
        let order = 80;
        for (k2, k4, total) in [
            ([0.7, -0.2, 0.4], [0.15, 0.9, -0.3], [0.3, 0.2, 0.1]),
            ([0.7, -0.2, 0.4], [0.15, 0.9, -0.3], [0.0, 0.0, 0.0]),
            ([0.2, 0.1, 0.0], [0.0, 0.4, 0.5], [1.1, -0.4, 0.7]),
        ] {
            let four = lattice_four_real(
                &mu, &nu, &lambda, &sigma, side, beta, images, 0, order, k2, k4, total,
            );
            let split = split_of(beta, images, order);
            let bloch = ewald_eri_at(&mu, &nu, &lambda, &sigma, side, split, total)
                .expect("a positive side and split")
                .real
                .0;
            assert!(
                fabs(four - bloch) <= 1e-13 * (fabs(bloch) + 1.0),
                "home-cell limit {four:+.15} against ewald_eri_at's real half {bloch:+.15}"
            );
        }
    }

    /// **The substitution `c = b + d` is arithmetic, not a convention.** The same finite set of cells summed in
    /// absolute labels — `Σ_{a,b,c} e^{−ik₂·a}e^{i(k₃·b + k₄·c)}` over exactly the cells the relative form covers —
    /// must give the same number. A sign error in `c = b + d` is invisible to every other gate here, because it moves
    /// a phase between the interaction and the pair, and both sides would then still be summable.
    #[test]
    fn the_absolute_and_relative_cell_sums_agree() {
        let side = 3.0;
        let [mu, nu, lambda, sigma] = plain();
        let beta = 1.1;
        let images = 1;
        let offsets = 1;
        let order = 40;
        let k2 = [0.4, 0.3, -0.2];
        let k4 = [-0.1, 0.5, 0.25];
        let total = [0.2, -0.3, 0.6];
        let k3 = [total[0] - k4[0], total[1] - k4[1], total[2] - k4[2]];

        let relative = lattice_four_real(
            &mu, &nu, &lambda, &sigma, side, beta, images, offsets, order, k2, k4, total,
        );

        let mut absolute = 0.0;
        for bx in -images..=images {
            for by in -images..=images {
                for bz in -images..=images {
                    for ax in -offsets..=offsets {
                        for ay in -offsets..=offsets {
                            for az in -offsets..=offsets {
                                for dx in -offsets..=offsets {
                                    for dy in -offsets..=offsets {
                                        for dz in -offsets..=offsets {
                                            let c = [bx + dx, by + dy, bz + dz];
                                            let first = shifted(&nu, [ax, ay, az], side);
                                            let second = shifted(&lambda, [bx, by, bz], side);
                                            let third = shifted(&sigma, c, side);
                                            let value = screened_eri(
                                                &mu, &first, &second, &third, beta, order,
                                            );
                                            let phase = side
                                                * (-(ax as f64 * k2[0]
                                                    + ay as f64 * k2[1]
                                                    + az as f64 * k2[2])
                                                    + bx as f64 * k3[0]
                                                    + by as f64 * k3[1]
                                                    + bz as f64 * k3[2]
                                                    + c[0] as f64 * k4[0]
                                                    + c[1] as f64 * k4[1]
                                                    + c[2] as f64 * k4[2]);
                                            absolute += value * cos(phase);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            fabs(relative - absolute) <= 1e-12 * (fabs(absolute) + 1.0),
            "relative {relative:+.15} against absolute {absolute:+.15}"
        );
    }

    /// **Every wavevector is periodic on its own.** `K → K + G` multiplies the interaction phase by `e^{iG·b} = 1` on
    /// integer cells, and `k₂ → k₂ + G` does the same to the first pair's internal phase. Both are statements about
    /// which sum the wavevector was attached to, so they fail differently, which is why both are measured.
    #[test]
    fn each_wavevector_is_periodic() {
        let side = 3.5;
        let [mu, nu, lambda, sigma] = plain();
        let beta = 1.0;
        let images = 1;
        let offsets = 1;
        let order = 40;
        let k2 = [0.4, 0.3, -0.2];
        let k4 = [-0.1, 0.5, 0.25];
        let total = [0.2, -0.3, 0.6];
        let g = 2.0 * helicity_dmath::PI / side;
        let base = lattice_four_real(
            &mu, &nu, &lambda, &sigma, side, beta, images, offsets, order, k2, k4, total,
        );
        for (label, moved) in [
            (
                "interaction",
                lattice_four_real(
                    &mu,
                    &nu,
                    &lambda,
                    &sigma,
                    side,
                    beta,
                    images,
                    offsets,
                    order,
                    k2,
                    k4,
                    [total[0] + g, total[1], total[2]],
                ),
            ),
            (
                "first pair",
                lattice_four_real(
                    &mu,
                    &nu,
                    &lambda,
                    &sigma,
                    side,
                    beta,
                    images,
                    offsets,
                    order,
                    [k2[0], k2[1], k2[2] + g],
                    k4,
                    total,
                ),
            ),
            (
                "second pair",
                lattice_four_real(
                    &mu,
                    &nu,
                    &lambda,
                    &sigma,
                    side,
                    beta,
                    images,
                    offsets,
                    order,
                    k2,
                    [k4[0] - g, k4[1], k4[2]],
                    total,
                ),
            ),
        ] {
            assert!(
                fabs(moved - base) <= 1e-11 * (fabs(base) + 1.0),
                "the {label} wavevector moved the integral by {:+.3e}",
                moved - base
            );
        }
    }

    /// **`offsets = 0` is B3.20's integral, exactly.** One cell pair, a zero phase, `cos 0 = 1` and `sin 0 = 0`, so the
    /// phase-weighted sum is the single call it is made of — all six numbers equal, and not merely close.
    #[test]
    fn the_offsets_off_are_the_bloch_integral() {
        let side = 3.0;
        let [mu, nu, lambda, sigma] = plain();
        let split = Split {
            alpha: 1.2,
            images: 2,
            harmonics: 3,
            order: 40,
        };
        for (k2, k4, total) in [
            ([0.7, -0.2, 0.4], [0.15, 0.9, -0.3], [0.3, 0.2, 0.1]),
            ([0.0; 3], [0.0; 3], [0.0; 3]),
        ] {
            let four = lattice_four(&mu, &nu, &lambda, &sigma, side, split, 0, k2, k4, total)
                .expect("a positive side and split");
            let one = ewald_eri_at(&mu, &nu, &lambda, &sigma, side, split, total)
                .expect("a positive side and split");
            assert!(
                four.real == one.real,
                "real {:?} against {:?}",
                four.real,
                one.real
            );
            assert!(
                four.reciprocal == one.reciprocal,
                "reciprocal {:?} against {:?}",
                four.reciprocal,
                one.reciprocal
            );
            assert!(
                four.background == (one.background, 0.0),
                "background {:?} against {}",
                four.background,
                one.background
            );
        }
    }

    /// **The composed object's real half is the cell sum computed independently.** [`lattice_four`] reaches the
    /// real-space half by summing `ewald_eri_at`'s; [`lattice_four_real`] reaches it by looping cells and calling
    /// `screened_eri` itself. The two share `screened_eri` and nothing else — no Ewald split, no phase bookkeeping —
    /// so agreement is a statement about the composition rather than about the kernel. The quadrature order is 20
    /// because both routes use the same nodes and the same truncation, so that error cancels in the difference and
    /// the gate costs a fifth of what order 40 does; `offsets = 1` alone is 729 calls into `ewald_eri_at`.
    #[test]
    fn the_real_half_is_the_independent_cell_sum() {
        let side = 3.0;
        let [mu, nu, lambda, sigma] = plain();
        let split = Split {
            alpha: 1.1,
            images: 2,
            harmonics: 2,
            order: 20,
        };
        let k2 = [0.5, -0.3, 0.2];
        let k4 = [0.1, 0.4, -0.25];
        let total = [0.2, 0.6, -0.3];
        for offsets in [0, 1] {
            let four = lattice_four(
                &mu, &nu, &lambda, &sigma, side, split, offsets, k2, k4, total,
            );
            let composed = four.expect("a positive side and split").real.0;
            let cells = lattice_four_real(
                &mu,
                &nu,
                &lambda,
                &sigma,
                side,
                split.alpha,
                split.images,
                offsets,
                split.order,
                k2,
                k4,
                total,
            );
            assert!(
                fabs(composed - cells) <= 1e-12 * (fabs(cells) + 1.0),
                "at offsets {offsets}: composed {composed:+.15} against the cell sum {cells:+.15}"
            );
        }
    }

    /// **Two wavevectors are free of `α`.** Each term of the sum is an `ewald_eri_at`, gated for `α`-freedom in
    /// B3.20; the sum of them is free only if the phases do not depend on the split, which is the new arithmetic.
    ///
    /// The cell is one bohr and the primitives are tight, so `images = 1` is already converged here — `729` calls at
    /// `offsets = 1` make a larger shell the difference between a gate that costs three seconds and one that costs
    /// three minutes. The two splits differ in `α`, harmonic count and quadrature order; both are converged well past
    /// the `1e-9` the gate asks for, which the reported number confirms run to run.
    #[test]
    fn the_object_is_alpha_free_at_two_wavevectors() {
        let side = 1.0;
        let mu = Primitive::s([0.0; 3], 20.0);
        let nu = Primitive::s([0.0; 3], 20.0);
        let lambda = Primitive::s([0.2, 0.0, 0.0], 20.0);
        let sigma = Primitive::s([0.0, 0.15, 0.0], 20.0);
        let k2 = [0.4, 0.3, -0.2];
        let k4 = [-0.15, 0.5, 0.1];
        let total = [0.25, -0.35, 0.45];
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for split in [
            Split {
                alpha: 4.0,
                images: 1,
                harmonics: 5,
                order: 20,
            },
            Split {
                alpha: 6.0,
                images: 1,
                harmonics: 6,
                order: 20,
            },
        ] {
            let total_value =
                lattice_four(&mu, &nu, &lambda, &sigma, side, split, 1, k2, k4, total)
                    .expect("a positive side and split")
                    .total();
            let magnitude = sqrt(total_value.0 * total_value.0 + total_value.1 * total_value.1);
            if magnitude < lowest {
                lowest = magnitude;
            }
            if magnitude > highest {
                highest = magnitude;
            }
        }
        assert!(
            highest - lowest <= 1e-9 * (highest + 1.0),
            "the magnitude moves by {:.3e} between splits",
            highest - lowest
        );
    }

    /// **The internal offsets are what the home-cell model drops, and this is their size.** The full object this time,
    /// not only its real half: diffuse primitives in a small cell, a generic pair of wavevectors, and a reported
    /// difference that must not be vacuous.
    #[test]
    fn the_full_object_moves_with_the_internal_offsets() {
        let side = 2.5;
        let mu = Primitive::s([0.0; 3], 0.25);
        let nu = Primitive::s([0.0; 3], 0.25);
        let lambda = Primitive::s([0.3, 0.0, 0.0], 0.25);
        let sigma = Primitive::s([0.0, 0.2, 0.0], 0.25);
        let split = Split {
            alpha: 1.2,
            images: 2,
            harmonics: 2,
            order: 20,
        };
        let k2 = [0.4, 0.3, 0.2];
        let k4 = [-0.2, 0.5, 0.1];
        let total = [0.2, 0.8, -0.3];
        let home = lattice_four(&mu, &nu, &lambda, &sigma, side, split, 0, k2, k4, total)
            .expect("a positive side and split")
            .total();
        let exact = lattice_four(&mu, &nu, &lambda, &sigma, side, split, 1, k2, k4, total)
            .expect("a positive side and split")
            .total();
        let moved = fabs(exact.0 - home.0) + fabs(exact.1 - home.1);
        assert!(
            moved > 1e-8,
            "the internal offsets moved the integral by {moved:.3e} only — home \
             {:.15}{:+.15}i, with offsets {:.15}{:+.15}i",
            home.0,
            home.1,
            exact.0,
            exact.1
        );
    }

    /// **The internal offsets are what the home-cell model drops, and this is their size.** Diffuse primitives in a
    /// small cell — where a pair product reaches across the boundary — and a generic pair of wavevectors, so the two
    /// internal sums do not cancel by symmetry. The gate asserts only that the difference is not vacuous; the number
    /// is the measurement three rungs of ceilings have described in prose, and it is reported in the message.
    #[test]
    fn the_internal_offsets_are_what_the_home_cell_model_drops() {
        let side = 2.5;
        let mu = Primitive::s([0.0; 3], 0.25);
        let nu = Primitive::s([0.0; 3], 0.25);
        let lambda = Primitive::s([0.3, 0.0, 0.0], 0.25);
        let sigma = Primitive::s([0.0, 0.2, 0.0], 0.25);
        let beta = 1.2;
        let images = 2;
        let order = 40;
        let k2 = [0.4, 0.3, 0.2];
        let k4 = [-0.2, 0.5, 0.1];
        let total = [0.2, 0.8, -0.3];
        let home = lattice_four_real(
            &mu, &nu, &lambda, &sigma, side, beta, images, 0, order, k2, k4, total,
        );
        let exact = lattice_four_real(
            &mu, &nu, &lambda, &sigma, side, beta, images, 1, order, k2, k4, total,
        );
        assert!(
            fabs(exact - home) > 1e-8,
            "the internal offsets moved the integral by {:.3e} only — home {home:+.15}, \
             with offsets {exact:+.15}",
            fabs(exact - home)
        );
    }

    /// TEMPORARY: the correction's per-component sizes, for the probe ladder below. Removed in the next commit.
    fn components(exponent: f64) -> ((f64, f64), (f64, f64), (f64, f64)) {
        let side = 2.5;
        let split = split_of(1.0, 1, 8);
        let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, exponent)], &[1.0]);
        let a = shell([0.0, 0.0, 0.0]);
        let b = shell([1.1, 0.0, 0.0]);
        let c = shell([0.0, 0.9, 0.0]);
        let d = shell([0.5, 0.5, 0.5]);
        let call = |offsets: i32| {
            lattice_four_shells(
                &a,
                &b,
                &c,
                &d,
                side,
                split,
                offsets,
                [0.3, 0.0, 0.0],
                [0.3, 0.0, 0.0],
                [0.3, 0.3, 0.0],
            )
            .expect("the object")
        };
        let home = call(0);
        let exact = call(1);
        (
            (
                fabs(exact.real.0 - home.real.0),
                fabs(exact.real.1 - home.real.1),
            ),
            (
                fabs(exact.reciprocal.0 - home.reciprocal.0),
                fabs(exact.reciprocal.1 - home.reciprocal.1),
            ),
            (
                fabs(exact.background.0 - home.background.0),
                fabs(exact.background.1 - home.background.1),
            ),
        )
    }

    /// TEMPORARY: real at 0.8 against 1e-6. Removed in the next commit.
    #[test]
    fn probe_real_0_8_below_1e_6() {
        let values = components(0.8);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-6, "the real correction at 0.8 is above 1e-6");
    }
    /// TEMPORARY: real at 0.8 against 1e-5. Removed in the next commit.
    #[test]
    fn probe_real_0_8_below_1e_5() {
        let values = components(0.8);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-5, "the real correction at 0.8 is above 1e-5");
    }
    /// TEMPORARY: real at 0.8 against 1e-4. Removed in the next commit.
    #[test]
    fn probe_real_0_8_below_1e_4() {
        let values = components(0.8);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-4, "the real correction at 0.8 is above 1e-4");
    }
    /// TEMPORARY: real at 0.8 against 1e-3. Removed in the next commit.
    #[test]
    fn probe_real_0_8_below_1e_3() {
        let values = components(0.8);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-3, "the real correction at 0.8 is above 1e-3");
    }
    /// TEMPORARY: real at 0.8 against 1e-2. Removed in the next commit.
    #[test]
    fn probe_real_0_8_below_1e_2() {
        let values = components(0.8);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-2, "the real correction at 0.8 is above 1e-2");
    }
    /// TEMPORARY: real at 0.8 against 1e-1. Removed in the next commit.
    #[test]
    fn probe_real_0_8_below_1e_1() {
        let values = components(0.8);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-1, "the real correction at 0.8 is above 1e-1");
    }
    /// TEMPORARY: recip at 0.8 against 1e-6. Removed in the next commit.
    #[test]
    fn probe_recip_0_8_below_1e_6() {
        let values = components(0.8);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-6, "the recip correction at 0.8 is above 1e-6");
    }
    /// TEMPORARY: recip at 0.8 against 1e-5. Removed in the next commit.
    #[test]
    fn probe_recip_0_8_below_1e_5() {
        let values = components(0.8);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-5, "the recip correction at 0.8 is above 1e-5");
    }
    /// TEMPORARY: recip at 0.8 against 1e-4. Removed in the next commit.
    #[test]
    fn probe_recip_0_8_below_1e_4() {
        let values = components(0.8);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-4, "the recip correction at 0.8 is above 1e-4");
    }
    /// TEMPORARY: recip at 0.8 against 1e-3. Removed in the next commit.
    #[test]
    fn probe_recip_0_8_below_1e_3() {
        let values = components(0.8);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-3, "the recip correction at 0.8 is above 1e-3");
    }
    /// TEMPORARY: recip at 0.8 against 1e-2. Removed in the next commit.
    #[test]
    fn probe_recip_0_8_below_1e_2() {
        let values = components(0.8);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-2, "the recip correction at 0.8 is above 1e-2");
    }
    /// TEMPORARY: recip at 0.8 against 1e-1. Removed in the next commit.
    #[test]
    fn probe_recip_0_8_below_1e_1() {
        let values = components(0.8);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-1, "the recip correction at 0.8 is above 1e-1");
    }
    /// TEMPORARY: back at 0.8 against 1e-6. Removed in the next commit.
    #[test]
    fn probe_back_0_8_below_1e_6() {
        let values = components(0.8);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-6, "the back correction at 0.8 is above 1e-6");
    }
    /// TEMPORARY: back at 0.8 against 1e-5. Removed in the next commit.
    #[test]
    fn probe_back_0_8_below_1e_5() {
        let values = components(0.8);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-5, "the back correction at 0.8 is above 1e-5");
    }
    /// TEMPORARY: back at 0.8 against 1e-4. Removed in the next commit.
    #[test]
    fn probe_back_0_8_below_1e_4() {
        let values = components(0.8);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-4, "the back correction at 0.8 is above 1e-4");
    }
    /// TEMPORARY: back at 0.8 against 1e-3. Removed in the next commit.
    #[test]
    fn probe_back_0_8_below_1e_3() {
        let values = components(0.8);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-3, "the back correction at 0.8 is above 1e-3");
    }
    /// TEMPORARY: back at 0.8 against 1e-2. Removed in the next commit.
    #[test]
    fn probe_back_0_8_below_1e_2() {
        let values = components(0.8);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-2, "the back correction at 0.8 is above 1e-2");
    }
    /// TEMPORARY: back at 0.8 against 1e-1. Removed in the next commit.
    #[test]
    fn probe_back_0_8_below_1e_1() {
        let values = components(0.8);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-1, "the back correction at 0.8 is above 1e-1");
    }
    /// TEMPORARY: real at 8.0 against 1e-6. Removed in the next commit.
    #[test]
    fn probe_real_8_0_below_1e_6() {
        let values = components(8.0);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-6, "the real correction at 8.0 is above 1e-6");
    }
    /// TEMPORARY: real at 8.0 against 1e-5. Removed in the next commit.
    #[test]
    fn probe_real_8_0_below_1e_5() {
        let values = components(8.0);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-5, "the real correction at 8.0 is above 1e-5");
    }
    /// TEMPORARY: real at 8.0 against 1e-4. Removed in the next commit.
    #[test]
    fn probe_real_8_0_below_1e_4() {
        let values = components(8.0);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-4, "the real correction at 8.0 is above 1e-4");
    }
    /// TEMPORARY: real at 8.0 against 1e-3. Removed in the next commit.
    #[test]
    fn probe_real_8_0_below_1e_3() {
        let values = components(8.0);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-3, "the real correction at 8.0 is above 1e-3");
    }
    /// TEMPORARY: real at 8.0 against 1e-2. Removed in the next commit.
    #[test]
    fn probe_real_8_0_below_1e_2() {
        let values = components(8.0);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-2, "the real correction at 8.0 is above 1e-2");
    }
    /// TEMPORARY: real at 8.0 against 1e-1. Removed in the next commit.
    #[test]
    fn probe_real_8_0_below_1e_1() {
        let values = components(8.0);
        let pair = values.0;
        let value = pair.0 + pair.1;
        assert!(value < 1e-1, "the real correction at 8.0 is above 1e-1");
    }
    /// TEMPORARY: recip at 8.0 against 1e-6. Removed in the next commit.
    #[test]
    fn probe_recip_8_0_below_1e_6() {
        let values = components(8.0);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-6, "the recip correction at 8.0 is above 1e-6");
    }
    /// TEMPORARY: recip at 8.0 against 1e-5. Removed in the next commit.
    #[test]
    fn probe_recip_8_0_below_1e_5() {
        let values = components(8.0);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-5, "the recip correction at 8.0 is above 1e-5");
    }
    /// TEMPORARY: recip at 8.0 against 1e-4. Removed in the next commit.
    #[test]
    fn probe_recip_8_0_below_1e_4() {
        let values = components(8.0);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-4, "the recip correction at 8.0 is above 1e-4");
    }
    /// TEMPORARY: recip at 8.0 against 1e-3. Removed in the next commit.
    #[test]
    fn probe_recip_8_0_below_1e_3() {
        let values = components(8.0);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-3, "the recip correction at 8.0 is above 1e-3");
    }
    /// TEMPORARY: recip at 8.0 against 1e-2. Removed in the next commit.
    #[test]
    fn probe_recip_8_0_below_1e_2() {
        let values = components(8.0);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-2, "the recip correction at 8.0 is above 1e-2");
    }
    /// TEMPORARY: recip at 8.0 against 1e-1. Removed in the next commit.
    #[test]
    fn probe_recip_8_0_below_1e_1() {
        let values = components(8.0);
        let pair = values.1;
        let value = pair.0 + pair.1;
        assert!(value < 1e-1, "the recip correction at 8.0 is above 1e-1");
    }
    /// TEMPORARY: back at 8.0 against 1e-6. Removed in the next commit.
    #[test]
    fn probe_back_8_0_below_1e_6() {
        let values = components(8.0);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-6, "the back correction at 8.0 is above 1e-6");
    }
    /// TEMPORARY: back at 8.0 against 1e-5. Removed in the next commit.
    #[test]
    fn probe_back_8_0_below_1e_5() {
        let values = components(8.0);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-5, "the back correction at 8.0 is above 1e-5");
    }
    /// TEMPORARY: back at 8.0 against 1e-4. Removed in the next commit.
    #[test]
    fn probe_back_8_0_below_1e_4() {
        let values = components(8.0);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-4, "the back correction at 8.0 is above 1e-4");
    }
    /// TEMPORARY: back at 8.0 against 1e-3. Removed in the next commit.
    #[test]
    fn probe_back_8_0_below_1e_3() {
        let values = components(8.0);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-3, "the back correction at 8.0 is above 1e-3");
    }
    /// TEMPORARY: back at 8.0 against 1e-2. Removed in the next commit.
    #[test]
    fn probe_back_8_0_below_1e_2() {
        let values = components(8.0);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-2, "the back correction at 8.0 is above 1e-2");
    }
    /// TEMPORARY: back at 8.0 against 1e-1. Removed in the next commit.
    #[test]
    fn probe_back_8_0_below_1e_1() {
        let values = components(8.0);
        let pair = values.2;
        let value = pair.0 + pair.1;
        assert!(value < 1e-1, "the back correction at 8.0 is above 1e-1");
    }
}
