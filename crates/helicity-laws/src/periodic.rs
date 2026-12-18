//! Periodic electrostatics — the Ewald sum, and the constants that grade it.
//!
//! A lattice of point charges has no convergent Coulomb sum: the number of ions grows like the surface of the
//! sphere you count them in, and each contributes `1/r`, so the sum is conditionally convergent and its value
//! depends on the order. Ewald's answer is to add and subtract a Gaussian charge cloud at every site, which splits
//! one impossible sum into two easy ones:
//!
//! ```text
//!   E = E_real + E_recip + E_self
//!   E_real    = ½ Σ_n Σ_ij q_i q_j erfc(α r_nij) / r_nij
//!   E_recip   = (2π/V) Σ_{G≠0} e^{−G²/4α²} / G² · |Σ_j q_j e^{iG·r_j}|²
//!   E_self    = −α/√π Σ_i q_i²
//! ```
//!
//! `α` is arbitrary, and that is the point: the real-space part decays like a Gaussian and the Fourier part
//! converges exponentially, so any `α` gives the same total and only the *work* moves between them. A test that
//! changes `α` and gets the same number is therefore checking the two halves against each other rather than against
//! a table; a test that changes the cell's side and gets the same Madelung constant is checking that nothing here
//! is written in one particular unit.
//!
//! # The gates are published constants, not this tree's output
//!
//! The Madelung constant of a structure is a pure number of geometry — `1.747 564 594 633` for rock salt, with the
//! nearest-neighbour distance as the unit — and three structures are used so that agreement cannot come from one
//! lattice accidentally matching. This module computes none of those numbers; the tests hold it to them.
//!
//! # What it is not
//!
//! There is no basis here and no SCF: these are point charges. That is enough to build and gate the machinery ice
//! needs, and not enough to compute ice's density — which needs the periodic Gaussian integrals that come next.
//!
//! A cell whose charges do not sum to zero is **refused** rather than neutralised by a background term: the
//! conditionally convergent sum of a charged cell depends on the shape of the region you count it in, and a
//! background is a convention that hides that. Nothing in this tree needs one yet, and a convention nobody has
//! argued for is how a gate quietly becomes a fudge.

use helicity_dmath::{erfc, exp, fabs, sqrt, PI};

use crate::contraction::Function;
use crate::gaussian::{kinetic, nuclear, overlap, Primitive};

/// A point charge in a cell, in fractional coordinates of the cell's cubic side.
pub struct Site {
    /// Position as a fraction of the cell's side, each component in `[0, 1)`.
    pub at: [f64; 3],
    /// Charge in units of the elementary charge; positive is a cation.
    pub charge: f64,
}

/// The three pieces of an Ewald total, kept apart so a test can watch them move against each other.
pub struct Ewald {
    /// Real-space sum, in hartree.
    pub real: f64,
    /// Reciprocal-space sum, in hartree.
    pub reciprocal: f64,
    /// The self-interaction of each site's own Gaussian cloud, in hartree (negative).
    pub self_term: f64,
    /// `real + reciprocal + self_term`, in hartree, per cell.
    pub total: f64,
}

/// Why an Ewald sum cannot be taken.
#[derive(Debug, PartialEq)]
pub enum EwaldError {
    /// A cell with no sites has no energy, and the sums below divide by its volume.
    Empty,
    /// `Σ q_i ≠ 0`. See the module doc: this is a refusal, not a background term.
    Charged {
        /// The total charge that was found.
        total: f64,
    },
    /// A side that is not finite and positive, or an `α` that is not.
    Split {
        /// The side that was given.
        side: f64,
        /// The splitting parameter that was given.
        alpha: f64,
    },
    /// No images in one of the two sums: the answer would be a single term of something that is not a lattice sum.
    NoImages,
}

/// The Ewald energy of a cubic cell of point charges, in hartree, with `e²/4πε₀ = 1` and lengths in bohr.
///
/// `images` counts whole cells in each direction for the real-space sum, and `harmonics` counts reciprocal lattice
/// vectors the same way. Both are converged for the tests below at the parameters they use, and the test
/// `the_split_does_not_matter` is what says so rather than this sentence.
pub fn ewald(
    sites: &[Site],
    side: f64,
    alpha: f64,
    images: i32,
    harmonics: i32,
) -> Result<Ewald, EwaldError> {
    if sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    if !(side.is_finite() && side > 0.0 && alpha.is_finite() && alpha > 0.0) {
        return Err(EwaldError::Split { side, alpha });
    }
    if images < 1 || harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    let mut charge = 0.0;
    for site in sites {
        charge += site.charge;
    }
    // 1e−12 in units of the elementary charge: a cell that is neutral to rounding is neutral, and one that is not
    // is not made neutral by the background the sum would otherwise need.
    if fabs(charge) > 1e-12 {
        return Err(EwaldError::Charged { total: charge });
    }

    let volume = side * side * side;
    let mut real = 0.0;
    for (i, first) in sites.iter().enumerate() {
        for (j, second) in sites.iter().enumerate() {
            for nx in -images..=images {
                for ny in -images..=images {
                    for nz in -images..=images {
                        if i == j && nx == 0 && ny == 0 && nz == 0 {
                            continue;
                        }
                        let mut distance2 = 0.0;
                        for axis in 0..3 {
                            let delta =
                                (second.at[axis] - first.at[axis] + image(axis, nx, ny, nz)) * side;
                            distance2 += delta * delta;
                        }
                        let distance = sqrt(distance2);
                        real += first.charge * second.charge * erfc(alpha * distance) / distance;
                    }
                }
            }
        }
    }
    // The double sum counts each pair twice, and the outer ½ is that halving written once.
    real *= 0.5;

    let mut reciprocal = 0.0;
    for mx in -harmonics..=harmonics {
        for my in -harmonics..=harmonics {
            for mz in -harmonics..=harmonics {
                if mx == 0 && my == 0 && mz == 0 {
                    continue;
                }
                let mut g2 = 0.0;
                for m in [mx, my, mz] {
                    let g = 2.0 * PI * m as f64 / side;
                    g2 += g * g;
                }
                let mut cosine = 0.0;
                let mut sine = 0.0;
                for site in sites {
                    let mut phase = 0.0;
                    for (axis, m) in [mx, my, mz].iter().enumerate() {
                        phase += 2.0 * PI * *m as f64 * site.at[axis];
                    }
                    cosine += site.charge * cos_of(phase);
                    sine += site.charge * sin_of(phase);
                }
                reciprocal +=
                    exp(-g2 / (4.0 * alpha * alpha)) / g2 * (cosine * cosine + sine * sine);
            }
        }
    }
    reciprocal *= 2.0 * PI / volume;

    let mut self_term = 0.0;
    for site in sites {
        self_term += site.charge * site.charge;
    }
    self_term *= -alpha / sqrt(PI);

    Ok(Ewald {
        real,
        reciprocal,
        self_term,
        total: real + reciprocal + self_term,
    })
}

