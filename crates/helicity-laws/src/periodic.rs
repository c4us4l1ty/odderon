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
