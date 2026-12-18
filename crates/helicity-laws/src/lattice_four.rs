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

use crate::gaussian::Primitive;
use crate::periodic::screened_eri;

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

#[cfg(test)]
mod lattice_four_tests {
    use super::*;
    use crate::periodic::{ewald_eri_at, Split};
    use helicity_dmath::fabs;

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
}
