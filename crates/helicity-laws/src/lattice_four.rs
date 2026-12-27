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
//! `Σ_b e^{iK·b}(μ₀ν₀|λ_bσ_b)`: exactly B3.20's real half at transfer `K`. That identity is the first gate in `tests`,
//! and it is what fixes the interaction phase as the **sum** `K` rather than a difference — a sign this file does not
//! get to choose, because the comparison integral was gated before it existed.
//!
//! # What this is not
//!
//! The real-space half only, with an explicit `β` instead of an Ewald split: nothing here is `α`-free, and nothing here
//! is called by an assembly. It is the combinatorics — which cell carries which phase — measured against an integral
//! that is already gated, before a reciprocal half is written on top of it. The difference between this sum with the
//! internal offsets switched on and the home-cell sum is the quantity three rungs of ceilings have described in prose
//! and none has measured; the last gate in `tests` reports its size at the parameters it uses and asserts only that it
//! is not vacuous.
//!
//! # The object collapses onto B3.20, and that is the whole of it
//!
//! The interaction sum over `b` at fixed internal offsets is *exactly* [`crate::periodic::ewald_eri_at`]'s object:
//! `Σ_b e^{iK·b}(μ₀ν_a|λ_bσ_{b+d})` is `ewald_eri_at(μ, ν_a, λ, σ_d, lattice, split, K)`, whose second pair is
//! translated by `b` and which already carries its own Ewald split. So
//!
//! ```text
//! (μk₁νk₂|λk₃σk₄) = Σ_a Σ_d e^{−ik₂·a + ik₄·d} · ewald_eri_at(μ, ν_a, λ, σ_d, lattice, split, K)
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
//! The gates in `tests` therefore run at `order = 40`: every comparison is between two sums at the *same* order, so the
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
    ewald_eri_at, screened_eri, translated, EwaldError, HomeCellInteraction, HomeCellMatrix,
    Lattice, MonkhorstPack, Split,
};
use crate::rhf::MAX_FUNCTIONS;