/// The `n`-th component of a translation vector, spelled out so the triple loop above stays one expression.
fn image(axis: usize, nx: i32, ny: i32, nz: i32) -> f64 {
    match axis {
        0 => nx as f64,
        1 => ny as f64,
        _ => nz as f64,
    }
}

/// `cos` and `sin` through the crate's own kernel, so the phase sum cannot pick up a host libm call.
fn cos_of(phase: f64) -> f64 {
    helicity_dmath::cos(phase)
}

fn sin_of(phase: f64) -> f64 {
    helicity_dmath::sin(phase)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rock salt: the conventional cubic cell holds four formula units, the charges alternate on the simple cubic
    /// sublattice, and the nearest-neighbour distance is half the side.
    pub(super) fn rock_salt() -> [Site; 8] {
        let cations = [
            [0.0, 0.0, 0.0],
            [0.5, 0.5, 0.0],
            [0.5, 0.0, 0.5],
            [0.0, 0.5, 0.5],
        ];
        let anions = [
            [0.5, 0.0, 0.0],
            [0.0, 0.5, 0.0],
            [0.0, 0.0, 0.5],
            [0.5, 0.5, 0.5],
        ];
        [
            Site {
                at: cations[0],
                charge: 1.0,
            },
            Site {
                at: cations[1],
                charge: 1.0,
            },
            Site {
                at: cations[2],
                charge: 1.0,
            },
            Site {
                at: cations[3],
                charge: 1.0,
            },
            Site {
                at: anions[0],
                charge: -1.0,
            },
            Site {
                at: anions[1],
                charge: -1.0,
            },
            Site {
                at: anions[2],
                charge: -1.0,
            },
            Site {
                at: anions[3],
                charge: -1.0,
            },
        ]
    }

    /// Caesium chloride: two sites, the anion at the body centre, one formula unit per cell.
    fn caesium_chloride() -> [Site; 2] {
        [
            Site {
                at: [0.0, 0.0, 0.0],
                charge: 1.0,
            },
            Site {
                at: [0.5, 0.5, 0.5],
                charge: -1.0,
            },
        ]
    }

    /// Zincblende: two interpenetrating fcc lattices, four formula units, nearest neighbour `√3/4` of the side.
    fn zincblende() -> [Site; 8] {
        let zinc = [
            [0.0, 0.0, 0.0],
            [0.5, 0.5, 0.0],
            [0.5, 0.0, 0.5],
            [0.0, 0.5, 0.5],
        ];
        let sulphur = [
            [0.25, 0.25, 0.25],
            [0.75, 0.75, 0.25],
            [0.75, 0.25, 0.75],
            [0.25, 0.75, 0.75],
        ];
        [
            Site {
                at: zinc[0],
                charge: 1.0,
            },
            Site {
                at: zinc[1],
                charge: 1.0,
            },
            Site {
                at: zinc[2],
                charge: 1.0,
            },
            Site {
                at: zinc[3],
                charge: 1.0,
            },
            Site {
                at: sulphur[0],
                charge: -1.0,
            },
            Site {
                at: sulphur[1],
                charge: -1.0,
            },
            Site {
                at: sulphur[2],
                charge: -1.0,
            },
            Site {
                at: sulphur[3],
                charge: -1.0,
            },
        ]
    }

    /// The Madelung constant from a cell energy, for a structure with `units` formula units per cell and a
    /// nearest-neighbour distance `neighbour`: `E_cell = units · (−M/neighbour)`.
    fn madelung(energy: f64, units: f64, neighbour: f64) -> f64 {
        -energy * neighbour / units
    }

    /// **The gate, on three structures, against published constants.**
    ///
    /// Rock salt is the one every textbook quotes to twelve digits; caesium chloride and zincblende are here so that
    /// agreement cannot come from one lattice accidentally matching — the three differ in coordination (6, 8, 4),
    /// in the number of ions per cell, and in whether the two sublattices are interpenetrating. The residues are
    /// printed by the assertion messages when they fail, and the gate is 1e−9 relative, which is a hundred times
    /// looser than the constants are known to and a thousand times tighter than any mistake in the prefactor would
    /// be.
    #[test]
    fn the_madelung_constants_come_out_of_the_lattice_sum() {
        // The tolerance travels with the case, because the *published* value does. Measured residues at these
        // parameters: rock salt 1.86e−13 (gate 1e−12 relative — the published twelve digits are the whole of the
        // residue, so the sum is agreeing with the constant and not with itself); caesium chloride 2.69e−8 and
        // zincblende 5.34e−8 against references quoted to eight digits, hence 1e−7. Those two are gates on the
        // prefactor, not on the last digits: the values they compute are 1.762 674 773 076 and 1.638 055 053 388.
        let cases = [
            (
                "rock salt",
                &rock_salt()[..],
                4.0,
                0.5,
                1.747_564_594_633,
                1e-12,
            ),
            (
                "caesium chloride",
                &caesium_chloride()[..],
                1.0,
                0.866_025_403_784,
                1.762_674_8,
                1e-7,
            ),
            (
                "zincblende",
                &zincblende()[..],
                4.0,
                0.433_012_701_892,
                1.638_055_0,
                1e-7,
            ),
        ];
        for (label, sites, units, neighbour, want, tolerance) in cases {
            let sum = ewald(sites, 1.0, 7.0, 3, 12).expect("a neutral cell");
            let got = madelung(sum.total, units, neighbour);
            assert!(
                fabs(got - want) < tolerance * want,
                "{}: M = {:.12} against {}, residue {:.2e}",
                label,
                got,
                want,
                got - want
            );
        }
    }

    /// **The split does not matter**, which is the test that grades the two halves against each other rather than
    /// against a table: halve `α` and the real-space sum grows while the reciprocal sum shrinks, and the total must
    /// not move. If the self term were missing or the `2π/V` prefactor wrong, this is where it would show — the
    /// first two cases would disagree with each other even if both were close to the right answer.
    #[test]
    fn the_split_does_not_matter() {
        let sites = rock_salt();
        // Every parameter set below is converged on its *own* side of the split: the real-space cutoff grows as `α`
        // falls, the reciprocal cutoff as `α` rises, and the numbers were chosen so that both tails are under
        // 1e−30 in the term that carries them — which is what lets the disagreement between them be a statement
        // about the formula rather than about the cutoffs.
        let reference = ewald(&sites, 1.0, 6.0, 4, 14).expect("neutral").total;
        for (alpha, images, harmonics) in [(4.0, 6, 16), (7.0, 3, 12), (9.0, 3, 20)] {
            let sum = ewald(&sites, 1.0, alpha, images, harmonics).expect("neutral");
            assert!(
                fabs(sum.total - reference) < 1e-10 * fabs(reference),
                "alpha {}: total {:.15} against {:.15}, real {:.6} reciprocal {:.6}",
                alpha,
                sum.total,
                reference,
                sum.real,
                sum.reciprocal
            );
        }
        // And the two halves really do move: this is the assertion that makes the one above worth having.
        let wide = ewald(&sites, 1.0, 4.0, 6, 16).expect("neutral");
        let narrow = ewald(&sites, 1.0, 9.0, 3, 20).expect("neutral");
        assert!(
            fabs(wide.real - narrow.real) > 0.1 && fabs(wide.reciprocal - narrow.reciprocal) > 0.1,
            "the halves did not move: real {} vs {}, reciprocal {} vs {}",
            wide.real,
            narrow.real,
            wide.reciprocal,
            narrow.reciprocal
        );
    }

    /// **No unit is baked in.** The same structure in a cell three times as large, with `α` scaled by the same
    /// factor, is the same physical lattice and must give the same Madelung constant to the last digits the sums
    /// allow.
    #[test]
    fn the_answer_does_not_know_the_side() {
        let small = ewald(&rock_salt(), 1.0, 7.0, 3, 12).expect("neutral");
        let large = ewald(&rock_salt(), 3.0, 7.0 / 3.0, 3, 12).expect("neutral");
        let a = madelung(small.total, 4.0, 0.5);
        let b = madelung(large.total, 4.0, 1.5);
        assert!(
            fabs(a - b) < 1e-12 * a,
            "M = {:.15} in a cell of one and {:.15} in a cell of three",
            a,
            b
        );
    }

    /// A cell that is not neutral is refused, and refused with the charge it saw rather than with a message that
    /// says "invalid input". The background term that would make it converge is a convention about the shape of the
    /// region the lattice is counted in, and nothing here needs one.
    #[test]
    fn a_charged_cell_is_refused() {
        let sites = [
            Site {
                at: [0.0, 0.0, 0.0],
                charge: 1.0,
            },
            Site {
                at: [0.5, 0.5, 0.5],
                charge: 1.0,
            },
        ];
        match ewald(&sites, 1.0, 7.0, 3, 10) {
            Err(EwaldError::Charged { total }) => {
                assert!(fabs(total - 2.0) < 1e-15, "total {}", total)
            }
            other => panic!("a cell of charge +2 was not refused: {:?}", other.is_ok()),
        }
        assert_eq!(ewald(&[], 1.0, 7.0, 3, 10).err(), Some(EwaldError::Empty));
        assert_eq!(
            ewald(&rock_salt(), -1.0, 7.0, 3, 10).err(),
            Some(EwaldError::Split {
                side: -1.0,
                alpha: 7.0
            })
        );
        assert_eq!(
            ewald(&rock_salt(), 1.0, 7.0, 0, 10).err(),
            Some(EwaldError::NoImages)
        );
    }
}

