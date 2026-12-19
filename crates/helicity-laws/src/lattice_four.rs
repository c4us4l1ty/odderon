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
use crate::periodic::{
    ewald_eri_at, screened_eri, EwaldError, HomeCellInteraction, HomeCellMatrix, MonkhorstPack,
    Split,
};
use crate::rhf::MAX_FUNCTIONS;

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
    lattice_four_shells_split(
        mu, nu, lambda, sigma, side, split, offsets, offsets, k2, k4, total,
    )
}

/// **The contracted object with the two internal sums bounded separately** — [`lattice_four_split`] under
/// [`lattice_four_shells`]'s loop. The reason it exists is the cost: `offsets_a` alone is `(2n+1)³` integrals per
/// interaction cell, so the convergence of one internal sum is a measurement a test can pay for, and this is the entry
/// point that lets it.
#[allow(clippy::too_many_arguments)] // four shells, side, split, two bounds and three wavevectors
pub fn lattice_four_shells_split(
    mu: &Function,
    nu: &Function,
    lambda: &Function,
    sigma: &Function,
    side: f64,
    split: Split,
    offsets_a: i32,
    offsets_d: i32,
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
                    let value = lattice_four_split(
                        mu.primitive(i),
                        nu.primitive(j),
                        lambda.primitive(k),
                        sigma.primitive(l),
                        side,
                        split,
                        offsets_a,
                        offsets_d,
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
/// **The home-cell exchange of [`crate::periodic::home_cell_exchange`], with the cells in and the transfer convention
/// a parameter** — the assembly-level counterpart of [`exchange_term`], and the shape §B3.31 said the mesh solve would
/// need.
///
/// The loops are `home_cell_exchange`'s: four indices over the basis, then the mesh's density matrices, the `−½` and
/// the complex product. Two things differ, and both are the point. Each term is [`lattice_four_shells`] at the given
/// `offsets`, so the internal cells are summed rather than truncated at the home cell; and the interaction vector is
/// built from the pair's two wavevectors — `k_destination ± k_source` — so the convention is `pair_sum` and nothing
/// else. At `offsets = 0` and a Γ-only mesh this reduces to `home_cell_exchange` term for term, which is its anchor.
///
/// # Errors
///
/// As [`lattice_four_shells`], and [`EwaldError::Empty`] or [`EwaldError::Basis`] for a basis outside the kernel's
/// ceilings.
#[allow(clippy::too_many_arguments)] // the loop's own parameters, plus the two knobs
pub fn exact_exchange(
    basis: &[Function],
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    side: f64,
    split: Split,
    offsets: i32,
    pair_sum: bool,
) -> Result<HomeCellInteraction, EwaldError> {
    exact_exchange_split(
        basis,
        density,
        mesh,
        destination,
        side,
        split,
        offsets,
        offsets,
        pair_sum,
    )
}

/// **The same assembly with the two internal sums bounded separately** — [`exact_exchange`] above
/// [`lattice_four_shells_split`]. §B3.40 showed that one internal sum costs `(2n+1)³` integrals rather than `(2n+1)⁶`,
/// so a cell-converged assembly is reachable here for seconds: `offsets = (2, 0)` and `(0, 2)` bound twenty-five cells
/// each where `(2, 2)` bounds six hundred and twenty-five. The brackets §B3.39 reported were measured at one shell;
/// this is the entry point that says what they become with a shell of each sum in.
#[allow(clippy::too_many_arguments)] // basis, density, mesh, point, side, split, two bounds, convention
pub fn exact_exchange_split(
    basis: &[Function],
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    side: f64,
    split: Split,
    offsets_a: i32,
    offsets_d: i32,
    pair_sum: bool,
) -> Result<HomeCellInteraction, EwaldError> {
    let n = basis.len();
    if n == 0 {
        return Err(EwaldError::Empty);
    }
    if n > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells: n });
    }
    let mut parted = HomeCellInteraction {
        regular: [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS],
        background: [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS],
    };
    let here = mesh
        .point(destination)
        .ok_or(EwaldError::Mesh {
            points: mesh.points(),
            density: density.len(),
            destination,
            scale: mesh.scale(),
        })?
        .0;
    for i in 0..n {
        for j in 0..n {
            let mut regular = (0.0, 0.0);
            let mut background = (0.0, 0.0);
            for l in 0..n {
                for s in 0..n {
                    for (q, d) in density.iter().enumerate() {
                        let rho = d[l][s];
                        if rho == (0.0, 0.0) {
                            continue;
                        }
                        let there = mesh
                            .point(q)
                            .ok_or(EwaldError::Mesh {
                                points: mesh.points(),
                                density: density.len(),
                                destination,
                                scale: mesh.scale(),
                            })?
                            .0;
                        let total = if pair_sum {
                            [here[0] + there[0], here[1] + there[1], here[2] + there[2]]
                        } else {
                            [here[0] - there[0], here[1] - there[1], here[2] - there[2]]
                        };
                        let value = lattice_four_shells_split(
                            &basis[i], &basis[l], &basis[j], &basis[s], side, split, offsets_a,
                            offsets_d, there, there, total,
                        )?;
                        let term = times(
                            rho,
                            (
                                value.real.0 + value.reciprocal.0,
                                value.real.1 + value.reciprocal.1,
                            ),
                        );
                        regular.0 -= 0.5 * term.0;
                        regular.1 -= 0.5 * term.1;
                        let back = times(rho, (value.background.0, value.background.1));
                        background.0 -= 0.5 * back.0;
                        background.1 -= 0.5 * back.1;
                    }
                }
            }
            parted.regular[i][j] = regular;
            parted.background[i][j] = background;
        }
    }
    Ok(parted)
}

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
    lattice_four_split(
        mu, nu, lambda, sigma, side, split, offsets, offsets, k2, k4, total,
    )
}