/// The two internal sums at a fixed interaction vector `b`: `Σ_a Σ_d e^{−ik₂·a + ik₄·d}(μ₀ν_a|f|λ_bσ_{b+d})`, as the
/// real and imaginary parts of a complex number.
#[allow(clippy::too_many_arguments)] // four primitives and the sums' own parameters
fn internal(
    mu: &Primitive,
    nu: &Primitive,
    lambda: &Primitive,
    sigma: &Primitive,
    b: [i32; 3],
    lattice: &Lattice,
    beta: f64,
    offsets: i32,
    order: usize,
    k2: [f64; 3],
    k4: [f64; 3],
) -> (f64, f64) {
    let second = translated(lambda, b, lattice);
    let mut real = 0.0;
    let mut imaginary = 0.0;
    for ax in -offsets..=offsets {
        for ay in -offsets..=offsets {
            for az in -offsets..=offsets {
                let first = translated(nu, [ax, ay, az], lattice);
                for dx in -offsets..=offsets {
                    for dy in -offsets..=offsets {
                        for dz in -offsets..=offsets {
                            let third =
                                translated(sigma, [b[0] + dx, b[1] + dy, b[2] + dz], lattice);
                            let value = screened_eri(mu, &first, &second, &third, beta, order);
                            let ta = lattice.translation([ax, ay, az]);
                            let td = lattice.translation([dx, dy, dz]);
                            let phase = -(ta[0] * k2[0] + ta[1] * k2[1] + ta[2] * k2[2])
                                + (td[0] * k4[0] + td[1] * k4[1] + td[2] * k4[2]);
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
    lattice: &Lattice,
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
                let tb = lattice.translation([bx, by, bz]);
                let outside = tb[0] * total[0] + tb[1] * total[1] + tb[2] * total[2];
                let (real, imaginary) = internal(
                    mu,
                    nu,
                    lambda,
                    sigma,
                    [bx, by, bz],
                    lattice,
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
/// and each term is the same call. That is a gate in `tests`, and it is what makes this function a wrapper rather than
/// a second implementation.
#[allow(clippy::too_many_arguments)] // four shells, a side, a split, an offset bound and two wavevectors
pub fn lattice_four_shells(
    mu: &Function,
    nu: &Function,
    lambda: &Function,
    sigma: &Function,
    lattice: &Lattice,
    split: Split,
    offsets: i32,
    k2: [f64; 3],
    k4: [f64; 3],
    total: [f64; 3],
) -> Result<FourCentre, EwaldError> {
    lattice_four_shells_split(
        mu, nu, lambda, sigma, lattice, split, offsets, offsets, k2, k4, total,
    )
}

/// **The contracted object with the two internal sums bounded separately** — [`lattice_four_split`] under
/// [`lattice_four_shells`]'s loop. The reason it exists is the cost: `offsets_a` alone is `(2n+1)³` integrals per
/// interaction cell, so the convergence of one internal sum is a measurement a test can pay for, and this is the entry
/// point that lets it.
#[allow(clippy::too_many_arguments)] // four shells, lattice, split, two bounds and three wavevectors
pub fn lattice_four_shells_split(
    mu: &Function,
    nu: &Function,
    lambda: &Function,
    sigma: &Function,
    lattice: &Lattice,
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
                        lattice,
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
    lattice: &Lattice,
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
        mu, nu, lambda, sigma, lattice, split, offsets, source, source, total,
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

/// `Σ_a Σ_d e^{−ik₂·a + ik₄·d} · ewald_eri_at(μ, ν_a, λ, σ_d, lattice, split, K)` — **the exact four-index lattice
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
    lattice: &Lattice,
    split: Split,
    offsets: i32,
    pair_sum: bool,
) -> Result<HomeCellInteraction, EwaldError> {
    exact_exchange_split(
        basis,
        density,
        mesh,
        destination,
        lattice,
        split,
        offsets,
        offsets,
        pair_sum,
    )
}

/// **The same assembly with the two internal sums bounded separately** — [`exact_exchange`] above
/// [`lattice_four_shells_split`]. §B3.40 showed that one internal sum costs `(2n+1)³` integrals rather than `(2n+1)⁶`,
/// so a cell-converged assembly is reachable here for seconds: `offsets = (2, 0)` and `(0, 2)` bound `5³ = 125` cells
/// each where `(2, 2)` bounds `5⁶ = 15 625`. The brackets §B3.39 reported were measured at one shell;
/// this is the entry point that says what they become with a shell of each sum in.
#[allow(clippy::too_many_arguments)] // basis, density, mesh, point, lattice, split, two bounds, convention
pub fn exact_exchange_split(
    basis: &[Function],
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    lattice: &Lattice,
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
                            &basis[i], &basis[l], &basis[j], &basis[s], lattice, split, offsets_a,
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
    lattice: &Lattice,
    split: Split,
    offsets: i32,
    k2: [f64; 3],
    k4: [f64; 3],
    total: [f64; 3],
) -> Result<FourCentre, EwaldError> {
    lattice_four_split(
        mu, nu, lambda, sigma, lattice, split, offsets, offsets, k2, k4, total,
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
    lattice: &Lattice,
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
                let first = translated(nu, [ax, ay, az], lattice);
                for dx in -offsets_d..=offsets_d {
                    for dy in -offsets_d..=offsets_d {
                        for dz in -offsets_d..=offsets_d {
                            let second = translated(sigma, [dx, dy, dz], lattice);
                            let ta = lattice.translation([ax, ay, az]);
                            let td = lattice.translation([dx, dy, dz]);
                            let phase = -(ta[0] * k2[0] + ta[1] * k2[1] + ta[2] * k2[2])
                                + (td[0] * k4[0] + td[1] * k4[1] + td[2] * k4[2]);
                            let turn = (cos(phase), sin(phase));
                            let value =
                                ewald_eri_at(mu, &first, lambda, &second, lattice, split, total)?;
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
mod tests;