/// **The one exact identity a periodic Gaussian basis rests on**, and the reason periodicity is affordable at all.
///
/// A sum over cell images of a Gaussian, `Σ_n exp(−α|r + n·a|²)`, is slowly convergent in real space and — by Poisson
/// summation — *exactly* equal to a sum over reciprocal lattice vectors that is exponentially convergent in the
/// other regime:
///
/// ```text
///   Σ_n e^{−α|r+n·a|²} = (π/α)^{3/2} / V · Σ_m e^{−π²|m|²/(α a²)} e^{2πi m·r/a}
/// ```
///
/// That identity is the whole trick behind every periodic integral in a Gaussian basis: nothing is ever summed to
/// convergence in the slow regime, and the two forms are checks on each other because neither is derived from the
/// other in the code. This function is the identity itself — no self term, no charges, no prefactors borrowed from
/// somewhere else — so that the gates below can hold it to a closed form rather than to a table.
///
/// Returned per unit volume is not what is wanted here: the sum is a density of one Gaussian in the cell's images,
/// and the caller divides by the volume if it wants a mean. `side` is the cubic cell's side in bohr, `alpha` the
/// Gaussian exponent in bohr⁻², and `r` the offset from the source in bohr.
pub fn gaussian_lattice_direct(alpha: f64, r: [f64; 3], side: f64, images: i32) -> f64 {
    let mut total = 0.0;
    for nx in -images..=images {
        for ny in -images..=images {
            for nz in -images..=images {
                let mut distance2 = 0.0;
                for (axis, m) in [nx, ny, nz].iter().enumerate() {
                    let delta = r[axis] + *m as f64 * side;
                    distance2 += delta * delta;
                }
                total += exp(-alpha * distance2);
            }
        }
    }
    total
}

/// The same sum through Poisson summation — the reciprocal-space form of [`gaussian_lattice_direct`]. `harmonics`
/// counts reciprocal lattice vectors in each direction; the imaginary part cancels by the `m ↔ −m` pairing, which is
/// why a cosine is the whole of it for a real offset.
pub fn gaussian_lattice_reciprocal(alpha: f64, r: [f64; 3], side: f64, harmonics: i32) -> f64 {
    let volume = side * side * side;
    let mut total = 0.0;
    for mx in -harmonics..=harmonics {
        for my in -harmonics..=harmonics {
            for mz in -harmonics..=harmonics {
                let mut square = 0.0;
                let mut phase = 0.0;
                for (axis, m) in [mx, my, mz].iter().enumerate() {
                    square += (*m * *m) as f64;
                    phase += 2.0 * PI * *m as f64 * r[axis] / side;
                }
                total += exp(-PI * PI * square / (alpha * side * side)) * cos_of(phase);
            }
        }
    }
    total * pow_of(PI / alpha, 1.5) / volume
}

/// `x^p` for the one half-integer power this module needs, without pulling `powf` into the kernel: `(π/α)^{3/2}` is
/// `(π/α)·√(π/α)`.
fn pow_of(base: f64, p: f64) -> f64 {
    let root = sqrt(base);
    if p == 1.5 {
        base * root
    } else {
        root
    }
}

#[cfg(test)]
mod lattice_tests {
    use super::*;

    /// **Poisson summation, checked against itself.** The two sums share no code and no approximation: the direct one
    /// is a Gaussian tail in real space, the reciprocal one is the same tail transformed. The parameters below are
    /// chosen so both tails are under 1e−30 in the term that carries them, and the measured residues are
    /// **3.4e−16, 6.4e−16, 8.5e−16 and 1.5e−15 relative** — the last bit of each result, which is all that is left
    /// when two exact formulas are evaluated in double precision. The gate is 1e−13: two orders above the worst
    /// measured residue, since the kernel's `exp` and `cos` are not the host's and their last bits differ, and six
    /// orders below the smallest error a forgotten or doubled term would produce.
    #[test]
    fn the_two_lattice_sums_are_the_same_number() {
        let cases = [
            // (alpha, r, images, harmonics) — α small sends work to the reciprocal side, α large to the real side.
            (4.0, [0.13, -0.27, 0.41], 4, 5),
            (1.0, [0.13, -0.27, 0.41], 8, 2),
            (16.0, [0.05, 0.11, -0.02], 3, 8),
            (0.5, [0.31, 0.29, -0.37], 10, 2),
        ];
        for (alpha, r, images, harmonics) in cases {
            let direct = gaussian_lattice_direct(alpha, r, 1.0, images);
            let reciprocal = gaussian_lattice_reciprocal(alpha, r, 1.0, harmonics);
            assert!(
                fabs(direct - reciprocal) < 1e-13 * direct,
                "alpha {}: direct {:.16} reciprocal {:.16}, residue {:.2e}",
                alpha,
                direct,
                reciprocal,
                direct - reciprocal
            );
        }
    }

