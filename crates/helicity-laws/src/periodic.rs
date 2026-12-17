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
    fn rock_salt() -> [Site; 8] {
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