/// **The same object with the two internal sums bounded separately** — `offsets_a` over the first pair's cells and
/// `offsets_d` over the second pair's. They are structurally the same sum — `Σ_a e^{−ik₂·a}(μ₀ν_a|f|…)` and
/// `Σ_d e^{ik₄·d}(…|λ₀σ_d)` — so a convergence study needs one of them at a time, and bounding them together costs
/// `(2n+1)⁶` integrals where bounding one costs `(2n+1)³`. At `n = 3` that is 3.2e6 against 9300: the difference
/// between a question this ladder cannot ask and one a test pays for.
#[allow(clippy::too_many_arguments)] // four primitives, the two bounds, a split and three wavevectors
pub fn lattice_four_split(
    mu: &Primitive,
    nu: &Primitive,
    lambda: &Primitive,
    sigma: &Primitive,
    side: f64,
    split: Split,
    offsets_a: i32,
    offsets_d: i32,
    k2: [f64; 3],
    k4: [f64; 3],
    total: [f64; 3],
) -> Result<FourCentre, EwaldError> {
    let mut sum = FourCentre {
        real: (0.0, 0.0),
        reciprocal: (0.0, 0.0),
        background: (0.0, 0.0),
    };
    for ax in -offsets_a..=offsets_a {
        for ay in -offsets_a..=offsets_a {
            for az in -offsets_a..=offsets_a {
                let first = shifted(nu, [ax, ay, az], side);
                for dx in -offsets_d..=offsets_d {
                    for dy in -offsets_d..=offsets_d {
                        for dz in -offsets_d..=offsets_d {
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

    /// The correction the home cell's truncation makes, split into the two halves the Ewald object already separates:
    /// the real-space sum (short-ranged, controlled by the overlap of a primitive with its own images) and the
    /// reciprocal sum (long-ranged, controlled by the primitive's Fourier weight at `|G + K|`).
    fn correction_halves(exponent: f64) -> (f64, f64) {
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
            fabs(exact.real.0 - home.real.0) + fabs(exact.real.1 - home.real.1),
            fabs(exact.reciprocal.0 - home.reciprocal.0)
                + fabs(exact.reciprocal.1 - home.reciprocal.1),
        )
    }

    /// **The real-space half of the truncation is the overlap, and collapses when the functions stop overlapping.**
    /// B3.31 measured the total correction — one shell of cells moving an exchange term by about twenty times the
    /// transfer convention's effect — and the obvious reading was that a tight enough basis would make the home cell
    /// exact. That reading is half right, and this is the half. In real space the correction is
    /// `exp(−α·side²/2)`-controlled: at `α = 0.8` it is between **0.1** and **1**, one step of exponent cuts it by more
    /// than half, and at `α = 8` — where the nearest image's overlap is `exp(−25)` — it is below **1e−4**.
    #[test]
    fn the_real_half_of_the_truncation_is_the_overlap() {
        let (loose, _) = correction_halves(0.8);
        let (medium, _) = correction_halves(1.2);
        let (tight, _) = correction_halves(8.0);
        assert!(
            loose > 0.05,
            "the loose real-space correction is {loose:.3e}: nothing to watch collapse"
        );
        assert!(
            medium < 0.5 * loose,
            "one step of exponent takes the real half from {loose:.3e} to {medium:.3e}"
        );
        assert!(
            tight < 1e-4,
            "at α = 8 the real-space correction is still {tight:.3e}"
        );
    }

    /// **The reciprocal half of the truncation is not the overlap, and at a tight basis it is what is left.** This is
    /// the finding that corrects B3.32's first reading. The reciprocal half falls too — the primitive's weight at
    /// `|G + K|` shrinks with `α` — but far more slowly: from between **0.1** and **1** at `α = 0.8` to between
    /// **1e−4** and **1e−3** at `α = 8`, where it is at least **ten times** the real half and therefore the whole of
    /// the remaining error. So the home cell's truncation is a *long-ranged* error with a short-ranged part: tightening
    /// the basis removes the part nobody was worried about and leaves the part that matters, which is why the block
    /// records the home-cell model as an assumption with a measured error rather than as a limit.
    #[test]
    fn the_reciprocal_half_of_the_truncation_is_not_the_overlap() {
        let (loose_real, loose_reciprocal) = correction_halves(0.8);
        let (tight_real, tight_reciprocal) = correction_halves(8.0);
        assert!(
            loose_reciprocal > 0.05,
            "the loose reciprocal correction is {loose_reciprocal:.3e}"
        );
        assert!(
            tight_reciprocal > 1e-5,
            "at α = 8 the reciprocal correction is {tight_reciprocal:.3e}: the reading holds"
        );
        assert!(
            tight_reciprocal > 5.0 * tight_real,
            "at α = 8 the halves are {tight_reciprocal:.3e} and {tight_real:.3e}"
        );
        assert!(
            loose_real + loose_reciprocal > 0.1,
            "the loose total is {:.3e}",
            loose_real + loose_reciprocal
        );
    }
    /// What the home-cell truncation costs, as a pair: the term the home cell reports and the size of what one shell
    /// of cells adds to it. `β` is the Ewald split's parameter, `side` the cell, `exponent` the primitives'.
    fn truncation(exponent: f64, side: f64, beta: f64) -> (f64, f64) {
        let split = split_of(beta, 1, 8);
        let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, exponent)], &[1.0]);
        let a = shell([0.0, 0.0, 0.0]);
        let b = shell([0.55, 0.0, 0.0]);
        let c = shell([0.0, 0.45, 0.0]);
        let d = shell([0.25, 0.25, 0.25]);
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
        let whole = |v: &FourCentre| v.real.0 + v.reciprocal.0 + v.background.0;
        (whole(&home), fabs(whole(&exact) - whole(&home)))
    }

    /// **The truncation is a property of the cell, not of the split, and not of the basis.** B3.32 left the reading
    /// "the images are far, so tighten the basis" — this gate kills both halves of it. At a one-bohr cell with
    /// `α = 0.8`, one shell of cells adds more than a hundred times the home term, and the split's `β` changes nothing:
    /// at `β = 1, 4, 8` the correction is the same to within a few per cent. Ewald's split is doing its job — the exact
    /// sum is split-invariant — and the home cell's error is therefore a truncation of the *sum*, which no choice of
    /// `β` can hide.
    #[test]
    fn the_truncation_is_the_cell_and_not_the_split() {
        let (home, correction) = truncation(0.8, 1.0, 1.0);
        let relative = correction / fabs(home);
        assert!(
            relative > 1.0,
            "the correction is {relative:.3e} of the home term at a one-bohr cell"
        );
        for beta in [4.0, 8.0] {
            let (_, other) = truncation(0.8, 1.0, beta);
            let ratio = other / correction;
            assert!(
                fabs(ratio - 1.0) < 0.05,
                "β = {beta} moves the truncation by {ratio:.6}, not by nothing"
            );
        }
    }

    /// **The truncation collapses as the cell grows, and a one-bohr cell is the worst case the ladder has.** The same
    /// diffuse primitive, four cells: the relative correction is **1.7e2** at `side = 1`, then `3.8e1`, then `1.7`,
    /// then `2.0e−2` — each step at least a factor of two — and at `side = 8` the correction is below **1e−9**
    /// absolute, machine zero. So the model is not wrong everywhere; it is wrong exactly where the ladder's own
    /// periodic tests live.
    #[test]
    fn the_truncation_collapses_as_the_cell_grows() {
        let mut previous = truncation(0.8, 1.0, 1.0).1;
        for side in [1.5, 2.5] {
            let (home, correction) = truncation(0.8, side, 1.0);
            let relative = correction / fabs(home);
            assert!(
                correction < 0.5 * previous,
                "side {side} moves the correction from {previous:.3e} to {correction:.3e}"
            );
            assert!(
                relative > 1e-2,
                "side {side} already reports {relative:.3e}: nothing left to watch fall"
            );
            previous = correction;
        }
        let (_, far) = truncation(0.8, 8.0, 1.0);
        assert!(far < 1e-9, "at side 8 the correction is still {far:.3e}");
    }

    /// **No basis makes the home cell right in a one-bohr cell, and a 2.5-bohr cell makes it right for a tight one.**
    /// The tightest primitive the ladder tests with is `α = 12`; in a one-bohr cell one shell of cells still doubles
    /// the term — `|correction|/|home|` is about **2.2** — and the same primitive in a 2.5-bohr cell reports
    /// **5.5e−10**. So "the home-cell model" is a statement about `cell ≫ function`, and the periodic gates of
    /// §B3.21–B3.30, which use a cell of one bohr, were computed outside the regime where it holds.
    #[test]
    fn no_basis_rescues_a_small_cell() {
        let (home, correction) = truncation(12.0, 1.0, 1.0);
        let relative = correction / fabs(home);
        assert!(
            relative > 1.0,
            "a tight primitive in a one-bohr cell reports {relative:.3e} only"
        );
        let (_, tight) = truncation(12.0, 2.5, 1.0);
        assert!(
            tight < 1e-8,
            "the same primitive in a 2.5-bohr cell corrects by {tight:.3e}"
        );
    }
    /// The truncation as a fraction of the term, at one exponent and one cell.
    fn relative_truncation(exponent: f64, side: f64) -> f64 {
        let (home, correction) = truncation(exponent, side, 1.0);
        correction / fabs(home)
    }

    /// **A cell of four and a half bohr makes the home cell a per-cent model of the exchange, and four is not enough.**
    /// B3.33 said the truncation is the cell; this gate says where the cell stops being the problem, for the most
    /// diffuse function a basis would carry. At `α = 0.8` the relative correction is still **2.0e−2** at a four-bohr
    /// cell and **3.2e−3** at four and a half, so the one-per-cent crossing sits in between — and it keeps falling from
    /// there (`4.2e−4` at five, `3.7e−6` at six).
    #[test]
    fn a_cell_of_four_and_a_half_bohr_makes_the_home_cell_a_per_cent_model() {
        let four = relative_truncation(0.8, 4.0);
        let four_and_a_half = relative_truncation(0.8, 4.5);
        let five = relative_truncation(0.8, 5.0);
        let six = relative_truncation(0.8, 6.0);
        assert!(
            four > 1e-2 && four_and_a_half < 1e-2,
            "the per-cent crossing is not between four and four and a half: {four:.3e} and \
             {four_and_a_half:.3e}"
        );
        assert!(
            five < 1e-3 && six < 1e-5,
            "at five the correction is {five:.3e} and at six {six:.3e}"
        );
    }

    /// **The crossing moves in as the basis tightens, so a cell that suffices for one primitive is generous for the
    /// next.** The same one-per-cent test at two more exponents, each bracketed: `α = 2.5` crosses between **2.5** and
    /// **3** bohr (`1.7e−2` and `7.8e−4`), `α = 12` between **1.5** and **2.5** (`2.6e−2` and `5.5e−10`). So the
    /// crossing is a function of the pair, not of the cell: four and a half bohr for the diffuse end of a real basis,
    /// about one and a half for the tight end.
    #[test]
    fn the_crossing_moves_in_as_the_basis_tightens() {
        let medium_in = relative_truncation(2.5, 2.5);
        let medium_out = relative_truncation(2.5, 3.0);
        assert!(
            medium_in > 1e-2 && medium_out < 1e-2,
            "the crossing at α = 2.5 is not between 2.5 and 3: {medium_in:.3e} and {medium_out:.3e}"
        );
        let tight_in = relative_truncation(12.0, 1.5);
        let tight_out = relative_truncation(12.0, 2.5);
        assert!(
            tight_in < 1e-1 && tight_out < 1e-8,
            "the crossing at α = 12 is not between 1.5 and 2.5: {tight_in:.3e} and {tight_out:.3e}"
        );
        // The same cell, two exponents: the brackets place the crossings in the order 12, 2.5, 0.8, and this is the
        // statement at a fixed cell -- a tighter basis truncates less. Comparing the crossings directly would compare
        // two different cells, which is what the first version of this assertion did and what it got wrong.
        let loose_at_side = relative_truncation(0.8, 1.5);
        let tight_at_side = relative_truncation(12.0, 1.5);
        assert!(
            tight_at_side < loose_at_side,
            "at 1.5 bohr: tight {tight_at_side:.3e}, loose {loose_at_side:.3e}"
        );
    }
    /// The exchange term's sensitivity to the two things that are not the integral: the transfer convention, and the
    /// cells. Returns the conventions' gap, the cells' move, and the size of the term itself.
    fn convention_and_cells(side: f64) -> (f64, f64, f64) {
        let split = split_of(1.0, 1, 8);
        let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, 0.8)], &[1.0]);
        let a = shell([0.0, 0.0, 0.0]);
        let b = shell([1.1, 0.0, 0.0]);
        let c = shell([0.0, 0.9, 0.0]);
        let d = shell([0.5, 0.5, 0.5]);
        let call = |offsets: i32, pair_sum: bool| {
            exchange_term(
                &a,
                &b,
                &c,
                &d,
                (0.7, -0.35),
                side,
                split,
                offsets,
                [0.3, 0.0, 0.0],
                [0.0, 0.3, 0.0],
                pair_sum,
            )
            .expect("the term")
        };
        let summed = call(0, true);
        let differenced = call(0, false);
        let cells = call(1, true);
        (
            fabs(summed.0 - differenced.0) + fabs(summed.1 - differenced.1),
            fabs(cells.0 - summed.0) + fabs(cells.1 - summed.1),
            fabs(summed.0) + fabs(summed.1),
        )
    }

    /// **At a converged cell the transfer convention is the first-order question, and it is measurable.** B3.31
    /// measured the two conventions' gap at `side = 2.5` and found the cells eighteen times larger, which is why
    /// §B3.32–B3.34 went after the cells. Here is the other end of it. At six bohr — past the per-cent crossing for
    /// this exponent — the gap is **1.05e−2** on a term of **1.86e−1**, the cells' move is **7.1e−6**, and the move is
    /// therefore **6.7e−4** of the gap: gone from the measurement, as far as six digits are concerned.
    #[test]
    fn at_a_converged_cell_the_convention_is_the_only_difference_left() {
        let (gap, moved, term) = convention_and_cells(6.0);
        assert!(
            gap > 5e-3,
            "the conventions differ by {gap:.3e} on a term of {term:.3e}: not measurable"
        );
        assert!(
            moved < 1e-4,
            "the cells still move the term by {moved:.3e} at six bohr"
        );
        let share = moved / gap;
        assert!(
            share < 1e-2,
            "the cells are {share:.3e} of the convention's gap: they are not out of the way"
        );
    }

    /// **The ordering inverts as the cell grows, and the crossing of the two effects is between four and six bohr.**
    /// The same measurement at three cells: the cells are **18.5 times** the gap at `side = 2.5`, **0.44 times** at
    /// four, and **6.7e−4** at six. So B3.31's "twenty times" is a statement about a cell, not about the exchange — and
    /// the ladder's order, cells first and convention second, is right for the cell the ladder happened to use and
    /// wrong for a converged one.
    #[test]
    fn the_ordering_inverts_as_the_cell_grows() {
        let (loose_gap, loose_moved, _) = convention_and_cells(2.5);
        let (medium_gap, medium_moved, _) = convention_and_cells(4.0);
        let (tight_gap, tight_moved, _) = convention_and_cells(6.0);
        assert!(
            loose_moved / loose_gap > 10.0,
            "at 2.5 bohr the cells are {:.3e} of the gap",
            loose_moved / loose_gap
        );
        assert!(
            medium_moved / medium_gap < 1.0,
            "at four bohr the cells are {:.3e} of the gap",
            medium_moved / medium_gap
        );
        assert!(
            tight_moved / tight_gap < 1e-2,
            "at six bohr the cells are {:.3e} of the gap",
            tight_moved / tight_gap
        );
        // And the gap itself falls with the cell, so the convention is not merely out-shouted -- it shrinks.
        assert!(
            tight_gap < medium_gap && medium_gap < loose_gap,
            "the gap runs {loose_gap:.3e}, {medium_gap:.3e}, {tight_gap:.3e}"
        );
    }
    /// The truncation at the largest wavevector a mesh has, `|K| = pi/side`, with half of it on each of the two
    /// phases so that the internal sums oscillate as they do in a real assembly.
    fn zone_boundary_truncation(exponent: f64, side: f64) -> (f64, f64) {
        let half = core::f64::consts::PI / (2.0 * side);
        let split = split_of(1.0, 1, 8);
        let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, exponent)], &[1.0]);
        let a = shell([0.0, 0.0, 0.0]);
        let b = shell([0.55, 0.0, 0.0]);
        let c = shell([0.0, 0.45, 0.0]);
        let d = shell([0.25, 0.25, 0.25]);
        let call = |offsets: i32| {
            lattice_four_shells(
                &a,
                &b,
                &c,
                &d,
                side,
                split,
                offsets,
                [half, 0.0, 0.0],
                [half, 0.0, 0.0],
                [2.0 * half, 0.0, 0.0],
            )
            .expect("the object")
        };
        let home = call(0);
        let exact = call(1);
        let whole = |v: &FourCentre| v.real.0 + v.reciprocal.0 + v.background.0;
        (whole(&home), fabs(whole(&exact) - whole(&home)))
    }

    /// **The truncation is worst at a small transfer, not at the zone boundary, and that is the reassuring way.**
    /// The worry that motivated this rung is that a mesh's zone-boundary points might truncate worse than the small
    /// wavevector every gate above used. They do not: at `side = 2.5` the zone boundary's relative correction is
    /// **0.90** against **1.7** at `|K| = 0.42`, and at four bohr **9.6e−3** against **2.0e−2**. Convergence here comes
    /// from the phases `e^{−ik·a}` over the internal cells, so a larger wavevector is *better* conditioned — and the
    /// points a mesh weights most heavily, the ones near `Γ`, are the ones this truncation cares about.
    #[test]
    fn the_zone_boundary_truncates_less_than_a_small_transfer() {
        for side in [2.5, 4.0] {
            let (home, correction) = zone_boundary_truncation(0.8, side);
            let boundary = correction / fabs(home);
            let small = relative_truncation(0.8, side);
            assert!(
                boundary < small,
                "at side {side}: zone boundary {boundary:.3e}, small transfer {small:.3e}"
            );
        }
    }

    /// **B3.34's crossing still holds at the worst wavevector, with room.** The per-cent crossing at `|K| = pi/side`:
    /// **0.90** at 2.5 bohr, **9.6e−3** at four, **1.6e−3** at four and a half, **2.2e−6** at six. So a cell that
    /// satisfies B3.34's bracket for a small transfer satisfies this one too, and the conclusion — four and a half
    /// bohr buys a per-cent model for the diffuse end of a real basis — does not depend on which wavevector the
    /// assembly happens to weight.
    #[test]
    fn the_per_cent_cell_holds_at_the_worst_wavevector() {
        let (home, correction) = zone_boundary_truncation(0.8, 2.5);
        assert!(
            correction / fabs(home) > 0.1,
            "the zone boundary at 2.5 bohr reports {:.3e} of the term",
            correction / fabs(home)
        );
        let (four_home, four) = zone_boundary_truncation(0.8, 4.0);
        let four = four / fabs(four_home);
        let (half_home, half) = zone_boundary_truncation(0.8, 4.5);
        let half = half / fabs(half_home);
        let (six_home, six) = zone_boundary_truncation(0.8, 6.0);
        let six = six / fabs(six_home);
        assert!(
            four < 2e-2 && half < 2e-3 && six < 1e-5,
            "the zone boundary runs {four:.3e}, {half:.3e}, {six:.3e} at 4, 4.5 and 6 bohr"
        );
    }
    /// **The periodic ladder's own pair basis carries a fraction of a per cent, and the audit is the correction to
    /// this stretch's own headline.** The home-cell exchange gates of §B3.21–§B3.30 run at `side = 4.0` with a pair of
    /// `s` primitives at `α = 1.1` and `α = 0.7`. Measured here at the same cell: **2.2e−3** for the tight one and
    /// **4.2e−2** for the diffuse one. So those gates are inside the regime where the home cell is a per-cent-to-four-
    /// per-cent approximation, and §B3.33's sentence that they "were computed outside the regime where it holds" was
    /// wrong — it generalised from B3.31's geometry, a cell of `2.5` with a diffuse primitive, to gates at a cell of
    /// four. This gate is the audit that fixes it.
    #[test]
    fn the_ladder_pair_basis_carries_a_fraction_of_a_per_cent() {
        let tight = relative_truncation(1.1, 4.0);
        let diffuse = relative_truncation(0.7, 4.0);
        assert!(
            tight > 1e-4 && tight < 5e-3,
            "the tight primitive of the pair basis carries {tight:.3e}"
        );
        assert!(
            diffuse > 1e-2 && diffuse < 5e-2,
            "the diffuse primitive of the pair basis carries {diffuse:.3e}"
        );
    }

    /// **One bohr more takes the same basis three orders below the per-cent line.** `α = 0.7` and `α = 1.1` at five
    /// bohr carry **1.4e−3** and **1.4e−5**; at eight bohr the diffuse one carries **3.9e−10**. So the ladder's cell is
    /// not merely adequate — it is one bohr away from being three orders better, which is worth knowing before anyone
    /// re-tunes it.
    #[test]
    fn one_bohr_more_takes_the_pair_basis_three_orders_lower() {
        let tight = relative_truncation(1.1, 5.0);
        let diffuse = relative_truncation(0.7, 5.0);
        let far = relative_truncation(0.7, 8.0);
        assert!(
            tight < 1e-4 && diffuse < 2e-3,
            "at five bohr the pair basis carries {tight:.3e} and {diffuse:.3e}"
        );
        assert!(
            far < 1e-9,
            "at eight bohr the diffuse primitive carries {far:.3e}"
        );
    }
    /// The truncation for a primitive of arbitrary angular momentum, at the geometry the crossing gates use: four
    /// centres at the same offsets, one primitive each, exponent `0.8`. `angular` is `s`, `p` or `d` and `component`
    /// its Cartesian index.
    fn shell_truncation(angular: u8, component: usize, side: f64) -> f64 {
        let split = split_of(1.0, 1, 8);
        let shell = |centre: [f64; 3]| {
            Function::new(
                &[Primitive::component(centre, 0.8, angular, component)],
                &[1.0],
            )
        };
        let a = shell([0.0, 0.0, 0.0]);
        let b = shell([0.55, 0.0, 0.0]);
        let c = shell([0.0, 0.45, 0.0]);
        let d = shell([0.25, 0.25, 0.25]);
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
        let whole = |v: &FourCentre| v.real.0 + v.reciprocal.0 + v.background.0;
        fabs(whole(&exact) - whole(&home)) / fabs(whole(&home))
    }

    /// **Angular momentum costs a cell, and six bohr is enough for all three at once.** The crossing measurements of
    /// §B3.34 and of the integration test that followed them (`crates/helicity-laws/tests/cell_crossing.rs`, PR #365)
    /// give `s` crossing at four to four and a half bohr and `p` and `d` between four and a half and six and a half.
    /// This gate is the join between the two: at six bohr the three corrections are ordered strictly `s`, `p`, `d` and
    /// the largest of them is still under a per cent — so a cell that satisfies §B3.35's converged-convention
    /// measurement satisfies the higher angular momenta too, without a second table.
    #[test]
    fn six_bohr_covers_s_p_and_d_at_once() {
        let s = shell_truncation(0, 0, 6.0);
        let p = shell_truncation(1, 0, 6.0);
        let d = shell_truncation(2, 0, 6.0);
        assert!(
            s < p && p < d,
            "at six bohr the corrections are s {s:.3e}, p {p:.3e}, d {d:.3e}: not ordered"
        );
        assert!(
            d < 1e-2,
            "at six bohr the largest of the three is {d:.3e}, above the per-cent line"
        );
    }
    /// The assembly-level exchange test's own inputs: one `s` function at `α = 0.8`, a two-point mesh, and a density
    /// that is nonzero at exactly one mesh point so that each configuration costs one four-index term.
    fn one_term_assembly() -> ([Function; 1], [HomeCellMatrix; 2]) {
        let mut sparse: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        sparse[0][0] = (1.0, 0.3);
        let empty: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        (
            [Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0])],
            [empty, sparse],
        )
    }

    /// **The assembly's exchange reduces to the home cell at `Γ`, and that is the anchor for the gate below.** With a
    /// one-point mesh every wavevector is zero, so `exact_exchange` at `offsets = 0` must equal
    /// [`crate::periodic::home_cell_exchange`] term for term — regular and background, to the last bit — for *both*
    /// transfer conventions, which coincide at `Γ` by definition. This is §B3.31's anchor lifted from one term to the
    /// object an assembly returns.
    #[test]
    fn the_assembly_reduces_to_the_home_cell_at_gamma() {
        let split = split_of(1.0, 1, 8);
        let (basis, _) = one_term_assembly();
        let mut single: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        single[0][0] = (1.0, 0.3);
        let mesh = MonkhorstPack::new(1, 2.5).expect("a mesh");
        let home = crate::periodic::home_cell_exchange(&basis, &[single], mesh, 0, 2.5, split)
            .expect("the home cell");
        assert!(
            fabs(home.regular[0][0].0) > 1e-6,
            "the home-cell element is {:.3e}, too small to anchor against",
            fabs(home.regular[0][0].0)
        );
        for pair_sum in [true, false] {
            let exact = exact_exchange(&basis, &[single], mesh, 0, 2.5, split, 0, pair_sum)
                .expect("the exact term");
            assert!(
                exact.regular[0][0] == home.regular[0][0]
                    && exact.background[0][0] == home.background[0][0],
                "at Γ the exact assembly is ({:+.17},{:+.17}) against ({:+.17},{:+.17})",
                exact.regular[0][0].0,
                exact.regular[0][0].1,
                home.regular[0][0].0,
                home.regular[0][0].1
            );
        }
    }

    /// **The assembly's cells move one matrix element by five per cent at `2.5 bohr` and by nothing at six.** The
    /// per-term measurements of §B3.31–§B3.38 become, here, a number on the object a mesh solve would read: the
    /// element `regular[0][0]` for a one-function assembly on a two-point mesh. With the pair-sum convention it is
    /// `−2.0918e−1` at the home cell and `−2.2074e−1` with one shell of cells — **5.5e−2** — at `side = 2.5`; at six
    /// bohr the same move is **1.1e−7**. The difference convention's move at `side = 2.5` is **2.7e−2**, so the two do
    /// not even see the same truncation, which is why §B3.35 looked for a cell where the cells are out of the way
    /// before varying the convention.
    #[test]
    fn the_assembly_cells_move_a_few_per_cent_and_then_nothing() {
        let split = split_of(1.0, 1, 8);
        let (basis, density) = one_term_assembly();
        let relative = |side: f64, pair_sum: bool| {
            let mesh = MonkhorstPack::new(2, side).expect("a mesh");
            let home = exact_exchange(&basis, &density, mesh, 0, side, split, 0, pair_sum)
                .expect("the home term");
            let exact = exact_exchange(&basis, &density, mesh, 0, side, split, 1, pair_sum)
                .expect("the exact term");
            (
                home.regular[0][0].0,
                fabs(exact.regular[0][0].0 - home.regular[0][0].0) / fabs(home.regular[0][0].0),
            )
        };
        let (_, loose) = relative(2.5, true);
        let (_, loose_difference) = relative(2.5, false);
        let (_, tight) = relative(6.0, true);
        assert!(
            loose > 1e-2 && loose < 2e-1,
            "the assembly's cells move the element by {loose:.3e} at 2.5 bohr"
        );
        assert!(
            loose_difference > 1e-2 && loose_difference < 2e-1,
            "the difference convention moves by {loose_difference:.3e} at 2.5 bohr"
        );
        assert!(
            tight < 1e-5,
            "the assembly's cells still move the element by {tight:.3e} at six bohr"
        );
    }
    /// The full object at the four-centre test geometry, with the two internal sums bounded separately — the entry
    /// point that makes one sum's convergence a measurement instead of an afternoon.
    fn one_sum(side: f64, offsets_a: i32, offsets_d: i32) -> f64 {
        let split = split_of(1.0, 1, 8);
        let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, 0.8)], &[1.0]);
        let a = shell([0.0, 0.0, 0.0]);
        let b = shell([0.55, 0.0, 0.0]);
        let c = shell([0.0, 0.45, 0.0]);
        let d = shell([0.25, 0.25, 0.25]);
        let value = lattice_four_shells_split(
            &a,
            &b,
            &c,
            &d,
            side,
            split,
            offsets_a,
            offsets_d,
            [0.3, 0.0, 0.0],
            [0.3, 0.0, 0.0],
            [0.3, 0.3, 0.0],
        )
        .expect("the object");
        value.real.0 + value.reciprocal.0 + value.background.0
    }

    /// **The internal sum converges, and two shells are enough: this is the question the ladder could not ask.**
    /// §B3.31–§B3.38 measured the truncation of a *one-shell* sum and could not say whether that sum converges at these
    /// parameters — with both internal sums bounded together the next shell costs `(2n+1)⁶` integrals, so `offsets = 2`
    /// was an hour of CI. Bounding one sum at a time costs `(2n+1)³`, and the answer arrives in five seconds. At
    /// `side = 2.5` with `α = 0.8` the first shell adds **6.7e−1** of the term, the second **6.5e−4**, the third
    /// **3.5e−9**: the increments fall by about three orders per shell, so the sum converges and `offsets = 2` is
    /// converged to nine digits — which is what makes every truncation number in this stretch a *truncation* and not a
    /// divergence.
    #[test]
    fn the_internal_sum_converges_and_two_shells_are_enough() {
        let none = one_sum(2.5, 0, 0);
        let one = one_sum(2.5, 1, 0);
        let two = one_sum(2.5, 2, 0);
        let three = one_sum(2.5, 3, 0);
        let first = (one - none) / fabs(none);
        let second = (two - one) / fabs(none);
        let third = (three - two) / fabs(none);
        assert!(
            first > 0.1,
            "the first shell adds {first:.3e}: there is no series to converge"
        );
        assert!(
            fabs(second) < 1e-2 && fabs(third) < 1e-2,
            "the increments run {first:.3e}, {second:.3e}, {third:.3e}"
        );
        // Each increment is at least a hundred times the next: convergence, not a plateau that happens to be small.
        assert!(
            fabs(second / first) < 1e-2 && fabs(third / second) < 1e-2,
            "the ratios run {:.3e} and {:.3e}",
            fabs(second / first),
            fabs(third / second)
        );
    }

    /// **Bounding the two sums separately is the same object, and it reproduces §B3.33's number.** `offsets = (1, 1)`
    /// is what every earlier gate computed with one bound, and here it moves the term by **1.70** of itself — the
    /// figure §B3.33 reported as `1.7`. A separate-bound path that did not reduce to the joint one would be a second
    /// implementation, and this is the gate that says it is not.
    #[test]
    fn the_separate_bounds_reduce_to_the_joint_one() {
        let none = one_sum(2.5, 0, 0);
        let joint = (one_sum(2.5, 1, 1) - none) / fabs(none);
        assert!(
            joint > 1.5 && joint < 1.9,
            "the joint one-shell correction is {joint:.3e}, against §B3.33's 1.70"
        );
    }
    /// The B3.39 gate's inputs with each internal sum bounded separately — the entry point §B3.40 made affordable.
    fn split_assembly(offsets_a: i32, offsets_d: i32, pair_sum: bool) -> f64 {
        let split = split_of(1.0, 1, 8);
        let (basis, density) = one_term_assembly();
        let mesh = MonkhorstPack::new(2, 2.5).expect("a mesh");
        let each = exact_exchange_split(
            &basis, &density, mesh, 0, 2.5, split, offsets_a, offsets_d, pair_sum,
        )
        .expect("the assembly");
        each.regular[0][0].0
    }

    /// **The assembly's cell correction is a two-sum sector, and one shell of each sum is converged.** §B3.39 reported
    /// the exchange element moving by 5.5e−2 when the cells came in, measured with a single bound — and could not say
    /// whether that bracket was truncation. Bounding the sums separately answers both questions at once. Bounding
    /// **one** of them two shells deep (`(2, 0)` and `(0, 2)`, which agree by the transpose symmetry) moves the
    /// element off its home-cell value by **1.2e−4** — nothing. So the correction is not a sum of two one-sided
    /// corrections but a genuine two-cell sector: it needs a shift in *each* pair at once. And bounding both to two
    /// shells moves the element by **1.8e−4** from the one-shell value, so §B3.39's brackets were converged to two
    /// parts in ten thousand: the number that rung published is the number.
    #[test]
    fn the_assembly_correction_is_a_two_sum_sector_and_is_converged() {
        let none = split_assembly(0, 0, true);
        let first = split_assembly(1, 1, true);
        let second = split_assembly(2, 2, true);
        let one_side_a = split_assembly(2, 0, true);
        let one_side_d = split_assembly(0, 2, true);
        // Two shells of one sum and none of the other is the home cell's answer: the sector needs both.
        assert!(
            fabs(one_side_a - none) / fabs(none) < 1e-3
                && fabs(one_side_d - none) / fabs(none) < 1e-3,
            "one sum alone moves the element by {:.3e} and {:.3e}",
            fabs(one_side_a - none) / fabs(none),
            fabs(one_side_d - none) / fabs(none)
        );
        // Together they move it by five per cent -- the sector is real and it is where the correction lives.
        let sector = fabs(first - none) / fabs(none);
        assert!(
            sector > 4e-2 && sector < 7e-2,
            "both sums move the element by {sector:.3e}, not §B3.39's five per cent"
        );
        // And the next shell of each changes almost nothing: the published bracket was converged.
        let drift = fabs(second - first) / fabs(first);
        assert!(
            drift < 1e-3,
            "a second shell moves the element by {drift:.3e}: §B3.39's bracket was not converged"
        );
    }

    /// **The same statement for the difference convention**, which is the one the home-cell loop has always used.
    /// Its element is three times larger than the pair sum's — `−3.59e−1` against `−2.21e−1` — but the structure is
    /// identical: the one-sided bounds do nothing, the two-cell sector carries the correction, and a second shell of
    /// each moves the result by two parts in ten thousand. A convergence that held for one convention and not the other
    /// would have made §B3.39's convention gap a truncation artefact, and this is the gate that rules that out.
    #[test]
    fn the_difference_convention_converges_the_same_way() {
        let none = split_assembly(0, 0, false);
        let first = split_assembly(1, 1, false);
        let second = split_assembly(2, 2, false);
        let one_side = split_assembly(2, 0, false);
        assert!(
            fabs(one_side - none) / fabs(none) < 1e-3,
            "one sum alone moves the difference element by {:.3e}",
            fabs(one_side - none) / fabs(none)
        );
        let drift = fabs(second - first) / fabs(first);
        assert!(
            drift < 1e-3,
            "a second shell of each sum moves the difference element by {drift:.3e}"
        );
    }
}