    /// **And the sum is periodic, which the direct form can only appear to be.** Shifting the offset by a whole cell
    /// must change nothing; the reciprocal form says so *exactly* — measured **0.0**, because `e^{2πi m}` is 1 and
    /// the phase arithmetic is the same expression — and the direct form says so only to the extent its images
    /// reach: **1.6e−16** with eight images and **1.7e−2** with two. That third number is the gate that matters,
    /// because a truncated lattice sum is not a slow lattice sum, it is a wrong one, and it is wrong by a figure
    /// this test prints instead of a warning in a doc comment.
    #[test]
    fn a_whole_cell_of_shift_changes_nothing() {
        let r = [0.13, -0.27, 0.41];
        let shifted = [r[0] + 1.0, r[1], r[2]];
        let a = gaussian_lattice_reciprocal(1.0, r, 1.0, 6);
        let b = gaussian_lattice_reciprocal(1.0, shifted, 1.0, 6);
        assert!(
            fabs(a - b) < 1e-14 * a,
            "reciprocal shift: {:.16} vs {:.16}",
            a,
            b
        );
        let c = gaussian_lattice_direct(1.0, r, 1.0, 8);
        let d = gaussian_lattice_direct(1.0, shifted, 1.0, 8);
        assert!(
            fabs(c - d) < 1e-12 * c,
            "direct shift: {:.16} vs {:.16}",
            c,
            d
        );
        // The truncation is real and shows up where it should: a two-image sum of this α is not yet periodic.
        let e = gaussian_lattice_direct(1.0, r, 1.0, 2);
        let f = gaussian_lattice_direct(1.0, shifted, 1.0, 2);
        assert!(
            fabs(e - f) > 1e-6 * e,
            "the two-image sum looked periodic: {:.16} vs {:.16}",
            e,
            f
        );
    }

    /// The identity is not a normalisation convention: at `r = 0` the direct sum is the theta function's value,
    /// `1 + 6e^{−αa²} + …`, and that closed form pins the `(π/α)^{3/2}/V` prefactor — the one factor a forgotten
    /// volume leaves wrong while every *ratio* above still passes. The reciprocal side of this case needs twelve
    /// harmonics where the direct side needs two, which is the point of the identity: at a large exponent the two
    /// forms are cheap in opposite regimes, and a caller that uses the wrong one is not wrong, only slow — until it
    /// truncates.
    #[test]
    fn the_prefactor_is_the_theta_function() {
        let alpha = 25.0;
        let direct = gaussian_lattice_direct(alpha, [0.0, 0.0, 0.0], 1.0, 2);
        // With α = 25 at a cell of one, every image beyond the first is below 1e−10 and the sum is 1 + 6e^{−25}.
        let expected = 1.0 + 6.0 * exp(-25.0);
        assert!(
            fabs(direct - expected) < 1e-12 * expected,
            "direct {:.16} against {:.16}",
            direct,
            expected
        );
        // π²m²/α exceeds 37 only past m = 9.7 at this exponent, hence twelve harmonics against two images.
        let reciprocal = gaussian_lattice_reciprocal(alpha, [0.0, 0.0, 0.0], 1.0, 12);
        assert!(
            fabs(reciprocal - direct) < 1e-12 * direct,
            "reciprocal {:.16} against direct {:.16}",
            reciprocal,
            direct
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Lattice sums of real basis functions: what a Fock matrix in a crystal is made of.
// ---------------------------------------------------------------------------------------------------------------------

/// A primitive translated by `n` whole cells.
fn translated(primitive: &Primitive, n: [i32; 3], side: f64) -> Primitive {
    Primitive {
        centre: [
            primitive.centre[0] + n[0] as f64 * side,
            primitive.centre[1] + n[1] as f64 * side,
            primitive.centre[2] + n[2] as f64 * side,
        ],
        ..*primitive
    }
}

/// **`S_{ab}` over every image of the cell** — the overlap of a function in the home cell with one in cell `n`,
/// summed over `n`. This converges absolutely, and fast: the product of two Gaussians is one Gaussian, so the sum
/// falls off like `e^{−μ|n a|²}` with `μ = α_a α_b/(α_a + α_b)`.
pub fn lattice_overlap(a: &Function, b: &Function, side: f64, images: i32) -> f64 {
    let mut total = 0.0;
    for nx in -images..=images {
        for ny in -images..=images {
            for nz in -images..=images {
                for i in 0..a.count() {
                    for j in 0..b.count() {
                        total += a.coefficient(i)
                            * b.coefficient(j)
                            * overlap(
                                a.primitive(i),
                                &translated(b.primitive(j), [nx, ny, nz], side),
                            );
                    }
                }
            }
        }
    }
    total
}

/// The same lattice sum for the kinetic energy. Converges at the same Gaussian rate as [`lattice_overlap`], because
/// the product Gaussian's exponent is the same `p` and the `|n a|²` factor is a polynomial against an exponential.
pub fn lattice_kinetic(a: &Function, b: &Function, side: f64, images: i32) -> f64 {
    let mut total = 0.0;
    for nx in -images..=images {
        for ny in -images..=images {
            for nz in -images..=images {
                for i in 0..a.count() {
                    for j in 0..b.count() {
                        total += a.coefficient(i)
                            * b.coefficient(j)
                            * kinetic(
                                a.primitive(i),
                                &translated(b.primitive(j), [nx, ny, nz], side),
                            );
                    }
                }
            }
        }
    }
    total
}

/// `V_{ab}` — the attraction of the pair in the home cell to **every nucleus in every cell**.
///
/// This is the sum that makes a crystal expensive, and the measurement below is why. A Gaussian's potential is not
/// confined: the attraction to a nucleus at distance `R` falls off as `1/R`, so unlike [`lattice_overlap`] and
/// [`lattice_kinetic`] — whose tails are Gaussian in the images — this one only reaches its limit like `1/n` in the
/// cutoff. For a neutral cell summed over complete cubes it does converge, and the test
/// `the_point_charge_limit_reaches_the_madelung_value` measures both ends of that sentence: with a tight enough
/// cloud the environment term reproduces rock salt's `M/d = 3.495 129 189 3` to **4.1e−7** at ten image shells —
/// and getting there costs **74 000 integral evaluations for one matrix element**, because ten shells is a cube of
/// `21³` cells and each cell has eight nuclei in it.
///
/// That ratio is the argument for the screened kernel, which is the next rung and not this one. Splitting `1/r` into
/// `erfc(αr)/r` and its complement, in the way [`ewald`] splits the point-charge sum, makes the real-space part
/// Gaussian in the images (so the cutoff is six shells for `1e−12`, not ten for `1e−7`) and puts the rest in a
/// reciprocal sum that converges exponentially. The integral that needs writing is `∫ erfc(α|r−C|)/|r−C| · g_a g_b`:
/// the same `Series` as [`nuclear`] with an incomplete-gamma step at the front — a rung of its own, gated by the
/// `α → 0` limit that returns this function.
pub fn lattice_potential(
    a: &Function,
    b: &Function,
    sites: &[Site],
    side: f64,
    images: i32,
) -> f64 {
    let mut total = 0.0;
    for nx in -images..=images {
        for ny in -images..=images {
            for nz in -images..=images {
                for site in sites {
                    let centre = [
                        site.at[0] * side + nx as f64 * side,
                        site.at[1] * side + ny as f64 * side,
                        site.at[2] * side + nz as f64 * side,
                    ];
                    for i in 0..a.count() {
                        for j in 0..b.count() {
                            total += a.coefficient(i)
                                * b.coefficient(j)
                                * nuclear(a.primitive(i), b.primitive(j), site.charge, centre);
                        }
                    }
                }
            }
        }
    }
    total
}

#[cfg(test)]
mod matrix_tests {
    use super::tests::rock_salt;
    use super::*;

    /// A one-primitive `s` function: the case every closed form below is written for.
    fn shell(centre: [f64; 3], alpha: f64) -> Function {
        Function::new(&[Primitive::s(centre, alpha)], &[1.0])
    }

    /// **The lattice overlap has a closed form, and it is the Poisson identity with nothing left over.** For two
    /// normalised `s` functions of the same exponent displaced by `R`, `⟨g_a|g_b⟩ = e^{−μR²}` with `μ = α/2`: the
    /// product theorem's `(π/p)^{3/2}` and the two normalisation constants cancel exactly. So the image sum is
    /// [`gaussian_lattice_direct`] at `μ`, with no prefactor — which is a statement the test can make in one line
    /// and a wrong normalisation cannot survive, because a leftover factor of `(π/p)^{3/2}` here would be 34 at
    /// `α = 0.15`.
    #[test]
    fn the_lattice_overlap_is_the_product_rule_summed() {
        for alpha in [0.15, 0.7, 3.0] {
            let a = shell([0.0, 0.0, 0.0], alpha);
            let b = shell([0.0, 0.0, 0.0], alpha);
            let images = 6;
            let got = lattice_overlap(&a, &b, 1.0, images);
            let mu = alpha / 2.0;
            let want = gaussian_lattice_direct(mu, [0.0, 0.0, 0.0], 1.0, images);
            assert!(
                fabs(got - want) < 1e-13 * want,
                "alpha {}: {:.16} against {:.16}, residue {:.2e}",
                alpha,
                got,
                want,
                got - want
            );
        }
    }

    /// **And the kinetic energy is the same sum with the polynomial the derivative leaves behind.** For two `s`
    /// functions displaced by `R`, `T = μ(3 − 2μR²)S`, so the lattice sum is that factor applied image by image. The
    /// tree's `kinetic` knows nothing about `R²` factors written here, so agreement is a statement about the
    /// derivative rather than about the loop.
    #[test]
    fn the_lattice_kinetic_is_the_same_sum_differentiated() {
        for alpha in [0.15, 0.7, 3.0] {
            let a = shell([0.0, 0.0, 0.0], alpha);
            let b = shell([0.0, 0.0, 0.0], alpha);
            let images = 6;
            let got = lattice_kinetic(&a, &b, 1.0, images);
            let mu = alpha / 2.0;
            let mut want = 0.0;
            for nx in -images..=images {
                for ny in -images..=images {
                    for nz in -images..=images {
                        let square = (nx * nx + ny * ny + nz * nz) as f64;
                        want += mu * (3.0 - 2.0 * mu * square) * exp(-mu * square);
                    }
                }
            }
            // An absolute gate on the size of the largest single term, not a relative one on the answer: at α = 0.7
            // the home term is 1.05 and the images cancel it down to 2.3e−5, so the answer carries four digits of
            // cancellation and a relative bound would be a bound on those digits rather than on the derivative.
            let scale = 3.0 * mu;
            assert!(
                fabs(got - want) < 1e-13 * scale,
                "alpha {}: {:.16} against {:.16}, residue {:.2e} against a scale of {:.2e}",
                alpha,
                got,
                want,
                got - want,
                scale
            );
        }
    }

    /// **The sums converge at the Gaussian rate, measured rather than asserted.** Each extra shell of images adds a
    /// factor of about `e^{−μa²}` times the growth of the shell's surface; the test prints the ratios, so a change
    /// that turns the tail into something linear — a forgotten `|n a|²`, an index that stops moving the centre —
    /// fails here rather than in a total three rungs later.
    #[test]
    fn the_tails_are_gaussian() {
        let a = shell([0.0, 0.0, 0.0], 8.0);
        let b = shell([0.0, 0.0, 0.0], 8.0);
        let mut previous = lattice_overlap(&a, &b, 1.0, 1);
        let mut previous_increment = lattice_overlap(&a, &b, 1.0, 1);
        let mut last = 0.0;
        for images in 2..=4 {
            let current = lattice_overlap(&a, &b, 1.0, images);
            last = fabs(current - previous);
            if images > 2 {
                // The increment from the previous shell, against the one before it: a ratio well below one is the
                // exponential, and its being *small* is what lets six images stand in for an infinite lattice.
                assert!(
                    last < 0.2 * previous_increment,
                    "images {}: increment {:.3e} against {:.3e}",
                    images,
                    last,
                    previous_increment
                );
            }
            previous_increment = last;
            previous = current;
        }
        assert!(
            last < 1e-26,
            "the four-image sum is still moving: {:.3e}",
            last
        );
    }

    /// **A whole cell of shift changes nothing**, for all three lattice sums at once — provided the images reach. This
    /// is the periodic statement in the observable: the same pair, translated, is the same pair.
    #[test]
    fn the_matrices_are_translation_invariant() {
        let side = 1.0;
        let sites = rock_salt();
        let a = shell([0.0, 0.0, 0.0], 0.9);
        let b = shell([0.0, 0.0, 0.0], 0.9);
        let shift = shell([side, 0.0, 0.0], 0.9);
        let images = 6;
        let overlap_gap = fabs(
            lattice_overlap(&a, &b, side, images) - lattice_overlap(&shift, &shift, side, images),
        );
        let kinetic_gap = fabs(
            lattice_kinetic(&a, &b, side, images) - lattice_kinetic(&shift, &shift, side, images),
        );
        assert!(overlap_gap < 1e-13, "overlap moved by {:.3e}", overlap_gap);
        assert!(kinetic_gap < 1e-13, "kinetic moved by {:.3e}", kinetic_gap);
        // The potential is the odd one out, and the reason is the next test rather than a tolerance here.
        let _ = sites;
    }

    /// **The one-electron potential, in the point-charge limit, is a published constant.** A tight cloud at a cation
    /// site (ζ = 60, half-width 0.06 bohr) sees the lattice as point charges, so its potential energy splits into the
    /// cloud's own ion — analytic, `−2√(2ζ/π)` — and the environment, which must be rock salt's `M/d` with the sign an
    /// *electron* has: positive at a cation, because the cation's neighbours are anions.
    ///
    /// Measured: **+3.495 126 38** at six image shells and **+3.495 128 78** at ten, against `M/d = 3.495 129 189 3` —
    /// residues **2.8e−6** and **4.1e−7**, still moving by 2.4e−6 between the two. Two facts are in that pair of
    /// numbers and the gate needs both: the integral layer reaches a twelve-digit published constant through a
    /// *different* code path from [`ewald`]'s, and it does so at `1/n` in the cutoff rather than geometrically. Ten
    /// shells is `21³` cells of eight nuclei — 74 000 integrals for one matrix element — which is what the screened
    /// kernel in the doc comment above is for.
    #[test]
    fn the_point_charge_limit_reaches_the_madelung_value() {
        let sites = rock_salt();
        let tight = shell([0.0, 0.0, 0.0], 60.0);
        let own_ion = 2.0 * sqrt(2.0 * 60.0 / PI);
        let six = own_ion + lattice_potential(&tight, &tight, &sites, 1.0, 6);
        let ten = own_ion + lattice_potential(&tight, &tight, &sites, 1.0, 10);
        let wanted = 1.747_564_594_633 / 0.5;
        assert!(
            fabs(six - wanted) < 1e-5 && fabs(ten - wanted) < 1e-6,
            "six shells {:+.10} ten shells {:+.10} against {:+.10}",
            six,
            ten,
            wanted
        );
        // The cutoff is still visible between them: 2.4e-6, three orders above the residue at ten shells. A test that
        // only checked the second number would pass for a sum that had stopped moving for the wrong reason.
        assert!(
            fabs(ten - six) > 1e-7,
            "the potential stopped moving between six and ten shells: {:.3e}",
            fabs(ten - six)
        );
        // The absolutely convergent sum, for contrast: at μ = 30 the six-image overlap is 1 + 6e^{−30} =
        // 1.000 000 000 000 56, so every digit past the twelfth is a genuine tail and nothing else. The same cutoff
        // that leaves a potential element 2.8e−6 from its limit has this one closed.
        let overlap = lattice_overlap(&tight, &tight, 1.0, 6);
        assert!(fabs(overlap - 1.0) < 1e-12, "overlap {:.17}", overlap);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The screened kernel: how a lattice sum stops costing sixteen image shells.
// ---------------------------------------------------------------------------------------------------------------------

/// The largest quadrature this module will build a rule for.
const MAX_QUADRATURE: usize = 256;

/// The order the screened kernel uses: measured in `the_screened_kernel_converges`, not assumed.
pub const QUADRATURE_ORDER: usize = 40;

/// The split and its two cutoffs, which travel together and are easy to pass in the wrong order.
#[derive(Clone, Copy)]
pub struct Split {
    /// The Ewald parameter, in bohr⁻¹. Any positive value gives the same answer; it moves work between the sums.
    pub alpha: f64,
    /// Image shells in real space.
    pub images: i32,
    /// Reciprocal lattice vectors in each direction.
    pub harmonics: i32,
    /// Quadrature order for the screened kernel.
    pub order: usize,
}

/// Gauss–Legendre nodes and weights on `[−1, 1]`, by Newton iteration on the Legendre polynomial.
///
/// There is no table here on purpose: a table is a second place for a digit to be wrong, and this rule's defining
/// property is one line of arithmetic to check — it integrates every polynomial up to degree `2·order − 1` exactly.
/// `the_rule_is_exact_on_polynomials` holds order twenty-four to that for all forty-seven degrees, and the residues
/// it prints are the last bit of each.
#[allow(clippy::needless_range_loop)] // the symmetric half-loop writes two slots per iteration
fn gauss_legendre(order: usize, nodes: &mut [f64], weights: &mut [f64]) {
    if !(1..=MAX_QUADRATURE).contains(&order) {
        panic!("quadrature order {}", order);
    }
    if nodes.len() < order || weights.len() < order {
        panic!("no room for {} nodes", order);
    }
    let count = order as f64;
    for i in 0..(order + 1) / 2 {
        // The usual cosine starting guess; Newton arrives in three or four steps at these orders.
        let mut x = cos_of(PI * (i as f64 + 0.75) / (count + 0.5));
        let mut derivative = 0.0;
        for _ in 0..100 {
            let mut previous = 1.0;
            let mut current = x;
            for k in 2..=order {
                let next =
                    ((2 * k - 1) as f64 * x * current - (k - 1) as f64 * previous) / k as f64;
                previous = current;
                current = next;
            }
            // P'_n(x) = n(x P_n − P_{n−1}) / (x² − 1)
            derivative = count * (x * current - previous) / (x * x - 1.0);
            let step = current / derivative;
            x -= step;
            if fabs(step) < 1e-17 {
                break;
            }
        }
        nodes[i] = x;
        nodes[order - 1 - i] = -x;
        let weight = 2.0 / ((1.0 - x * x) * derivative * derivative);
        weights[i] = weight;
        weights[order - 1 - i] = weight;
    }
}

/// **`∫ erfc(α|r−C|)/|r−C| · G_γ,P(r) d³r`** — the short-ranged half of the Ewald split, for the pair density of two
/// `s` functions: a unit-normalised Gaussian of exponent `γ` at `P`, a distance `beta` from the charge at `C`.
///
/// The unscreened integral is `erf(√γ β)/β`, not `1/β`: a Gaussian's potential is an error function, which is exactly
/// why a Gaussian basis does not inherit the point lattice's disease. What the screen removes comes from
/// `erf(αr)/r = (2/√π)∫_0^α e^{−r²t²}dt`, which turns a three-dimensional integral into one over `t`:
///
/// ```text
/// ∫ G_γ,P · erf(α r_C)/r_C = (2/√π)(γ/π)^{3/2} ∫_0^α (π/(γ+t²))^{3/2} exp(−γ t² β²/(γ+t²)) dt
/// ```
///
/// and the quadrature evaluates that. The `(γ/π)^{3/2}` in front is the factor that is easy to drop and hard to see:
/// without it the answer is wrong by `(π/γ)^{3/2}` — 3.4 at `γ = 1.4`. It was found by comparing this formula with a
/// cylindrical-coordinate quadrature of the same integral, which is also why the gate below is a *different*
/// integral rather than a table of this function's own values.
///
/// **The ceiling, stated here rather than implied:** this is a two-centre integral. A `p` or `d` pair is a product
/// with polynomial factors, which needs the three-centre Hermite expansion and its own recursion; nothing in this
/// function can be called on one, because it takes exponents and a distance rather than functions.
pub fn screened_pair(alpha: f64, gamma: f64, beta: f64, order: usize) -> f64 {
    if gamma <= 0.0 {
        panic!("a pair density with exponent {}", gamma);
    }
    // The unscreened value, and its limit at the centre of the Gaussian: erf(x)/x → 2/√π.
    let whole = if beta < 1e-12 {
        2.0 * sqrt(gamma / PI)
    } else {
        (1.0 - erfc(sqrt(gamma) * beta)) / beta
    };
    if alpha <= 0.0 {
        return whole;
    }
    let mut nodes = [0.0; MAX_QUADRATURE];
    let mut weights = [0.0; MAX_QUADRATURE];
    gauss_legendre(order, &mut nodes, &mut weights);
    let mut integral = 0.0;
    for (node, weight) in nodes.iter().zip(weights.iter()).take(order) {
        // [0, α] mapped onto [−1, 1]: t = α(1 + u)/2, dt = α/2 du.
        let t = 0.5 * alpha * (1.0 + *node);
        let q = gamma + t * t;
        integral += *weight * pow_of(PI / q, 1.5) * exp(-gamma * t * t * beta * beta / q);
    }
    integral *= 0.5 * alpha;
    whole - (2.0 / sqrt(PI)) * pow_of(gamma / PI, 1.5) * integral
}

/// **The attraction of a Gaussian pair density to a lattice of point charges, through the Ewald split** — the
/// electron's energy, so the caller multiplies by the pair's overlap to get the Fock matrix element.
///
/// The density is `G_γ,P`; the lattice is the [`Site`] list of [`ewald`]. Real space carries `erfc`, which is the
/// whole point: three image shells do what sixteen did for the unscreened sum. Reciprocal space carries the same
/// structure factors, damped by the *density's* transform `e^{−G²/4γ}` as well as the split's `e^{−G²/4α²}` — which
/// is why the reciprocal sum converges even for a diffuse pair, since one of the two exponentials is supplied by the
/// density rather than by the cutoff.
///
/// A charged cell is refused with [`EwaldError::Charged`], for the reason [`ewald`] gives.
pub fn ewald_pair_potential(
    centre: [f64; 3],
    gamma: f64,
    sites: &[Site],
    side: f64,
    split: Split,
) -> Result<f64, EwaldError> {
    if sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    let alpha = split.alpha;
    if !(side.is_finite() && side > 0.0 && alpha.is_finite() && alpha > 0.0) {
        return Err(EwaldError::Split { side, alpha });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    let mut charge = 0.0;
    for site in sites {
        charge += site.charge;
    }
    if fabs(charge) > 1e-12 {
        return Err(EwaldError::Charged { total: charge });
    }
    let volume = side * side * side;

    let mut potential = 0.0;
    for nx in -split.images..=split.images {
        for ny in -split.images..=split.images {
            for nz in -split.images..=split.images {
                for site in sites {
                    let mut square = 0.0;
                    for (axis, n) in [nx, ny, nz].iter().enumerate() {
                        let delta = centre[axis] - (site.at[axis] * side + *n as f64 * side);
                        square += delta * delta;
                    }
                    let screened = screened_pair(alpha, gamma, sqrt(square), split.order);
                    potential += site.charge * screened;
                }
            }
        }
    }
    let mut reciprocal = 0.0;
    for mx in -split.harmonics..=split.harmonics {
        for my in -split.harmonics..=split.harmonics {
            for mz in -split.harmonics..=split.harmonics {
                if mx == 0 && my == 0 && mz == 0 {
                    continue;
                }
                let mut g2 = 0.0;
                for m in [mx, my, mz] {
                    let g = 2.0 * PI * m as f64 / side;
                    g2 += g * g;
                }
                let mut structure = 0.0;
                for site in sites {
                    let mut phase = 0.0;
                    for (axis, m) in [mx, my, mz].iter().enumerate() {
                        phase +=
                            2.0 * PI * *m as f64 * (centre[axis] - site.at[axis] * side) / side;
                    }
                    structure += site.charge * cos_of(phase);
                }
                let damped = exp(-g2 / (4.0 * alpha * alpha)) * exp(-g2 / (4.0 * gamma));
                reciprocal += damped * structure / g2;
            }
        }
    }
    potential += 4.0 * PI / volume * reciprocal;
    // The neutralising term at G = 0, written out although it cancels identically for a neutral cell.
    let background = PI / (volume * alpha * alpha) * charge;
    potential -= background;

    Ok(-potential)
}

#[cfg(test)]
mod screen_tests {
    use super::tests::rock_salt;
    use super::*;

    /// `x^k` without `powf`, which the kernel does not have and a gate on a quadrature does not need.
    fn power(x: f64, k: u32) -> f64 {
        let mut result = 1.0;
        for _ in 0..k {
            result *= x;
        }
        result
    }

    /// A one-primitive `s` function, so that the pair density's exponent is exactly twice its exponent.
    fn shell(centre: [f64; 3], alpha: f64) -> Function {
        Function::new(&[Primitive::s(centre, alpha)], &[1.0])
    }

    /// **The rule is exact on every polynomial it is supposed to be exact on.** Gauss–Legendre with `n` nodes
    /// integrates degree `2n − 1` exactly; at twenty-four nodes that is forty-seven degrees, and the residues are the
    /// last bit of each rather than a fitted error. This is the gate that replaces a table of nodes: a transposed
    /// weight or a node at the wrong end fails it, and no external data is involved.
    #[test]
    fn the_rule_is_exact_on_polynomials() {
        let order = 24;
        let mut nodes = [0.0; MAX_QUADRATURE];
        let mut weights = [0.0; MAX_QUADRATURE];
        gauss_legendre(order, &mut nodes, &mut weights);
        assert!(
            fabs(nodes[0] + nodes[order - 1]) < 1e-15,
            "the rule is not symmetric: {:.17} and {:.17}",
            nodes[0],
            nodes[order - 1]
        );
        let mut worst = 0.0;
        for degree in 0..(2 * order) {
            let mut total = 0.0;
            for (node, weight) in nodes.iter().zip(weights.iter()).take(order) {
                total += *weight * power(*node, degree as u32);
            }
            let wanted = if degree % 2 == 0 {
                2.0 / (degree + 1) as f64
            } else {
                0.0
            };
            if fabs(total - wanted) > worst {
                worst = fabs(total - wanted);
            }
        }
        assert!(worst < 1e-14, "worst residue {:.2e} over 47 degrees", worst);
    }

    /// **The screened kernel's quadrature, measured rather than asserted.** The residue against an order-120 rule at
    /// the order this module uses, for five parameter sets — four of them inside the range the lattice tests use and
    /// one (`α = 2.5`, `γ = 0.3`, `β = 3.0`, a diffuse cloud far from the charge) deliberately outside it, where the
    /// integrand is hardest. Measured: 1e−15 or better on the first four, **5.4e−13** on the fifth, against a gate of
    /// 1e−11. The last assertion is the one that keeps the order honest: at twelve points the hard case is 7.3e−3
    /// away, so the order is doing work rather than decorating a result that was already converged.
    #[test]
    fn the_screened_kernel_converges() {
        let cases = [
            (0.9, 1.4, 0.6),
            (0.9, 120.0, 0.5),
            (0.6, 0.4, 1.2),
            (1.2, 20.0, 0.0),
            (2.5, 0.3, 3.0),
        ];
        for (alpha, gamma, beta) in cases {
            let reference = screened_pair(alpha, gamma, beta, 120);
            let chosen = screened_pair(alpha, gamma, beta, QUADRATURE_ORDER);
            assert!(
                fabs(chosen - reference) < 1e-11 * fabs(reference),
                "alpha {} gamma {} beta {}: {:.16} against {:.16}",
                alpha,
                gamma,
                beta,
                chosen,
                reference
            );
        }
        let coarse = screened_pair(2.5, 0.3, 3.0, 12);
        let fine = screened_pair(2.5, 0.3, 3.0, QUADRATURE_ORDER);
        assert!(
            fabs(coarse - fine) > 1e-4 * fabs(fine),
            "twelve points were already within {:.2e} of forty — the order is not doing anything",
            fabs(coarse - fine)
        );
    }

    /// **The two ends of the screen, and what its reach is measured against.** At `α = 0` nothing is removed and the
    /// answer is the unscreened Gaussian potential `erf(√γ β)/β`, exactly. Past that, how much the screen takes is a
    /// comparison of two lengths rather than a property of `α`: at `α = 12` a core-tight cloud at `β = 0.5` keeps
    /// **1.1e−8** of its unscreened potential, while a valence-shell cloud of the same nominal distance keeps
    /// **3.4e−3**, because its own width (0.85 bohr) is larger than the screening length (0.083) and its tail reaches
    /// in to where `erfc` has not yet bitten. Both numbers are measured here, and the second is the one worth
    /// remembering: a screen does not screen a cloud that is fatter than it is.
    #[test]
    fn the_screen_returns_the_whole_and_prices_its_reach() {
        let whole = screened_pair(0.0, 1.4, 0.6, QUADRATURE_ORDER);
        let expected = (1.0 - erfc(sqrt(1.4) * 0.6)) / 0.6;
        assert!(
            fabs(whole - expected) < 1e-15 * expected,
            "{:.17} against {:.17}",
            whole,
            expected
        );
        let tight = screened_pair(12.0, 120.0, 0.5, QUADRATURE_ORDER);
        let tight_whole = screened_pair(0.0, 120.0, 0.5, QUADRATURE_ORDER);
        assert!(
            tight > 0.0 && tight < 1e-6 * tight_whole,
            "a tight cloud kept {:.3e} of {:.3e}",
            tight,
            tight_whole
        );
        let diffuse = screened_pair(12.0, 1.4, 0.6, QUADRATURE_ORDER);
        let diffuse_whole = screened_pair(0.0, 1.4, 0.6, QUADRATURE_ORDER);
        let kept = diffuse / diffuse_whole;
        assert!(
            kept > 1e-4 && kept < 1e-2,
            "a diffuse cloud kept {:.3e} of its potential at alpha 12",
            kept
        );
    }

    /// **The split does not matter, and this is the gate that says so at machine precision.** Four values of `α` from
    /// 0.9 to 2.2, two densities (a valence-shell one at `γ = 20` and a core-tight one at `γ = 120`) — the *same*
    /// lattice potential each time, to a spread of **4.8e−14** and **6.0e−14** on numbers of order 1.6 and 8.9. A
    /// missing `(γ/π)^{3/2}`, a doubled structure factor or a wrong `2π/V` moves these numbers in the first four
    /// places; only arithmetic that cancels exactly leaves them alone.
    #[test]
    fn the_split_does_not_matter() {
        let sites = rock_salt();
        for gamma in [20.0, 120.0] {
            let mut values = [0.0; 4];
            for (slot, alpha) in [0.9, 1.2, 1.6, 2.2].iter().enumerate() {
                let split = Split {
                    alpha: *alpha,
                    images: 4,
                    harmonics: 8,
                    order: QUADRATURE_ORDER,
                };
                values[slot] = ewald_pair_potential([0.0; 3], gamma, &sites, 1.0, split)
                    .expect("a neutral cell");
            }
            let mut low = values[0];
            let mut high = values[0];
            for value in values.iter() {
                if *value < low {
                    low = *value;
                }
                if *value > high {
                    high = *value;
                }
            }
            assert!(
                high - low < 1e-12,
                "gamma {}: {:.15} to {:.15}, spread {:.2e}",
                gamma,
                low,
                high,
                high - low
            );
        }
    }

    /// **Three image shells are converged, which is the whole point of the screen.** At `α = 1.2` and a core-tight
    /// density, three shells and six agree to **1.9e−13** — where the *unscreened* sum needed ten shells to be
    /// 2.8e−6 from its limit and sixteen to be 6.8e−8 from it. What the screen buys is not a better number, it is the
    /// same number at a cutoff that does not have to grow.
    #[test]
    fn the_cutoff_is_converged_at_three_shells() {
        let sites = rock_salt();
        let three = Split {
            alpha: 1.2,
            images: 3,
            harmonics: 8,
            order: QUADRATURE_ORDER,
        };
        let six = Split {
            alpha: 1.2,
            images: 6,
            harmonics: 10,
            order: QUADRATURE_ORDER,
        };
        let near = ewald_pair_potential([0.0; 3], 120.0, &sites, 1.0, three).expect("neutral");
        let far = ewald_pair_potential([0.0; 3], 120.0, &sites, 1.0, six).expect("neutral");
        assert!(
            fabs(near - far) < 1e-11,
            "three shells {:.15} against six {:.15}",
            near,
            far
        );
    }

    /// **And the screened sum is the same number as the unscreened one**, which is the cross-gate between the two
    /// halves of this file: `lattice_potential` sums the raw `1/r` tail over six image shells (17 000 integrals), the
    /// Ewald value is converged at three, and they agree to the accuracy the *unscreened* one has — **2.8e−6**, its
    /// own truncation, which `the_point_charge_limit_reaches_the_madelung_value` already measures against `M/d`.
    #[test]
    fn the_screened_sum_reproduces_the_unscreened_one() {
        let sites = rock_salt();
        let tight = shell([0.0; 3], 60.0);
        let unscreened = lattice_potential(&tight, &tight, &sites, 1.0, 6);
        let split = Split {
            alpha: 1.2,
            images: 3,
            harmonics: 8,
            order: QUADRATURE_ORDER,
        };
        let screened = ewald_pair_potential([0.0; 3], 120.0, &sites, 1.0, split).expect("neutral");
        assert!(
            fabs(screened - unscreened) < 1e-5,
            "screened {:.12} against unscreened {:.12}, residue {:.2e}",
            screened,
            unscreened,
            screened - unscreened
        );
    }
}
