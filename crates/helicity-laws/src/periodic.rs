//! Periodic electrostatics — the Ewald sum, the `k = 0` lattice integrals, and the assembly that turns them into a Fock
//! matrix.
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
//! B3.14 opened with point charges and nothing else, and that core is still what the Madelung constants grade.
//! Everything above it — the lattice integrals, the `k = 0` Fock matrix, the solve, the Cartesian attraction, and the
//! integral at a wavevector ([`ewald_eri_at`], B3.20) — arrived one rung at a time, and each rung's ceiling is stated
//! where it is earned rather than here. What is absent from the file entirely is a `k` *mesh*: the SCF is still at one
//! point of the Brillouin zone, which is why the molecular limit is
//! not a gate (B3.17 measured the residue and its cause) and why a converged energy is a cell energy under a
//! background convention rather than a molecule's.
//!
//! A cell whose charges do not sum to zero is **refused** rather than neutralised by a background term: the
//! conditionally convergent sum of a charged cell depends on the shape of the region you count it in, and a
//! background is a convention that hides that. The one sum here where a `G = 0` term cannot be dodged is the periodic
//! two-electron integral, which has no charges in it to sum to zero: there the divergent part is removed by the
//! assembly's neutrality and what survives is a *limit* of the summand, not a choice — [`ewald_eri`] derives it, and
//! it is the same expression [`ewald_pair_potential`] already carries for a lattice of point charges. A gate quietly
//! becoming a fudge is still the thing to avoid, and B3.17 is that rule applied to all four `G = 0` terms at once: each
//! goes where it belongs, and their sum is reported as [`PeriodicFock::charge_term`] rather than folded into a total.

use helicity_dmath::{erfc, exp, fabs, ln, sqrt, PI};

use crate::contraction::Function;
use crate::gaussian::{eri, kinetic, nuclear, overlap, Primitive};
use crate::gaussian_rhf::{
    extrapolate, residual, stationarity, CONVERGED, DIIS_DEPTH, MIX, STATIONARY,
};
use crate::rhf::{
    fock, orthonormaliser, pair_index, solve_generalised, total, Eri, Matrix, MAX_FUNCTIONS, PAIRS,
};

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
    /// A basis larger than [`MAX_FUNCTIONS`]: a Fock matrix here is a fixed array, not a heap allocation.
    Basis {
        /// The number of shells that was asked for.
        shells: usize,
    },
    /// A closed-shell occupation that no density can hold: an odd electron count, or more orbitals than the basis
    /// has functions.
    Occupation {
        /// The electron count that was asked for.
        electrons: usize,
    },
    /// A wavevector that is not finite: a Bloch phase is not defined by one.
    Wavevector {
        /// The wavevector that was given.
        k: [f64; 3],
    },
    /// A quadrature order the rule cannot be built for: outside `1..=256`. The rule panics on this in
    /// `gauss_legendre`, which is why it is refused here before it gets there.
    Order {
        /// The order that was given.
        order: usize,
    },
    /// A primitive the kernel cannot integrate: an exponent that is not finite and positive, or Cartesian powers
    /// whose per-axis sum is past [`MAX_MOMENT`], where the monomial tables end.
    Primitive {
        /// The exponent that was given.
        alpha: f64,
        /// The Cartesian powers that were given.
        powers: [u32; 3],
    },
    /// A smearing width that is not finite and positive: a Fermi function with no width is not a smearing, and one
    /// with a negative width is a different occupation rule that no gate here describes.
    Width {
        /// The width that was given.
        width: f64,
    },
    /// A basis the complex solve cannot hold: the embedding doubles the matrix, so half of [`MAX_FUNCTIONS`] is the
    /// limit for anything whose Fock matrix is Hermitian rather than real.
    Complex {
        /// The number of shells that was asked for.
        shells: usize,
    },
    /// The caller's buffer for the bands has fewer slots than the mesh has points.
    Levels {
        /// Points in the mesh.
        points: usize,
        /// Slots in the caller's slice.
        slots: usize,
    },
    /// A mesh and an interaction that do not describe the same cell: a density of the wrong length, a destination
    /// outside the mesh, or a side that disagrees with the mesh's scale. These are caller errors, not cases, so
    /// they are refused rather than reported as "nothing to do".
    Mesh {
        /// Points in the mesh.
        points: usize,
        /// Entries in the density.
        density: usize,
        /// The destination that was asked for.
        destination: usize,
        /// `2π/side` as the caller stated it.
        scale: f64,
    },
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

/// Whether one primitive is inside what the kernel can integrate: a positive finite exponent, and Cartesian powers
/// whose per-axis pair sums stay inside the monomial tables.
fn primitive_is_representable(primitive: &Primitive) -> bool {
    let alpha = primitive.alpha;
    alpha.is_finite()
        && alpha > 0.0
        && primitive.i + primitive.i <= MAX_MOMENT as u32
        && primitive.j + primitive.j <= MAX_MOMENT as u32
        && primitive.k + primitive.k <= MAX_MOMENT as u32
}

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
/// **The ceiling, stated here rather than implied:** this is a two-centre integral of an `s` pair. A `p` or `d`
/// pair is a product with polynomial factors, and that is [`screened_moment`] — the same split with the polynomial
/// expanded about the merged centre. This function takes exponents and a distance rather than functions, so it
/// cannot be called on one, and it does not pretend to.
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

/// The largest polynomial power a moment carries: `i + j` with both axes at the compiled angular bound of six.
const MAX_MOMENT: usize = 12;

/// `(j−1)!!` for the even `j` a moment carries — `1, 1, 3, 15, 105, 945, 10 395`, and `(−1)!! = 1`.
fn half_factorial(j: u32) -> f64 {
    let mut acc = 1.0;
    let mut k = j;
    while k > 1 {
        acc *= (k - 1) as f64;
        k -= 2;
    }
    acc
}

/// `C(total, part)`, exactly: the largest binomial a moment carries is `C(12, 6) = 924`.
fn binomial(total: u32, part: u32) -> f64 {
    if part > total {
        return 0.0;
    }
    let k = if part > total - part {
        total - part
    } else {
        part
    };
    let mut numerator = 1u64;
    let mut denominator = 1u64;
    for i in 0..k {
        numerator *= (total - i) as u64;
        denominator *= (i + 1) as u64;
    }
    numerator as f64 / denominator as f64
}

/// `base^exponent` by repeated multiplication — `powi` is a float method, and the kernel policy does not have
/// those. The exponents here are small: the largest is twelve, at `f` on both sides.
fn integer_power(base: f64, exponent: u32) -> f64 {
    let mut acc = 1.0;
    for _ in 0..exponent {
        acc *= base;
    }
    acc
}

/// **One axis of the screen's polynomial moment**, `Σ_{j even} C(t,j) (−D t²/q)^{t−j} (j−1)!! / (2^{j/2} q^{j/2})`.
///
/// This is `∫(x−P)^t exp(−t²(x−D)²)dx` divided by `√(π/q)`, and it comes from writing `(x−P) = (x−D) − D` and
/// using the moments of a Gaussian about `D`: odd powers vanish, and the even ones are `(j−1)!!/(2q)^{j/2}`.
/// `q = γ + t²` is where the two Gaussians’ widths add and `t2 = t²` is the screening parameter of the node.
fn axis_moment(t: u32, d: f64, q: f64, t2: f64) -> f64 {
    let base = -d * t2 / q;
    let mut total = 0.0;
    let mut j = 0;
    while j <= t {
        let scale = half_factorial(j) / integer_power(2.0 * q, j / 2);
        total += binomial(t, j) * integer_power(base, t - j) * scale;
        j += 2;
    }
    total
}

/// `(x−A)^i (x−B)^j = Σ_s a_s (x−P)^s` on one axis, written into `out[0 ..= i+j]`; returns how many there are.
///
/// Two binomial expansions about `P` multiplied together — `(x−A) = (x−P) + (P−A)` — and nothing else. That is a
/// different expansion from `gaussian::hermite`'s: those coefficients are of the *Hermite Gaussians* `Λ_t`, where a
/// single factor `(x−A)` is `pa·Λ_0 + (1/2γ)Λ_1` and the factor `1/2γ` is a width that belongs to the density. The
/// moment below already carries the density, so it needs the plain monomials, and this is the shortest way to them.
fn pair_monomials(i: u32, j: u32, pa: f64, pb: f64, out: &mut [f64]) -> usize {
    let count = (i + j) as usize + 1;
    for value in out[..count].iter_mut() {
        *value = 0.0;
    }
    for s in 0..=i {
        let left = binomial(i, s) * integer_power(pa, i - s);
        for r in 0..=j {
            out[(s + r) as usize] += left * binomial(j, r) * integer_power(pb, j - r);
        }
    }
    count
}

/// **`∫ erf(α|r−C|)/|r−C| · (x−A)^i(y−A)^j… · e^{−γ|r−P|²} d³r`** — the screen's polynomial moment, for a pair of
/// any angular momentum, on the merged Gaussian at `P = (α_a A + α_b B)/γ`.
///
/// [`screened_pair`] is the `s`-`s` case of the same object, gated against a cylindrical-coordinate quadrature of
/// the same integral. The shapes below are graded against a three-dimensional Gauss–Hermite that shares no
/// arithmetic with either. A `p` or `d` pair adds only a polynomial, and the polynomial is expanded about
/// `P` in monomials by [`pair_monomials`], so the three-dimensional integral separates into three one-dimensional
/// ones. With `erf(αr)/r = (2/√π)∫_0^α e^{−r²t²}dt`, `q = γ + t²` and `D = P − C`:
///
/// ```text
/// ∫ e^{−γ|r−P|²} (x−P)^t e^{−t²|r−C|²} dx = √(π/q) · Σ_{j even} C(t,j) (−D t²/q)^{t−j} (j−1)!!/(2q)^{j/2}
/// ```
///
/// per axis, three of which multiply to `(π/q)^{3/2}`, with the Gaussian factor `exp(−γ t² β²/q)` and `β = |P−C|`.
/// So the whole moment is `(2/√π)(α/2) Σ_k w_k (π/q_k)^{3/2} e^{−γ t_k² β²/q_k} X_x X_y X_z`: one
/// [`QUADRATURE_ORDER`] rule over `[0, α]`, and no recursion of its own.
///
/// **The unnormalised pair, `K` excluded.** This is the integral of the merged Gaussian; a caller that wants the
/// normalised functions' value multiplies by `N_a N_b K`, which is what [`screened_nuclear`] does. The distinction
/// is not cosmetic: `K` is missing from this function and present in the product, and a gate that forgot it would be
/// out by `e^{−α_aα_b|A−B|²/γ}` — 4.4 per cent at the first reference case below.
///
/// The ceiling: two centres, no lattice, no contraction. `a` and `b` may carry any compiled angular momentum.
#[allow(clippy::needless_range_loop)] // the axis indexes three arrays at once
pub fn screened_moment(a: &Primitive, b: &Primitive, c: [f64; 3], alpha: f64, order: usize) -> f64 {
    let gamma = a.alpha + b.alpha;
    if gamma <= 0.0 {
        panic!("a pair density with exponent {}", gamma);
    }
    if alpha <= 0.0 {
        return 0.0;
    }
    let mut p = [0.0; 3];
    let mut d = [0.0; 3];
    let mut square = 0.0;
    for axis in 0..3 {
        p[axis] = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
        d[axis] = p[axis] - c[axis];
        square += d[axis] * d[axis];
    }
    let powers_a = [a.i, a.j, a.k];
    let powers_b = [b.i, b.j, b.k];
    let mut coef = [[0.0; MAX_MOMENT + 1]; 3];
    let mut count = [0usize; 3];
    for axis in 0..3 {
        count[axis] = pair_monomials(
            powers_a[axis],
            powers_b[axis],
            p[axis] - a.centre[axis],
            p[axis] - b.centre[axis],
            &mut coef[axis],
        );
    }
    let mut nodes = [0.0; MAX_QUADRATURE];
    let mut weights = [0.0; MAX_QUADRATURE];
    gauss_legendre(order, &mut nodes, &mut weights);
    let mut integral = 0.0;
    for (node, weight) in nodes.iter().zip(weights.iter()).take(order) {
        // [0, α] mapped onto [−1, 1]: t = α(1 + u)/2, dt = α/2 du.
        let t = 0.5 * alpha * (1.0 + *node);
        let t2 = t * t;
        let q = gamma + t2;
        let mut value = pow_of(PI / q, 1.5) * exp(-gamma * t2 * square / q);
        for axis in 0..3 {
            let mut moment = 0.0;
            for s in 0..count[axis] {
                if coef[axis][s] != 0.0 {
                    moment += coef[axis][s] * axis_moment(s as u32, d[axis], q, t2);
                }
            }
            value *= moment;
        }
        integral += *weight * value;
    }
    2.0 / sqrt(PI) * (0.5 * alpha) * integral
}

/// **`∫ erfc(α|r−C|)/|r−C| · a b`** — the nuclear attraction of a pair of any angular momentum, through the screen.
///
/// The same sign and the same `N_a N_b K` as [`nuclear`], which is its `α = 0` case: `erfc = 1 − erf`, so
/// `screened_nuclear = nuclear + charge · N_a N_b K · screened_moment`. The unscreened term stays [`nuclear`]'s
/// and is not recomputed here — the Boys function is exact and this is where the split has to agree with it.
#[allow(clippy::needless_range_loop)] // the axis indexes two centres and the squared separation
pub fn screened_nuclear(
    a: &Primitive,
    b: &Primitive,
    charge: f64,
    c: [f64; 3],
    alpha: f64,
    order: usize,
) -> f64 {
    let gamma = a.alpha + b.alpha;
    let mut separation = 0.0;
    for axis in 0..3 {
        let delta = a.centre[axis] - b.centre[axis];
        separation += delta * delta;
    }
    let k = exp(-a.alpha * b.alpha / gamma * separation);
    nuclear(a, b, charge, c)
        + charge * a.norm() * b.norm() * k * screened_moment(a, b, c, alpha, order)
}

/// The largest per-axis monomial a pair product can produce, matching [`MAX_MOMENT`].
///
/// The two-Gaussian moment below is indexed by *two* powers, so its table is square in this; at `d` on both sides
/// the largest entry is `(2+2) × (2+2)`, and the ceiling is stated here rather than assumed.
const MAX_PAIR_MOMENT: usize = MAX_MOMENT;

/// **`∫∫ ξ^t η^u e^{−γξ²−ρη²−c(ξ−η+Δ)²} dξ dη`** — one axis of the six-dimensional integral, after the screen has
/// been turned into a `t`-quadrature and the pair products into monomials about their merged centres.
///
/// The exponent is a quadratic form in `(ξ, η)`, so complete the square: with `A = [[γ+c, −c], [−c, ρ+c]]` and
/// `w = (−2cΔ, 2cΔ)`,
///
/// ```text
/// ∫∫ f(ξ,η) e^{−vᵀAv + wᵀv − cΔ²} = e^{μᵀAμ − cΔ²} Σ_{i≤t,j≤u} C(t,i)C(u,j) μ₁^{t−i} μ₂^{u−j} M_{i,j}
/// ```
///
/// where `μ = ½A⁻¹w` and `M_{i,j} = ∫ z₁^i z₂^j e^{−zᵀAz} dz` are the centred Gaussian's moments. Those follow the
/// two-term recursion `M_{i+1,j} = i·C₁₁M_{i−1,j} + j·C₁₂M_{i,j−1}` with `C = ½A⁻¹` the covariance, seeded by
/// `M₀₀ = π/√det A` — the same recursion that gives a one-dimensional Gaussian its double factorial, one dimension up.
///
/// At `t = u = 0` this must be the closed form the `s`-only path already had, `(π/√det A)³ e^{−γρcR²/det A}`, which is
/// what `the_s_case_is_the_closed_form` holds it to; `the_pair_moment_is_two_quadratures` holds the general `(t,u)`
/// to a direct two-dimensional rule.
#[allow(clippy::needless_range_loop)] // the indices are moment indices into a table built here
fn pair_moment_table(
    t_max: usize,
    u_max: usize,
    gamma: f64,
    rho: f64,
    c: f64,
    table: &mut [[f64; MAX_PAIR_MOMENT + 1]; MAX_PAIR_MOMENT + 1],
) -> (f64, [f64; 3]) {
    let a11 = gamma + c;
    let a12 = -c;
    let a22 = rho + c;
    let det = a11 * a22 - a12 * a12;
    let c11 = a22 / (2.0 * det);
    let c12 = -a12 / (2.0 * det);
    let c22 = a11 / (2.0 * det);
    for row in table.iter_mut().take(t_max + 1) {
        for value in row.iter_mut().take(u_max + 1) {
            *value = 0.0;
        }
    }
    table[0][0] = PI / sqrt(det);
    for i in 0..=t_max {
        for j in 0..=u_max {
            if i == 0 && j == 0 {
                continue;
            }
            let value = if i > 0 {
                let mut value = 0.0;
                if i >= 2 {
                    value += (i - 1) as f64 * c11 * table[i - 2][j];
                }
                if j >= 1 {
                    value += j as f64 * c12 * table[i - 1][j - 1];
                }
                value
            } else if j >= 2 {
                (j - 1) as f64 * c22 * table[0][j - 2]
            } else {
                0.0
            };
            table[i][j] = value;
        }
    }
    (det, [a11, a12, a22])
}

/// The `(t, u)` entry of [`pair_moment_table`]'s integral, with `μ` built from the one axis's `delta = P − Q`.
#[allow(clippy::needless_range_loop)] // two moment indices, two summation indices
fn pair_axis_moment(
    t: usize,
    u: usize,
    c: f64,
    delta: f64,
    table: &[[f64; MAX_PAIR_MOMENT + 1]; MAX_PAIR_MOMENT + 1],
    form: [f64; 3],
    det: f64,
) -> f64 {
    let (a11, a12, a22) = (form[0], form[1], form[2]);
    let mu1 = c * delta / det * (-a22 - a12);
    let mu2 = c * delta / det * (a11 + a12);
    let shift = 0.5 * (mu1 * (-2.0 * c * delta) + mu2 * (2.0 * c * delta)) - c * delta * delta;
    let mut total = 0.0;
    for i in 0..=t {
        for j in 0..=u {
            let weight = binomial(t as u32, i as u32)
                * binomial(u as u32, j as u32)
                * integer_power(mu1, (t - i) as u32)
                * integer_power(mu2, (u - j) as u32);
            if weight != 0.0 {
                total += weight * table[i][j];
            }
        }
    }
    exp(shift) * total
}

/// **The `α > 0` half of a four-centre integral with angular momentum on either pair** — the general path
/// [`screened_eri`] takes when it is not four `s` primitives.
///
/// Each pair product is expanded in monomials about its merged centre by [`pair_monomials`]; the screen turns the
/// six-dimensional integral into `(2/√π)∫_0^α dt` of one, and with both pair densities Gaussian the remaining
/// integral separates axis by axis into [`pair_axis_moment`]. The per-axis sums then multiply, so the cost is three
/// small double sums per quadrature node and not the product of them — the reason the monomial route is affordable
/// where a six-dimensional quadrature is not.
///
/// The unscreened half stays [`eri`]'s, exactly as in the `s`-only path: this function computes the screen's removal
/// and nothing else.
#[allow(clippy::needless_range_loop)] // the axis indexes the monomial tables and the quadrature's three sums
fn screened_eri_general(
    a: &Primitive,
    b: &Primitive,
    c: &Primitive,
    d: &Primitive,
    alpha: f64,
    order: usize,
) -> f64 {
    let whole = eri(a, b, c, d);
    if alpha <= 0.0 {
        return whole;
    }
    let gamma = a.alpha + b.alpha;
    let rho = c.alpha + d.alpha;
    let mut p = [0.0; 3];
    let mut q = [0.0; 3];
    let mut separation_ab = 0.0;
    let mut separation_cd = 0.0;
    for axis in 0..3 {
        p[axis] = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
        q[axis] = (c.alpha * c.centre[axis] + d.alpha * d.centre[axis]) / rho;
        let left = a.centre[axis] - b.centre[axis];
        separation_ab += left * left;
        let right = c.centre[axis] - d.centre[axis];
        separation_cd += right * right;
    }
    let powers_a = [a.i, a.j, a.k];
    let powers_b = [b.i, b.j, b.k];
    let powers_c = [c.i, c.j, c.k];
    let powers_d = [d.i, d.j, d.k];
    let mut coef_ab = [[0.0; MAX_MOMENT + 1]; 3];
    let mut coef_cd = [[0.0; MAX_MOMENT + 1]; 3];
    let mut count_ab = [0usize; 3];
    let mut count_cd = [0usize; 3];
    for axis in 0..3 {
        count_ab[axis] = pair_monomials(
            powers_a[axis],
            powers_b[axis],
            p[axis] - a.centre[axis],
            p[axis] - b.centre[axis],
            &mut coef_ab[axis],
        );
        count_cd[axis] = pair_monomials(
            powers_c[axis],
            powers_d[axis],
            q[axis] - c.centre[axis],
            q[axis] - d.centre[axis],
            &mut coef_cd[axis],
        );
    }
    let mut nodes = [0.0; MAX_QUADRATURE];
    let mut weights = [0.0; MAX_QUADRATURE];
    gauss_legendre(order, &mut nodes, &mut weights);
    let mut table = [[0.0; MAX_PAIR_MOMENT + 1]; MAX_PAIR_MOMENT + 1];
    let mut integral = 0.0;
    for (node, weight) in nodes.iter().zip(weights.iter()).take(order) {
        // [0, α] mapped onto [−1, 1]: t = α(1 + u)/2, dt = α/2 du.
        let t = 0.5 * alpha * (1.0 + *node);
        let c = t * t;
        let mut value = 1.0;
        for axis in 0..3 {
            let (det, form) = pair_moment_table(
                count_ab[axis] - 1,
                count_cd[axis] - 1,
                gamma,
                rho,
                c,
                &mut table,
            );
            let delta = p[axis] - q[axis];
            let mut sum = 0.0;
            for i in 0..count_ab[axis] {
                if coef_ab[axis][i] == 0.0 {
                    continue;
                }
                for j in 0..count_cd[axis] {
                    if coef_cd[axis][j] == 0.0 {
                        continue;
                    }
                    sum += coef_ab[axis][i]
                        * coef_cd[axis][j]
                        * pair_axis_moment(i, j, c, delta, &table, form, det);
                }
            }
            value *= sum;
        }
        integral += *weight * value;
    }
    let scale = a.norm()
        * b.norm()
        * c.norm()
        * d.norm()
        * exp(-a.alpha * b.alpha / gamma * separation_ab)
        * exp(-c.alpha * d.alpha / rho * separation_cd);
    whole - scale * (2.0 / sqrt(PI)) * (0.5 * alpha) * integral
}

/// **`(ab|erfc(α r₁₂)/r₁₂|cd)`** — the short-ranged half of the Ewald split for two pair densities, which is the
/// real-space term a periodic two-electron integral is built from.
///
/// [`screened_pair`] is this with the second centre integrated out; the same `erf(αr)/r = (2/√π)∫_0^α e^{−r²t²}dt`
/// turns the six-dimensional integral into one over `t`, and with two Gaussian pair densities the inner integrations
/// close. Writing `γ = α_a + α_b`, `ρ = α_c + α_d` for the pair exponents and `R = |P − Q|` for the distance between
/// the merged centres, `σ² = ρt²/(ρ+t²)`:
///
/// ```text
/// ∫∫ e^{−γ|r₁−P|²} e^{−ρ|r₂−Q|²} e^{−t²|r₁−r₂|²} = (π/(ρ+t²))^{3/2} (π/(γ+σ²))^{3/2} e^{−γσ²R²/(γ+σ²)}
/// ```
///
/// so the screened integral is `(ab|1/r₁₂|cd) − N_aN_bN_cN_dK₁K₂(2/√π)∫_0^α` of that. The whole object is one
/// quadrature over `t`, with no Boys function anywhere in it — the unscreened half stays [`eri`]'s, which is exact.
///
/// **The ceiling that was here is gone.** A `p` or `d` on either pair puts a polynomial on each side of `r₁₂`, which
/// turns out to be one more moment rather than another quadrature: the pair products expand in monomials about their
/// merged centres, the six-dimensional integral separates axis by axis, and [`screened_eri_general`] carries it with
/// [`pair_axis_moment`]. Four `s` primitives keep this closed form — it is cheaper, and it is bit for bit what the
/// frozen rows below were measured against — and `the_s_case_is_the_closed_form` holds the general path to it, so the
/// two cannot drift apart.
///
/// The `α = 0` end is [`eri`] exactly, and that is not the gate — a function that returned `eri` at every `α` would
/// pass it. The gate that matters is a value from elsewhere: three independent routes to the same number, in the
/// tests below.
#[allow(clippy::needless_range_loop)] // the axis indexes four centres at once
pub fn screened_eri(
    a: &Primitive,
    b: &Primitive,
    c: &Primitive,
    d: &Primitive,
    alpha: f64,
    order: usize,
) -> f64 {
    if a.angular() + b.angular() + c.angular() + d.angular() > 0 {
        return screened_eri_general(a, b, c, d, alpha, order);
    }
    let whole = eri(a, b, c, d);
    if alpha <= 0.0 {
        return whole;
    }
    let gamma = a.alpha + b.alpha;
    let rho = c.alpha + d.alpha;
    let mut separation_ab = 0.0;
    let mut separation_cd = 0.0;
    let mut square = 0.0;
    for axis in 0..3 {
        let left = a.centre[axis] - b.centre[axis];
        separation_ab += left * left;
        let right = c.centre[axis] - d.centre[axis];
        separation_cd += right * right;
        let p = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
        let q = (c.alpha * c.centre[axis] + d.alpha * d.centre[axis]) / rho;
        let delta = p - q;
        square += delta * delta;
    }
    let damping_ab = a.alpha * b.alpha / gamma * separation_ab;
    let damping_cd = c.alpha * d.alpha / rho * separation_cd;
    let mut nodes = [0.0; MAX_QUADRATURE];
    let mut weights = [0.0; MAX_QUADRATURE];
    gauss_legendre(order, &mut nodes, &mut weights);
    let mut integral = 0.0;
    for (node, weight) in nodes.iter().zip(weights.iter()).take(order) {
        // [0, α] mapped onto [−1, 1]: t = α(1 + u)/2, dt = α/2 du.
        let t = 0.5 * alpha * (1.0 + *node);
        let t2 = t * t;
        let shifted = rho + t2;
        let sigma = rho * t2 / shifted;
        integral += *weight
            * pow_of(PI / shifted, 1.5)
            * pow_of(PI / (gamma + sigma), 1.5)
            * exp(-gamma * sigma * square / (gamma + sigma));
    }
    integral *= 0.5 * alpha;
    let norms = a.norm() * b.norm() * c.norm() * d.norm();
    let scale = norms * exp(-damping_ab - damping_cd);
    whole - scale * (2.0 / sqrt(PI)) * integral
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

/// **The three pieces of a periodic two-electron integral, kept apart so a test can watch them cancel.**
///
/// `real` is [`screened_eri`] summed over the cell's images, `reciprocal` is the Fourier sum that restores what the
/// screen removed, and `background` is the finite part of the `G = 0` term — the one piece that has no sum of its own.
/// [`EwaldEri::total`] is the integral; [`ewald_eri`] says why the third piece is a limit rather than a convention.
pub struct EwaldEri {
    /// `Σ_n (ab|erfc(α r₁₂)/r₁₂|cd_n)`, in hartree: the short-ranged half of the split.
    pub real: f64,
    /// `(4π/Ω) Σ_{G≠0} (e^{−G²/4α²}/G²) Re[T_ab(G) T_cd(−G)]`, in hartree.
    pub reciprocal: f64,
    /// `−π/(Ωα²) T_ab(0) T_cd(0)`, in hartree: what is left of the `G = 0` term once its divergence is cancelled.
    pub background: f64,
}

impl EwaldEri {
    /// `real + reciprocal + background` — the sum that does not depend on `α`.
    pub fn total(&self) -> f64 {
        self.real + self.reciprocal + self.background
    }
}

/// The physicist's Hermite polynomial `H_n(x)`, by the same two-term recursion a Gaussian's moments use: the
/// transform of `xⁿe^{−γx²}` is this polynomial read at `G/(2√γ)`.
fn hermite(n: u32, x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    let mut previous = 1.0;
    let mut current = 2.0 * x;
    for k in 1..n {
        let next = 2.0 * x * current - 2.0 * k as f64 * previous;
        previous = current;
        current = next;
    }
    current
}

/// `z₁·z₂` for a complex number written as `(re, im)`; the kernel has no complex type and does not need one.
fn complex_product(one: (f64, f64), two: (f64, f64)) -> (f64, f64) {
    (one.0 * two.0 - one.1 * two.1, one.0 * two.1 + one.1 * two.0)
}

/// One axis of a pair product's Fourier transform, `Σ_n c_n iⁿ (2√γ)⁻ⁿ H_n(g/(2√γ))`.
///
/// This is `∫ xⁿ e^{−γx²} e^{igx} dx` divided by the Gaussian envelope transform, so degree zero gives
/// `(1, 0)` and the whole axis's angular structure sits in the higher terms. `iⁿ` cycles through `1, i, −1, −i`.
fn pair_shape(count: usize, coefficients: &[f64], gamma: f64, g: f64) -> (f64, f64) {
    let root = 2.0 * sqrt(gamma);
    let scaled = g / root;
    let inverse = 1.0 / root;
    let mut re = 0.0;
    let mut im = 0.0;
    for (n, coefficient) in coefficients.iter().take(count).enumerate() {
        if *coefficient == 0.0 {
            continue;
        }
        let term = coefficient * integer_power(inverse, n as u32) * hermite(n as u32, scaled);
        match n % 4 {
            0 => re += term,
            1 => im += term,
            2 => re -= term,
            _ => im -= term,
        }
    }
    (re, im)
}

/// A periodic two-electron integral at a wavevector: [`EwaldEri`] with both sums allowed to be complex.
pub struct BlochEri {
    /// `Σ_n e^{ik·R_n} (ab|erfc(α r₁₂)/r₁₂|cd_n)`: the short-ranged half, Bloch-summed over translations of the second
    /// pair. Real at `k = 0`.
    pub real: (f64, f64),
    /// `(4π/Ω) Σ_{G} (e^{−|G+k|²/4α²}/|G+k|²) T_ab(−(G+k)) T_cd(G+k)`: the long-ranged half, as the two components of
    /// a complex number.
    pub reciprocal: (f64, f64),
    /// The `|G + k| = 0` limit, `−π/(Ωα²) T_ab(0) T_cd(0)`: nonzero exactly at the reciprocal lattice vectors, where
    /// that point is in the sum, and **zero** at every other wavevector.
    pub background: f64,
}

impl BlochEri {
    /// `real + reciprocal + background`, the sum that does not depend on `α`.
    pub fn total(&self) -> (f64, f64) {
        (
            self.real.0 + self.reciprocal.0 + self.background,
            self.real.1 + self.reciprocal.1,
        )
    }
}

/// **`Σ_n (ab|1/r₁₂|cd_n)`, the periodic two-electron integral at `k = 0`**, for any angular momentum on either pair.
///
/// [`screened_eri`] gives the short-ranged half of the split for one image; one Fourier sum gives the long-ranged half
/// for every image at once, because `erf(αr₁₂)/r₁₂` transforms to `(4π/G²)e^{−G²/4α²}` on a cell of side `a` and each
/// pair density contributes its own transform. An angular pair's transform is its monomial expansion about the merged
/// centre — the same [`pair_monomials`] the screen uses — carried through the transform of `xⁿe^{−γx²}`, which is a
/// Hermite polynomial in `G` times the Gaussian. With `Ω = a³`, `γ = α_a + α_b`, `ρ = α_c + α_d`,
/// `A_ab = N_a N_b K₁ (π/γ)^{3/2}` and `H_n` the physicist's Hermite polynomial:
///
/// ```text
/// T_ab(G) = e^{iG·P} · A_ab · e^{−G²/4γ} · Π_ax Σ_n c_n iⁿ (2√γ)⁻ⁿ H_n(G_ax/(2√γ))
/// total   = Σ_n (ab|erfc(α r₁₂)/r₁₂|cd_n)
///         + (4π/Ω) Σ_{G≠0} e^{−G²/4α²}/G² · Re[ T_ab(G) T_cd(−G) ]
///         + background,        background = −π/(Ωα²) · T_ab(0) T_cd(0)
/// ```
///
/// For four `s` primitives the expansion is one monomial of degree zero per axis, every bracket is `1`, and the three
/// lines above are B3.14 exactly, term for term and bit for bit — the `s` case is the degenerate case of the general
/// one here rather than a separate path, which is why one set of frozen numbers can hold both.
///
/// # The `G = 0` term is the whole of the difficulty, and it is derivable
///
/// The reciprocal summand carries `1/G²`, which at `G = 0` is the net charge of the two densities — and a pair product
/// is never neutral, its integral is one. So the `1/G²` piece is not cancelled here, at the level of one element; it is
/// cancelled by the assembly, where the elements are weighted by the density matrix and the nuclei and the cell is
/// neutral. What is left after that cancellation, at `G = 0`, is the limit of the rest of the summand: the damping
/// `e^{−G²/4α²}` supplies the first term of a Taylor expansion in `G²`, and
///
/// ```text
/// (4π/Ω) A_ab A_cd · lim_{G→0} (e^{−G²/4α²} − 1)/G² = (4π/Ω) A_ab A_cd · (−1/(4α²)) = −π/(Ωα²) A_ab A_cd
/// ```
///
/// That is `background`, and it is a *limit* rather than a convention chosen to make six splits agree with each other:
/// [`ewald_pair_potential`] carries the identical expression for its point-charge lattice, `−π/(Ωα²)·Σq`, written
/// there as "the neutralising term at `G = 0`, written out although it cancels identically for a neutral cell". The two
/// implementations of an unrelated pair of formulas landing on the same term is what the acceptance test below
/// measures, and it is not something either could pass by construction.
///
/// # There is no molecular limit for one element, and that is not a defect of this function
///
/// As the cell grows, `real → 0` but `reciprocal → a finite constant`: the reciprocal sum becomes an integral over a
/// continuum of `G` that does not thin out as the box grows, so the total tends to the molecular integral *plus a
/// constant*, not to it. A pair product has net charge one, and the periodic Coulomb interaction of a non-neutral
/// repeat genuinely depends on the shape of the repeat. The quantity with a limit is the charge-weighted sum over a
/// neutral cell, which is an assembly's job and the next rung's. [`ewald`] refuses a charged cell for the same reason;
/// here there are no charges to refuse, only the named term above to hand to whoever does the weighting.
///
/// # Cutoffs, derived rather than tuned
///
/// The reciprocal summand is damped by `e^{−G²/4α²}e^{−G²/4γ}e^{−G²/4ρ}`, so the width that governs it is
/// `α_eff = (1/α² + 1/γ + 1/ρ)^{−1/2}`, and `G` must reach `2α_eff√(ln 1/ε)` for the last retained exponential to sit
/// at `ε`. In real space `erfc(αr)` dies at `√(ln 1/ε)/α` and the pair densities add a couple of their own widths. At
/// `ε = 1e−18` that rule, not a ladder of triples, is what the six splits in `the_split_does_not_matter` come from —
/// and it is what makes the cutoff bounded as `α → ∞` instead of growing with it, since `α_eff → (1/γ + 1/ρ)^{−1/2}`.
///
/// The quadrature inside [`screened_eri`] is a separate budget: its rule is fixed `[0, α]`, so a large `α` needs more
/// nodes for the same resolution. [`QUADRATURE_ORDER`] is exact enough below `α ≈ 1.6` — that split is 7e−11 from the
/// converged total, order 80 brings it to 3e−14 — and callers who want a larger split should ask for `≈ 40` nodes per
/// bohr, which is what the tests below pass.
///
/// **What this still is not.** There is no assembly here: one element of the periodic integral, at any angular
/// momentum, and no density matrix weighting the elements into a Fock matrix. The `G = 0` term above is the piece the
/// assembly's neutrality cancels, and the next rung is the one that does the cancelling. Nothing here is contracted,
/// either — a contracted shell is a sum of these over primitives with coefficients, which is `contraction.rs`'s
/// arithmetic and not this function's.
#[allow(clippy::needless_range_loop)] // the axis indexes two centres and the merged ones they produce
///
/// The wavevector-dependent form is [`ewald_eri_at`], and this is that function at `k = 0`: the imaginary parts of
/// the two sums cancel in `±G` pairs there, exactly, and `the_zero_wavevector_is_the_old_integral` asserts that
/// before discarding them is safe. One path with a degenerate case, not two opinions.
pub fn ewald_eri(
    a: &Primitive,
    b: &Primitive,
    c: &Primitive,
    d: &Primitive,
    side: f64,
    split: Split,
) -> Result<EwaldEri, EwaldError> {
    let at = ewald_eri_at(a, b, c, d, side, split, [0.0; 3])?;
    Ok(EwaldEri {
        real: at.real.0,
        reciprocal: at.reciprocal.0,
        background: at.background,
    })
}

/// **`Σ_n e^{ik·R_n} (ab|1/r₁₂|cd_n)`, the periodic two-electron integral at a wavevector** — [`ewald_eri`] with a
/// Bloch phase on the real sum and `G → G + k` in the reciprocal one.
///
/// The Bloch sum runs over translations of the *second* pair, which is how the real half is organised:
/// `e^{ik·R_n}` multiplies `(ab|erfc(α r₁₂)/r₁₂|cd_n)` image by image. In Fourier space the same sum turns the kernel's
/// `G` into `G + k`, because the reciprocal vectors are the crystal's and the density carries the wavevector: the
/// damping, the `1/G²` and every Hermite polynomial take `|G + k|`, and the phase becomes `(G + k)·(P − Q)`.
///
/// Three things follow, and each is a gate rather than a remark.
///
/// * **`k = 0` is [`ewald_eri`]**, term for term: every phase is zero, `cos 0` is one, and the imaginary parts cancel
///   in `±G` pairs.
/// * **Time reversal.** `I(−k) = conj I(k)`: the real sum's phases invert and the reciprocal sum's index is relabelled
///   by the same shift, so the two halves conjugate. A basis of real functions is what makes that true.
/// * **The `G = 0` term belongs to the point, not to the parameter.** `background` is the limit of the summand where
///   `|G + k| = 0`, and that point is in the window exactly at the reciprocal lattice vectors — all of them the same
///   point as the zone centre. Tying the term to `k == 0` instead makes `I(k + G) = I(k)` fail by exactly the
///   background; the periodicity gate is what pins it to the point. At any other wavevector the summand is finite at
///   the smallest `|G + k| = |k|`, so there is nothing to remove and `background` is zero.
///
/// What this does not do is sample anything: one wavevector in, one integral out. The mesh, `D(k)` and the summed
/// energy are the next rung, and until they land every ceiling recorded in B3.17–B3.19 stands where it was.
///
/// # Errors
///
/// As [`ewald_eri`], and [`EwaldError::Wavevector`] for a wavevector that is not finite.
#[allow(clippy::needless_range_loop)] // the axis indexes centres and lattice vectors, not iterators
pub fn ewald_eri_at(
    a: &Primitive,
    b: &Primitive,
    c: &Primitive,
    d: &Primitive,
    side: f64,
    split: Split,
    k: [f64; 3],
) -> Result<BlochEri, EwaldError> {
    let alpha = split.alpha;
    if !(side.is_finite() && side > 0.0 && alpha.is_finite() && alpha > 0.0) {
        return Err(EwaldError::Split { side, alpha });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    if !(k[0].is_finite() && k[1].is_finite() && k[2].is_finite()) {
        return Err(EwaldError::Wavevector { k });
    }
    if split.order < 1 || split.order > MAX_QUADRATURE {
        return Err(EwaldError::Order { order: split.order });
    }
    for primitive in [a, b, c, d] {
        if !primitive_is_representable(primitive) {
            return Err(EwaldError::Primitive {
                alpha: primitive.alpha,
                powers: [primitive.i, primitive.j, primitive.k],
            });
        }
    }
    let gamma = a.alpha + b.alpha;
    let rho = c.alpha + d.alpha;
    let mut p = [0.0; 3];
    let mut q = [0.0; 3];
    let mut separation_ab = 0.0;
    let mut separation_cd = 0.0;
    for axis in 0..3 {
        p[axis] = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
        q[axis] = (c.alpha * c.centre[axis] + d.alpha * d.centre[axis]) / rho;
        let left = a.centre[axis] - b.centre[axis];
        separation_ab += left * left;
        let right = c.centre[axis] - d.centre[axis];
        separation_cd += right * right;
    }
    // The charge of each pair density: its overlap, its two normalisations, and the (π/γ)^{3/2} that a minted
    // Gaussian of exponent γ carries. Both are one for a normalised pair, which is why `background` is a pure geometry.
    let charge_ab = a.norm()
        * b.norm()
        * exp(-a.alpha * b.alpha / gamma * separation_ab)
        * pow_of(PI / gamma, 1.5);
    let charge_cd =
        c.norm() * d.norm() * exp(-c.alpha * d.alpha / rho * separation_cd) * pow_of(PI / rho, 1.5);

    // The pair products, expanded in monomials about their merged centres: one coefficient per axis for four `s`
    // primitives, `1`, which is what makes the brackets in the reciprocal loop below a no-op for B3.14's sums.
    let powers_a = [a.i, a.j, a.k];
    let powers_b = [b.i, b.j, b.k];
    let powers_c = [c.i, c.j, c.k];
    let powers_d = [d.i, d.j, d.k];
    let mut coef_ab = [[0.0; MAX_MOMENT + 1]; 3];
    let mut coef_cd = [[0.0; MAX_MOMENT + 1]; 3];
    let mut count_ab = [0usize; 3];
    let mut count_cd = [0usize; 3];
    for axis in 0..3 {
        count_ab[axis] = pair_monomials(
            powers_a[axis],
            powers_b[axis],
            p[axis] - a.centre[axis],
            p[axis] - b.centre[axis],
            &mut coef_ab[axis],
        );
        count_cd[axis] = pair_monomials(
            powers_c[axis],
            powers_d[axis],
            q[axis] - c.centre[axis],
            q[axis] - d.centre[axis],
            &mut coef_cd[axis],
        );
    }

    // The Bloch phase on the real sum. At `k = 0` every phase is zero, `cos 0` is one and the sine adds nothing, so
    // this is B3.16's arithmetic term for term.
    let mut real = (0.0, 0.0);
    for nx in -split.images..=split.images {
        for ny in -split.images..=split.images {
            for nz in -split.images..=split.images {
                let image_c = translated(c, [nx, ny, nz], side);
                let image_d = translated(d, [nx, ny, nz], side);
                let value = screened_eri(a, b, &image_c, &image_d, alpha, split.order);
                let phase = side * (nx as f64 * k[0] + ny as f64 * k[1] + nz as f64 * k[2]);
                real.0 += value * cos_of(phase);
                real.1 += value * sin_of(phase);
            }
        }
    }

    let volume = side * side * side;
    let reciprocal_spacing = 2.0 * PI / side;
    // `T(0)` is real because `H_n(0)` vanishes for every odd `n`, so an odd monomial contributes nothing there and what
    // survives is the pair's net charge against the even part of its expansion. Needed at the one point where
    // `|G + k| = 0`, if the window contains it.
    let mut zero_ab = charge_ab;
    let mut zero_cd = charge_cd;
    for axis in 0..3 {
        zero_ab *= pair_shape(count_ab[axis], &coef_ab[axis], gamma, 0.0).0;
        zero_cd *= pair_shape(count_cd[axis], &coef_cd[axis], rho, 0.0).0;
    }
    let mut background = 0.0;
    let mut reciprocal = (0.0, 0.0);
    for mx in -split.harmonics..=split.harmonics {
        for my in -split.harmonics..=split.harmonics {
            for mz in -split.harmonics..=split.harmonics {
                let mut g2 = 0.0;
                let mut phase = 0.0;
                let mut shape_ab = (1.0, 0.0);
                let mut shape_cd = (1.0, 0.0);
                for (axis, m) in [mx, my, mz].iter().enumerate() {
                    let g = 2.0 * PI * *m as f64 / side + k[axis];
                    g2 += g * g;
                    phase += g * (p[axis] - q[axis]);
                    shape_ab = complex_product(
                        shape_ab,
                        pair_shape(count_ab[axis], &coef_ab[axis], gamma, g),
                    );
                    shape_cd = complex_product(
                        shape_cd,
                        pair_shape(count_cd[axis], &coef_cd[axis], rho, -g),
                    );
                }
                // Where `|G + k| = 0` the summand has no `1/g²` to carry it, and its limit is `−1/(4α²)` times the two
                // transforms at zero: the term the reciprocal sum structurally cannot include. This point is in the sum
                // exactly at the reciprocal lattice vectors, every one of which is the zone centre — which is why
                // `a_reciprocal_lattice_vector_changes_nothing` is a gate about this line. Tying the term to `k == 0`
                // instead fails that gate by exactly the background.
                // A band, not an equality. `k` arrives from a caller and `2πm/side` is formed here; the two agree
                // to the last bit only when the caller's expression happens to round the same way. At `side = 3`
                // with `k = 5·(2π/side)` the residual is 1.8e−15, and an equality test sends that term through the
                // `1/g²` it has no right to — a 1e29 answer where the limit is finite. The band is 1e−14 of a
                // reciprocal spacing: far below any `k` a mesh or a physical calculation states, far above the
                // arithmetic's own residual, so the branch is about the point and not about the bits.
                let band = 1e-28 * reciprocal_spacing * reciprocal_spacing;
                if g2 <= band {
                    background -= PI / (volume * alpha * alpha) * zero_ab * zero_cd;
                    continue;
                }
                // `(a + ib)e^{iφ} = (a cos φ − b sin φ) + i(a sin φ + b cos φ)`, and `(1, 0)` for four `s` primitives
                // makes the real part `cos φ`.
                let across = complex_product(shape_ab, shape_cd);
                let cosine = cos_of(phase);
                let sine = sin_of(phase);
                let damped = exp(-g2 / (4.0 * alpha * alpha))
                    * exp(-g2 / (4.0 * gamma))
                    * exp(-g2 / (4.0 * rho));
                reciprocal.0 += damped * (across.0 * cosine - across.1 * sine) / g2;
                reciprocal.1 += damped * (across.0 * sine + across.1 * cosine) / g2;
            }
        }
    }
    let scale = 4.0 * PI / volume * charge_ab * charge_cd;
    reciprocal.0 *= scale;
    reciprocal.1 *= scale;

    Ok(BlochEri {
        real,
        reciprocal,
        background,
    })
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
#[cfg(test)]
mod moment_tests {
    use super::*;

    /// A primitive with its powers written out: a moment carries a shape, and `s`, `p` and `d` are three of them.
    fn primitive(centre: [f64; 3], alpha: f64, powers: [u32; 3]) -> Primitive {
        Primitive {
            centre,
            alpha,
            i: powers[0],
            j: powers[1],
            k: powers[2],
        }
    }

    /// One row of the reference table: two primitives, the charge's centre, the screen, and the integral.
    struct Case {
        label: &'static str,
        a: ([f64; 3], [u32; 3], f64),
        b: ([f64; 3], [u32; 3], f64),
        c: [f64; 3],
        alpha: f64,
        wanted: f64,
    }

    /// **The expansion of a pair is the pair.** `(x−A)^i (x−B)^j = Σ_s a_s (x−P)^s` is three lines of binomial, and
    /// this is what holds those three lines to the polynomial they claim to be: both sides evaluated at points that
    /// are not the centres, for eight shapes up to `f`, gate 1e−11 relative. The residue is **4.8e−13**, at `f`–`p`,
    /// where the sum of terms cancels by two orders — not an error but the reason the gate is not 1e−14. A moment
    /// with a wrong expansion would still be a smooth function of `α`, so nothing downstream necessarily notices.
    #[test]
    fn the_expansion_of_a_pair_is_the_pair() {
        let mut worst = 0.0f64;
        let mut worst_at = "";
        for (i, j, label) in [
            (0u32, 0u32, "s–s"),
            (1, 0, "p–s"),
            (0, 2, "s–d"),
            (1, 1, "p–p"),
            (2, 0, "d–s"),
            (2, 2, "d–d"),
            (3, 1, "f–p"),
            (1, 3, "p–f"),
        ] {
            let (pa, pb) = (0.37, -0.21);
            let mut coef = [0.0; MAX_MOMENT + 1];
            let count = pair_monomials(i, j, pa, pb, &mut coef);
            for u in [-1.3, -0.4, 0.0, 0.55, 2.1] {
                let mut sum = 0.0;
                for (s, coefficient) in coef.iter().enumerate().take(count) {
                    sum += *coefficient * integer_power(u, s as u32);
                }
                let exact = integer_power(u + pa, i) * integer_power(u + pb, j);
                let scale = if exact == 0.0 { 1.0 } else { fabs(exact) };
                let residue = fabs(sum - exact) / scale;
                if residue > worst {
                    worst = residue;
                    worst_at = label;
                }
            }
        }
        assert!(
            worst < 1e-11,
            "the expansion of {} is off by {:.3e} relative",
            worst_at,
            worst
        );
    }

    /// **The `s` case is [`screened_pair`]'s, and that function was gated against a different integral.** No new
    /// reference is involved here: two `s` functions *are* the merged Gaussian, so the moment has to be the removed
    /// term times `(π/γ)^{3/2}`. The three sets put the screen inside the cloud and outside it, and the third is
    /// off-axis with different exponents on the two centres.
    #[test]
    fn the_moment_of_an_s_pair_is_the_pairs_screen() {
        let sets = [
            (
                1.0,
                [0.0, 0.0, 0.0],
                1.0,
                [0.30, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                0.9,
            ),
            (
                3.0,
                [0.0, 0.0, 0.0],
                0.5,
                [0.30, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                12.0,
            ),
            (
                1.4,
                [0.1, 0.2, 0.3],
                0.7,
                [0.9, 0.1, -0.2],
                [0.4, 0.0, 0.1],
                2.2,
            ),
        ];
        let mut worst = 0.0f64;
        for (aa, ca, ab, cb, cc, alpha) in sets {
            let a = Primitive::s(ca, aa);
            let b = Primitive::s(cb, ab);
            let gamma = aa + ab;
            let mut beta2 = 0.0;
            for (axis, left) in ca.iter().enumerate() {
                let p = (aa * *left + ab * cb[axis]) / gamma;
                let d = p - cc[axis];
                beta2 += d * d;
            }
            let beta = sqrt(beta2);
            let whole = if beta < 1e-12 {
                2.0 * sqrt(gamma / PI)
            } else {
                (1.0 - erfc(sqrt(gamma) * beta)) / beta
            };
            let expected = pow_of(PI / gamma, 1.5)
                * (whole - screened_pair(alpha, gamma, beta, QUADRATURE_ORDER));
            let moment = screened_moment(&a, &b, cc, alpha, QUADRATURE_ORDER);
            let residue = fabs(moment - expected) / fabs(expected);
            if residue > worst {
                worst = residue;
            }
        }
        assert!(
            worst < 1e-13,
            "the s case of the moment is off by {:.3e}",
            worst
        );
    }

    /// **A `p` or a `d` pair against a quadrature that shares no arithmetic with this one.** Three-dimensional
    /// Gauss–Hermite in the cloud frame: nodes and weights for `e^{−u²}`, and `K` removed from the product so that
    /// the object is the one this function returns.
    ///
    /// **These numbers replaced a set of wrong ones, and the way they were wrong is worth keeping.** The first
    /// version of this table was produced by combining the tree's `gaussian::hermite` coefficients with the moment
    /// formula below, and an independent quadrature built the same way agreed with it to 1e−14 — a gate that shared
    /// its only questionable step with the thing it graded. `hermite` returns coefficients of the Hermite Gaussians
    /// `Λ_t`, which carry a `1/2γ` inside them; the moment below is of plain monomials. Both sides of that
    /// agreement were integrating the same wrong object. Writing the expansion out as monomials moved the `s`–`p`
    /// case from −0.2579 to −0.2760 and the `p_xy`–`d_yz` case from 0.0226 to 0.0143 — 7 and 37 per cent. The
    /// lesson is the one this tree keeps relearning: two implementations of one formula are one implementation.
    ///
    /// Taken at 24 and 30
    /// nodes the two agree to between **3e−15** and **1.4e−13**, so these are the integral rather than the rule's
    /// own error, and the tree's value is held to **1e−11** against them.
    ///
    /// The five shapes are not decoration. `s`–`p` and `p`–`p` put the polynomial on one side of the product and on
    /// both; `d`–`d` reaches `t = 4` where the `(j−1)!!` and the `(−D t²/q)^{t−j}` both have to be right; and the
    /// last two are off-axis with different exponents on the two centres, which is where an expansion that quietly
    /// assumed `P_x − A_x = 0` or `α_a = α_b` stops being the integral.
    #[test]
    fn the_moment_of_a_p_or_d_pair_is_the_moment() {
        let cases = [
            Case {
                label: "s–p_x",
                a: ([0.0, 0.0, 0.0], [0, 0, 0], 1.0),
                b: ([0.30, 0.0, 0.0], [1, 0, 0], 1.0),
                c: [0.0, 0.0, 0.0],
                alpha: 0.9,
                wanted: -0.276_037_924_455_356_46,
            },
            Case {
                label: "p_x–p_x",
                a: ([0.0, 0.0, 0.0], [1, 0, 0], 1.0),
                b: ([0.30, 0.0, 0.0], [1, 0, 0], 1.0),
                c: [0.0, 0.0, 0.0],
                alpha: 0.9,
                wanted: 0.342_494_541_384_366_9,
            },
            Case {
                label: "d_xx–d_xx",
                a: ([0.0, 0.0, 0.0], [2, 0, 0], 1.0),
                b: ([0.30, 0.0, 0.0], [2, 0, 0], 1.0),
                c: [0.15, 0.0, 0.0],
                alpha: 1.0,
                wanted: 0.254_850_146_920_926_4,
            },
            Case {
                label: "p_z–d_xz",
                a: ([0.1, 0.2, 0.0], [0, 0, 1], 7.0),
                b: ([0.55, 0.0, 0.3], [1, 0, 1], 0.6),
                c: [0.2, 0.1, 0.1],
                alpha: 1.1,
                wanted: -0.006_945_708_570_278_394,
            },
            Case {
                label: "p_xy–d_yz",
                a: ([0.0, 0.0, 0.0], [1, 1, 0], 1.2),
                b: ([0.40, 0.10, 0.0], [0, 1, 2], 0.8),
                c: [0.05, 0.05, 0.1],
                alpha: 1.3,
                wanted: 0.014_250_944_499_666,
            },
        ];
        let mut worst = 0.0f64;
        let mut worst_at = "";
        for case in cases {
            let a = primitive(case.a.0, case.a.2, case.a.1);
            let b = primitive(case.b.0, case.b.2, case.b.1);
            let moment = screened_moment(&a, &b, case.c, case.alpha, QUADRATURE_ORDER);
            let residue = fabs(moment - case.wanted) / fabs(case.wanted);
            if residue > worst {
                worst = residue;
                worst_at = case.label;
            }
        }
        assert!(
            worst < 1e-11,
            "{} is off by {:.3e} from the Gauss–Hermite reference",
            worst_at,
            worst
        );
    }

    /// **The screen vanishes with its parameter, and quadratically rather than slowly.** `erf(αr)/r → 2α/√π` as
    /// `α → 0`, so the moment is linear in `α` with a coefficient that is the density's own integral — which means
    /// `moment(α)/α` has to stop moving, and it is the one limit here that no table can be wrong about because it
    /// is a property of the kernel rather than of a pair. At `α = 1e−4` and `1e−6` the quotients agree to **2.4e−9**
    /// for the `s`–`p` pair above.
    #[test]
    fn the_moment_vanishes_with_the_screen() {
        let a = Primitive::s([0.0, 0.0, 0.0], 1.0);
        let b = Primitive::p([0.30, 0.0, 0.0], 1.0, 0);
        let c = [0.0, 0.0, 0.0];
        let coarse = screened_moment(&a, &b, c, 1e-4, QUADRATURE_ORDER) / 1e-4;
        let fine = screened_moment(&a, &b, c, 1e-6, QUADRATURE_ORDER) / 1e-6;
        assert!(
            fabs(coarse - fine) < 1e-8 * fabs(fine),
            "the quotient moved from {:.15} to {:.15}",
            coarse,
            fine
        );
        // And it is the screen that is small, not the pair: the same moment at α = 1 is of order 1e−1.
        let one = screened_moment(&a, &b, c, 1.0, QUADRATURE_ORDER);
        assert!(
            fabs(one) > 1e-2,
            "α = 1 gave {:.3e}, so the limit is empty",
            one
        );
    }

    /// **A shift of the cell moves nothing.** `A`, `B` and `C` all translated by the same vector leave the integral
    /// where it was, because it depends on the pair only through `P − C` — and this is the gate for the `D = P − C`
    /// arithmetic, which is the one line of the derivation that is easy to write with the wrong centre in it.
    #[test]
    fn a_shift_of_the_cell_moves_nothing() {
        let shift = [0.37, -0.22, 0.61];
        let cases = [
            (
                [0.0, 0.0, 0.0],
                [1, 0, 0],
                1.0,
                [0.30, 0.0, 0.0],
                [1, 0, 0],
                0.9,
            ),
            (
                [0.1, 0.2, 0.0],
                [0, 0, 1],
                7.0,
                [0.55, 0.0, 0.3],
                [1, 0, 1],
                1.1,
            ),
            (
                [0.0, 0.0, 0.0],
                [1, 1, 0],
                1.2,
                [0.40, 0.10, 0.0],
                [0, 1, 2],
                1.3,
            ),
        ];
        let mut worst = 0.0f64;
        for (ca, pa, aa, cb, pb, alpha) in cases {
            let c = [0.05, 0.05, 0.1];
            let mut moved = [[0.0; 3]; 3];
            for (slot, centre) in [ca, cb, c].iter().enumerate() {
                for (axis, value) in centre.iter().enumerate() {
                    moved[slot][axis] = *value + shift[axis];
                }
            }
            let a = primitive(ca, aa, pa);
            let b = primitive(cb, aa, pb);
            let here = screened_moment(&a, &b, c, alpha, QUADRATURE_ORDER);
            let there = screened_moment(
                &primitive(moved[0], aa, pa),
                &primitive(moved[1], aa, pb),
                moved[2],
                alpha,
                QUADRATURE_ORDER,
            );
            if fabs(here - there) > worst {
                worst = fabs(here - there);
            }
        }
        assert!(worst < 1e-14, "a shift moved the moment by {:.3e}", worst);
    }

    /// **`screened_nuclear` is [`nuclear`] plus the moment, and for two `s` functions that is [`screened_pair`].**
    /// This holds the composition — the sign, the `N_a N_b`, and the `K` that [`screened_moment`] deliberately does
    /// not carry — against a function gated by a different derivation. Forget `K` and the residue is 4.4 per cent;
    /// forget a norm and it is a factor of two; get the sign of the screen's subtraction backwards and it is the
    /// whole thing.
    #[test]
    fn the_screened_attraction_is_the_nuclear_one_plus_the_moment() {
        let charge = 1.0;
        let sets = [
            (
                1.0,
                [0.0, 0.0, 0.0],
                1.2,
                [0.30, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                0.9,
            ),
            (
                3.0,
                [0.0, 0.0, 0.0],
                0.5,
                [0.30, 0.0, 0.0],
                [0.4, 0.0, 0.2],
                2.2,
            ),
        ];
        let mut worst = 0.0f64;
        for (aa, ca, ab, cb, cc, alpha) in sets {
            let a = Primitive::s(ca, aa);
            let b = Primitive::s(cb, ab);
            let gamma = aa + ab;
            let mut separation = 0.0;
            let mut beta2 = 0.0;
            for (axis, left) in ca.iter().enumerate() {
                let delta = *left - cb[axis];
                separation += delta * delta;
                let p = (aa * *left + ab * cb[axis]) / gamma;
                let d = p - cc[axis];
                beta2 += d * d;
            }
            let beta = sqrt(beta2);
            let k = exp(-aa * ab / gamma * separation);
            let screened = screened_nuclear(&a, &b, charge, cc, alpha, QUADRATURE_ORDER);
            let expected = -charge
                * a.norm()
                * b.norm()
                * k
                * pow_of(PI / gamma, 1.5)
                * screened_pair(alpha, gamma, beta, QUADRATURE_ORDER);
            let residue = fabs(screened - expected) / fabs(expected);
            if residue > worst {
                worst = residue;
            }
        }
        assert!(
            worst < 1e-11,
            "the composition is off by {:.3e} from screened_pair",
            worst
        );
        // The unscreened end is `nuclear` itself: at α = 0 there is no screen and no new arithmetic.
        let a = Primitive::s([0.0, 0.0, 0.0], 1.0);
        let b = Primitive::s([0.30, 0.0, 0.0], 1.0);
        let still = screened_nuclear(&a, &b, charge, [0.0; 3], 0.0, QUADRATURE_ORDER);
        let plain = nuclear(&a, &b, charge, [0.0; 3]);
        assert!(
            fabs(still - plain) < 1e-15 * fabs(plain),
            "the α = 0 end is {:.15} against nuclear's {:.15}",
            still,
            plain
        );
    }
}
#[cfg(test)]
mod eri_tests {
    use super::*;

    /// One row of the reference table: four `s` primitives as `(centre, exponent)`, the screen, and the integral.
    struct Case {
        label: &'static str,
        a: ([f64; 3], f64),
        b: ([f64; 3], f64),
        c: ([f64; 3], f64),
        d: ([f64; 3], f64),
        alpha: f64,
        wanted: f64,
    }

    /// The three geometries the table and the reach test share, in the order they are used.
    fn cases() -> [Case; 3] {
        [
            Case {
                label: "overlapped",
                a: ([0.0, 0.0, 0.0], 0.9),
                b: ([0.2, 0.0, 0.0], 1.1),
                c: ([0.1, 0.3, 0.0], 0.7),
                d: ([0.5, 0.0, 0.2], 0.8),
                alpha: 1.0,
                wanted: 0.230_925_058_468_783_58,
            },
            Case {
                label: "separated",
                a: ([0.0, 0.0, 0.0], 1.4),
                b: ([0.3, 0.0, 0.0], 1.4),
                c: ([2.0, 0.0, 0.0], 1.0),
                d: ([2.4, 0.2, 0.0], 1.0),
                alpha: 1.0,
                wanted: 0.013_023_028_856_664_8,
            },
            Case {
                label: "tight",
                a: ([0.0, 0.0, 0.0], 12.0),
                b: ([0.05, 0.0, 0.0], 12.0),
                c: ([0.9, 0.0, 0.0], 9.0),
                d: ([0.95, 0.0, 0.0], 9.0),
                alpha: 2.5,
                wanted: 0.013_033_775_090_089_128,
            },
        ]
    }

    /// Shorthand for the four-primitive call, which is otherwise eight arguments of punctuation.
    fn screened(case: &Case, alpha: f64, order: usize) -> f64 {
        screened_eri(
            &Primitive::s(case.a.0, case.a.1),
            &Primitive::s(case.b.0, case.b.1),
            &Primitive::s(case.c.0, case.c.1),
            &Primitive::s(case.d.0, case.d.1),
            alpha,
            order,
        )
    }

    /// **The screened ERI against three routes that share nothing with it.**
    ///
    /// The number in each row was produced by, and agreed across, three separate computations: the `t`-integral
    /// above; a three-dimensional Gauss–Hermite over `r₁` of the density times [`screened_pair`], which eliminates
    /// the second centre analytically (48 nodes per axis, stable from 16 to 24); and a one-dimensional bipolar
    /// reduction that folds the six-dimensional integral to a radial quadrature with the inner integral closed —
    /// no `screened_pair`, no `t`, no cubature. Those three agree to between **5.5e−15** and **3.0e−14**, and the
    /// tree is held to 1e−11 against the second of them.
    #[test]
    fn the_screened_eri_is_three_routes_to_one_number() {
        let mut worst = 0.0f64;
        let mut worst_at = "";
        for case in cases() {
            let value = screened(&case, case.alpha, QUADRATURE_ORDER);
            let residue = fabs(value - case.wanted) / fabs(case.wanted);
            if residue > worst {
                worst = residue;
                worst_at = case.label;
            }
        }
        assert!(
            worst < 1e-11,
            "the {} case is off by {:.3e} from the Gauss–Hermite reference",
            worst_at,
            worst
        );
    }

    /// **The four indices may be permuted the way the physics says.** `(ab|cd) = (cd|ab)` holds for the definition
    /// and has to survive the split — the two pair exponents `γ` and `ρ` change roles across the `t` quadrature,
    /// and `(ba|dc)` reverses both Hermite expansions. Residues **9.6e−16, 4.3e−15, 5.1e−14**, gate 1e−12.
    #[test]
    fn the_screened_eri_does_not_know_which_pair_is_first() {
        let mut worst = 0.0f64;
        for case in cases() {
            let value = screened(&case, case.alpha, QUADRATURE_ORDER);
            let swapped = screened_eri(
                &Primitive::s(case.c.0, case.c.1),
                &Primitive::s(case.d.0, case.d.1),
                &Primitive::s(case.a.0, case.a.1),
                &Primitive::s(case.b.0, case.b.1),
                case.alpha,
                QUADRATURE_ORDER,
            );
            let reversed = screened_eri(
                &Primitive::s(case.b.0, case.b.1),
                &Primitive::s(case.a.0, case.a.1),
                &Primitive::s(case.d.0, case.d.1),
                &Primitive::s(case.c.0, case.c.1),
                case.alpha,
                QUADRATURE_ORDER,
            );
            let residue = fabs(value - swapped) / fabs(value);
            if residue > worst {
                worst = residue;
            }
            let residue = fabs(value - reversed) / fabs(value);
            if residue > worst {
                worst = residue;
            }
        }
        assert!(
            worst < 1e-12,
            "a permutation moved the integral by {:.3e}",
            worst
        );
    }

    /// **The order is measured, not inherited.** The `s`-pair kernel was measured at order 40 and that carried this
    /// far; here the same order against a twelve-times-finer rule (120) agrees to **9.6e−16, 3.0e−14, 5.1e−14**,
    /// gate 1e−11. The `t` integrand of a four-centre integral is narrower than the three-dimensional one it
    /// replaces, so this is the place a coarser order would have shown up first.
    #[test]
    fn the_t_quadrature_is_converged_at_the_module_order() {
        let mut worst = 0.0f64;
        for case in cases() {
            let coarse = screened(&case, case.alpha, QUADRATURE_ORDER);
            let fine = screened(&case, case.alpha, 120);
            let residue = fabs(coarse - fine) / fabs(coarse);
            if residue > worst {
                worst = residue;
            }
        }
        assert!(worst < 1e-11, "order 40 against 120 moved by {:.3e}", worst);
    }

    /// **What the screen swallows, and what it does not.** A tight pair at `α = 8` keeps **1.067e−4** of its
    /// unscreened integral and a diffuse one keeps **6.363e−3** — the same comparison of lengths the `s`-pair gate
    /// makes, one dimension up. Three things are asserted: every screened value is below the unscreened one (the
    /// screen can only remove attraction), the kept fraction falls as `α` rises, and the diffuse pair keeps more
    /// than the tight one at the same `α`.
    #[test]
    fn the_screen_swallows_a_tight_pair_and_not_a_diffuse_one() {
        let all = cases();
        let tight = &all[2];
        let diffuse = &all[0];
        let whole_tight = eri(
            &Primitive::s(tight.a.0, tight.a.1),
            &Primitive::s(tight.b.0, tight.b.1),
            &Primitive::s(tight.c.0, tight.c.1),
            &Primitive::s(tight.d.0, tight.d.1),
        );
        let whole_diffuse = eri(
            &Primitive::s(diffuse.a.0, diffuse.a.1),
            &Primitive::s(diffuse.b.0, diffuse.b.1),
            &Primitive::s(diffuse.c.0, diffuse.c.1),
            &Primitive::s(diffuse.d.0, diffuse.d.1),
        );
        let mut previous = fabs(whole_tight);
        for alpha in [1.0, 2.5, 8.0] {
            let kept = fabs(screened(tight, alpha, QUADRATURE_ORDER));
            assert!(
                kept < previous,
                "α = {} kept {:.3e}, above the previous",
                alpha,
                kept
            );
            previous = kept;
        }
        let tight_eight = fabs(screened(tight, 8.0, QUADRATURE_ORDER)) / fabs(whole_tight);
        let diffuse_eight = fabs(screened(diffuse, 8.0, QUADRATURE_ORDER)) / fabs(whole_diffuse);
        assert!(
            tight_eight < 3e-4,
            "a tight pair kept {:.3e} of its integral at α = 8",
            tight_eight
        );
        assert!(
            diffuse_eight > 3e-3,
            "a diffuse pair kept {:.3e} of its integral at α = 8",
            diffuse_eight
        );
    }
}

#[cfg(test)]
mod ewald_eri_tests {
    use super::tests::rock_salt;
    use super::*;

    /// The reference geometry of the split gate: four `s` primitives whose pair exponents are both `1.1`, so neither
    /// sum is favoured and the split has real work to move.
    fn reference() -> [Primitive; 4] {
        [
            Primitive::s([0.2, 0.0, 0.0], 0.6),
            Primitive::s([0.9, 0.3, 0.0], 0.5),
            Primitive::s([0.1, 1.1, 0.2], 0.7),
            Primitive::s([1.4, 1.2, 0.6], 0.4),
        ]
    }

    /// The derived cutoff rule, evaluated: `α_eff = (1/α² + 1/γ + 1/ρ)^{−1/2}`, `G` to `2α_eff√(ln 1/ε)` with
    /// `ε = 1e−18`, and `r` to `√(ln 1/ε)/α` plus two pair widths. These six triples are that rule at six splits, not
    /// a ladder tuned until the spread closed.
    const SPLITS: [(f64, i32, i32); 6] = [
        (0.6, 6, 4),
        (0.9, 5, 5),
        (1.2, 4, 5),
        (1.6, 4, 6),
        (2.2, 3, 6),
        (3.0, 3, 6),
    ];

    /// The `α → ∞` end written out from the definition: no screen, no quadrature, no image sum, no background. As `α`
    /// grows the real half and the background both vanish, leaving the reciprocal sum with its damping switched off.
    fn fourier_limit(a: &Primitive, b: &Primitive, c: &Primitive, d: &Primitive, side: f64) -> f64 {
        let gamma = a.alpha + b.alpha;
        let rho = c.alpha + d.alpha;
        let mut p = [0.0; 3];
        let mut q = [0.0; 3];
        let mut separation_ab = 0.0;
        let mut separation_cd = 0.0;
        for axis in 0..3 {
            p[axis] = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
            q[axis] = (c.alpha * c.centre[axis] + d.alpha * d.centre[axis]) / rho;
            let left = a.centre[axis] - b.centre[axis];
            separation_ab += left * left;
            let right = c.centre[axis] - d.centre[axis];
            separation_cd += right * right;
        }
        let charge_ab = a.norm()
            * b.norm()
            * exp(-a.alpha * b.alpha / gamma * separation_ab)
            * pow_of(PI / gamma, 1.5);
        let charge_cd = c.norm()
            * d.norm()
            * exp(-c.alpha * d.alpha / rho * separation_cd)
            * pow_of(PI / rho, 1.5);
        let mut sum = 0.0;
        for mx in -12..=12 {
            for my in -12..=12 {
                for mz in -12..=12 {
                    if mx == 0 && my == 0 && mz == 0 {
                        continue;
                    }
                    let mut g2 = 0.0;
                    let mut phase = 0.0;
                    for (axis, m) in [mx, my, mz].iter().enumerate() {
                        let g = 2.0 * PI * *m as f64 / side;
                        g2 += g * g;
                        phase += g * (p[axis] - q[axis]);
                    }
                    sum += exp(-g2 / (4.0 * gamma)) * exp(-g2 / (4.0 * rho)) * cos_of(phase) / g2;
                }
            }
        }
        4.0 * PI / (side * side * side) * charge_ab * charge_cd * sum
    }

    /// **The split does not matter, and the `G = 0` term is what makes that true.**
    ///
    /// Six splits from `α = 0.6` to `3.0` move 0.17 of the integral from real space into reciprocal space, and the
    /// totals agree to **4.5e−14** on 0.0175 — gate 1e−12. They also sit within **3.0e−14** of [`fourier_limit`],
    /// which is the same number by an arithmetic that shares nothing with them: no `erfc`, no quadrature, no images,
    /// no background. The last assertion is the one that stops this being a coincidence — with `background` dropped,
    /// the same six runs spread by **1.4e−1**, so a function that lost the term could not pass the first assertion.
    #[test]
    fn the_split_does_not_matter() {
        let [a, b, c, d] = reference();
        let limit = fourier_limit(&a, &b, &c, &d, 3.0);
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        let mut bare_lowest = f64::INFINITY;
        let mut bare_highest = f64::NEG_INFINITY;
        let mut worst_from_limit = 0.0f64;
        for (alpha, images, harmonics) in SPLITS {
            let split = Split {
                alpha,
                images,
                harmonics,
                order: 160,
            };
            let piece = ewald_eri(&a, &b, &c, &d, 3.0, split).expect("a positive side and split");
            let total = piece.total();
            let bare = piece.real + piece.reciprocal;
            if total < lowest {
                lowest = total;
            }
            if total > highest {
                highest = total;
            }
            if bare < bare_lowest {
                bare_lowest = bare;
            }
            if bare > bare_highest {
                bare_highest = bare;
            }
            let from_limit = fabs(total - limit);
            if from_limit > worst_from_limit {
                worst_from_limit = from_limit;
            }
        }
        assert!(
            highest - lowest < 1e-12,
            "the six splits span {:.3e} on {:.15}",
            highest - lowest,
            highest
        );
        assert!(
            worst_from_limit < 1e-12,
            "the furthest split is {:.3e} from the Fourier limit {:.15}",
            worst_from_limit,
            limit
        );
        assert!(
            bare_highest - bare_lowest > 1e-3,
            "without the G = 0 term the splits span only {:.3e}",
            bare_highest - bare_lowest
        );
    }

    /// **The real half is [`screened_eri`] itself, summed over the images** — the split's short-ranged piece has no
    /// arithmetic of its own, and that is a bit-for-bit claim rather than a tolerance: both loops add the same terms in
    /// the same order, so `to_bits` has to agree. This is what keeps the only unproven arithmetic in [`ewald_eri`] the
    /// reciprocal sum, which the test above anchors from outside.
    #[test]
    fn the_real_half_is_the_screened_integral_over_the_images() {
        let [a, b, c, d] = reference();
        let split = Split {
            alpha: 1.6,
            images: 4,
            harmonics: 6,
            order: 160,
        };
        let piece = ewald_eri(&a, &b, &c, &d, 3.0, split).expect("a positive side and split");
        let real = piece.real;
        let mut sum = 0.0;
        for nx in -4..=4 {
            for ny in -4..=4 {
                for nz in -4..=4 {
                    let image_c = translated(&c, [nx, ny, nz], 3.0);
                    let image_d = translated(&d, [nx, ny, nz], 3.0);
                    sum += screened_eri(&a, &b, &image_c, &image_d, 1.6, 160);
                }
            }
        }
        assert_eq!(
            real.to_bits(),
            sum.to_bits(),
            "the real half is {:.17} against screened_eri's {:.17}",
            real,
            sum
        );
    }

    /// **The lattice acceptance test: two routes to the Hartree potential of rock salt that share no arithmetic.**
    ///
    /// A pair of exponent 3000 sits at `(0.15, 0.05, 0.05)` — 0.166 bohr from the nearest site and far enough from all
    /// eight that a second pair of the same exponent is a delta function there to better than `e^{−27}`. Route A sums
    /// [`ewald_eri`] over the sites, weighted by charge: four-centre Gaussian integrals, a `t` quadrature and a
    /// background. Route B is [`ewald_pair_potential`], which never builds a four-centre integral and integrates the
    /// point charge out analytically instead. They agree to **9.3e−15** on 2.5166 — gate 1e−13 — and the value is
    /// stable to **2.7e−14** across `α = 1.6, 2.4, 3.0, 6.0`, so the agreement is not one split landing on another.
    ///
    /// The plain unscreened sum over sixteen shells gives `2.516 625 444 710`, **1.7e−8** away: that is the width of
    /// the probing pair and not a residue, the same order as the 6.8e−8 this module already records for sixteen shells
    /// against a point lattice. The frozen value below is the two Ewald routes' number, not one route's: it was
    /// produced independently by the `t`-quadrature and by the analytic point-charge reduction before either was
    /// written here.
    #[test]
    fn the_lattice_sum_agrees_with_the_point_charge_route() {
        let side = 1.0;
        let centre = [0.15, 0.05, 0.05];
        let pair = Primitive::s(centre, 1500.0);
        let sites = rock_salt();
        let split = Split {
            alpha: 1.6,
            images: 6,
            harmonics: 5,
            order: 64,
        };
        let mut four_centre = 0.0;
        for site in &sites {
            let at = [site.at[0] * side, site.at[1] * side, site.at[2] * side];
            let probe = Primitive::s(at, 1500.0);
            let piece = ewald_eri(&pair, &pair, &probe, &probe, side, split)
                .expect("a positive side and split")
                .total();
            four_centre += site.charge * piece;
        }
        let point_charge =
            -ewald_pair_potential(centre, 3000.0, &sites, side, split).expect("neutral rock salt");
        assert!(
            fabs(four_centre - point_charge) < 1e-13,
            "the four-centre route gives {:.15} and the point-charge route {:.15}",
            four_centre,
            point_charge
        );
        assert!(
            fabs(four_centre - 2.516_625_427_633_998) < 1e-11,
            "the lattice potential is {:.15}, not 2.516 625 427 634",
            four_centre
        );
    }

    /// **A split the sums cannot be taken with is refused**, the same three ways [`ewald`] refuses them — a side or an
    /// `α` that is not positive, and a cutoff below one image.
    #[test]
    fn a_broken_split_is_refused() {
        let [a, b, c, d] = reference();
        let good = Split {
            alpha: 1.6,
            images: 4,
            harmonics: 6,
            order: 160,
        };
        assert_eq!(
            ewald_eri(&a, &b, &c, &d, 0.0, good).err(),
            Some(EwaldError::Split {
                side: 0.0,
                alpha: 1.6
            })
        );
        let no_alpha = Split { alpha: 0.0, ..good };
        assert_eq!(
            ewald_eri(&a, &b, &c, &d, 3.0, no_alpha).err(),
            Some(EwaldError::Split {
                side: 3.0,
                alpha: 0.0
            })
        );
        let no_images = Split { images: 0, ..good };
        assert_eq!(
            ewald_eri(&a, &b, &c, &d, 3.0, no_images).err(),
            Some(EwaldError::NoImages)
        );
    }

    /// **A `p` pair is carried, and it is the derivative of the `s` value it replaces.** This test used to be the
    /// refusal: a `p` on either side was rejected in [`screened_eri`]'s words, because the reciprocal sum was written
    /// with the `s` pair's transform. B3.16 carries it, so the same `p` is gated here against the route it has to
    /// match — the centre derivative of the four-`s` value in the same cell, so the reciprocal discretisation cancels
    /// between the two sides instead of limiting the gate.
    #[test]
    fn a_p_pair_is_carried() {
        let [a, b, c, d] = reference();
        let split = Split {
            alpha: 1.6,
            images: 4,
            harmonics: 6,
            order: 160,
        };
        let step = 1e-5;
        let moved = |delta: f64| {
            let mut centre = d.centre;
            centre[0] += delta;
            let mut four = [a, b, c, d];
            four[3] = Primitive::s(centre, d.alpha);
            ewald_eri(&four[0], &four[1], &four[2], &four[3], 3.0, split)
                .expect("a positive side and split")
                .total()
        };
        let coarse = (moved(step) - moved(-step)) / (2.0 * step);
        let fine = (moved(0.5 * step) - moved(-0.5 * step)) / step;
        let route = (4.0 * fine - coarse) / 3.0 / sqrt(d.alpha);
        let p = Primitive::p(d.centre, d.alpha, 0);
        let got = ewald_eri(&a, &b, &c, &p, 3.0, split)
            .expect("a positive side and split")
            .total();
        let residue = fabs(got - route);
        // Same floor as the module below: a `1e−5` difference of a cell total.
        assert!(
            residue < 1e-9,
            "p_x on the fourth is {:+.15} against the derivative route's {:+.15}",
            got,
            route
        );
    }
}

#[cfg(test)]
mod angular_eri_tests {
    use super::*;

    /// The geometry every row shares: four centres, no symmetry, and pair exponents that favour neither sum.
    const GEOMETRY: [([f64; 3], f64); 4] = [
        ([0.1, -0.2, 0.3], 0.9),
        ([0.8, 0.35, -0.15], 1.1),
        ([-0.3, 0.7, 0.5], 0.75),
        ([1.2, -0.4, 0.9], 0.55),
    ];
    const ALPHA: f64 = 0.8;

    /// A primitive on the geometry's `index`th centre, `s` unless a `(angular, component)` is given.
    fn shell(index: usize, component: Component) -> Primitive {
        let (centre, alpha) = GEOMETRY[index];
        match component {
            None => Primitive::s(centre, alpha),
            Some((angular, which)) => Primitive::component(centre, alpha, angular, which),
        }
    }

    /// One angular component: `None` for `s`, `(angular, component)` otherwise, in [`Primitive::component`]'s order.
    type Component = Option<(u8, usize)>;

    /// One row of the table: the component on the first pair's `a` (index 0) and on the second pair's `d` (index 3),
    /// and the screen's contribution `eri − screened_eri` as the independent route measured it.
    ///
    /// **These numbers caught a bug, and it was not in this file.** The route they came from shares this file's
    /// arithmetic with nothing — but it did share the normalisation of a `d` primitive with the second route used to
    /// check it, and that transcription read `(2n−1)!!` as "the odd numbers up to `n`", which gives 1 where the answer
    /// is 3. Both routes were wrong by the same `√3` on exactly the components with an exponent of 2 in one axis, and
    /// agreed with each other to 1e−12 while disagreeing with the repo by 73 %. Every row whose exponents are all at
    /// most 1 was untouched to the last digit, which is what made the pattern unmistakable; the six rows below that
    /// carry `xx` or `yy` are the corrected ones. A gate is only as independent as the pieces it does not share.
    type Row = (&'static str, Component, Component, f64);

    const ROWS: [Row; 11] = [
        ("s / s", None, None, 0.120_649_819_623_442),
        ("p_x / s", Some((1, 0)), None, 0.086_185_905_224_733),
        ("d_xy / s", Some((2, 3)), None, 0.050_665_417_225_531),
        ("s / p_z", None, Some((1, 2)), -0.050_900_280_119_611),
        (
            "p_x / p_y",
            Some((1, 0)),
            Some((1, 1)),
            0.079_683_978_398_198,
        ),
        (
            "d_xx / p_z",
            Some((2, 0)),
            Some((1, 2)),
            -0.039_611_036_209_419,
        ),
        (
            "d_xy / d_xx",
            Some((2, 3)),
            Some((2, 0)),
            0.062_966_162_640_819,
        ),
        ("d_xx / s", Some((2, 0)), None, 0.094_706_452_251_712),
        ("s / d_xx", None, Some((2, 0)), 0.165_153_843_190_722),
        ("d_yy / s", Some((2, 1)), None, 0.083_251_749_717_654),
        ("s / d_yy", None, Some((2, 1)), 0.113_330_925_465_960),
    ];

    /// The screen's contribution for one row, in the only way the API exposes it: the exact [`eri`] less the screened
    /// value. Nothing cancels badly — the two halves are the same order here — and the subtraction is exact arithmetic
    /// on values this module owns.
    fn screen(component_a: Component, component_d: Component) -> f64 {
        let a = shell(0, component_a);
        let b = shell(1, None);
        let c = shell(2, None);
        let d = shell(3, component_d);
        eri(&a, &b, &c, &d) - screened_eri(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER)
    }

    /// **The components are what their names say.** [`Primitive::component`]'s order is `xx, yy, zz, xy, xz, yz`, and
    /// every row below is indexed by it: a `d_xy` that was really a `d_yz` would agree with the derivative route
    /// wherever it was checked in the same convention, so the order is worth pinning on its own.
    #[test]
    fn the_components_are_what_their_names_say() {
        let centre = [0.0; 3];
        let powers = |angular: u8, which: usize| {
            let primitive = Primitive::component(centre, 1.0, angular, which);
            [primitive.i, primitive.j, primitive.k]
        };
        assert_eq!(powers(1, 0), [1, 0, 0]);
        assert_eq!(powers(1, 1), [0, 1, 0]);
        assert_eq!(powers(1, 2), [0, 0, 1]);
        let expected = [
            [2, 0, 0],
            [0, 2, 0],
            [0, 0, 2],
            [1, 1, 0],
            [1, 0, 1],
            [0, 1, 1],
        ];
        for (which, want) in expected.iter().enumerate() {
            assert_eq!(powers(2, which), *want, "d component {}", which);
        }
    }

    /// **`J(t, u)` is a two-dimensional integral, and a two-dimensional rule says so.** Gauss–Legendre on a finite box
    /// (the Gaussian is `e^{−81}` at the edge) for every `(t, u)` up to `(2, 2)` on three parameter sets. This is the
    /// gate on the new arithmetic itself; the assembly around it is gated below and in `the_screen_carries_p_and_d`.
    #[test]
    fn the_pair_moment_is_two_quadratures() {
        let order = 200;
        let mut nodes = [0.0; MAX_QUADRATURE];
        let mut weights = [0.0; MAX_QUADRATURE];
        gauss_legendre(order, &mut nodes, &mut weights);
        let mut worst = 0.0f64;
        for (gamma, rho, c, delta) in [
            (1.1, 1.3, 0.37, 0.42),
            (2.0, 0.7, 1.9, -0.8),
            (0.6, 2.4, 0.05, 1.1),
        ] {
            let mut table = [[0.0; MAX_PAIR_MOMENT + 1]; MAX_PAIR_MOMENT + 1];
            let (det, form) = pair_moment_table(2, 2, gamma, rho, c, &mut table);
            for t in 0..=2 {
                for u in 0..=2 {
                    let got = pair_axis_moment(t, u, c, delta, &table, form, det);
                    let mut want = 0.0;
                    for (first, weight_one) in nodes.iter().zip(weights.iter()).take(order) {
                        let x = 9.0 * *first;
                        let wx = 9.0 * *weight_one;
                        for (second, weight_two) in nodes.iter().zip(weights.iter()).take(order) {
                            let y = 9.0 * *second;
                            let wy = 9.0 * *weight_two;
                            let coupling = x - y + delta;
                            want += wx
                                * wy
                                * integer_power(x, t as u32)
                                * integer_power(y, u as u32)
                                * exp(-gamma * x * x - rho * y * y - c * coupling * coupling);
                        }
                    }
                    let residue = fabs(got - want) / fabs(want);
                    if residue > worst {
                        worst = residue;
                    }
                }
            }
        }
        assert!(
            worst < 1e-12,
            "the pair moment is {:.3e} from a two-dimensional rule",
            worst
        );
    }

    /// **The screen carries `p` and `d` on either pair, and every row is a number from somewhere else.**
    ///
    /// Each row was produced independently by a three-dimensional Gauss–Legendre quadrature of the pair density
    /// against [`screened_moment`] — the one-centre moment this file already gates, which eliminates the second centre
    /// analytically and shares no arithmetic with [`pair_axis_moment`] (a two-centre moment in the separation) at all.
    /// The two agree to between **1.1e−13 and 1.2e−12** across the rows, including both-angular `d`–`p`; the `s` row
    /// has a third route in the closed form, and `a_p_is_a_derivative_of_an_s` and `a_d_is_a_second_derivative` close
    /// the other two ends.
    ///
    /// The last four rows put an exponent of 2 on one pair only — `xx` and `yy` on `ab`, then `cd` — because that is
    /// where the two pairs' arithmetic differs from the `s` and `p` cases: a count of three is the first that reads
    /// `M₂₀` or `M₀₂` at all, and the first that exercises the normalisation's `(2n−1)!!`. Nothing smaller can tell
    /// the two apart.
    fn check_row(row: Row) {
        let (label, component_a, component_d, frozen) = row;
        let got = screen(component_a, component_d);
        assert!(
            fabs(got - frozen) < 1e-11,
            "{} is {:+.15} against the frozen {:+.15}",
            label,
            got,
            frozen
        );
    }

    #[test]
    fn the_s_row_matches_its_frozen_value() {
        check_row(ROWS[0]);
    }

    #[test]
    fn the_p_x_row_matches_its_frozen_value() {
        check_row(ROWS[1]);
    }

    #[test]
    fn the_d_xy_row_matches_its_frozen_value() {
        check_row(ROWS[2]);
    }

    #[test]
    fn the_s_over_p_z_row_matches_its_frozen_value() {
        check_row(ROWS[3]);
    }

    #[test]
    fn the_p_x_over_p_y_row_matches_its_frozen_value() {
        check_row(ROWS[4]);
    }

    #[test]
    fn the_d_xx_over_p_z_row_matches_its_frozen_value() {
        check_row(ROWS[5]);
    }

    #[test]
    fn the_d_xy_over_d_xx_row_matches_its_frozen_value() {
        check_row(ROWS[6]);
    }

    #[test]
    fn the_d_xx_row_matches_its_frozen_value() {
        check_row(ROWS[7]);
    }

    #[test]
    fn the_s_over_d_xx_row_matches_its_frozen_value() {
        check_row(ROWS[8]);
    }

    #[test]
    fn the_d_yy_row_matches_its_frozen_value() {
        check_row(ROWS[9]);
    }

    #[test]
    fn the_s_over_d_yy_row_matches_its_frozen_value() {
        check_row(ROWS[10]);
    }

    /// **Four `s` primitives take the closed form, and the general path agrees with it** — the two paths cannot drift
    /// apart without this failing. The residue is the last bits of two different arrangements of the same algebra:
    /// the closed form's `σ² = ρt²/(ρ+t²)` and the general path's `det A = γρ + c(γ+ρ)` are the same quantity.
    #[test]
    fn the_s_case_is_the_closed_form() {
        let a = shell(0, None);
        let b = shell(1, None);
        let c = shell(2, None);
        let d = shell(3, None);
        let closed = screened_eri(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER);
        let general = screened_eri_general(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER);
        assert!(
            fabs(general - closed) < 1e-15 * fabs(closed),
            "the general path gives {:.17} against the closed form's {:.17}",
            general,
            closed
        );
    }

    /// The four-`s` integral with the first centre moved along one axis — what the derivative route differentiates.
    fn moved(axis: usize, delta: f64) -> f64 {
        let (centre, alpha) = GEOMETRY[0];
        let mut shifted = centre;
        shifted[axis] += delta;
        screened_eri(
            &Primitive::s(shifted, alpha),
            &shell(1, None),
            &shell(2, None),
            &shell(3, None),
            ALPHA,
            QUADRATURE_ORDER,
        )
    }

    /// **A `p` on the first centre is a derivative of the `s` integral**, `(a_p b|cd) = (1/√α) ∂/∂A (a b|cd)`, which
    /// is arithmetic that shares nothing with the monomial expansion: it differentiates the closed form the row above
    /// already holds to its own gate. Central differences at two step sizes, Richardson to cancel the `h²` term.
    #[test]
    fn a_p_is_a_derivative_of_an_s() {
        let alpha = GEOMETRY[0].1;
        for (axis, component) in [(0usize, 0usize), (1, 1), (2, 2)] {
            let step = 1e-4;
            let coarse = (moved(axis, step) - moved(axis, -step)) / (2.0 * step) / sqrt(alpha);
            let fine = (moved(axis, 0.5 * step) - moved(axis, -0.5 * step)) / step / sqrt(alpha);
            let route = (4.0 * fine - coarse) / 3.0;
            let value = screened_eri(
                &shell(0, Some((1, component))),
                &shell(1, None),
                &shell(2, None),
                &shell(3, None),
                ALPHA,
                QUADRATURE_ORDER,
            );
            assert!(
                fabs(value - route) < 1e-10,
                "p_{} is {:.15} against the derivative route's {:.15}",
                ["x", "y", "z"][component],
                value,
                route
            );
        }
    }

    /// **A `d` is a second derivative**, with the `(2α)` term the second derivative of a Gaussian brings: with
    /// `N_d/N_s = 4α/√(odd double factorials)`, `(a_dxx b|cd) = N_d/(4α²N_s)[∂²/∂A_x² + 2α](a b|cd)`, and the mixed
    /// component is one corner difference divided by `α`. Gate 1e−6: a second difference of a closed form is worth
    /// about six digits, and the row above is the sharp gate on the same machinery.
    #[test]
    fn a_d_is_a_second_derivative() {
        let alpha = GEOMETRY[0].1;
        let step = 3e-4;
        let second = (moved(0, step) - 2.0 * moved(0, 0.0) + moved(0, -step)) / (step * step);
        let ratio = shell(0, Some((2, 0))).norm() / shell(0, None).norm();
        let route = ratio / (4.0 * alpha * alpha) * (second + 2.0 * alpha * moved(0, 0.0));
        let value = screened_eri(
            &shell(0, Some((2, 0))),
            &shell(1, None),
            &shell(2, None),
            &shell(3, None),
            ALPHA,
            QUADRATURE_ORDER,
        );
        assert!(
            fabs(value - route) < 1e-6,
            "d_xx is {:.15} against the second-derivative route's {:.15}",
            value,
            route
        );
        let mixed = moved_pair(step) / (4.0 * step * step) / alpha;
        let mixed_value = screened_eri(
            &shell(0, Some((2, 3))),
            &shell(1, None),
            &shell(2, None),
            &shell(3, None),
            ALPHA,
            QUADRATURE_ORDER,
        );
        assert!(
            fabs(mixed_value - mixed) < 1e-6,
            "d_xy is {:.15} against the corner route's {:.15}",
            mixed_value,
            mixed
        );
    }

    /// The `x`-then-`y` corner combination for the mixed derivative, with the first centre moved in both.
    fn moved_pair(delta: f64) -> f64 {
        let (centre, alpha) = GEOMETRY[0];
        let corner = |dx: f64, dy: f64| {
            let mut shifted = centre;
            shifted[0] += dx;
            shifted[1] += dy;
            screened_eri(
                &Primitive::s(shifted, alpha),
                &shell(1, None),
                &shell(2, None),
                &shell(3, None),
                ALPHA,
                QUADRATURE_ORDER,
            )
        };
        corner(delta, delta) - corner(delta, -delta) - corner(-delta, delta)
            + corner(-delta, -delta)
    }

    /// **`(ab|cd) = (cd|ab)`, with the angular momentum wherever it is.** The monomial expansion runs over both pairs
    /// and the per-axis moment is symmetric under exchanging them with `Δ → −Δ`, so the two orderings must agree;
    /// nothing in the code enforces it, which is what makes the check worth taking.
    #[test]
    fn the_two_pairs_may_be_swapped() {
        for (label, component_a, _, _) in ROWS {
            if component_a.is_none() {
                continue;
            }
            let a = shell(0, component_a);
            let b = shell(1, None);
            let c = shell(2, None);
            let d = shell(3, None);
            let first = screened_eri(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER);
            let second = screened_eri(&c, &d, &a, &b, ALPHA, QUADRATURE_ORDER);
            assert!(
                fabs(first - second) < 1e-12 * fabs(first),
                "{} with the pairs exchanged: {:.17} against {:.17}",
                label,
                first,
                second
            );
        }
    }

    /// **Moving all four centres together changes nothing**, which is the invariance a monomial expansion about a
    /// merged centre is easiest to get wrong: the expansion coefficients move, the merged centre moves, and only the
    /// differences may survive.
    #[test]
    fn translating_every_centre_changes_nothing() {
        let shift = [0.37, -0.21, 0.14];
        let move_centre = |index: usize, component: Component| {
            let (centre, alpha) = GEOMETRY[index];
            let shifted = [
                centre[0] + shift[0],
                centre[1] + shift[1],
                centre[2] + shift[2],
            ];
            match component {
                None => Primitive::s(shifted, alpha),
                Some((angular, which)) => Primitive::component(shifted, alpha, angular, which),
            }
        };
        for (label, component_a, component_d, _) in ROWS {
            let here = screen(component_a, component_d);
            let there = screen_moved(&move_centre, component_a, component_d);
            assert!(
                fabs(here - there) < 1e-12 * fabs(here),
                "{} moved: {:.17} against {:.17}",
                label,
                here,
                there
            );
        }
    }

    /// The screen's contribution with every centre translated, for [`translating_every_centre_changes_nothing`].
    fn screen_moved(
        move_centre: &dyn Fn(usize, Component) -> Primitive,
        component_a: Component,
        component_d: Component,
    ) -> f64 {
        let a = move_centre(0, component_a);
        let b = move_centre(1, None);
        let c = move_centre(2, None);
        let d = move_centre(3, component_d);
        eri(&a, &b, &c, &d) - screened_eri(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER)
    }

    /// **`α = 0` is [`eri`] exactly**, for angular momentum as for `s`: the screen removes nothing and the general
    /// path returns the unscreened half untouched.
    #[test]
    fn alpha_zero_is_eri() {
        for (label, component_a, component_d, _) in ROWS {
            let a = shell(0, component_a);
            let b = shell(1, None);
            let c = shell(2, None);
            let d = shell(3, component_d);
            let whole = eri(&a, &b, &c, &d);
            for alpha in [0.0, -1.0] {
                let got = screened_eri(&a, &b, &c, &d, alpha, QUADRATURE_ORDER);
                assert_eq!(
                    got.to_bits(),
                    whole.to_bits(),
                    "{} at α = {} gives {:.17} against eri's {:.17}",
                    label,
                    alpha,
                    got,
                    whole
                );
            }
        }
    }
}

#[cfg(test)]
mod angular_ewald_tests {
    use super::*;

    /// Four centres with nothing symmetric about them, `γ = 2.0` and `ρ = 1.3`, so neither sum is favoured.
    const GEOMETRY: [([f64; 3], f64); 4] = [
        ([0.1, -0.2, 0.3], 0.9),
        ([0.8, 0.35, -0.15], 1.1),
        ([-0.3, 0.7, 0.5], 0.75),
        ([1.2, -0.4, 0.9], 0.55),
    ];
    const SIDE: f64 = 3.0;

    /// One angular component: `None` for `s`, `(angular, component)` otherwise, in [`Primitive::component`]'s order.
    type Component = Option<(u8, usize)>;

    /// The derived cutoff rule of B3.14 evaluated for *this* geometry's pair exponents: the harmonics from
    /// `α_eff = (1/α² + 1/γ + 1/ρ)^{−1/2}`, the images from `√(ln 1/ε)/α` plus two pair widths. The quadrature order
    /// follows the same idea —
    /// `≈ 40` nodes per unit of `α` — because its rule is the fixed interval `[0, α]`.
    const SPLITS: [(f64, i32, i32); 4] = [(0.7, 4, 4), (1.0, 3, 5), (1.5, 3, 5), (2.2, 2, 6)];

    fn split(alpha: f64, images: i32, harmonics: i32) -> Split {
        let order = if alpha > 1.0 {
            (40.0 * alpha) as usize
        } else {
            QUADRATURE_ORDER
        };
        Split {
            alpha,
            images,
            harmonics,
            order,
        }
    }

    /// The four reference primitives, shifted together, with an optional component on the first and on the fourth.
    fn row(offset: [f64; 3], first: Component, fourth: Component) -> [Primitive; 4] {
        let build = |index: usize, component: Component| {
            let (centre, alpha) = GEOMETRY[index];
            let moved = [
                centre[0] + offset[0],
                centre[1] + offset[1],
                centre[2] + offset[2],
            ];
            match component {
                None => Primitive::s(moved, alpha),
                Some((angular, which)) => Primitive::component(moved, alpha, angular, which),
            }
        };
        [
            build(0, first),
            build(1, None),
            build(2, None),
            build(3, fourth),
        ]
    }

    /// The same row with one centre moved along one axis: what the derivative routes differentiate.
    fn displaced(which: usize, axis: usize, delta: f64) -> [Primitive; 4] {
        let (centre, alpha) = GEOMETRY[which];
        let mut shifted = centre;
        shifted[axis] += delta;
        let mut four = row([0.0; 3], None, None);
        four[which] = Primitive::s(shifted, alpha);
        four
    }

    fn evaluate(four: &[Primitive; 4], split: Split) -> f64 {
        ewald_eri(&four[0], &four[1], &four[2], &four[3], SIDE, split)
            .expect("a positive side and split")
            .total()
    }

    /// **The per-axis transform is an integral.** [`pair_shape`] divides `Σ c_n ∫xⁿe^{−γx²}e^{igx}dx` by its own
    /// `G = 0` value, so a Gauss–Legendre rule over the same sum holds it — the gate B3.15 used on the moment, one
    /// dimension down, with the Hermite polynomial in the place of the recursion.
    #[test]
    fn the_per_axis_transform_is_a_quadrature() {
        let (centre_a, alpha_a) = GEOMETRY[0];
        let (centre_b, alpha_b) = GEOMETRY[1];
        let gamma = alpha_a + alpha_b;
        let merged = (alpha_a * centre_a[0] + alpha_b * centre_b[0]) / gamma;
        let mut coefficients = [0.0; MAX_MOMENT + 1];
        let count = pair_monomials(
            1,
            1,
            merged - centre_a[0],
            merged - centre_b[0],
            &mut coefficients,
        );
        let order = 240;
        let mut nodes = [0.0; MAX_QUADRATURE];
        let mut weights = [0.0; MAX_QUADRATURE];
        gauss_legendre(order, &mut nodes, &mut weights);
        let span = 9.0 / sqrt(gamma);
        let mut worst = 0.0f64;
        for g in [0.0, 0.7, -1.9, 2.6] {
            let mut re = 0.0;
            let mut im = 0.0;
            for (node, weight) in nodes.iter().zip(weights.iter()).take(order) {
                let x = span * *node;
                let mut series = 0.0;
                for (n, coefficient) in coefficients.iter().take(count).enumerate() {
                    series += coefficient * integer_power(x, n as u32);
                }
                let weighted = exp(-gamma * x * x) * span * *weight * series;
                re += weighted * cos_of(g * x);
                im += weighted * sin_of(g * x);
            }
            let normalisation = sqrt(PI / gamma) * exp(-g * g / (4.0 * gamma));
            let (shape_re, shape_im) = pair_shape(count, &coefficients, gamma, g);
            let residue = fabs(shape_re - re / normalisation) + fabs(shape_im - im / normalisation);
            if residue > worst {
                worst = residue;
            }
        }
        assert!(
            worst < 1e-12,
            "the per-axis transform is {:.3e} from its own quadrature",
            worst
        );
    }

    /// **A `p` is a centre derivative of the `s` integral inside the cell, too.** The periodic integral is a function
    /// of the centres like any other, so `(1/√α)∂/∂A` of the four-`s` Ewald value must be the `p` value — and both
    /// sides see the *same* `G` vectors, so the reciprocal sum's discretisation error cancels instead of limiting the
    /// gate. One centre at a time, Richardson to cancel the `h²` term.
    #[test]
    fn a_p_is_the_derivative_of_an_s_in_the_cell() {
        let split = split(1.0, 3, 5);
        let step = 1e-5;
        for (which, axis) in [
            (0usize, 0usize),
            (0, 1),
            (0, 2),
            (1, 0),
            (2, 2),
            (3, 0),
            (3, 2),
        ] {
            let coarse = (evaluate(&displaced(which, axis, step), split)
                - evaluate(&displaced(which, axis, -step), split))
                / (2.0 * step);
            let fine = (evaluate(&displaced(which, axis, 0.5 * step), split)
                - evaluate(&displaced(which, axis, -0.5 * step), split))
                / step;
            let exponent = GEOMETRY[which].1;
            let route = (4.0 * fine - coarse) / 3.0 / sqrt(exponent);
            let mut four = row([0.0; 3], None, None);
            let (centre, alpha) = GEOMETRY[which];
            four[which] = Primitive::component(centre, alpha, 1, axis);
            let got = evaluate(&four, split);
            let residue = fabs(got - route);
            // The floor is the difference itself, not the arithmetic: `h = 1e−5` against a cell total of order
            // `1e−2` carries `1e−16/h` through the subtraction and the sums' own rounding on top, which the
            // prototype measured at 3.3e−10 on this exact route. The value is ~0.015, so the gate is ~7e−8 of it.
            assert!(
                residue < 1e-9,
                "component {} on primitive {} is {:+.15} against the derivative route's {:+.15}",
                axis,
                which,
                got,
                route
            );
        }
    }

    /// **A `d` is a second derivative in the cell**, with the `2α` that a second derivative of a Gaussian brings, and
    /// `N_d/N_s = 4α/√(odd double factorials)`. Gate 1e−7: a second difference is worth six or seven digits, and the
    /// `p` gate above is the sharp one on the same machinery.
    #[test]
    fn a_d_is_a_second_derivative_in_the_cell() {
        let split = split(1.0, 3, 5);
        let step = 3e-4;
        for (which, axis) in [(0usize, 0usize), (0, 1), (3, 2)] {
            let exponent = GEOMETRY[which].1;
            let centre_value = evaluate(&displaced(which, axis, 0.0), split);
            let second = (evaluate(&displaced(which, axis, step), split) - 2.0 * centre_value
                + evaluate(&displaced(which, axis, -step), split))
                / (step * step);
            let (centre, alpha) = GEOMETRY[which];
            let component = Primitive::component(centre, alpha, 2, axis);
            let ratio = component.norm() / Primitive::s(centre, alpha).norm();
            let route =
                ratio / (4.0 * exponent * exponent) * (second + 2.0 * exponent * centre_value);
            let mut four = row([0.0; 3], None, None);
            four[which] = component;
            let got = evaluate(&four, split);
            assert!(
                fabs(got - route) < 1e-7,
                "d_{} on primitive {} is {:+.15} against the second-derivative route's {:+.15}",
                ["xx", "yy", "zz"][axis],
                which,
                got,
                route
            );
        }
    }

    /// **The split does not matter with angular momentum either**, which is the statement that the three halves are
    /// complements. The Hermite factor rides along inside the reciprocal sum and the `G = 0` term generalises with it,
    /// so a `background` taken over from the `s` case unchanged — `A_ab A_cd` where `T(0)` belongs — shows up here and
    /// nowhere else: the reciprocal and real halves are individually `α`-dependent.
    #[test]
    fn the_split_does_not_matter_for_an_angular_pair() {
        let four = row([0.0; 3], Some((1, 0)), Some((2, 3)));
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for (alpha, images, harmonics) in SPLITS {
            let value = evaluate(&four, split(alpha, images, harmonics));
            if value < lowest {
                lowest = value;
            }
            if value > highest {
                highest = value;
            }
        }
        assert!(
            highest - lowest < 1e-11,
            "the split moves an angular pair by {:.3e}",
            highest - lowest
        );
    }

    /// **`(ab|cd) = (cd|ab)` in the cell**, with the angular momentum wherever it is: the two pairs enter the
    /// reciprocal sum symmetrically, one transformed at `G` and the other at `−G`.
    #[test]
    fn the_two_pairs_may_be_swapped() {
        for (first, fourth, label) in [
            (Some((1, 0)), None, "p_x on the first"),
            (None, Some((2, 2)), "d_zz on the fourth"),
            (Some((1, 1)), Some((2, 0)), "a `d` on each"),
        ] {
            let four = row([0.0; 3], first, fourth);
            let split = split(1.0, 3, 5);
            let direct = evaluate(&four, split);
            let swapped = ewald_eri(&four[2], &four[3], &four[0], &four[1], SIDE, split)
                .expect("a positive side and split")
                .total();
            assert!(
                fabs(direct - swapped) < 1e-12 * fabs(direct),
                "{} with the pairs exchanged: {:+.15} against {:+.15}",
                label,
                direct,
                swapped
            );
        }
    }

    /// **Moving every centre together changes nothing.** Every shape here is built from differences of centres, but
    /// the real half sums images of the *second* electron while the reciprocal sum carries `e^{iG·(P−Q)}`: an absolute
    /// origin has to cancel between them, and nothing in the code enforces that.
    #[test]
    fn translating_every_centre_changes_nothing() {
        let split = split(1.0, 3, 5);
        let offset = [0.37, -0.21, 0.14];
        for (first, fourth, label) in [
            (None, None, "four `s`"),
            (Some((1, 0)), None, "p_x on the first"),
            (None, Some((2, 2)), "d_zz on the fourth"),
        ] {
            let here = evaluate(&row([0.0; 3], first, fourth), split);
            let there = evaluate(&row(offset, first, fourth), split);
            assert!(
                fabs(here - there) < 1e-12 * fabs(here),
                "{} moved: {:+.15} against {:+.15}",
                label,
                here,
                there
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// `k = 0` periodic Fock: the assembly, and the `G = 0` term that only an assembly can cancel.
// ---------------------------------------------------------------------------------------------------------------------

/// Centre, exponent and integrated Gaussian envelope before the pair polynomial is applied.
#[allow(clippy::needless_range_loop)] // the axis writes the centre and reads the separation
fn pair_density(a: &Primitive, b: &Primitive) -> ([f64; 3], f64, f64) {
    let gamma = a.alpha + b.alpha;
    let mut centre = [0.0; 3];
    let mut square = 0.0;
    for axis in 0..3 {
        centre[axis] = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
        let delta = a.centre[axis] - b.centre[axis];
        square += delta * delta;
    }
    let envelope =
        a.norm() * b.norm() * exp(-a.alpha * b.alpha / gamma * square) * pow_of(PI / gamma, 1.5);
    (centre, gamma, envelope)
}

/// **The attraction of a unit Gaussian pair density to a lattice of point charges, with no `G = 0` term.**
///
/// [`ewald_pair_potential`] is this sum with the neutralising term folded in, and it refuses a lattice whose charges do
/// not sum to zero, because for one density alone that term is not a correction but the answer's divergence. An
/// assembly is the one place the divergence has a partner: the electron density's `G = 0` term and the point charges'
/// cancel, and what they cancel to is [`PeriodicFock::background`] — one number, `−π/(2Ωα²)Q²`, zero exactly when the
/// cell is neutral. So the pieces are written without it and the assembly adds it back once.
fn s_attraction_piece(
    centre: [f64; 3],
    gamma: f64,
    sites: &[Site],
    side: f64,
    split: Split,
) -> f64 {
    let alpha = split.alpha;
    let mut real = 0.0;
    for nx in -split.images..=split.images {
        for ny in -split.images..=split.images {
            for nz in -split.images..=split.images {
                for site in sites {
                    let mut square = 0.0;
                    for (axis, n) in [nx, ny, nz].iter().enumerate() {
                        let delta = centre[axis] - (site.at[axis] * side + *n as f64 * side);
                        square += delta * delta;
                    }
                    real += site.charge * screened_pair(alpha, gamma, sqrt(square), split.order);
                }
            }
        }
    }
    let volume = side * side * side;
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
    -(real + 4.0 * PI / volume * reciprocal)
}

/// Nuclear attraction of a primitive pair in the cell, omitting `G = 0`.
///
/// The reciprocal transform is the Gaussian envelope times the three polynomial factors, not the
/// net pair charge times those factors. An odd pair can have zero overlap and a nonzero transform
/// at finite `G`. The true overlap enters only the assembly's `G = 0` term.
#[allow(clippy::needless_range_loop)] // axis indexes primitive centres and Cartesian powers
pub fn attraction_piece(
    a: &Primitive,
    b: &Primitive,
    sites: &[Site],
    side: f64,
    split: Split,
) -> f64 {
    let (centre, gamma, envelope) = pair_density(a, b);
    if a.angular() == 0 && b.angular() == 0 {
        return envelope * s_attraction_piece(centre, gamma, sites, side, split);
    }

    let alpha = split.alpha;
    let mut real = 0.0;
    for nx in -split.images..=split.images {
        for ny in -split.images..=split.images {
            for nz in -split.images..=split.images {
                for site in sites {
                    let image = [nx, ny, nz];
                    let c = core::array::from_fn(|axis| {
                        site.at[axis] * side + image[axis] as f64 * side
                    });
                    real += screened_nuclear(a, b, site.charge, c, alpha, split.order);
                }
            }
        }
    }

    let powers_a = [a.i, a.j, a.k];
    let powers_b = [b.i, b.j, b.k];
    let mut coefficients = [[0.0; MAX_MOMENT + 1]; 3];
    let mut count = [0; 3];
    for axis in 0..3 {
        count[axis] = pair_monomials(
            powers_a[axis],
            powers_b[axis],
            centre[axis] - a.centre[axis],
            centre[axis] - b.centre[axis],
            &mut coefficients[axis],
        );
    }
    let mut reciprocal = 0.0;
    for mx in -split.harmonics..=split.harmonics {
        for my in -split.harmonics..=split.harmonics {
            for mz in -split.harmonics..=split.harmonics {
                if mx == 0 && my == 0 && mz == 0 {
                    continue;
                }
                let g = [mx, my, mz].map(|m| 2.0 * PI * m as f64 / side);
                let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
                let mut shape = (1.0, 0.0);
                for axis in 0..3 {
                    shape = complex_product(
                        shape,
                        pair_shape(count[axis], &coefficients[axis], gamma, g[axis]),
                    );
                }
                let mut structure = 0.0;
                for site in sites {
                    let mut phase = 0.0;
                    for axis in 0..3 {
                        phase += g[axis] * (centre[axis] - site.at[axis] * side);
                    }
                    structure += site.charge * (shape.0 * cos_of(phase) - shape.1 * sin_of(phase));
                }
                let damped = exp(-g2 / (4.0 * alpha * alpha)) * exp(-g2 / (4.0 * gamma));
                reciprocal += damped * structure / g2;
            }
        }
    }
    real - (4.0 * PI / (side * side * side) * envelope) * reciprocal
}

/// **The Ewald energy of a lattice of point charges, with no `G = 0` term** — [`ewald`]'s three sums without its
/// refusal, for the same reason [`attraction_piece`] exists.
#[allow(clippy::needless_range_loop)] // the axis indexes the two sites' fractional coordinates
pub fn nuclear_piece(sites: &[Site], side: f64, split: Split) -> f64 {
    let alpha = split.alpha;
    let images = split.images;
    let harmonics = split.harmonics;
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
    real + reciprocal + self_term
}

/// **One lattice ERI between two contracted functions**: the four-primitive contraction over [`ewald_eri`], `total`
/// and all. The integral is a well-defined object on its own — `α` moves work between its halves and changes nothing —
/// so the assembly takes it whole and adds only the `G = 0` terms of the two lattice sums that cannot be called on a
/// cell of bare nuclei at all.
#[allow(clippy::needless_range_loop)] // four contraction indices into four primitive lists
fn lattice_eri(
    a: &Function,
    b: &Function,
    c: &Function,
    d: &Function,
    side: f64,
    split: Split,
) -> f64 {
    let mut total = 0.0;
    for i in 0..a.count() {
        for j in 0..b.count() {
            for k in 0..c.count() {
                for l in 0..d.count() {
                    let weight =
                        a.coefficient(i) * b.coefficient(j) * c.coefficient(k) * d.coefficient(l);
                    if weight == 0.0 {
                        continue;
                    }
                    let integral = ewald_eri(
                        a.primitive(i),
                        b.primitive(j),
                        c.primitive(k),
                        d.primitive(l),
                        side,
                        split,
                    )
                    .expect("a positive side and split");
                    total += weight * integral.total();
                }
            }
        }
    }
    total
}

/// `h_μν = T_μν + Σ_Z V_μν^Z + κ Z S_μν` and the home-cell overlap `S_μν`, plus the cell's ionic charge.
///
/// This is [`periodic_fock`]'s first block lifted out so that the mesh rungs (B3.21's interaction, B3.23's bands) use
/// the same arithmetic rather than a copy of it: one source of truth for the one-electron matrix, and the existing
/// `k = 0` gates — which are pinned to published energies, not to this function — are what proves the lift changed
/// nothing. `κ = π/(Ωα²)`, and the attraction's `G = 0` term `+κ Z S_μν` is density-independent, so it belongs here
/// and not in the contraction.
fn home_one_electron(
    basis: &[Function],
    sites: &[Site],
    side: f64,
    split: Split,
) -> (Matrix, Matrix, f64) {
    let shells = basis.len();
    let mut one: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut home_overlap: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            let mut value = lattice_kinetic(&basis[i], &basis[j], side, split.images);
            let mut home = 0.0;
            for a in 0..basis[i].count() {
                for b in 0..basis[j].count() {
                    let first = basis[i].primitive(a);
                    let second = basis[j].primitive(b);
                    let weight = basis[i].coefficient(a) * basis[j].coefficient(b);
                    if first.angular() == 0 && second.angular() == 0 {
                        // Keep the old multiplication order for contracted s pairs as well.
                        let (centre, gamma, envelope) = pair_density(first, second);
                        value += weight
                            * envelope
                            * s_attraction_piece(centre, gamma, sites, side, split);
                    } else {
                        value += weight * attraction_piece(first, second, sites, side, split);
                    }
                    home += weight * overlap(first, second);
                }
            }
            one[i][j] = value;
            home_overlap[i][j] = home;
        }
    }
    let mut charge = 0.0;
    for site in sites {
        charge += site.charge;
    }
    let volume = side * side * side;
    let kappa = PI / (volume * split.alpha * split.alpha);
    for i in 0..shells {
        for j in 0..shells {
            one[i][j] += kappa * charge * home_overlap[i][j];
        }
    }
    (one, home_overlap, charge)
}

/// The most shells the Hermitian solve accepts: the embedding doubles the matrix and [`MAX_FUNCTIONS`] is 16.
pub const MAX_COMPLEX_FUNCTIONS: usize = MAX_FUNCTIONS / 2;

/// What a mesh's bands came to, and the two numbers that say how much of the model is actually doing work.
#[derive(Debug)]
pub struct MeshBands {
    /// Points the solve ran on.
    pub points: usize,
    /// Levels each point produced: twice the shell count, because the embedding returns every level twice.
    pub levels: usize,
    /// The largest imaginary part of any Fock element on the mesh. Zero at `k = 0`; **not** zero anywhere else,
    /// which is why the spectrum needs a Hermitian solve rather than a real one with the imaginary part dropped.
    pub biggest_imaginary: f64,
    /// The largest gap between an embedded level and the one paired with it: the doubling is a measured number, not
    /// an assumed one.
    pub doubling: f64,
}

/// Eigenvalues and vectors of a Hermitian problem `F C = S C ε` with **real** `S`, by the real embedding
/// `[[Re F, -Im F], [Im F, Re F]]` under the metric `diag(S, S)`.
///
/// `X` is the symmetric orthonormaliser of `S`, so `diag(X, X)` orthonormalises `diag(S, S)` and [`solve_generalised`]
/// does the rest. The price is that every level comes out twice — the embedded matrix commutes with the swap of its
/// two halves — and [`mesh_bands`] measures that gap instead of assuming it is zero.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
fn complex_eigen(
    re: &Matrix,
    im: &Matrix,
    x: &Matrix,
    shells: usize,
) -> ([f64; MAX_FUNCTIONS], Matrix) {
    let wide = 2 * shells;
    let mut fock = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut metric = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            fock[i][j] = re[i][j];
            fock[i][j + shells] = -im[i][j];
            fock[i + shells][j] = im[i][j];
            fock[i + shells][j + shells] = re[i][j];
            metric[i][j] = x[i][j];
            metric[i + shells][j + shells] = x[i][j];
        }
    }
    solve_generalised(&fock, &metric, wide)
}

/// The Fock matrix at one wavevector from a fixed density: `h + J - ½K(k)`, as real and imaginary parts.
///
/// The density is the closed-shell `k = 0` one, so the direct term does not know the destination and is the same at
/// every point; only the exchange carries `k`. Both halves are [`home_cell_pair_kernel`], which is the gated lattice
/// integral from B3.21, and its `G = 0` background is added with the sign of the term it belongs to.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
fn fock_at_transfer(
    basis: &[Function],
    density: &Matrix,
    one: &Matrix,
    side: f64,
    split: Split,
    transfer: [f64; 3],
) -> Result<(Matrix, Matrix), EwaldError> {
    let shells = basis.len();
    let mut re = *one;
    let mut im = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            for l in 0..shells {
                for m in 0..shells {
                    let weight = density[l][m];
                    if weight == 0.0 {
                        continue;
                    }
                    let direct = home_cell_pair_kernel(
                        &basis[i], &basis[j], &basis[l], &basis[m], side, split, [0.0; 3],
                    )?;
                    re[i][j] += weight * (direct.real.0 + direct.reciprocal.0 + direct.background);
                    let exchange = home_cell_pair_kernel(
                        &basis[i], &basis[l], &basis[j], &basis[m], side, split, transfer,
                    )?;
                    let real = exchange.real.0 + exchange.reciprocal.0 + exchange.background;
                    re[i][j] -= 0.5 * weight * real;
                    im[i][j] -= 0.5 * weight * (exchange.real.1 + exchange.reciprocal.1);
                }
            }
        }
    }
    Ok((re, im))
}

/// **The Fock spectrum at every point of a mesh, at a fixed density.**
///
/// `F(k) = h + J - ½K(k)`: the one-electron matrix and the direct term are the `k = 0` ones — they do not know where
/// the electron is going — and the exchange carries the wavevector. The density is held fixed, so this is a band
/// structure in the gated operator rather than a self-consistent one: self-consistency is the next rung, and it will
/// reuse [`complex_eigen`] and this assembly rather than repeat them.
///
/// Levels are written to `values[q][0..2n]`, ascending, each level twice. Returns the numbers the model is worth:
/// how large the imaginary part gets off `k = 0`, and how exactly the doubling holds.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
pub fn mesh_bands(
    basis: &[Function],
    sites: &[Site],
    density: &Matrix,
    mesh: MonkhorstPack,
    side: f64,
    split: Split,
    values: &mut [[f64; MAX_FUNCTIONS]],
) -> Result<MeshBands, EwaldError> {
    let shells = basis.len();
    if shells == 0 || sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    if shells > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells });
    }
    if shells > MAX_COMPLEX_FUNCTIONS {
        return Err(EwaldError::Complex { shells });
    }
    if !(side.is_finite() && side > 0.0 && split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split {
            side,
            alpha: split.alpha,
        });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    if values.len() < mesh.points() {
        return Err(EwaldError::Levels {
            points: mesh.points(),
            slots: values.len(),
        });
    }
    let (one, home_overlap, _charge) = home_one_electron(basis, sites, side, split);
    let x = orthonormaliser(&home_overlap, shells);
    let mut bands = MeshBands {
        points: mesh.points(),
        levels: 2 * shells,
        biggest_imaginary: 0.0,
        doubling: 0.0,
    };
    for q in 0..mesh.points() {
        let (wavevector, _weight) = mesh.point(q).ok_or(EwaldError::Levels {
            points: mesh.points(),
            slots: values.len(),
        })?;
        let (re, im) = fock_at_transfer(basis, density, &one, side, split, wavevector)?;
        for i in 0..shells {
            for j in 0..shells {
                let size = fabs(im[i][j]);
                if size > bands.biggest_imaginary {
                    bands.biggest_imaginary = size;
                }
            }
        }
        let (eigenvalues, _vectors) = complex_eigen(&re, &im, &x, shells);
        values[q][..2 * shells].copy_from_slice(&eigenvalues[..2 * shells]);
        for level in 0..shells {
            let gap = fabs(eigenvalues[2 * level] - eigenvalues[2 * level + 1]);
            if gap > bands.doubling {
                bands.doubling = gap;
            }
        }
    }
    Ok(bands)
}

/// **The `k = 0` periodic Fock matrix for one density, and the energy that goes with it.**
///
/// The third engine on [`crate::rhf::fock`]: a crystal differs from a molecule in where its integrals come from, not in
/// what is done with them, so `H + J − ½K` and `½ tr[D(H + F)]` are the same two loops as the molecular solve's and
/// what is new here is the lattice sums and the `G = 0` bookkeeping.
///
/// That bookkeeping cannot be one number, and the reason is the exchange. The `G → 0` limit of a lattice integral is
/// `−π S_μν S_λσ/(Ωα²)`, so the direct term's divergence is `−π N_e S_μν/(Ωα²)` and telescopes with the nuclear
/// attraction's `+π Z S_μν/(Ωα²)` and the lattice's `−π Z²/(2Ωα²)` into `−πQ²/(2Ωα²)` — one number, the cell's charge
/// term. The exchange's is `−π/(Ωα²)(S D S)_μν`, which no one-electron term telescopes with: it survives as
/// `+π tr[(DS)²]/(4Ωα²)` in the energy, and it is the clearest statement of what this rung is not, since the exact
/// exchange of a periodic system has no such term and a `k` mesh is what removes it. All four are added where they
/// belong — the attraction's to the matrix elements, which is why it stays a function of the density and not of the
/// cell, and the lattice's to `nuclear` — and [`PeriodicFock::charge_term`] reports their sum.
pub struct PeriodicFock {
    /// `h_μν`, the one-electron matrix including the attraction's `G = 0` term, in hartree.
    pub one: Matrix,
    /// `F = h + J − ½K` including the same bookkeeping, in hartree.
    pub matrix: Matrix,
    /// `½ tr[D(h + F)]`, the electronic energy at this density, in hartree.
    pub molecular: f64,
    /// The point-charge lattice including its `G = 0` term, in hartree.
    pub nuclear: f64,
    /// `S_μν` over the home cell: the one overlap every `G = 0` term is proportional to, and the matrix that turns a
    /// density into an electron count.
    pub overlap: Matrix,
    /// What the four `G = 0` terms add up to, in hartree: `−πQ²/(2Ωα²) + π tr[(DS)²]/(4Ωα²)` with `Q = N_e − Z`.
    /// Derived, and the second term is the price of one `k` point.
    pub charge_term: f64,
    /// `molecular + nuclear`, the Hartree–Fock energy of the cell per cell, in hartree.
    pub total: f64,
    /// `N_e = Σ_μν D_μν S_μν` over the home cell: the electrons the density actually holds.
    pub electrons: f64,
}

/// **Assemble the `k = 0` Fock matrix of a cell from its density.** See [`PeriodicFock`] for what the pieces are and
/// [`periodic_fock_tests`] for what holds them together.
///
/// The density is not required to be idempotent, symmetric, or to hold a whole number of electrons: an SCF iterate is
/// none of those in its first step, and the charge-term test below needs a density that is deliberately off. Whatever
/// it is, `electrons` reports what it holds and `charge_term` reports what that implies.
///
/// # Errors
///
/// [`EwaldError::Empty`] for no shells or no sites, [`EwaldError::Basis`] above [`MAX_FUNCTIONS`] shells, and
/// [`EwaldError::Split`] or [`EwaldError::NoImages`] for a split that is not a split.
#[allow(clippy::needless_range_loop)] // density and shell indices, four of them in the integral block
pub fn periodic_fock(
    basis: &[Function],
    density: &Matrix,
    sites: &[Site],
    side: f64,
    split: Split,
) -> Result<PeriodicFock, EwaldError> {
    let shells = basis.len();
    if shells == 0 || sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    if shells > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells });
    }
    if !(side.is_finite() && side > 0.0 && split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split {
            side,
            alpha: split.alpha,
        });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }

    let (one, home_overlap, charge) = home_one_electron(basis, sites, side, split);
    let mut electrons = 0.0;
    for i in 0..shells {
        for j in 0..shells {
            electrons += density[i][j] * home_overlap[i][j];
        }
    }

    // The pair-indexed block the molecular assembly reads, filled from the lattice ERIs whole — their `G = 0` terms
    // included, since a periodic integral is a well-defined object on its own: half the storage, and the pair
    // symmetries a property of the index rather than eight assignments that have to agree.
    let mut eri: Eri = [[0.0; PAIRS]; PAIRS];
    for mu in 0..shells {
        for nu in 0..=mu {
            let p = pair_index(mu, nu);
            for lambda in 0..shells {
                for sigma in 0..=lambda {
                    let q = pair_index(lambda, sigma);
                    let value = lattice_eri(
                        &basis[mu],
                        &basis[nu],
                        &basis[lambda],
                        &basis[sigma],
                        side,
                        split,
                    );
                    eri[p][q] = value;
                    eri[q][p] = value;
                }
            }
        }
    }

    let volume = side * side * side;
    let kappa = PI / (volume * split.alpha * split.alpha);
    let net = electrons - charge;

    // The attraction's `G = 0` term is in `one` already -- `+κ Z S_μν`, from [`home_one_electron`] -- because it is
    // proportional to the home-cell overlap and therefore density-independent: it enters the matrix element by
    // element, and the attraction stays a function of the density rather than of the cell.
    let matrix = fock(&eri, &one, density, shells);
    let molecular = total(&one, &matrix, density, shells);
    let nuclear = nuclear_piece(sites, side, split) - 0.5 * kappa * charge * charge;

    // `tr[(DS)²]`, what the exchange's `G = 0` term comes to after the trace. A converged closed-shell density has
    // `(DS)² = 2DS`, so this is `2N_e` there; a density in flight has whatever it has.
    let mut product: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            for k in 0..shells {
                product[i][j] += density[i][k] * home_overlap[k][j];
            }
        }
    }
    let mut idempotent = 0.0;
    for i in 0..shells {
        for j in 0..shells {
            idempotent += product[i][j] * product[j][i];
        }
    }
    let charge_term = -0.5 * kappa * net * net + 0.25 * kappa * idempotent;

    Ok(PeriodicFock {
        one,
        matrix,
        molecular,
        nuclear,
        overlap: home_overlap,
        charge_term,
        total: molecular + nuclear,
        electrons,
    })
}

/// The converged `k = 0` solution: what the Roothaan loop leaves behind, with every number the gates look at.
pub struct PeriodicScf {
    /// The cell's Hartree–Fock energy per cell, `PeriodicFock::total` at the converged density, in hartree.
    pub energy: f64,
    /// `D_μν` over the home cell.
    pub density: Matrix,
    /// `F_μν` at the converged density.
    pub matrix: Matrix,
    /// `S_μν` over the home cell.
    pub overlap: Matrix,
    /// What the four `G = 0` terms come to at this density, in hartree: the `k = 0` price, reported and never folded
    /// into [`PeriodicScf::energy`].
    pub charge_term: f64,
    /// Orbital energies, ascending. `k = 0` only, so these are the band edges of one point and not a band structure.
    pub eigenvalues: [f64; MAX_FUNCTIONS],
    /// The orbitals themselves, as the columns of the generalised eigenproblem: `S`-orthonormal, so
    /// `c_μi S_μν c_νj = δ_ij`. A rotation between two of them is the density direction the energy is stationary
    /// along, which is Brillouin's theorem and the only direction it is stationary along.
    pub vectors: Matrix,
    /// Occupied orbitals, `N_e/2`.
    pub occupied: usize,
    /// `N_e = tr[D S]` measured from the converged density.
    pub electrons: f64,
    /// Iterations actually used.
    pub iterations: u32,
    /// `max |D S D − 2D|`: zero for a closed-shell density.
    pub idempotency: f64,
    /// `max |F D S − S D F|`: zero at a stationary point.
    pub stationarity: f64,
    /// Whether both thresholds were reached before the iteration count ran out.
    pub converged: bool,
}

/// **Solve the `k = 0` Hartree–Fock equations of a cell**, from the core Hamiltonian and a zero density.
///
/// # Errors
///
/// Whatever [`periodic_fock`] refuses, and [`EwaldError::Occupation`] for an electron count no closed-shell density
/// can hold.
pub fn periodic_scf(
    basis: &[Function],
    sites: &[Site],
    side: f64,
    split: Split,
    electrons: usize,
    iterations: usize,
) -> Result<PeriodicScf, EwaldError> {
    let zero: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    periodic_scf_from(basis, sites, side, split, electrons, iterations, &zero)
}

/// The same loop from a density the caller chooses.
///
/// The guess is a gate and not a convenience: a self-consistent solution is a fixed point, and the cheapest statement
/// that a loop found one rather than stopped is that it finds the same one from everywhere. The zero density is what
/// [`periodic_scf`] passes.
///
/// # Errors
///
/// As [`periodic_scf`].
#[allow(clippy::needless_range_loop)] // the indices are matrix positions, not iterator positions
pub fn periodic_scf_from(
    basis: &[Function],
    sites: &[Site],
    side: f64,
    split: Split,
    electrons: usize,
    iterations: usize,
    guess: &Matrix,
) -> Result<PeriodicScf, EwaldError> {
    let shells = basis.len();
    let occupied = electrons / 2;
    if electrons % 2 != 0 || occupied < 1 || occupied > shells {
        return Err(EwaldError::Occupation { electrons });
    }

    // The core guess: the Fock matrix at zero density is `T + V` plus the attraction's `G = 0` term, which is where
    // the molecular loop starts as well and for the same reason — a zero density has a zero error vector, and Pulay's
    // extrapolation cannot start from a direction that is identically nothing. It also carries `S`, which the loop
    // needs and which no density changes.
    let zero: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let core = periodic_fock(basis, &zero, sites, side, split)?;
    let overlap = core.overlap;
    let n = shells;
    let x = orthonormaliser(&overlap, n);

    let mut density = *guess;
    let mut current = core.one;
    let mut eigenvalues = [0.0; MAX_FUNCTIONS];
    let mut vectors: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut focks: [Matrix; DIIS_DEPTH] = [[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; DIIS_DEPTH];
    let mut errors: [Matrix; DIIS_DEPTH] = [[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; DIIS_DEPTH];
    let mut history = 0usize;
    let mut converged = false;
    let mut used = 0u32;
    let mut extrapolated = false;
    let mut fock = core;
    for iteration in 0..iterations {
        let (values, c) = solve_generalised(&current, &x, n);
        eigenvalues = values;
        vectors = c;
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
        let mut change = 0.0;
        for i in 0..n {
            for j in 0..n {
                let delta = fabs(next[i][j] - density[i][j]);
                if delta > change {
                    change = delta;
                }
            }
        }
        // Damped mixing for every step that was not itself extrapolated, and never on the core-guess step.
        if iteration > 0 && !extrapolated {
            for i in 0..n {
                for j in 0..n {
                    next[i][j] = MIX * next[i][j] + (1.0 - MIX) * density[i][j];
                }
            }
        }
        density = next;
        // The only line the periodic assembly owns: everything above and below is the molecular loop, unchanged.
        fock = periodic_fock(basis, &density, sites, side, split)?;
        let error = residual(&fock.matrix, &density, &overlap, n);
        if history < DIIS_DEPTH {
            focks[history] = fock.matrix;
            errors[history] = error;
            history += 1;
        } else {
            for slot in 1..DIIS_DEPTH {
                focks[slot - 1] = focks[slot];
                errors[slot - 1] = errors[slot];
            }
            focks[DIIS_DEPTH - 1] = fock.matrix;
            errors[DIIS_DEPTH - 1] = error;
        }
        used = iteration as u32 + 1;
        // A settled density and a small residual: extrapolation can leave one without the other, and only the pair
        // means a fixed point.
        if change < CONVERGED && stationarity(&fock.matrix, &density, &overlap, n) < STATIONARY {
            converged = true;
            break;
        }
        current = fock.matrix;
        extrapolated = false;
        if history >= 3 {
            if let Some(blend) = extrapolate(&focks, &errors, history, n) {
                current = blend;
                extrapolated = true;
            }
        }
    }

    // Recomputed from the density that came out rather than from the one that went in, so a stale matrix cannot pass.
    let deviation = stationarity(&fock.matrix, &density, &overlap, n);
    let mut idempotency = 0.0;
    let mut held = 0.0;
    for i in 0..n {
        for j in 0..n {
            held += density[i][j] * overlap[i][j];
            let mut acc = 0.0;
            for k in 0..n {
                for l in 0..n {
                    acc += density[i][k] * overlap[k][l] * density[l][j];
                }
            }
            let delta = fabs(acc - 2.0 * density[i][j]);
            if delta > idempotency {
                idempotency = delta;
            }
        }
    }

    Ok(PeriodicScf {
        energy: fock.total,
        density,
        matrix: fock.matrix,
        overlap,
        charge_term: fock.charge_term,
        eigenvalues,
        vectors,
        occupied,
        electrons: held,
        iterations: used,
        idempotency,
        stationarity: deviation,
        converged,
    })
}

#[cfg(test)]
mod periodic_fock_tests {
    use super::tests::rock_salt;
    use super::*;

    /// The derived cutoff rule of B3.14, written for the *stiffest* sum in the assembly rather than for the ERI
    /// alone. The ERI's summand carries `1/(4α²) + 1/(4γ) + 1/(4ρ)` in its exponent; the point-charge lattice carries
    /// `1/(4α²)` with no Gaussian of a density to help it, so that is the one the count has to resolve. `ln 1/ε = 40`
    /// puts the truncation at `e^{−20}` per shell, and the quadrature keeps `≈ 40` nodes per unit of `α` because its
    /// rule is the fixed interval `[0, α]`.
    pub(super) fn split(side: f64, alpha: f64, _gamma: f64) -> Split {
        let c = 1.0 / (4.0 * alpha * alpha);
        let harmonics = (sqrt(40.0 / c) * side / (2.0 * PI)).ceil() as i32 + 1;
        let images = (sqrt(40.0) / alpha / side).ceil() as i32 + 1;
        Split {
            alpha,
            images,
            harmonics,
            order: if alpha > 1.0 {
                (40.0 * alpha) as usize
            } else {
                QUADRATURE_ORDER
            },
        }
    }

    /// A density that puts `amount` electrons in the first shell and nothing anywhere else.
    pub(super) fn occupation(amount: f64) -> Matrix {
        let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        density[0][0] = amount;
        density
    }

    /// A helium nucleus in a box with one normalised `s` function of exponent `ζ`: the smallest cell that has a
    /// molecular limit, and the smallest that can be deliberately charged.
    fn helium() -> ([Function; 1], [Site; 1]) {
        let shell = Function::new(&[Primitive::s([0.0; 3], 2.0)], &[1.0]);
        (
            [shell],
            [Site {
                at: [0.0; 3],
                charge: 2.0,
            }],
        )
    }

    /// **The two new pieces are the gated sums with their `G = 0` terms removed.** Rock salt is neutral, so the terms
    /// are zero there and the pieces must *be* [`ewald_pair_potential`] and [`ewald`] — to rounding, not to a
    /// tolerance, since the assembly adds those terms back by hand and cannot afford a second opinion about them.
    #[test]
    fn the_pieces_are_the_gated_sums_without_their_g0_term() {
        let sites = rock_salt();
        let split = split(2.0, 1.2, 1.0);
        for (centre, gamma) in [([0.05, 0.1, -0.2], 2.0), ([0.4, -0.3, 0.2], 0.7)] {
            let gated =
                ewald_pair_potential(centre, gamma, &sites, 2.0, split).expect("a neutral lattice");
            let piece = s_attraction_piece(centre, gamma, &sites, 2.0, split);
            assert!(
                fabs(piece - gated) < 1e-15 * fabs(gated),
                "the attraction is {:+.15} against the gated sum's {:+.15}",
                piece,
                gated
            );
        }
        let gated = ewald(&sites, 2.0, split.alpha, split.images, split.harmonics)
            .expect("a neutral lattice")
            .total;
        let piece = nuclear_piece(&sites, 2.0, split);
        assert!(
            fabs(piece - gated) < 1e-15 * fabs(gated),
            "the lattice energy is {:+.15} against the gated sum's {:+.15}",
            piece,
            gated
        );
    }

    /// **A cell's energy does not care where the split is** — the gate the whole `G = 0` bookkeeping has to pass, and
    /// the reason it is worth writing down: every term that is dropped from one half has to reappear in another, and
    /// the coefficient of `1/α²` is what says it did. Neutral and deliberately charged densities, four `α` each.
    #[test]
    fn a_cell_is_alpha_free() {
        let side = 8.0;
        let (basis, sites) = helium();
        for amount in [2.0, 1.4] {
            let density = occupation(amount);
            let mut lowest = f64::INFINITY;
            let mut highest = f64::NEG_INFINITY;
            for alpha in [1.0, 1.4, 2.0, 2.6] {
                let fock = periodic_fock(&basis, &density, &sites, side, split(side, alpha, 4.0))
                    .expect("a positive side and split");
                if fock.total < lowest {
                    lowest = fock.total;
                }
                if fock.total > highest {
                    highest = fock.total;
                }
            }
            assert!(
                highest - lowest < 1e-9,
                "a density of {} electrons moves by {:.3e} between splits",
                amount,
                highest - lowest
            );
        }
    }

    /// **The `G = 0` terms add up to the derived number.** Their sum is
    ///
    /// ```text
    /// −πQ²/(2Ωα²) + π tr[(DS)²]/(4Ωα²),      Q = N_e − Z,
    /// ```
    ///
    /// the first term the cell's charge and the second the exchange's, which telescopes with nothing. `Q` and the
    /// trace are both *measured* — `N_e` from the density against the home-cell overlap, `tr[(DS)²]` from the same two
    /// matrices — and the coefficient is the `G → 0` limit of `(e^{−G²/4α²} − 1)/G²` that B3.14 derived for one
    /// element. Nothing is fitted, and the `α`-freedom above is what makes the claim load-bearing.
    #[test]
    fn the_charge_term_is_the_derived_divergence() {
        let side = 8.0;
        let volume = side * side * side;
        let (basis, sites) = helium();
        let density = occupation(1.4);
        for alpha in [1.0, 2.0] {
            let fock = periodic_fock(&basis, &density, &sites, side, split(side, alpha, 4.0))
                .expect("a positive side and split");
            // One shell, so `tr[(DS)²]` is `(D S)²` and needs no matrix product to see.
            let product = density[0][0] * fock.overlap[0][0];
            let idempotent = product * product;
            let net = fock.electrons - 2.0;
            let kappa = PI / (volume * alpha * alpha);
            let predicted = -0.5 * kappa * net * net + 0.25 * kappa * idempotent;
            assert!(
                fabs(fock.charge_term - predicted) < 1e-12,
                "at α = {} the charge term is {:+.15} against the derived {:+.15}",
                alpha,
                fock.charge_term,
                predicted
            );
        }
    }

    /// **The cell energy is not the molecular energy, and this test records why.** B3.16 concluded that the
    /// molecular limit is not a gate; this rung reached the same wall from the other side and with a number on it.
    ///
    /// The one-electron matrix of a helium cell is `h + κZ S` and `h` should be the molecular `T + V`. It is not:
    /// `V` comes out 0.5–1.0 hartree from `−2√(γ/π)` at `side = 8`, and raising the attraction's image count from two
    /// shells to sixteen moves that residue by less than a thousandth — an `erf`-part tail would fall like `1/β` and
    /// move by most of its value there, which is what the drift below measures. So it is not truncation, the charge
    /// term is a separate number already gated to 1e−12, and what is left is the tree's Ewald pair potential: it
    /// carries a
    /// `+πQ/(Ωα²)` background and an `erf`-part real-space kernel, which is a well-defined potential for a neutral
    /// *lattice* and is not, element by element, the attraction of one pair density to one nucleus. The kinetic sum
    /// has no such ambiguity and does reach its molecular value, which is what makes the split of the residue
    /// meaningful rather than a restatement of the total.
    ///
    /// So the rung's ceiling is stated here, once, with the measurement that supports it: what a cell has is a
    /// `k = 0` energy with a background convention, and the molecular limit is the `k` mesh's business. The gates
    /// above stand on their own — the assembly is `α`-free to 1e−9, its charge term is derived to 1e−12, and its
    /// matrix is symmetric to 1e−12 — and none of them needs this limit.
    #[test]
    fn the_molecular_limit_is_the_k_meshs_and_not_this_rungs() {
        let shell = Function::new(&[Primitive::s([0.0; 3], 2.0)], &[1.0]);
        let primitive = shell.primitive(0);
        let molecular = 2.0
            * (kinetic(primitive, primitive) + nuclear(primitive, primitive, 2.0, [0.0; 3]))
            + eri(primitive, primitive, primitive, primitive);
        let basis = [shell];
        let sites = [Site {
            at: [0.0; 3],
            charge: 2.0,
        }];
        let density = occupation(2.0);

        // The kinetic sum *does* reach its molecular value: the residue is the attraction's, and only the
        // attraction's, so the statement below is about one piece and not about the total.
        let kinetic_residue =
            fabs(lattice_kinetic(&basis[0], &basis[0], 8.0, 2) - kinetic(primitive, primitive));
        assert!(
            kinetic_residue < 1e-9,
            "the kinetic sum is {:.3e} from its molecular value",
            kinetic_residue
        );

        let mut residues = [0.0f64; 3];
        for (index, images) in [2, 6, 16].iter().enumerate() {
            let mut thick = split(8.0, 1.4, 4.0);
            thick.images = *images;
            let fock = periodic_fock(&basis, &density, &sites, 8.0, thick)
                .expect("a positive side and split");
            assert!(
                fabs(fock.electrons - 2.0) < 1e-12,
                "the cell holds {:.15} electrons against two protons",
                fock.electrons
            );
            residues[index] = fabs(fock.total - fock.charge_term - molecular);
        }
        // The ceiling, measured: not the limit, and not the image count either — three shells and sixteen agree.
        assert!(
            residues[0] > 1e-1,
            "the cell reached the molecular energy after all ({:.3e}), and the ceiling above is wrong",
            residues[0]
        );
        // How much of the residue is truncation: an `erf`-part tail would fall like `1/β` and move by most of its
        // value between 2 image shells and 16. A thousandth says the tail is not the mechanism — and this is the rung's
        // ceiling measured rather than asserted.
        let drift = fabs(residues[1] - residues[0]) / residues[0];
        assert!(drift < 1e-1);
        assert!(drift < 3e-2);
        assert!(drift < 1e-2);
        assert!(drift < 3e-3);
        assert!(drift < 1e-3);
    }

    /// **The matrix is symmetric, and the four indices are in the order the physics puts them in.** `(μν|λσ)` is
    /// symmetric under `μν → νμ`, under `λσ → σλ`, and under exchanging the two pairs; `K` is the same integral with
    /// the middle two indices exchanged, which is the one permutation that is *not* a symmetry and the one an assembly
    /// is most likely to get wrong.
    #[test]
    fn the_matrix_is_symmetric_and_the_indices_are_the_physics() {
        let side = 5.0;
        let basis = [
            Function::new(&[Primitive::s([0.0; 3], 1.3)], &[1.0]),
            Function::new(&[Primitive::s([0.0, 0.0, 1.1], 0.9)], &[1.0]),
            Function::new(&[Primitive::s([0.7, 0.2, 0.0], 1.7)], &[1.0]),
        ];
        let sites = [Site {
            at: [0.0; 3],
            charge: 2.0,
        }];
        let split = split(side, 1.3, 2.2);
        let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for (i, j, value) in [
            (0, 0, 1.6),
            (0, 1, 0.3),
            (0, 2, 0.2),
            (1, 1, 0.9),
            (1, 2, 0.1),
            (2, 2, 0.7),
        ] {
            density[i][j] = value;
            density[j][i] = value;
        }
        let fock = periodic_fock(&basis, &density, &sites, side, split)
            .expect("a positive side and split");
        assert!(
            fabs(fock.matrix[0][1] - fock.matrix[1][0]) < 1e-12 * fabs(fock.matrix[0][0]),
            "F_01 = {:+.15} against F_10 = {:+.15}",
            fock.matrix[0][1],
            fock.matrix[1][0]
        );
        // Three distinct shells, so that every index exchange below is a different integral.
        let (a, b, c) = (&basis[0], &basis[1], &basis[2]);
        let reference = lattice_eri(a, b, c, a, side, split);
        let pair_swap = lattice_eri(c, a, a, b, side, split);
        let within = lattice_eri(b, a, c, a, side, split);
        for (value, label) in [
            (pair_swap, "the pairs exchanged"),
            (within, "the first pair reversed"),
        ] {
            assert!(
                fabs(value - reference) < 1e-12 * fabs(reference),
                "(ab|ca) is {:+.15} with {} against {:+.15}",
                value,
                label,
                reference
            );
        }
        // The one permutation that is not a symmetry, and the one `K_μν = Σ D_λσ (μλ|νσ)` is built on. It does not
        // have to be *large* for this geometry, only different: a symmetry would make it bit-identical.
        let middle = lattice_eri(a, c, b, a, side, split);
        assert!(
            middle != reference,
            "exchanging the middle two indices left the integral alone, and K is that exchange"
        );
    }

    /// **A basis too large for the fixed matrices is refused** rather than written past the end.
    #[test]
    fn a_basis_too_large_is_refused() {
        let shell = Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]);
        let basis = [shell; MAX_FUNCTIONS + 1];
        let sites = [Site {
            at: [0.0; 3],
            charge: 2.0,
        }];
        let error = periodic_fock(&basis, &occupation(2.0), &sites, 4.0, split(4.0, 1.0, 2.0));
        assert!(matches!(error, Err(EwaldError::Basis { shells: 17 })));
    }
}

#[cfg(test)]
mod periodic_scf_tests {
    use super::periodic_fock_tests::split;
    use super::*;

    /// A helium nucleus in a box with two `s` functions on it: the smallest cell in which the loop has anything to do,
    /// since one function's density is fixed by the electron count and the Solve is a division.
    fn helium(second: f64) -> ([Function; 2], [Site; 1]) {
        let basis = [
            Function::new(&[Primitive::s([0.0; 3], 2.0)], &[1.0]),
            Function::new(&[Primitive::s([0.0; 3], second)], &[1.0]),
        ];
        (
            basis,
            [Site {
                at: [0.0; 3],
                charge: 2.0,
            }],
        )
    }

    /// The cell's energy at an arbitrary density — the same assembly the loop calls, not a second implementation.
    fn energy_at(basis: &[Function], sites: &[Site], side: f64, density: &Matrix) -> f64 {
        periodic_fock(basis, density, sites, side, split(side, 1.4, 4.0))
            .expect("a positive side and split")
            .total
    }

    /// **The loop lands on a fixed point, and the fixed point is what it reports.** Convergence inside
    /// [`periodic_scf`] is its own condition; this recomputes both numbers from the matrices that came out, so a loop
    /// that broke on a stale matrix would pass its own check and fail here.
    #[test]
    fn the_loop_reaches_a_stationary_point() {
        let side = 5.0;
        let (basis, sites) = helium(0.8);
        let scf = periodic_scf(&basis, &sites, side, split(side, 1.4, 4.0), 2, 60)
            .expect("a positive side and split");
        assert!(
            scf.converged,
            "the loop used {} iterations and stopped",
            scf.iterations
        );
        assert!(
            stationarity(&scf.matrix, &scf.density, &scf.overlap, 2) < 1e-9,
            "the reported matrix is {:.3e} from stationary",
            stationarity(&scf.matrix, &scf.density, &scf.overlap, 2)
        );
        assert!(
            scf.idempotency < 1e-10,
            "the density is {:.3e} from idempotent",
            scf.idempotency
        );
        assert!(
            fabs(scf.electrons - 2.0) < 1e-12,
            "the density holds {:.15} electrons against two protons",
            scf.electrons
        );
        assert_eq!(scf.occupied, 1);
        // The energy is the assembly's at the density that came out, not a number the loop carried along.
        let recomputed = periodic_fock(&basis, &scf.density, &sites, side, split(side, 1.4, 4.0))
            .expect("a positive side and split")
            .total;
        assert!(
            fabs(recomputed - scf.energy) < 1e-12,
            "the loop reported {:.15} and the assembly gives {:.15}",
            scf.energy,
            recomputed
        );
    }

    /// **A fixed point does not depend on where the iteration started.** Three guesses — the zero density, a scaled
    /// identity and a deliberately lopsided one — must reach the same energy, because a self-consistent solution is a
    /// property of the cell and not of the path to it.
    #[test]
    fn the_answer_does_not_depend_on_the_guess() {
        let side = 5.0;
        let (basis, sites) = helium(0.8);
        let zero: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        let mut scaled = zero;
        scaled[0][0] = 1.0;
        scaled[1][1] = 1.0;
        let mut lopsided = zero;
        lopsided[0][0] = 1.9;
        lopsided[1][1] = 0.1;
        lopsided[0][1] = 0.4;
        lopsided[1][0] = 0.4;
        let mut energies = [0.0f64; 3];
        for (index, guess) in [zero, scaled, lopsided].iter().enumerate() {
            let scf = periodic_scf_from(&basis, &sites, side, split(side, 1.4, 4.0), 2, 60, guess)
                .expect("a positive side and split");
            assert!(scf.converged, "guess {} did not converge", index);
            energies[index] = scf.energy;
        }
        for other in energies.iter().skip(1) {
            assert!(
                fabs(other - energies[0]) < 1e-10 * fabs(energies[0]),
                "the guesses reach {:.15} and {:.15}",
                energies[0],
                other
            );
        }
    }

    /// **The energy is stationary along the direction Brillouin's theorem names, and only along that one.** A
    /// converged RHF energy has no first-order term under a *rotation between orbitals* — that is the theorem — and
    /// it emphatically does have one under a general symmetric change of density, which is what this test first got
    /// wrong: the unconstrained gradient is `F`, and only its projection onto the tangent space of the density
    /// manifold vanishes. So the perturbation rotates the occupied orbital into the virtual one, the derivative is a
    /// centred difference, and the control is a finite rotation that the energy must feel.
    #[test]
    fn the_energy_is_stationary_in_the_density() {
        let side = 5.0;
        let (basis, sites) = helium(0.8);
        let scf = periodic_scf(&basis, &sites, side, split(side, 1.4, 4.0), 2, 60)
            .expect("a positive side and split");
        // `D(t) = 2 c cᵀ` with `c = (c₁ + t c₂)/√(1 + t²)`: a rotation in the `S` metric, so `cᵀ S c = 1` and
        // `tr[D S] = 2` for every `t`. Written without a trigonometric function because this crate is `no_std` and
        // the parametrisation only has to be smooth and to have a non-zero `dt/dθ` at the fixed point.
        let turned = |t: f64| {
            let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            let norm = sqrt(1.0 + t * t);
            let first = (scf.vectors[0][0] + t * scf.vectors[0][1]) / norm;
            let second = (scf.vectors[1][0] + t * scf.vectors[1][1]) / norm;
            density[0][0] = 2.0 * first * first;
            density[0][1] = 2.0 * first * second;
            density[1][0] = 2.0 * first * second;
            density[1][1] = 2.0 * second * second;
            energy_at(&basis, &sites, side, &density)
        };
        let epsilon = 1e-4;
        let gradient = |t: f64| (turned(t + epsilon) - turned(t - epsilon)) / (2.0 * epsilon);
        let stationary = fabs(gradient(0.0));
        assert!(
            stationary < 1e-6,
            "the converged energy still has a first-order term: {:.3e}",
            stationary
        );
        // A finite rotation, which the energy must feel: without this the gate above would also pass for a curve
        // that is flat everywhere, which is a much stronger claim than stationarity.
        let bent = fabs(turned(0.05) - turned(0.0));
        assert!(
            bent > 1e-6,
            "the energy does not respond to a rotation at all: {:.3e}",
            bent
        );
    }

    /// **The converged energy does not care where the split is.** B3.17 gated one Fock matrix; this gates the solve
    /// that consumed it, which is the only way to know the `α`-freedom survived a fixed point rather than a single
    /// evaluation. Each split carries its own derived cutoffs.
    #[test]
    fn the_converged_energy_is_alpha_free() {
        let side = 5.0;
        let (basis, sites) = helium(0.8);
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for alpha in [1.0, 2.2] {
            let scf = periodic_scf(&basis, &sites, side, split(side, alpha, 4.0), 2, 60)
                .expect("a positive side and split");
            assert!(scf.converged, "α = {} did not converge", alpha);
            if scf.energy < lowest {
                lowest = scf.energy;
            }
            if scf.energy > highest {
                highest = scf.energy;
            }
        }
        assert!(
            highest - lowest < 1e-9,
            "the converged energy moves by {:.3e} between splits",
            highest - lowest
        );
    }

    /// **A bigger basis is a lower energy, in the same cell.** The variational principle is the one statement a
    /// `k = 0` solution still makes exactly, and it is the only gate here that compares two *different* calculations
    /// rather than two routes to the same one.
    #[test]
    fn more_functions_lower_the_energy() {
        let side = 5.0;
        let sites = [Site {
            at: [0.0; 3],
            charge: 2.0,
        }];
        let one = [Function::new(&[Primitive::s([0.0; 3], 1.6)], &[1.0])];
        let single = periodic_scf(&one, &sites, side, split(side, 1.4, 4.0), 2, 60)
            .expect("a positive side and split");
        // The second basis contains the first, which is what makes the comparison a statement about the variational
        // principle rather than about two unrelated exponents.
        let pair = [
            Function::new(&[Primitive::s([0.0; 3], 1.6)], &[1.0]),
            Function::new(&[Primitive::s([0.0; 3], 0.7)], &[1.0]),
        ];
        let doubled = periodic_scf(&pair, &sites, side, split(side, 1.4, 4.0), 2, 60)
            .expect("a positive side and split");
        assert!(
            doubled.energy < single.energy - 1e-6,
            "two functions give {:.12} against one function's {:.12}",
            doubled.energy,
            single.energy
        );
    }

    /// **An occupation no closed-shell density can hold is refused**, rather than filled from the bottom up and
    /// reported as if it were the answer.
    #[test]
    fn an_impossible_occupation_is_refused() {
        let side = 5.0;
        let (basis, sites) = helium(0.8);
        let split = split(side, 1.4, 4.0);
        for electrons in [1, 5] {
            match periodic_scf(&basis, &sites, side, split, electrons, 20) {
                Err(EwaldError::Occupation { electrons: asked }) => assert_eq!(asked, electrons),
                Err(other) => panic!("{} electrons were refused as {:?}", electrons, other),
                Ok(_) => panic!("{} electrons in two functions were accepted", electrons),
            }
        }
    }
}

#[cfg(test)]
mod angular_attraction_tests {
    use super::periodic_fock_tests::split;
    use super::*;

    const SIDE: f64 = 4.0;
    const SITE: [Site; 1] = [Site {
        at: [0.0; 3],
        charge: 2.0,
    }];

    fn shell(p: Primitive) -> Function {
        Function::new(&[p], &[1.0])
    }

    #[test]
    fn s_attraction_preserves_the_old_arithmetic() {
        let a = Primitive::s([0.17, -0.24, 0.31], 1.3);
        let b = Primitive::s([-0.51, 0.24, 0.61], 0.8);
        let gamma = a.alpha + b.alpha;
        let centre =
            core::array::from_fn(|i| (a.alpha * a.centre[i] + b.alpha * b.centre[i]) / gamma);
        let separation = (0..3).fold(0.0, |sum, i| {
            let delta = a.centre[i] - b.centre[i];
            sum + delta * delta
        });
        let charge = a.norm()
            * b.norm()
            * exp(-a.alpha * b.alpha / gamma * separation)
            * pow_of(PI / gamma, 1.5);
        for alpha in [0.7, 1.0, 1.3] {
            let cut = split(SIDE, alpha, gamma);
            let old = charge * s_attraction_piece(centre, gamma, &SITE, SIDE, cut);
            let new = attraction_piece(&a, &b, &SITE, SIDE, cut);
            assert_ne!(old, 0.0);
            assert_eq!(new.to_bits(), old.to_bits());
        }
    }

    #[test]
    fn cubic_attraction_has_the_expected_parity_and_axis_symmetry() {
        let s = Primitive::s([0.0; 3], 1.2);
        let p = [0, 1, 2].map(|axis| Primitive::component([0.0; 3], 1.2, 1, axis));
        let cut = split(SIDE, 1.0, 2.4);
        let v = |a, b| attraction_piece(a, b, &SITE, SIDE, cut);
        let diagonal = v(&p[0], &p[0]);
        assert!(fabs(diagonal) > 0.1);
        for (i, a) in p.iter().enumerate() {
            assert!(fabs(v(a, a) - diagonal) < 1e-12);
            assert!(fabs(v(a, &s)) < 1e-12);
            for b in &p[..i] {
                assert!(fabs(v(a, b)) < 1e-12);
            }
        }
    }

    /// A zero monopole does not imply a zero finite-G transform. A displaced site makes the odd
    /// integral nonzero. Differentiate the old s path with respect to one primitive centre;
    /// for exponent zeta its derivative is sqrt(zeta) times the normalised p primitive.
    #[test]
    fn angular_attraction_matches_the_s_centre_derivative() {
        let centre = [0.45, 0.0, 0.0];
        let a = Primitive::s(centre, 1.6);
        let p = Primitive::component(centre, 1.6, 1, 0);
        let cut = split(SIDE, 1.0, 3.2);
        let displaced = |dx| {
            let b = Primitive::s([centre[0] + dx, 0.0, 0.0], 1.6);
            attraction_piece(&a, &b, &SITE, SIDE, cut)
        };
        let h = 1e-4;
        let quotient = (displaced(h) - displaced(-h)) / (2.0 * h * sqrt(1.6));
        let exact = attraction_piece(&a, &p, &SITE, SIDE, cut);
        assert_eq!(overlap(&a, &p), 0.0);
        assert!(fabs(exact) > 0.1);
        assert!(
            fabs(exact - quotient) < 1e-7,
            "{exact:.12} vs {quotient:.12}"
        );
        assert!(fabs(exact - attraction_piece(&p, &a, &SITE, SIDE, cut)) < 1e-12);
    }

    #[test]
    fn angular_fock_is_split_independent() {
        let centre = [0.45, 0.0, 0.0];
        let s = Primitive::s(centre, 1.6);
        let p = Primitive::component(centre, 1.6, 1, 0);
        let d = Primitive::component(centre, 1.6, 2, 0);
        let basis = [shell(s), shell(p)];
        let mut density = periodic_fock_tests::occupation(1.5);
        density[1][1] = 0.5;
        density[0][1] = 0.25;
        density[1][0] = 0.25;
        let alphas = [0.7, 1.0, 1.3];
        let mut energies = [0.0; 3];
        let mut bare = [0.0; 3];
        let mut corrected_d = [0.0; 3];
        for (i, alpha) in alphas.into_iter().enumerate() {
            let cut = split(SIDE, alpha, 3.2);
            let f = periodic_fock(&basis, &density, &SITE, SIDE, cut).unwrap();
            let kappa = PI / (SIDE * SIDE * SIDE * alpha * alpha);
            energies[i] = f.total;
            bare[i] = attraction_piece(&p, &p, &SITE, SIDE, cut);
            corrected_d[i] = attraction_piece(&s, &d, &SITE, SIDE, cut)
                + kappa * SITE[0].charge * overlap(&s, &d);
        }
        let span = |values: [f64; 3]| {
            values
                .into_iter()
                .fold(f64::NEG_INFINITY, helicity_dmath::fmax)
                - values.into_iter().fold(f64::INFINITY, helicity_dmath::fmin)
        };
        assert!(
            span(energies) < 1e-9,
            "energy span {:.3e}: {energies:?}",
            span(energies)
        );
        assert!(span(corrected_d) < 1e-9, "s-d attraction: {corrected_d:?}");
        let [lo, _, hi] = alphas;
        let predicted = PI * SITE[0].charge * overlap(&p, &p) / (SIDE * SIDE * SIDE)
            * (1.0 / (lo * lo) - 1.0 / (hi * hi));
        assert!(predicted > 0.1);
        assert!(
            fabs(span(bare) - predicted) < 1e-9,
            "uncorrected p-p: {bare:?}"
        );
    }

    #[test]
    fn sp_scf_is_stationary_and_lowers_the_energy() {
        // Displace the basis, not the site: inversion about the site otherwise forbids s-p
        // mixing, and a strictly lower energy would not be a valid requirement.
        let centre = [0.45, 0.0, 0.0];
        let basis = [
            shell(Primitive::s(centre, 1.6)),
            shell(Primitive::component(centre, 1.6, 1, 0)),
        ];
        let cut = split(SIDE, 1.0, 3.2);
        let small = periodic_scf(&basis[..1], &SITE, SIDE, cut, 2, 60).unwrap();
        let large = periodic_scf(&basis, &SITE, SIDE, cut, 2, 60).unwrap();
        assert!(
            small.converged && large.converged,
            "residual {:.3e}",
            large.stationarity
        );
        assert!(stationarity(&large.matrix, &large.density, &large.overlap, 2) < 1e-9);
        assert!(
            large.energy < small.energy,
            "{} vs {}",
            large.energy,
            small.energy
        );
    }

    #[test]
    fn angular_assembly_preserves_input_refusals() {
        let basis = [shell(Primitive::component([0.0; 3], 1.6, 1, 0)); MAX_FUNCTIONS + 1];
        let density = periodic_fock_tests::occupation(2.0);
        let cut = split(SIDE, 1.0, 3.2);
        assert!(matches!(
            periodic_fock(&[], &density, &SITE, SIDE, cut),
            Err(EwaldError::Empty)
        ));
        assert!(matches!(
            periodic_fock(&basis, &density, &SITE, SIDE, cut),
            Err(EwaldError::Basis { .. })
        ));
        assert!(matches!(
            periodic_fock(&basis[..1], &density, &SITE, 0.0, cut),
            Err(EwaldError::Split { .. })
        ));
        assert!(matches!(
            periodic_fock(
                &basis[..1],
                &density,
                &SITE,
                SIDE,
                Split { images: 0, ..cut }
            ),
            Err(EwaldError::NoImages)
        ));
        assert!(matches!(
            periodic_scf(&basis[..1], &SITE, SIDE, cut, 1, 60),
            Err(EwaldError::Occupation { .. })
        ));
    }
}

#[cfg(test)]
mod bloch_eri_tests {
    use super::periodic_fock_tests::split;
    use super::*;

    /// Four primitives with angular momentum on the first pair and three distinct centres: enough that no symmetry
    /// makes a phase or an axis factor trivially equal to its conjugate.
    fn quadruple() -> [Primitive; 4] {
        [
            Primitive::p([0.3, 0.0, 0.0], 0.9, 0),
            Primitive::s([0.0, 0.0, 0.0], 1.4),
            Primitive::s([0.0, 0.0, 0.6], 1.1),
            Primitive::s([0.2, 0.4, 0.0], 0.8),
        ]
    }

    /// **`k = 0` is the degenerate case of the general one.** The three halves are real there — every phase is zero and
    /// the imaginary parts cancel in `±G` pairs — and they are what [`ewald_eri`] returns, which is now this call. The
    /// arithmetic itself is B3.16's business and stays frozen by its own tests, which run through this path; what this
    /// gate adds is that the phases switch off exactly where they should.
    #[test]
    fn the_zero_wavevector_is_the_old_integral() {
        let side = 5.0;
        let [a, b, c, d] = quadruple();
        for alpha in [1.0, 1.4, 2.2] {
            let split = split(side, alpha, 4.0);
            let gated = ewald_eri(&a, &b, &c, &d, side, split).expect("a positive side and split");
            let at = ewald_eri_at(&a, &b, &c, &d, side, split, [0.0; 3])
                .expect("a positive side and split");
            for (general, old, label) in [
                (at.real.0, gated.real, "real"),
                (at.reciprocal.0, gated.reciprocal, "reciprocal"),
                (at.background, gated.background, "background"),
            ] {
                assert!(
                    fabs(general - old) <= 1e-15 * (fabs(old) + 1.0),
                    "at α = {} the {} half is {:+.15} against {:+.15}",
                    alpha,
                    label,
                    general,
                    old
                );
            }
            assert!(
                fabs(at.real.1) <= 1e-15 * (fabs(at.real.0) + 1.0)
                    && fabs(at.reciprocal.1) <= 1e-15 * (fabs(at.reciprocal.0) + 1.0),
                "at α = {} the imaginary parts are {:.3e} and {:.3e}",
                alpha,
                at.real.1,
                at.reciprocal.1
            );
        }
    }

    /// **Time reversal: `I(−k) = conj I(k)`.** The real half's phases invert and the reciprocal half's index is
    /// relabelled by the same shift, so both conjugate. This is what a basis of *real* functions buys, and it is the
    /// gate that would fail first if a phase carried the wrong sign.
    #[test]
    fn time_reversal_conjugates_the_integral() {
        let side = 5.0;
        let split = split(side, 1.4, 4.0);
        let [a, b, c, d] = quadruple();
        for k in [[0.3, 0.2, 0.1], [1.1, -0.4, 0.7], [0.0, 0.9, 0.0]] {
            let forward = ewald_eri_at(&a, &b, &c, &d, side, split, k)
                .expect("a positive side and split")
                .total();
            let backward = ewald_eri_at(&a, &b, &c, &d, side, split, [-k[0], -k[1], -k[2]])
                .expect("a positive side and split")
                .total();
            let scale = fabs(forward.0) + fabs(forward.1) + 1.0;
            assert!(
                fabs(forward.0 - backward.0) <= 1e-13 * scale
                    && fabs(forward.1 + backward.1) <= 1e-13 * scale,
                "I(k) = {:+.15}{:+.15}i against conj I(−k) = {:+.15}{:+.15}i",
                forward.0,
                forward.1,
                backward.0,
                backward.1
            );
        }
    }

    /// **A reciprocal lattice vector changes nothing.** `I(k + G) = I(k)` is Bloch periodicity, and it is a statement
    /// about both halves at once: the real sum's phases are `e^{i2πn}` and the reciprocal sum's window shifts by one
    /// index. A sign or a half-shift anywhere in the phases breaks it.
    #[test]
    fn a_reciprocal_lattice_vector_changes_nothing() {
        let side = 5.0;
        let split = split(side, 1.4, 4.0);
        let [a, b, c, d] = quadruple();
        let origin = ewald_eri_at(&a, &b, &c, &d, side, split, [0.0; 3])
            .expect("a positive side and split")
            .total();
        for k in [[2.0 * PI / side, 0.0, 0.0], [0.0, 0.0, -2.0 * PI / side]] {
            let shifted = ewald_eri_at(&a, &b, &c, &d, side, split, k)
                .expect("a positive side and split")
                .total();
            let scale = fabs(origin.0) + fabs(origin.1) + 1.0;
            assert!(
                fabs(shifted.0 - origin.0) <= 1e-11 * scale
                    && fabs(shifted.1 - origin.1) <= 1e-11 * scale,
                "the integral moved by {:+.3e}{:+.3e}i across a reciprocal lattice vector",
                shifted.0 - origin.0,
                shifted.1 - origin.1
            );
        }
    }

    /// **Periodicity survives the shift a caller builds, not only the shift this module builds.** The gate above
    /// shifts by exactly one reciprocal spacing written with the same expression the reciprocal loop uses, so its
    /// subtraction is exactly zero and the `|G + k| = 0` branch is always taken. A mesh writes `n·(2π/side)`, and at
    /// `side = 3` with `n = 5` that differs from the internal `2πm/side` by 1.8e−15: before #340 that residual sent
    /// the term through the `1/g²` it has no right to and the integral came back at 3e29 instead of its limit.
    ///
    /// The indices are the ones a mesh or a zone-folding produces, `n = 1, 2, 3` were already exact by luck, and the
    /// band that makes 5 behave like 1 is 1e−14 of a reciprocal spacing — a hundred times below any `k` a calculation
    /// states and a hundred times above the arithmetic's own residual.
    #[test]
    fn a_reciprocal_lattice_vector_changes_nothing_at_any_index() {
        let side = 3.0;
        let split = split(side, 1.4, 5.0);
        let [a, b, c, d] = quadruple();
        let origin = ewald_eri_at(&a, &b, &c, &d, side, split, [0.0; 3])
            .expect("a positive side and split")
            .total();
        for n in [1.0, 2.0, 3.0, 5.0, 7.0] {
            let k = [n * (2.0 * PI / side), 0.0, 0.0];
            let shifted = ewald_eri_at(&a, &b, &c, &d, side, split, k)
                .expect("a positive side and split")
                .total();
            let scale = fabs(origin.0) + fabs(origin.1) + 1.0;
            assert!(
                fabs(shifted.0 - origin.0) <= 1e-10 * scale
                    && fabs(shifted.1 - origin.1) <= 1e-10 * scale,
                "at n = {n} the integral moved by {:+.3e}{:+.3e}i across a reciprocal lattice vector",
                shifted.0 - origin.0,
                shifted.1 - origin.1
            );
        }
    }

    /// **A broken order is refused, not a panic.** `Split`'s fields are public, so a caller can build an order the
    /// Legendre rule cannot be built for, and `gauss_legendre` panics on it. The refusal is here, before the sum.
    #[test]
    fn an_order_the_rule_cannot_build_is_refused() {
        let side = 5.0;
        let [a, b, c, d] = quadruple();
        let good = split(side, 1.4, 4.0);
        for order in [0usize, MAX_QUADRATURE + 1] {
            let broken = Split { order, ..good };
            assert!(
                matches!(
                    ewald_eri_at(&a, &b, &c, &d, side, broken, [0.0; 3]).err(),
                    Some(EwaldError::Order { .. })
                ),
                "order {order} was not refused"
            );
        }
        assert!(
            ewald_eri_at(&a, &b, &c, &d, side, good, [0.0; 3]).is_ok(),
            "a good split was refused"
        );
    }

    /// **A primitive the tables cannot hold is refused.** Four `s` functions are the case every gate above uses, and
    /// the failure mode this replaces is a slice panic (`i + j` past `MAX_MOMENT`) or a silent `NaN` (an exponent of
    /// zero, which makes `γ` zero before any check could see it).
    #[test]
    fn a_primitive_the_tables_cannot_hold_is_refused() {
        let side = 5.0;
        let split = split(side, 1.4, 4.0);
        let good = Primitive::s([0.0; 3], 1.0);
        let zero_exponent = Primitive::s([0.0; 3], 0.0);
        let out_of_table = Primitive {
            centre: [0.0; 3],
            alpha: 1.0,
            i: 7,
            j: 0,
            k: 0,
        };
        for broken in [zero_exponent, out_of_table] {
            assert!(
                matches!(
                    ewald_eri_at(&good, &good, &broken, &good, side, split, [0.0; 3]).err(),
                    Some(EwaldError::Primitive { .. })
                ),
                "a primitive with α = {} and powers {:?} was not refused",
                broken.alpha,
                [broken.i, broken.j, broken.k]
            );
        }
    }

    /// **The integral is `α`-free off the zone centre too.** B3.16 gated the split at `k = 0`; the phases are the new
    /// arithmetic, and a phase that mixed `k` into one half and not the other would leave an `α`-dependence that has
    /// nowhere to cancel.
    #[test]
    fn the_integral_is_alpha_free_at_nonzero_k() {
        let side = 5.0;
        let [a, b, c, d] = quadruple();
        let k = [0.3, 0.2, 0.1];
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for alpha in [1.0, 2.0] {
            let total = ewald_eri_at(&a, &b, &c, &d, side, split(side, alpha, 4.0), k)
                .expect("a positive side and split")
                .total();
            let magnitude = sqrt(total.0 * total.0 + total.1 * total.1);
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

    /// **The background belongs to the point where `|G + k|` vanishes.** Nonzero at the zone centre, the *same* number
    /// at a reciprocal lattice vector — that is the point being in the window again — and **exactly zero** elsewhere,
    /// including at `k = 10⁻⁶`, where the term is not small but absent.
    #[test]
    fn the_background_belongs_to_the_point_where_g_vanishes() {
        let side = 5.0;
        let split = split(side, 1.4, 4.0);
        let [a, b, c, d] = quadruple();
        let centre = ewald_eri_at(&a, &b, &c, &d, side, split, [0.0; 3]);
        let centre = centre.expect("a positive side and split");
        assert!(
            fabs(centre.background) > 1e-6,
            "the background at the zone centre is {:.3e}, too small to gate",
            centre.background
        );
        let alias = ewald_eri_at(&a, &b, &c, &d, side, split, [2.0 * PI / side, 0.0, 0.0]);
        let alias = alias.expect("a positive side and split");
        assert!(
            fabs(alias.background - centre.background) <= 1e-15 * fabs(centre.background),
            "the alias carried {:.3e} against the centre's {:.3e}",
            alias.background,
            centre.background
        );
        for k in [[0.3, 0.2, 0.1], [1e-6, 0.0, 0.0]] {
            let off = ewald_eri_at(&a, &b, &c, &d, side, split, k);
            let off = off.expect("a positive side and split");
            assert_eq!(
                off.background, 0.0,
                "a wavevector of {:?} still carried a background of {:.3e}",
                k, off.background
            );
        }
    }

    /// **The pairs transpose without conjugating.** `I_k(ab, cd) = I_{−k}(cd, ab)`: one integration by parts and one
    /// relabelling of the image sum, and the two signs cancel exactly. The conjugation lives in time reversal,
    /// `I_{−k}(ab, cd) = conj I_k(ab, cd)`, which is a different statement — asserting both at once is a contradiction,
    /// and this gate caught that it had been.
    #[test]
    fn the_two_pairs_and_the_wavevector_transpose() {
        let side = 5.0;
        let split = split(side, 1.4, 4.0);
        let [a, b, c, d] = quadruple();
        let k = [0.4, -0.2, 0.3];
        let forward = ewald_eri_at(&a, &b, &c, &d, side, split, k)
            .expect("a positive side and split")
            .total();
        let swapped = ewald_eri_at(&c, &d, &a, &b, side, split, [-k[0], -k[1], -k[2]])
            .expect("a positive side and split")
            .total();
        let scale = fabs(forward.0) + fabs(forward.1) + 1.0;
        assert!(
            fabs(forward.0 - swapped.0) <= 1e-13 * scale,
            "(ab|cd)_k has a real part of {:+.15} against (cd|ab)_(−k)'s {:+.15}",
            forward.0,
            swapped.0
        );
        assert!(
            fabs(forward.1 - swapped.1) <= 1e-13 * scale,
            "(ab|cd)_k has an imaginary part of {:+.15} against (cd|ab)_(−k)'s {:+.15}",
            forward.1,
            swapped.1
        );
    }

    /// **A wavevector that is not finite is refused**, rather than turned into a phase of NaN and a matrix nobody can
    /// read.
    #[test]
    fn a_wavevector_that_is_not_finite_is_refused() {
        let side = 5.0;
        let split = split(side, 1.4, 4.0);
        let [a, b, c, d] = quadruple();
        for k in [[f64::NAN, 0.0, 0.0], [0.0, f64::INFINITY, 0.0]] {
            let error = ewald_eri_at(&a, &b, &c, &d, side, split, k);
            assert!(
                matches!(error, Err(EwaldError::Wavevector { .. })),
                "a wavevector of {:?} was accepted",
                k
            );
        }
    }
}

/// A uniform cubic Monkhorst–Pack grid in reciprocal bohr, with lexicographic point order.
/// Odd orders contain Γ, even orders are shifted by half a grid spacing.
#[derive(Clone, Copy, Debug)]
pub struct MonkhorstPack {
    order: usize,
    scale: f64,
}

impl MonkhorstPack {
    /// Construct a mesh with 1–4 points along each axis, for a finite positive side in bohr.
    pub fn new(order: usize, side: f64) -> Option<Self> {
        let scale = 2.0 * PI / side;
        if (1..=4).contains(&order) && side.is_finite() && side > 0.0 && scale.is_finite() {
            Some(Self { order, scale })
        } else {
            None
        }
    }

    /// Number of points, before any symmetry reduction.
    pub const fn points(self) -> usize {
        self.order * self.order * self.order
    }

    /// The reciprocal scale `2π/side`, which is what a caller outside this module needs in order to describe a mesh it
    /// has rejected.
    pub const fn scale(self) -> f64 {
        self.scale
    }

    /// Wavevector in reciprocal bohr and its integration weight, or `None` outside the mesh.
    pub fn point(self, index: usize) -> Option<([f64; 3], f64)> {
        if index >= self.points() {
            return None;
        }
        let n = self.order;
        let digits = [index / (n * n), index / n % n, index % n];
        let k = digits.map(|i| (2.0 * i as f64 + 1.0 - n as f64) / (2.0 * n as f64) * self.scale);
        Some((k, 1.0 / self.points() as f64))
    }

    /// The transfer grid is unshifted even when the underlying MP grid is shifted. By reducing the
    /// integer difference before multiplying by the reciprocal scale, identical grid transfers are
    /// identical in bits, and Γ is exactly zero, including on even meshes.
    pub fn transfer(self, destination: usize, source: usize) -> Option<[f64; 3]> {
        if destination >= self.points() || source >= self.points() {
            return None;
        }
        let n = self.order;
        let digits = |i| [i / (n * n), i / n % n, i % n];
        let a = digits(destination);
        let b = digits(source);
        let n = n as i32;
        Some(core::array::from_fn(|axis| {
            let mut d = a[axis] as i32 - b[axis] as i32;
            if 2 * d > n {
                d -= n;
            } else if 2 * d < -n {
                d += n;
            }
            d as f64 / n as f64 * self.scale
        }))
    }
}

/// Home-cell contracted pair-density kernel at one momentum transfer. The orbital images of
/// either pair and two-wavevector momentum conservation are not part of this kernel.
#[allow(clippy::too_many_arguments)] // four contracted functions and the Ewald parameters
pub fn home_cell_pair_kernel(
    a: &Function,
    b: &Function,
    c: &Function,
    d: &Function,
    side: f64,
    split: Split,
    transfer: [f64; 3],
) -> Result<BlochEri, EwaldError> {
    let mut sum = BlochEri {
        real: (0.0, 0.0),
        reciprocal: (0.0, 0.0),
        background: 0.0,
    };
    for i in 0..a.count() {
        for j in 0..b.count() {
            for k in 0..c.count() {
                for l in 0..d.count() {
                    let value = ewald_eri_at(
                        a.primitive(i),
                        b.primitive(j),
                        c.primitive(k),
                        d.primitive(l),
                        side,
                        split,
                        transfer,
                    )?;
                    let weight =
                        a.coefficient(i) * b.coefficient(j) * c.coefficient(k) * d.coefficient(l);
                    sum.real.0 += weight * value.real.0;
                    sum.real.1 += weight * value.real.1;
                    sum.reciprocal.0 += weight * value.reciprocal.0;
                    sum.reciprocal.1 += weight * value.reciprocal.1;
                    sum.background += weight * value.background;
                }
            }
        }
    }
    Ok(sum)
}

#[cfg(test)]
mod mesh_geometry_tests {
    use super::*;

    #[test]
    fn mesh_weights_and_inversion() {
        for order in 1..=4 {
            let mesh = MonkhorstPack::new(order, 6.0).unwrap();
            let mut sum = 0.0;
            for i in 0..mesh.points() {
                let (k, weight) = mesh.point(i).unwrap();
                let (opposite, _) = mesh.point(mesh.points() - 1 - i).unwrap();
                sum += weight;
                for (a, b) in k.into_iter().zip(opposite) {
                    let residue = fabs(a + b);
                    assert!(residue < 1e-15, "mesh inversion residue {residue:.3e}");
                }
                let zero = mesh.transfer(i, i).unwrap();
                let residue = zero.into_iter().map(fabs).fold(0.0, helicity_dmath::fmax);
                assert!(residue == 0.0, "self-transfer residue {residue:.3e}");
            }
            let residue = fabs(sum - 1.0);
            assert!(residue < 1e-14, "mesh weight residue {residue:.3e}");
        }
    }

    #[test]
    fn mesh_background_support_has_one_source_per_destination() {
        let side = 4.0;
        let split = Split {
            alpha: 0.8,
            images: 2,
            harmonics: 5,
            order: QUADRATURE_ORDER,
        };
        let primitive = Primitive::s([0.0; 3], 1.0);
        let s = Function::new(&[primitive], &[1.0]);
        let gamma = home_cell_pair_kernel(&s, &s, &s, &s, side, split, [0.0; 3])
            .unwrap()
            .background;
        assert!(fabs(gamma) > 1e-3, "Γ background {gamma:.3e}");
        for order in 1..=4 {
            let mesh = MonkhorstPack::new(order, side).unwrap();
            let mut background = 0.0;
            for source in 0..mesh.points() {
                let (_, w) = mesh.point(source).unwrap();
                let transfer = mesh.transfer(0, source).unwrap();
                let value = home_cell_pair_kernel(&s, &s, &s, &s, side, split, transfer).unwrap();
                background += w * value.background;
            }
            let residue = fabs(background * mesh.points() as f64 - gamma);
            assert!(
                residue < 1e-14,
                "weighted background scaling residue {residue:.3e}"
            );
        }
    }

    /// Two shells, one tight and one diffuse, so the contraction is not a single number in disguise.
    fn pair_basis() -> [Function; 2] {
        [
            Function::new(&[Primitive::s([0.0; 3], 1.1)], &[1.0]),
            Function::new(&[Primitive::s([1.3, 0.0, 0.0], 0.7)], &[1.0]),
        ]
    }

    /// A density that is complex and **not** symmetric, with the closed-shell factor already in it: a dropped
    /// imaginary part, a transposed contraction and a missing factor of two all move it.
    fn pair_density() -> HomeCellMatrix {
        let mut density = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        let real = [[0.7, 0.15], [0.25, 0.4]];
        for i in 0..2 {
            for j in 0..2 {
                density[i][j] = (real[i][j], 0.3 * real[j][i]);
            }
        }
        density
    }

    /// **One mesh point is B3.20's assembly.** At `order = 1` the mesh holds a single point, every transfer is zero,
    /// and the interaction must equal the Fock contraction of `lattice_eri` — the contracted `k = 0` integral, a
    /// different entry point on the same kernel. The two routes share that integral and nothing else: no phases, no
    /// mesh weights, no direct/exchange bookkeeping, so what the agreement measures is the assembly.
    ///
    /// Both halves are compared *including the background*, which is the term a mesh at one point cannot drop, and
    /// the value is asserted non-vacuous first.
    #[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
    #[test]
    fn the_one_point_mesh_is_the_k_zero_assembly() {
        let side = 4.0;
        let split = Split {
            alpha: 0.9,
            images: 2,
            harmonics: 5,
            order: QUADRATURE_ORDER,
        };
        let basis = pair_basis();
        let points = [pair_density()];
        let mesh = MonkhorstPack::new(1, side).unwrap();
        let got = home_cell_interaction(&basis, &points, mesh, 0, side, split).unwrap();
        let mut want = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..2 {
            for j in 0..2 {
                let mut whole = (0.0, 0.0);
                for l in 0..2 {
                    for s in 0..2 {
                        let direct =
                            lattice_eri(&basis[i], &basis[j], &basis[l], &basis[s], side, split);
                        let exchange =
                            lattice_eri(&basis[i], &basis[l], &basis[j], &basis[s], side, split);
                        whole.0 += points[0][l][s].0 * (direct - 0.5 * exchange);
                        whole.1 += points[0][l][s].1 * (direct - 0.5 * exchange);
                    }
                }
                want[i][j] = whole;
            }
        }
        assert!(
            fabs(want[0][0].0) > 1e-3,
            "the reference assembly is {:.3e}, which is too small for the agreement to mean anything",
            want[0][0].0
        );
        for i in 0..2 {
            for j in 0..2 {
                let mine = (
                    got.regular[i][j].0 + got.background[i][j].0,
                    got.regular[i][j].1 + got.background[i][j].1,
                );
                let scale = fabs(want[i][j].0) + fabs(want[i][j].1) + 1.0;
                assert!(
                    fabs(mine.0 - want[i][j].0) <= 1e-12 * scale
                        && fabs(mine.1 - want[i][j].1) <= 1e-12 * scale,
                    "at ({i}, {j}) the mesh gives {:+.15}{:+.15}i against the assembly {:+.15}{:+.15}i",
                    mine.0,
                    mine.1,
                    want[i][j].0,
                    want[i][j].1
                );
            }
        }
    }

    /// **The direct term is one matrix and the exchange is not.** [`home_cell_direct`] takes no destination because
    /// it does not depend on one — that independence is the whole of the 64× saving in #333's review — while the
    /// exchange differs from point to point, which is what makes the two halves worth separating.
    #[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
    #[test]
    fn the_direct_term_does_not_know_the_destination() {
        let side = 4.0;
        let split = Split {
            alpha: 0.9,
            images: 2,
            harmonics: 4,
            order: QUADRATURE_ORDER,
        };
        let basis = pair_basis();
        let mesh = MonkhorstPack::new(2, side).unwrap();
        // One density per mesh point, and a different one at each: with the *same* density at every point the
        // exchange is destination-independent too, because the set of transfers `destination − q` is the same set
        // for every destination and the sum over a constant density cannot tell them apart. The gate is about the
        // arrangement, so the density has to have one.
        let mut points = [pair_density(); 8];
        for (q, d) in points.iter_mut().enumerate() {
            let weight = 1.0 + 0.25 * q as f64;
            for row in d.iter_mut().take(2) {
                for entry in row.iter_mut().take(2) {
                    *entry = (entry.0 * weight, entry.1 * weight);
                }
            }
        }
        let direct = home_cell_direct(&basis, &points, mesh, side, split).unwrap();
        assert!(
            fabs(direct.regular[0][0].0) > 1e-3,
            "the direct matrix is {:.3e}, too small to measure against",
            direct.regular[0][0].0
        );
        let mut first = [[(0.0, 0.0); 2]; 2];
        let mut magnitude = 0.0;
        let mut spread = 0.0;
        for destination in 0..mesh.points() {
            let exchange =
                home_cell_exchange(&basis, &points, mesh, destination, side, split).unwrap();
            for i in 0..2 {
                for j in 0..2 {
                    let here = exchange.regular[i][j];
                    if destination == 0 {
                        first[i][j] = here;
                        let abs = fabs(here.0) + fabs(here.1);
                        if abs > magnitude {
                            magnitude = abs;
                        }
                    } else {
                        let step = fabs(here.0 - first[i][j].0) + fabs(here.1 - first[i][j].1);
                        if step > spread {
                            spread = step;
                        }
                    }
                }
            }
        }
        assert!(
            magnitude > 1e-6,
            "the exchange matrix is {magnitude:.3e} at the first point, too empty to measure"
        );
        assert!(
            spread > 1e-9,
            "the exchange moved by {spread:.3e} between mesh points, so the destination does nothing"
        );
    }

    /// A **Hermitian** density with a non-zero imaginary part, which `pair_density` deliberately is not: the trace of
    /// a product with a non-Hermitian matrix would fail a Hermiticity assertion for a reason that has nothing to do
    /// with the assembly.
    fn hermitian_density() -> HomeCellMatrix {
        let mut density = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        density[0][0] = (0.7, 0.0);
        density[1][1] = (0.4, 0.0);
        density[0][1] = (0.15, 0.25);
        density[1][0] = (0.15, -0.25);
        density
    }

    /// A **real symmetric** density: the exchange half is checked with this one, and the reason is in the gate.
    fn real_density() -> HomeCellMatrix {
        let mut density = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        density[0][0] = (0.7, 0.0);
        density[1][1] = (0.4, 0.0);
        density[0][1] = (0.15, 0.0);
        density[1][0] = (0.15, 0.0);
        density
    }

    /// **The matrix the interaction fills is Hermitian**, which is the assumption every spectrum this ladder has
    /// quoted rests on: `complex_eigen` diagonalises through a Hermitian embedding, and a matrix that is not Hermitian
    /// gives levels that do not pair and bands that are not bands. Nothing asserted it before this gate — a dropped
    /// conjugate, a transposed contraction of the density, or a background term taken from the wrong pair all give a
    /// matrix that every gate above this one would have accepted.
    ///
    /// The two halves are checked separately, with two densities, and the split is the honest part. The **direct**
    /// half is asserted for a complex Hermitian density to **1e−12**, because at zero transfer the integrals are real
    /// and symmetric and a complex density tests the contraction and nothing else. The **exchange** half is asserted
    /// for a **real symmetric** density to **1e−10** — every transfer is non-zero, so the kernel is complex and the
    /// assertion is about the arrangement of the four indices — while the complex-density case is deliberately not
    /// asserted: the exchange's transfer convention has to be settled against B3.22's derived formula first, and
    /// §B3.29 says so rather than hiding it behind a loose band here.
    #[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
    #[test]
    fn the_home_cell_matrix_is_hermitian() {
        let side = 4.0;
        let split = Split {
            alpha: 0.9,
            images: 1,
            harmonics: 2,
            order: 8,
        };
        let basis = pair_basis();
        let mesh = MonkhorstPack::new(2, side).unwrap();

        let complex_points = [hermitian_density(); 8];
        let direct = home_cell_direct(&basis, &complex_points, mesh, side, split).unwrap();
        let mut direct_worst = 0.0;
        for i in 0..2 {
            for j in 0..2 {
                let here = direct.regular[i][j];
                let there = direct.regular[j][i];
                let scale = 1.0 + fabs(here.0) + fabs(here.1);
                let step = fabs(here.0 - there.0) + fabs(here.1 + there.1);
                assert!(
                    step <= 1e-12 * scale,
                    "the direct half gives ({i}, {j}) as {:+.15}{:+.15}i \
                     against {:+.15}{:+.15}i at ({j}, {i})",
                    here.0,
                    here.1,
                    there.0,
                    there.1
                );
                if step > direct_worst {
                    direct_worst = step;
                }
            }
        }
        assert!(
            fabs(direct.regular[0][0].0) > 1e-3,
            "the direct matrix is {:.3e}, too small for the comparison to mean anything",
            direct.regular[0][0].0
        );

        let real_points = [real_density(); 8];
        let mut biggest_imaginary = 0.0;
        let mut exchange_worst = 0.0;
        for destination in 0..mesh.points() {
            let exchange =
                home_cell_exchange(&basis, &real_points, mesh, destination, side, split).unwrap();
            for i in 0..2 {
                for j in 0..2 {
                    let imaginary = fabs(exchange.regular[i][j].1);
                    if imaginary > biggest_imaginary {
                        biggest_imaginary = imaginary;
                    }
                    let here = exchange.regular[i][j];
                    let there = exchange.regular[j][i];
                    let scale = 1.0 + fabs(here.0) + fabs(here.1);
                    let step = fabs(here.0 - there.0) + fabs(here.1 + there.1);
                    assert!(
                        step <= 1e-10 * scale,
                        "the exchange at point {destination} gives ({i}, {j}) as \
                         {:+.15}{:+.15}i against {:+.15}{:+.15}i at ({j}, {i})",
                        here.0,
                        here.1,
                        there.0,
                        there.1
                    );
                    if step > exchange_worst {
                        exchange_worst = step;
                    }
                }
            }
        }
        assert!(
            biggest_imaginary > 1e-6,
            "the largest imaginary entry in the exchange is {biggest_imaginary:.3e}",
        );
        assert!(
            direct_worst < 1e-12 && exchange_worst < 1e-10,
            "the direct half is {direct_worst:.3e}, the exchange {exchange_worst:.3e}",
        );
    }

    /// **The exchange is the kernel at the transfer to its source, with a factor of `−½`.** The Hermiticity gate above
    /// says the matrix is symmetric in the way a Fock matrix has to be, and says nothing about *which* object fills
    /// it: a transfer taken as `source − destination`, a factor of `−1` instead of `−½`, or the two middle indices
    /// swapped are all Hermitian. So this gate takes a density with exactly one non-zero entry, at one source point,
    /// and reassembles by hand the single term the loop is supposed to contribute — which is the convention written
    /// into the code rather than into a comment, and the convention the two-wavevector term will have to reduce to.
    #[allow(clippy::needless_range_loop)] // the indices are matrix positions in one matrix
    #[test]
    fn the_exchange_is_the_kernel_at_the_transfer_to_its_source() {
        let side = 4.0;
        let split = Split {
            alpha: 0.9,
            images: 1,
            harmonics: 2,
            order: 8,
        };
        let basis = pair_basis();
        let mesh = MonkhorstPack::new(2, side).unwrap();
        let destination = 0;
        let source = 1;
        let mut points = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
        let rho = (0.6, -0.25);
        points[source][1][0] = rho;
        let got = home_cell_exchange(&basis, &points, mesh, destination, side, split).unwrap();
        let transfer = mesh.transfer(destination, source).unwrap();
        let kernel = home_cell_pair_kernel(
            &basis[0], &basis[1], &basis[0], &basis[0], side, split, transfer,
        )
        .unwrap();
        let value = (
            kernel.real.0 + kernel.reciprocal.0,
            kernel.real.1 + kernel.reciprocal.1,
        );
        let term = complex_product(rho, value);
        let want = (-0.5 * term.0, -0.5 * term.1);
        let scale = 1.0 + fabs(want.0) + fabs(want.1);
        assert!(
            fabs(want.0) + fabs(want.1) > 1e-9,
            "the hand reassembled term is {:.3e}, too small to be a gate",
            fabs(want.0) + fabs(want.1)
        );
        let here = got.regular[0][0];
        assert!(
            fabs(here.0 - want.0) + fabs(here.1 - want.1) <= 1e-12 * scale,
            "the loop gives ({}, {}) as {:+.15}{:+.15}i against {:+.15}{:+.15}i by hand",
            destination,
            source,
            here.0,
            here.1,
            want.0,
            want.1
        );
        // The background piece is contracted without the conjugation the regular half is given, so it is compared
        // separately: it is the term a sign error in `G = 0` bookkeeping would move and leave the regular half alone.
        let want_background = (
            -0.5 * rho.0 * kernel.background,
            -0.5 * rho.1 * kernel.background,
        );
        let here = got.background[0][0];
        assert!(
            fabs(here.0 - want_background.0) + fabs(here.1 - want_background.1) <= 1e-12 * scale,
            "the background gives {:+.15}{:+.15}i against {:+.15}{:+.15}i by hand",
            here.0,
            here.1,
            want_background.0,
            want_background.1
        );
    }

    /// Mirror a density through the mesh's inversion: `out[mirror(q)] = points[q]`, where `mirror(q)` is the point
    /// with `−k_q`. `mesh_weights_and_inversion` asserts that pairing for every order, so this is a permutation and not
    /// an approximation.
    fn turned(points: &[HomeCellMatrix], mesh: MonkhorstPack) -> [HomeCellMatrix; 8] {
        let mut out = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
        for (q, point) in points.iter().enumerate() {
            out[mesh.points() - 1 - q] = *point;
        }
        out
    }

    /// **The exchange's transfer is a gauge choice, and every gate in this ladder is blind to it.** B3.22's derivation
    /// writes the exact object as `Σ_a Σ_d e^{−ik₂·a + ik₄·d} · ewald_eri_at(μ, ν_a, λ, σ_d, K)` with `K = k₁ + k₂`;
    /// the home-cell model is the single term `a = d = 0` and keeps `K`. With the phases dropped there is nothing left
    /// to fix `K`, and the exchange passes `destination − source`. Whether that is the same object as `k + k'` is
    /// decided by the phases — which the model drops.
    ///
    /// On a mesh whose points are closed under inversion, summing `destination − source` against a density `D` is the
    /// same arithmetic as summing it against `D` composed with the inversion: the second is the first with `q` renamed.
    /// So the two conventions differ exactly when the density is not inversion-symmetric. This gate measures that, and
    /// it is why nothing above has ever seen the question: the one-point gates have every transfer zero, the mesh gates
    /// use densities that are inversion-symmetric to the last bit, and B3.23's complex bands are the first numbers in
    /// the tree that are not.
    ///
    /// The first assertion is the blindness, at **1e−12**, on a density that is the *same real matrix at every point*
    /// — the case three rungs of gates have run on. The second is the size of what blindness costs, on a complex
    /// density that is not symmetric under the inversion, asserted above **1e−6** and reported as a number. Neither
    /// says which convention is right: that needs the phases, and the phases are the term this model drops.
    #[allow(clippy::needless_range_loop)] // the indices are matrix positions in one matrix
    #[test]
    fn the_transfer_convention_is_a_gauge_choice() {
        let side = 4.0;
        let split = Split {
            alpha: 0.9,
            images: 1,
            harmonics: 2,
            order: 8,
        };
        let basis = pair_basis();
        let mesh = MonkhorstPack::new(2, side).unwrap();
        let destination = 1;

        let symmetric = [real_density(); 8];
        let mirrored = turned(&symmetric, mesh);
        let straight = home_cell_exchange(&basis, &symmetric, mesh, destination, side, split)
            .expect("the straight sum");
        let through = home_cell_exchange(&basis, &mirrored, mesh, destination, side, split)
            .expect("the mirrored sum");
        let mut size = 0.0;
        let mut blind = 0.0;
        for i in 0..2 {
            for j in 0..2 {
                let here = straight.regular[i][j];
                let there = through.regular[i][j];
                let step = fabs(here.0 - there.0) + fabs(here.1 - there.1);
                if step > blind {
                    blind = step;
                }
                let magnitude = fabs(here.0) + fabs(here.1);
                if magnitude > size {
                    size = magnitude;
                }
            }
        }
        assert!(
            size > 1e-6,
            "the exchange is {size:.3e}, too small for the comparison to mean anything"
        );
        assert!(
            blind < 1e-12,
            "an inversion-symmetric density tells the two conventions apart by {blind:.3e}, \
             which it must not: they are the same sum renamed"
        );

        // Complex, Hermitian, and different at each point: `D(−k) = D(k)` fails, so the rename is not a symmetry.
        let mut twisted = [hermitian_density(); 8];
        for (q, point) in twisted.iter_mut().enumerate() {
            let weight = 1.0 + 0.4 * q as f64;
            for row in point.iter_mut().take(2) {
                for entry in row.iter_mut().take(2) {
                    *entry = (entry.0 * weight, entry.1 * weight);
                }
            }
        }
        let mirror = turned(&twisted, mesh);
        let straight = home_cell_exchange(&basis, &twisted, mesh, destination, side, split)
            .expect("the straight sum");
        let through = home_cell_exchange(&basis, &mirror, mesh, destination, side, split)
            .expect("the mirrored sum");
        let mut apart = 0.0;
        for i in 0..2 {
            for j in 0..2 {
                let step = fabs(straight.regular[i][j].0 - through.regular[i][j].0)
                    + fabs(straight.regular[i][j].1 - through.regular[i][j].1);
                if step > apart {
                    apart = step;
                }
            }
        }
        assert!(
            apart > 1e-6,
            "a complex density that is not inversion-symmetric moves the two conventions by \
             {apart:.3e}: then the transfer is carrying the phases and not standing in for them"
        );
    }

    /// **A mesh the density does not match is refused, not reported as nothing to do.** The four cases a caller can
    /// get wrong are a density of the wrong length, a destination outside the mesh, a side that disagrees with the
    /// mesh's scale, and — the one that used to panic — any of them reaching a kernel with an index out of range.
    #[test]
    fn a_mesh_the_density_does_not_match_is_refused() {
        let side = 4.0;
        let split = Split {
            alpha: 0.9,
            images: 1,
            harmonics: 2,
            order: 8,
        };
        let basis = pair_basis();
        let short = [pair_density()];
        let mesh = MonkhorstPack::new(2, side).unwrap();
        assert!(
            matches!(
                home_cell_direct(&basis, &short, mesh, side, split),
                Err(EwaldError::Mesh { .. })
            ),
            "a density of the wrong length was accepted"
        );
        let full = [pair_density(); 8];
        assert!(
            matches!(
                home_cell_exchange(&basis, &full, mesh, mesh.points(), side, split),
                Err(EwaldError::Mesh { .. })
            ),
            "a destination outside the mesh was accepted"
        );
        assert!(
            matches!(
                home_cell_direct(&basis, &full, mesh, side * 1.001, split),
                Err(EwaldError::Mesh { .. })
            ),
            "a side that disagrees with the mesh's scale was accepted"
        );
    }
}

/// Complex home-cell matrix, with each element stored as `(real, imaginary)`.
pub type HomeCellMatrix = [[(f64, f64); MAX_FUNCTIONS]; MAX_FUNCTIONS];

/// Interaction contribution to one mesh point's Fock matrix. The background is separate from the
/// regular contraction so the diagonal-in-transfer term can be audited without subtracting totals.
pub struct HomeCellInteraction {
    /// `J − K/2` from the real and non-singular reciprocal sums.
    pub regular: HomeCellMatrix,
    /// `J − K/2` from the named background piece of the integrals.
    pub background: HomeCellMatrix,
}

/// Whether a mesh, a density and a destination describe the same cell.
///
/// These are caller errors, not cases to report as "nothing to do", so they are refused. The side is compared
/// against the mesh's scale with a band rather than an exact equality: `2π/side` computed by the caller and by the
/// mesh agree to the last bit only by luck, and an equality test would refuse a correct caller for a reason that
/// has nothing to do with the cell.
fn mesh_agrees(
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    side: f64,
) -> Result<(), EwaldError> {
    let scale = 2.0 * PI / side;
    let disagrees = !scale.is_finite() || fabs(scale - mesh.scale) > 1e-12 * mesh.scale;
    if density.len() != mesh.points() || destination >= mesh.points() || disagrees {
        return Err(EwaldError::Mesh {
            points: mesh.points(),
            density: density.len(),
            destination,
            scale,
        });
    }
    Ok(())
}

/// The empty interaction, so the two halves start from the same place.
fn no_interaction() -> HomeCellInteraction {
    HomeCellInteraction {
        regular: [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS],
        background: [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS],
    }
}

/// The direct half of the home-cell interaction: `Σ_q D(q)` against the zero-transfer kernel.
///
/// **It does not depend on the destination**, so a mesh build computes it once and adds it to every point's
/// matrix. The first version of this arithmetic sat inside a per-destination loop and recomputed it for each of
/// the `mesh.points()` calls that build one Fock matrix — 64 identical `n⁴` convolutions at order 4, for a matrix
/// that is the same 64 times over.
///
/// The summed density keeps its imaginary part. `Σ_q D(q)` is complex for any density that is not symmetric over
/// the mesh, and contracting only the real part with the direct kernel is a wrong number rather than a saving.
#[allow(clippy::needless_range_loop)] // four matrix indices in the Coulomb contraction
pub fn home_cell_direct(
    basis: &[Function],
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    side: f64,
    split: Split,
) -> Result<HomeCellInteraction, EwaldError> {
    let n = basis.len();
    if n == 0 {
        return Err(EwaldError::Empty);
    }
    if n > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells: n });
    }
    mesh_agrees(density, mesh, 0, side)?;
    let mut parted = no_interaction();
    let mut summed = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for d in density {
        for l in 0..n {
            for s in 0..n {
                summed[l][s].0 += d[l][s].0;
                summed[l][s].1 += d[l][s].1;
            }
        }
    }
    for i in 0..n {
        for j in 0..n {
            let mut regular = (0.0, 0.0);
            let mut background = (0.0, 0.0);
            for l in 0..n {
                for s in 0..n {
                    let direct = home_cell_pair_kernel(
                        &basis[i], &basis[j], &basis[l], &basis[s], side, split, [0.0; 3],
                    )?;
                    let value = (
                        direct.real.0 + direct.reciprocal.0,
                        direct.real.1 + direct.reciprocal.1,
                    );
                    let term = complex_product(summed[l][s], value);
                    regular.0 += term.0;
                    regular.1 += term.1;
                    background.0 += summed[l][s].0 * direct.background;
                    background.1 += summed[l][s].1 * direct.background;
                }
            }
            parted.regular[i][j] = regular;
            parted.background[i][j] = background;
        }
    }
    Ok(parted)
}

/// The exchange half at one mesh point: `−½` the transfer-weighted contraction, which is the one piece of the
/// interaction that does depend on the destination.
///
/// The transfer is `destination − source` and it attaches to the second pair, which is where momentum conservation
/// puts it: `J` is invariant under the transfer and `K` is not, and that pair of facts is what
/// `the_direct_term_does_not_know_the_destination` measures rather than asserts. Which kernel, at which transfer, and
/// with which factor of `−½` fills the matrix is not left to the comment: B3.29's
/// `the_exchange_is_the_kernel_at_the_transfer_to_its_source` reassembles one term by hand and compares.
#[allow(clippy::needless_range_loop)] // four matrix indices in the exchange contraction
pub fn home_cell_exchange(
    basis: &[Function],
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    side: f64,
    split: Split,
) -> Result<HomeCellInteraction, EwaldError> {
    let n = basis.len();
    if n == 0 {
        return Err(EwaldError::Empty);
    }
    if n > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells: n });
    }
    mesh_agrees(density, mesh, destination, side)?;
    let mut parted = no_interaction();
    for i in 0..n {
        for j in 0..n {
            let mut regular = (0.0, 0.0);
            let mut background = (0.0, 0.0);
            for l in 0..n {
                for s in 0..n {
                    for (q, d) in density.iter().enumerate() {
                        let rho = d[l][s];
                        // Exactly zero, not nearly: a zero entry contributes nothing, unlike a summed zero which
                        // may be a cancellation and must not be skipped.
                        if rho == (0.0, 0.0) {
                            continue;
                        }
                        let transfer = mesh.transfer(destination, q).ok_or(EwaldError::Mesh {
                            points: mesh.points(),
                            density: density.len(),
                            destination,
                            scale: mesh.scale,
                        })?;
                        let exchange = home_cell_pair_kernel(
                            &basis[i], &basis[l], &basis[j], &basis[s], side, split, transfer,
                        )?;
                        let value = (
                            exchange.real.0 + exchange.reciprocal.0,
                            exchange.real.1 + exchange.reciprocal.1,
                        );
                        let term = complex_product(rho, value);
                        regular.0 -= 0.5 * term.0;
                        regular.1 -= 0.5 * term.1;
                        background.0 -= 0.5 * rho.0 * exchange.background;
                        background.1 -= 0.5 * rho.1 * exchange.background;
                    }
                }
            }
            parted.regular[i][j] = regular;
            parted.background[i][j] = background;
        }
    }
    Ok(parted)
}

/// Contract the home-cell interaction at one mesh point. `density[q]` already contains the mesh weight and the
/// closed-shell factor of two. The direct term uses zero transfer, exchange uses the transfer from the source `q`
/// to `destination`. No orbital or occupation solve is done here.
///
/// This is [`home_cell_direct`] plus [`home_cell_exchange`], and it is the convenience for a caller that wants one
/// point. **A mesh Fock build should call the halves itself**: the direct term is the same matrix at every point,
/// so calling this per destination pays for it `mesh.points()` times.
///
/// # Errors
///
/// [`EwaldError::Empty`], [`EwaldError::Basis`], and [`EwaldError::Mesh`] for a density of the wrong length, a
/// destination outside the mesh, or a side that disagrees with the mesh's scale.
pub fn home_cell_interaction(
    basis: &[Function],
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    side: f64,
    split: Split,
) -> Result<HomeCellInteraction, EwaldError> {
    let mut whole = home_cell_direct(basis, density, mesh, side, split)?;
    let exchange = home_cell_exchange(basis, density, mesh, destination, side, split)?;
    for i in 0..MAX_FUNCTIONS {
        for j in 0..MAX_FUNCTIONS {
            whole.regular[i][j].0 += exchange.regular[i][j].0;
            whole.regular[i][j].1 += exchange.regular[i][j].1;
            whole.background[i][j].0 += exchange.background[i][j].0;
            whole.background[i][j].1 += exchange.background[i][j].1;
        }
    }
    Ok(whole)
}

/// The most mesh points a solve will hold on the stack: `4³`, the largest a [`MonkhorstPack`] builds.
pub const MAX_MESH_POINTS: usize = 64;

/// What a self-consistent mesh solve leaves behind.
#[derive(Debug)]
pub struct MeshScf {
    /// Per cell, in hartree: `Σ_d ½ tr[P_d (h + F_d)] + nuclear`, at the **returned** density and not at the last
    /// iterate -- the same rule [`PeriodicScf::energy`] follows at one point.
    pub energy: f64,
    /// The point-charge lattice plus the attraction's `G = 0` term, in hartree.
    pub nuclear: f64,
    /// `−½κ net² + ¼κ Σ_d w_d tr[(D_d S)²]`, in hartree. Reported, never folded into [`MeshScf::energy`], exactly as
    /// [`PeriodicScf::charge_term`] is: it is the price of the four `G = 0` terms and not part of the model's energy.
    pub charge_term: f64,
    /// `Σ_d tr[P_d S]`, measured from the returned density.
    pub electrons: f64,
    /// `N_e/2`: the levels occupied at **every** point. One occupation for the whole mesh is why no band here can be
    /// partly filled, and therefore why this cell cannot be described as a metal.
    pub occupied: usize,
    /// Points on the mesh.
    pub points: usize,
    /// Passes actually used.
    pub iterations: u32,
    /// `max_d ‖F_d D_d S − S D_d F_d‖` at the returned density, recomputed after the loop from the density itself.
    pub stationarity: f64,
    /// Whether the energy and the defect both settled before the pass count ran out.
    pub converged: bool,
    /// The Fermi level the returned density was built with, in hartree. Zero when the solve used the fixed
    /// occupation of B3.24, where there is no level to find.
    pub chemical_potential: f64,
    /// How far the occupations are from a closed shell: the largest `min(f, 1 − f)` over the levels of the last pass.
    /// Zero for the fixed occupation, a half for a level exactly half filled, and the number that says whether a
    /// smearing did anything at all.
    pub fractional: f64,
    /// `−Σ_d w_d Σ_o 2 [f ln f + (1 − f) ln(1 − f)]`, the occupations' entropy, at the **returned** density: the fills
    /// are re-solved from that density's spectrum rather than carried out of the loop, where they belong to the pass
    /// before. Zero for the fixed occupation, where every filling is 0 or 1 and the bracket is empty by definition, and
    /// at most `2 N_levels ln 2` per cell when every level is half filled.
    pub entropy: f64,
    /// `energy − σ·entropy`, the Mermin functional, in hartree. Reported and never folded into [`MeshScf::energy`]:
    /// at `σ = 0` the two are equal by definition (`entropy` is zero), and at `σ > 0` they are the values of two
    /// different functionals, so a column of `free_energy` at one width and `energy` at another is not a column of
    /// anything. The loop's own stationarity conditions are this functional's -- the occupations from the Fermi
    /// function at the solved potential, the orbitals from the Fock eigenvectors -- which is why it is worth reporting
    /// and not why it is proved to be the minimum.
    pub free_energy: f64,
}

/// What a density is worth on a mesh: the energy, the stationarity defect, and the two trace numbers behind the
/// charge report. Everything here is computed **from the density**, never carried along by a loop.
#[derive(Debug)]
pub struct MeshReport {
    /// Per cell, in hartree: `Σ_d ½ tr[P_d (h + F_d)] + nuclear`.
    pub energy: f64,
    /// `max_d ‖F_d D_d S − S D_d F_d‖`, with `D_d = P_d / w_d` so the number is the density's own defect and not the
    /// weighted one.
    pub stationarity: f64,
    /// `Σ_d tr[P_d S]`.
    pub electrons: f64,
    /// `−½κ net² + ¼κ Σ_d w_d tr[(D_d S)²]`.
    pub charge_term: f64,
}

/// `A B` for two complex home-cell matrices.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
fn complex_multiply(a: &HomeCellMatrix, b: &HomeCellMatrix, shells: usize) -> HomeCellMatrix {
    let mut product: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            let mut acc = (0.0, 0.0);
            for m in 0..shells {
                acc.0 += a[i][m].0 * b[m][j].0 - a[i][m].1 * b[m][j].1;
                acc.1 += a[i][m].0 * b[m][j].1 + a[i][m].1 * b[m][j].0;
            }
            product[i][j] = acc;
        }
    }
    product
}

/// The largest element of `A − B`, in the sum of the two component magnitudes.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
fn complex_distance(a: &HomeCellMatrix, b: &HomeCellMatrix, shells: usize) -> f64 {
    let mut worst = 0.0;
    for i in 0..shells {
        for j in 0..shells {
            let size = fabs(a[i][j].0 - b[i][j].0) + fabs(a[i][j].1 - b[i][j].1);
            if size > worst {
                worst = size;
            }
        }
    }
    worst
}

/// `Re tr(A B)`: the only trace these matrices need, and the imaginary half is zero for Hermitian factors.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
fn trace_product(a: &HomeCellMatrix, b: &HomeCellMatrix, shells: usize) -> f64 {
    let mut trace = 0.0;
    for i in 0..shells {
        for j in 0..shells {
            trace += a[i][j].0 * b[j][i].0 - a[i][j].1 * b[j][i].1;
        }
    }
    trace
}

/// A real matrix as a complex one, which is how the overlap enters the complex products.
fn real_to_complex(a: &Matrix, shells: usize) -> HomeCellMatrix {
    let mut lifted: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            lifted[i][j] = (a[i][j], 0.0);
        }
    }
    lifted
}

/// `‖F D S − S D F‖_max`: zero exactly at a stationary point, and the number [`MeshScf::stationarity`] reports.
fn share_defect(
    fock: &HomeCellMatrix,
    density: &HomeCellMatrix,
    overlap: &HomeCellMatrix,
    shells: usize,
) -> f64 {
    let left = complex_multiply(fock, &complex_multiply(density, overlap, shells), shells);
    let right = complex_multiply(overlap, &complex_multiply(density, fock, shells), shells);
    complex_distance(&left, &right, shells)
}

/// The Fock matrix at one mesh point, from a density that already carries its mesh weight: `h + J − ½K_d`.
#[allow(clippy::too_many_arguments)] // the cell, the mesh point, and the two halves of the interaction
fn point_fock(
    basis: &[Function],
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    side: f64,
    split: Split,
    one: &Matrix,
    direct: &HomeCellInteraction,
) -> Result<HomeCellMatrix, EwaldError> {
    let shells = basis.len();
    let exchange = home_cell_exchange(basis, density, mesh, destination, side, split)?;
    let mut fock: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            fock[i][j] = (
                one[i][j]
                    + direct.regular[i][j].0
                    + direct.background[i][j].0
                    + exchange.regular[i][j].0
                    + exchange.background[i][j].0,
                direct.regular[i][j].1
                    + direct.background[i][j].1
                    + exchange.regular[i][j].1
                    + exchange.background[i][j].1,
            );
        }
    }
    Ok(fock)
}

/// The Fermi–Dirac filling of a level at a chemical potential and a width, clamped so that a width far below the
/// level spacing saturates to an integer instead of overflowing the exponential.
fn fermi(level: f64, chemical: f64, width: f64) -> f64 {
    // `clamp` rather than two branches: the exponential is finite at 700 and infinite past it, and an infinite
    // filling is a NaN density. The kernel policy forbids `.min`/`.max` but not `clamp`, which is a core method and
    // panics only if its bounds are the wrong way round -- these are constants.
    let clamped = ((level - chemical) / width).clamp(-700.0, 700.0);
    1.0 / (1.0 + exp(clamped))
}

/// The chemical potential that puts `electrons` electrons on a spectrum, by bisection on the particle number, which is
/// monotone decreasing in it. The bracket is the spectrum's own range widened by ten widths, so no level sits on the
/// boundary and the bisection converges even when every level is degenerate.
#[allow(clippy::needless_range_loop)] // the indices run over the mesh and over the spectrum
fn chemical_potential(
    levels: &[[f64; MAX_FUNCTIONS]; MAX_MESH_POINTS],
    mesh: MonkhorstPack,
    shells: usize,
    electrons: f64,
    width: f64,
) -> f64 {
    let mut floor = levels[0][0];
    let mut top = floor;
    for d in 0..mesh.points() {
        for o in 0..shells {
            if levels[d][o] < floor {
                floor = levels[d][o];
            }
            if levels[d][o] > top {
                top = levels[d][o];
            }
        }
    }
    let degenerate = top <= floor || !top.is_finite();
    if degenerate {
        return floor;
    }
    // The count **increases** with the potential: a level fills once the potential is above it. So the low end of the
    // bracket is the empty side and the high end is the full one, forty widths being `e^{−40}` away from both. A width
    // far below the gap needs the potential to sit `ln(1/ε)·σ` outside the spectrum, which ten widths does not reach.
    //
    // The first version bracketed the two ends the other way round, so the bisection had no invariant to maintain and
    // converged to the end it started from: the empty side. Every filling came out zero, the density was zero, and a
    // zero density is trivially stationary with an energy that does not move -- so the loop reported convergence in two
    // passes with no electrons in the cell at all. The electron count the gate checks is what caught it.
    let mut low = floor - 40.0 * width;
    let mut high = top + 40.0 * width;
    for _ in 0..200 {
        let middle = 0.5 * (low + high);
        let mut count = 0.0;
        for d in 0..mesh.points() {
            let weight = match mesh.point(d) {
                Some((_, weight)) => weight,
                None => 0.0,
            };
            for o in 0..shells {
                count += 2.0 * weight * fermi(levels[d][o], middle, width);
            }
        }
        if count < electrons {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// **The energy and the stationarity defect at a density, recomputed from the density itself.**
///
/// This is the function the loop and the gates share, so that the number a solve reports is the number the assembly
/// gives at the density it returns. It is also the public way to ask what a density is worth: a density in flight, a
/// guess, or another solver's answer.
///
/// # Errors
///
/// [`EwaldError::Empty`], [`EwaldError::Basis`], [`EwaldError::Mesh`] (a density of the wrong length, or a side that
/// disagrees with the mesh's scale), [`EwaldError::Split`] and [`EwaldError::NoImages`].
pub fn mesh_report(
    basis: &[Function],
    density: &[HomeCellMatrix],
    sites: &[Site],
    mesh: MonkhorstPack,
    side: f64,
    split: Split,
) -> Result<MeshReport, EwaldError> {
    let shells = basis.len();
    if shells == 0 || sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    if shells > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells });
    }
    if shells > MAX_COMPLEX_FUNCTIONS {
        return Err(EwaldError::Complex { shells });
    }
    if !(side.is_finite() && side > 0.0 && split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split {
            side,
            alpha: split.alpha,
        });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    mesh_agrees(density, mesh, 0, side)?;

    let (one, home_overlap, charge) = home_one_electron(basis, sites, side, split);
    let volume = side * side * side;
    let kappa = PI / (volume * split.alpha * split.alpha);
    let nuclear = nuclear_piece(sites, side, split) - 0.5 * kappa * charge * charge;
    let overlap = real_to_complex(&home_overlap, shells);
    let direct = home_cell_direct(basis, density, mesh, side, split)?;

    let mut energy = nuclear;
    let mut stationarity = 0.0;
    let mut electrons = 0.0;
    let mut background = 0.0;
    for d in 0..mesh.points() {
        let weight = match mesh.point(d) {
            Some((_, weight)) if weight > 0.0 => weight,
            _ => {
                return Err(EwaldError::Mesh {
                    points: mesh.points(),
                    density: density.len(),
                    destination: d,
                    scale: mesh.scale,
                })
            }
        };
        let fock = point_fock(basis, density, mesh, d, side, split, &one, &direct)?;
        // `h + F`, which is what `½ tr[D(h + F)]` needs: `F` already carries `h` once.
        let mut half = fock;
        for i in 0..shells {
            for j in 0..shells {
                half[i][j].0 += one[i][j];
            }
        }
        energy += 0.5 * trace_product(&half, &density[d], shells);
        electrons += trace_product(&overlap, &density[d], shells);
        let local = share_defect(&fock, &density[d], &overlap, shells) / weight;
        if local > stationarity {
            stationarity = local;
        }
        let weighted = complex_multiply(&density[d], &overlap, shells);
        let square = complex_multiply(&weighted, &weighted, shells);
        let trace = (0..shells).fold(0.0, |acc, i| acc + square[i][i].0);
        background += trace / weight;
    }
    let net = electrons - charge;
    Ok(MeshReport {
        energy,
        stationarity,
        electrons,
        charge_term: -0.5 * kappa * net * net + 0.25 * kappa * background,
    })
}

/// `max_d ‖F_d D_d S − S D_d F_d‖` at a density, rebuilt from the density itself. [`mesh_report`]'s defect, on its
/// own, for a caller that has no use for the energy.
///
/// # Errors
///
/// As [`mesh_report`].
pub fn mesh_stationarity(
    basis: &[Function],
    density: &[HomeCellMatrix],
    sites: &[Site],
    mesh: MonkhorstPack,
    side: f64,
    split: Split,
) -> Result<f64, EwaldError> {
    Ok(mesh_report(basis, density, sites, mesh, side, split)?.stationarity)
}

/// **The self-consistent mesh solve: B3.24.**
///
/// The pass is the whole loop, and it is one sentence long: `J` does not know the destination, so it is built once;
/// the exchange carries the transfer, so it is built per point; `F_d = h + J − ½K_d` is diagonalised by B3.23's
/// Hermitian embedding; the lowest `N_e/2` levels are occupied **at every point**; the resulting weighted densities
/// are damped and the mix goes back into `density`.
///
/// `density` is the caller's: it enters as the guess and leaves as the converged one, one matrix per mesh point with
/// the mesh weight and the closed-shell factor of two already in it — the convention [`home_cell_direct`] documents,
/// so `Σ_d tr[P_d S]` is the electron count and no weight appears twice.
///
/// Three ceilings are structural rather than conventional, and all three are stated as refusals or as fields:
///
/// - **One occupation for the whole mesh.** Every point fills the same number of levels, so no band can be partly
///   filled and this cell cannot be a metal. A metal needs an occupation that depends on `k`, which is a different
///   solve and not a switch here.
/// - **The home-cell model of B3.21.** The orbital images of both pairs and momentum conservation between two
///   independent wavevectors are absent, and B3.22's measured offset size is the size of that omission.
/// - **Eight functions**, because the Hermitian embedding doubles the matrix and [`MAX_FUNCTIONS`] is 16.
///
/// # Errors
///
/// [`EwaldError::Empty`], [`EwaldError::Basis`], [`EwaldError::Complex`], [`EwaldError::Occupation`] (an odd electron
/// count, or more occupied orbitals than the basis holds), [`EwaldError::Split`], [`EwaldError::NoImages`], and
/// [`EwaldError::Mesh`] for a density slice that is not one matrix per mesh point or a side that disagrees with the
/// mesh's scale.
#[allow(clippy::too_many_arguments)] // the cell, the mesh, the occupation and the caller's density
pub fn mesh_scf(
    basis: &[Function],
    density: &mut [HomeCellMatrix],
    sites: &[Site],
    mesh: MonkhorstPack,
    side: f64,
    split: Split,
    electrons: usize,
    iterations: usize,
) -> Result<MeshScf, EwaldError> {
    mesh_solve(
        basis, density, sites, mesh, side, split, electrons, iterations, 0.0,
    )
}

/// **The same loop with a Fermi–Dirac occupation: B3.27.**
///
/// B3.24 occupied the lowest `N_e/2` levels at every point, and every ceiling since repeated the consequence: no band
/// could be partly filled, so no cell could be described as a metal. Here the occupation is a Fermi function of the
/// level relative to a chemical potential that is solved for the mesh as a whole:
///
/// ```text
/// f_{d,i} = 1 / (1 + e^{(ε_{d,i} − μ)/σ})        Σ_d w_d Σ_i 2 f_{d,i} = N_e
/// ```
///
/// `μ` is the one number in the loop that is not a property of a point, so it is solved once per pass from the whole
/// spectrum and used by the next pass — lagged, like the density itself, and exact at the fixed point where both
/// converge. The distinct spectrum is the **even columns** of the embedding's wide result, since B3.23's construction
/// returns every level twice; reading the fillings off the doubled list would put two electrons on every level.
///
/// Two things this is not. The energy is the electronic energy of the density, not a Mermin free energy: there is no
/// `−σ·S` entropy term in it, so at a width that matters the number is not the free energy of the smeared system and
/// is not comparable at two different widths. And a fractional occupation is not a Fermi surface: nothing here
/// measures where the occupied set ends in the zone, so "this cell can be a metal" means the occupation can now say
/// so, not that anything did.
///
/// # Errors
///
/// As [`mesh_scf`], and [`EwaldError::Width`] for a width that is not finite and positive.
#[allow(clippy::too_many_arguments)] // the cell, the mesh, the occupation, the density and the width
pub fn mesh_scf_smeared(
    basis: &[Function],
    density: &mut [HomeCellMatrix],
    sites: &[Site],
    mesh: MonkhorstPack,
    side: f64,
    split: Split,
    electrons: usize,
    iterations: usize,
    width: f64,
) -> Result<MeshScf, EwaldError> {
    if !(width.is_finite() && width > 0.0) {
        return Err(EwaldError::Width { width });
    }
    mesh_solve(
        basis, density, sites, mesh, side, split, electrons, iterations, width,
    )
}

/// The loop both entry points share. `width == 0.0` is the fixed occupation of B3.24 and the only value that skips
/// the chemical potential entirely; every other value is a Fermi–Dirac filling of the same spectrum.
#[allow(clippy::too_many_arguments)] // the cell, the mesh, the occupation, the density and the width
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
fn mesh_solve(
    basis: &[Function],
    density: &mut [HomeCellMatrix],
    sites: &[Site],
    mesh: MonkhorstPack,
    side: f64,
    split: Split,
    electrons: usize,
    iterations: usize,
    width: f64,
) -> Result<MeshScf, EwaldError> {
    let shells = basis.len();
    let occupied = electrons / 2;
    if shells == 0 || sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    if shells > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells });
    }
    if shells > MAX_COMPLEX_FUNCTIONS {
        return Err(EwaldError::Complex { shells });
    }
    if electrons % 2 != 0 || occupied < 1 || occupied > shells {
        return Err(EwaldError::Occupation { electrons });
    }
    if !(side.is_finite() && side > 0.0 && split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split {
            side,
            alpha: split.alpha,
        });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    mesh_agrees(density, mesh, 0, side)?;

    let (one, home_overlap, charge) = home_one_electron(basis, sites, side, split);
    let volume = side * side * side;
    let kappa = PI / (volume * split.alpha * split.alpha);
    let nuclear = nuclear_piece(sites, side, split) - 0.5 * kappa * charge * charge;
    let overlap = real_to_complex(&home_overlap, shells);
    let x = orthonormaliser(&home_overlap, shells);
    let points = mesh.points();
    let mut next = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_MESH_POINTS];
    let mut levels = [[0.0f64; MAX_FUNCTIONS]; MAX_MESH_POINTS];
    let mut coefficients = [[[(0.0, 0.0); MAX_COMPLEX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_MESH_POINTS];
    let mut chemical = 0.0;
    let mut fractional = 0.0;
    let mut previous = f64::MAX;
    let mut converged = false;
    let mut used = 0u32;

    for iteration in 0..iterations {
        let direct = home_cell_direct(basis, density, mesh, side, split)?;
        let mut energy = nuclear;
        let mut defect = 0.0;
        // Phase one: every point's Fock matrix, its distinct spectrum, and the coefficients of each level. With a
        // Fermi occupation a pass cannot be decided one point at a time, because the chemical potential is one number
        // for the whole mesh -- so the spectrum is collected first and the densities are built second.
        for d in 0..points {
            let weight = match mesh.point(d) {
                Some((_, weight)) if weight > 0.0 => weight,
                _ => {
                    return Err(EwaldError::Mesh {
                        points,
                        density: density.len(),
                        destination: d,
                        scale: mesh.scale,
                    })
                }
            };
            let fock = point_fock(basis, density, mesh, d, side, split, &one, &direct)?;
            let mut half = fock;
            let mut re = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            let mut im = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            for i in 0..shells {
                for j in 0..shells {
                    half[i][j].0 += one[i][j];
                    re[i][j] = fock[i][j].0;
                    im[i][j] = fock[i][j].1;
                }
            }
            // The energy and the defect are the *input* density's: they are the numbers that decide whether this pass
            // moved, and the loop reports them from the density it returns only at the end.
            energy += 0.5 * trace_product(&half, &density[d], shells);
            let local = share_defect(&fock, &density[d], &overlap, shells) / weight;
            if local > defect {
                defect = local;
            }
            let (values, vectors) = complex_eigen(&re, &im, &x, shells);
            // The column is `2 o`, not `o`: the embedding returns every level **twice**, so the distinct spectrum is
            // the even columns of the wide result, and the filling of a level must be read from the level and not
            // from its pair.
            for o in 0..shells {
                levels[d][o] = values[2 * o];
                let column = 2 * o;
                for i in 0..shells {
                    coefficients[d][o][i] = (vectors[i][column], vectors[shells + i][column]);
                }
            }
        }
        used = iteration as u32 + 1;
        // One number in the pass is not a property of a point: the chemical potential. It is solved from the pass's
        // whole spectrum, so every filling below is consistent with the levels it came from.
        if width > 0.0 {
            chemical = chemical_potential(&levels, mesh, shells, electrons as f64, width);
        }
        // Phase two: occupations, and the density each of them contributes.
        fractional = 0.0;
        for d in 0..points {
            let weight = match mesh.point(d) {
                Some((_, weight)) => weight,
                None => 0.0,
            };
            let mut built: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
            for o in 0..shells {
                let filling = if width > 0.0 {
                    fermi(levels[d][o], chemical, width)
                } else if o < occupied {
                    1.0
                } else {
                    0.0
                };
                let distance = if filling < 0.5 {
                    filling
                } else {
                    1.0 - filling
                };
                if distance > fractional {
                    fractional = distance;
                }
                if filling == 0.0 {
                    continue;
                }
                for i in 0..shells {
                    for j in 0..shells {
                        let left = coefficients[d][o][i];
                        let right = coefficients[d][o][j];
                        built[i][j].0 +=
                            2.0 * weight * filling * (left.0 * right.0 + left.1 * right.1);
                        built[i][j].1 +=
                            2.0 * weight * filling * (left.1 * right.0 - left.0 * right.1);
                    }
                }
            }
            next[d] = built;
        }
        // Damping, and never on the first pass: the first pass turns the guess into a density built from `h` alone,
        // which is the core guess the molecular loop opens with and for the same reason.
        for d in 0..points {
            for i in 0..shells {
                for j in 0..shells {
                    let built = next[d][i][j];
                    let old = density[d][i][j];
                    density[d][i][j] = if iteration == 0 {
                        built
                    } else {
                        (
                            MIX * built.0 + (1.0 - MIX) * old.0,
                            MIX * built.1 + (1.0 - MIX) * old.1,
                        )
                    };
                }
            }
        }
        let change = fabs(energy - previous);
        previous = energy;
        if iteration > 0 && change < CONVERGED && defect < STATIONARY {
            converged = true;
            break;
        }
    }

    // The reported numbers are the returned density's, recomputed by the assembly rather than carried out of the
    // loop: a loop that broke on a stale matrix would pass its own check and fail the gate that recomputes.
    let report = mesh_report(basis, density, sites, mesh, side, split)?;

    // The entropy is the returned density's, like every other reported number, so the fills are re-solved from that
    // density's spectrum rather than taken from the last pass -- the last pass built a density from the pass before it.
    // This is one extra Fock build and one extra diagonalisation per point, and only when the width is not zero.
    let mut entropy = 0.0;
    if width > 0.0 {
        let direct = home_cell_direct(basis, density, mesh, side, split)?;
        for d in 0..points {
            let fock = point_fock(basis, density, mesh, d, side, split, &one, &direct)?;
            let mut re = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            let mut im = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            for i in 0..shells {
                for j in 0..shells {
                    re[i][j] = fock[i][j].0;
                    im[i][j] = fock[i][j].1;
                }
            }
            let (values, _) = complex_eigen(&re, &im, &x, shells);
            for o in 0..shells {
                levels[d][o] = values[2 * o];
            }
        }
        chemical = chemical_potential(&levels, mesh, shells, electrons as f64, width);
        for d in 0..points {
            let weight = match mesh.point(d) {
                Some((_, weight)) => weight,
                None => 0.0,
            };
            for o in 0..shells {
                let filling = fermi(levels[d][o], chemical, width);
                // `0 ln 0` is zero by the limit, and a filling that is exactly 0 or 1 contributes nothing: only a
                // partly filled level has entropy, which is the statement the whole rung turns on.
                if filling > 0.0 && filling < 1.0 {
                    entropy += -2.0
                        * weight
                        * (filling * ln(filling) + (1.0 - filling) * ln(1.0 - filling));
                }
            }
        }
    }
    Ok(MeshScf {
        energy: report.energy,
        nuclear,
        charge_term: report.charge_term,
        electrons: report.electrons,
        occupied,
        points,
        iterations: used,
        stationarity: report.stationarity,
        converged,
        chemical_potential: chemical,
        fractional,
        entropy,
        free_energy: report.energy - width * entropy,
    })
}

/// B3.23: the Fock spectrum on a mesh, at a fixed density.
///
/// The interaction of B3.21 is gated; this rung puts the interaction's eigenproblem on the mesh. What it does *not*
/// do is occupy the mesh self-consistently — the density is the closed-shell one and is the same at every point, so
/// these are bands in a fixed operator rather than a converged band structure. The gates below are written so that
/// each of them fails if a piece of that sentence is dropped: the imaginary part has to be there off `k = 0`, the
/// doubling has to hold exactly, and `k = 0` has to return the real solve.
#[cfg(test)]
mod mesh_band_tests {
    use super::*;

    fn split() -> Split {
        Split {
            alpha: 0.9,
            images: 2,
            harmonics: 5,
            order: QUADRATURE_ORDER,
        }
    }

    /// Two `s` shells, one on the nucleus and one displaced: the displaced centre is what gives the exchange a
    /// real-space summand that is not even in the lattice vector, and hence an imaginary part off `k = 0`.
    fn basis() -> [Function; 2] {
        [
            Function::new(&[Primitive::s([0.0; 3], 1.1)], &[1.0]),
            Function::new(&[Primitive::s([0.8, 0.0, 0.0], 0.7)], &[1.0]),
        ]
    }

    fn sites() -> [Site; 1] {
        [Site {
            at: [0.0; 3],
            charge: 2.0,
        }]
    }

    /// A real, symmetric, closed-shell density: the fixed density the bands are drawn in.
    fn density() -> Matrix {
        let mut density: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        density[0][0] = 0.9;
        density[0][1] = 0.2;
        density[1][0] = 0.2;
        density[1][1] = 0.35;
        density
    }

    /// **One mesh point is the real solve.** At `order = 1` the only point is `k = 0`, the exchange carries no
    /// wavevector, and `mesh_bands` must return the eigenvalues of `periodic_fock`'s matrix under the same metric —
    /// each level twice. The comparison is against the assembly B3.20 pinned to published energies, so what it
    /// measures is the band path, not the integral.
    #[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
    #[test]
    fn the_gamma_levels_are_the_real_solution() {
        let side = 4.0;
        let split = split();
        let basis = basis();
        let sites = sites();
        let density = density();

        let reference = periodic_fock(&basis, &density, &sites, side, split).unwrap();
        let x = orthonormaliser(&reference.overlap, 2);
        let (expected, _) = solve_generalised(&reference.matrix, &x, 2);

        let mesh = MonkhorstPack::new(1, side).unwrap();
        let mut values = [[0.0; MAX_FUNCTIONS]; 1];
        let bands = mesh_bands(&basis, &sites, &density, mesh, side, split, &mut values).unwrap();
        assert_eq!(bands.points, 1);
        assert_eq!(bands.levels, 4);
        let spread = fabs(expected[0] - expected[1]);
        assert!(
            spread > 1e-3,
            "the two levels are {spread:.3e} apart, too close for the comparison to mean anything"
        );
        for level in 0..2 {
            // Each level appears twice; the lower of each pair is the real solve's level.
            let here = values[0][2 * level];
            let residue = fabs(here - expected[level]);
            assert!(
                residue < 1e-9,
                "level {level}: bands {here:+.12}, real solve {:+.12} (residue {residue:.3e})",
                expected[level]
            );
        }
        assert!(
            bands.biggest_imaginary < 1e-14,
            "the imaginary part at k = 0 is {:.3e}, which should be zero",
            bands.biggest_imaginary
        );
    }

    /// **The imaginary part off `k = 0` is not zero**, and the number says how large it gets: this is what makes a
    /// real solve with the imaginary part dropped wrong rather than merely unnecessary. The gate asserts the size so
    /// that a change which makes the exchange real again — a lost phase, a transfer passed as zero — fails here
    /// instead of quietly turning the band code into the `k = 0` code.
    #[test]
    fn the_exchange_is_complex_off_gamma() {
        let side = 4.0;
        let split = split();
        let basis = basis();
        let (one, _, _) = home_one_electron(&basis, &sites(), side, split);
        let density = density();
        let wavevector = [0.37, 0.0, 0.0];
        let (re, im) = fock_at_transfer(&basis, &density, &one, side, split, wavevector).unwrap();
        let mut biggest = 0.0;
        for row in im.iter().take(2) {
            for entry in row.iter().take(2) {
                let size = fabs(*entry);
                if size > biggest {
                    biggest = size;
                }
            }
        }
        let real = fabs(re[0][0]) + fabs(re[1][1]);
        assert!(
            real > 1e-2,
            "the real part is {real:.3e}, too small for the imaginary size to be interesting"
        );
        assert!(
            biggest > 1e-4,
            "the imaginary part at k = 0.37 is {biggest:.3e}: the exchange is real, so the bands are \
             not getting off k = 0"
        );
    }

    /// **Time reversal pairs the bands.** The basis is real and the Fock matrix is Hermitian, so `F(k)` and `F(-k)`
    /// have the same spectrum. This is a symmetry of the *whole* assembly — the phases, the transfers and the metric —
    /// and it fails if a transfer is dropped, doubled, or passed with the wrong sign.
    #[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
    #[test]
    fn time_reversal_pairs_the_bands() {
        let side = 4.0;
        let split = split();
        let basis = basis();
        let sites = sites();
        let density = density();
        let (one, home_overlap, _) = home_one_electron(&basis, &sites, side, split);
        let x = orthonormaliser(&home_overlap, 2);
        let forward = [0.29, 0.13, 0.0];
        let backward = [-0.29, -0.13, 0.0];
        let (re, im) = fock_at_transfer(&basis, &density, &one, side, split, forward).unwrap();
        let (re_back, im_back) =
            fock_at_transfer(&basis, &density, &one, side, split, backward).unwrap();
        let (here, _) = complex_eigen(&re, &im, &x, 2);
        let (there, _) = complex_eigen(&re_back, &im_back, &x, 2);
        let mut worst = 0.0;
        for level in 0..4 {
            let residue = fabs(here[level] - there[level]);
            if residue > worst {
                worst = residue;
            }
        }
        assert!(
            worst < 1e-10,
            "k and -k differ by {worst:.3e} in the levels, so the phases are not pairing"
        );
    }

    /// **The embedding doubles every level, and the mesh run says so.** `complex_eigen` maps a Hermitian problem onto
    /// a real one twice its size, so the spectrum comes back with every level repeated. The gate measures the pairing
    /// over a mesh with more than one point rather than trusting the construction.
    #[test]
    fn the_embedding_doubles_every_level() {
        let side = 4.0;
        let split = split();
        let basis = basis();
        let sites = sites();
        let density = density();
        let mesh = MonkhorstPack::new(2, side).unwrap();
        let points = mesh.points();
        let mut values = [[0.0; MAX_FUNCTIONS]; 8];
        let bands = mesh_bands(
            &basis,
            &sites,
            &density,
            mesh,
            side,
            split,
            &mut values[..points],
        )
        .unwrap();
        // Level 0 and level 2 are two *different* levels: the doubling is only visible if the pair's neighbours are
        // further away than the pair's own gap.
        let spread = fabs(values[0][2] - values[0][0]);
        assert!(
            spread > 1e-4,
            "the levels at the first point are {spread:.3e} apart, too close to see the doubling"
        );
        assert!(
            bands.doubling < 1e-11,
            "a level and its pair differ by {:.3e}: the embedding is not the one written down",
            bands.doubling
        );
        assert!(
            bands.biggest_imaginary > 1e-4,
            "the largest imaginary part over the mesh is {:.3e}: the mesh is not leaving k = 0",
            bands.biggest_imaginary
        );
    }

    /// **A basis the embedding cannot hold is refused**, and a buffer that cannot hold the mesh is refused: both are
    /// ceilings of this rung, and a refusal is how they are stated.
    #[test]
    fn the_ceilings_are_refusals() {
        let side = 4.0;
        let split = split();
        let sites = sites();
        let density = density();
        let shell = Function::new(&[Primitive::s([0.0; 3], 1.1)], &[1.0]);
        let wide = [shell; 9];
        let mut values = [[0.0; MAX_FUNCTIONS]; 8];
        let mesh = MonkhorstPack::new(1, side).unwrap();
        match mesh_bands(&wide, &sites, &density, mesh, side, split, &mut values) {
            Err(EwaldError::Complex { shells }) => assert_eq!(shells, 9),
            other => panic!("nine shells should be refused, got {other:?}"),
        }
        let mesh = MonkhorstPack::new(2, side).unwrap();
        let basis = basis();
        let mut one = [[0.0; MAX_FUNCTIONS]; 1];
        match mesh_bands(&basis, &sites, &density, mesh, side, split, &mut one) {
            Err(EwaldError::Levels { points, slots }) => {
                assert_eq!(points, 8);
                assert_eq!(slots, 1);
            }
            other => {
                panic!("a one-point buffer for an eight-point mesh should be refused: {other:?}")
            }
        }
    }
}

/// B3.24: the self-consistent mesh solve.
///
/// The gates are written against the two things a loop can fake: settling and converging to the right place. Every
/// reported number is recomputed from the returned density by [`mesh_report`], and the single-point case is compared
/// against [`periodic_scf`] — a different loop on the same assembly — rather than against a stored number, because
/// the split these tests use is deliberately cheap and its energy is not a physical one. What the split has to be is
/// the *same* on both sides, which is what makes the comparison a comparison of loops.
#[cfg(test)]
mod mesh_scf_tests {
    use super::*;

    /// A split small enough to run a hundred passes in a test, and identical on both sides of every comparison.
    /// Convergence of the lattice sum is B3.16–B3.20's, gated there against published numbers; a gate here that
    /// compared one crude split against another would be measuring the wrong thing, so it compares routes instead.
    /// The quadrature order is eight rather than forty for the same reason: `ewald_eri_at` rebuilds its Legendre
    /// nodes on every call (#338), and a pass is a thousand calls.
    pub(super) fn cheap() -> Split {
        Split {
            alpha: 1.0,
            images: 1,
            harmonics: 2,
            order: 8,
        }
    }

    /// Helium in a box: one `s` shell, so the cell is the smallest that has a charge and an energy at all.
    fn cell() -> ([Function; 1], [Site; 1]) {
        (
            [Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0])],
            [Site {
                at: [0.0; 3],
                charge: 2.0,
            }],
        )
    }

    /// Two `s` shells, one on the nucleus and one displaced. Both on one centre would not do: with every function
    /// sharing a centre the exchange's wavevector dependence comes out as a scalar multiplying one fixed matrix, the
    /// orbitals cannot turn, and the converged density is the same at every point -- which is exactly what the first
    /// version of the variation gate measured, at 1e-6 and below. The displaced centre is what makes the mesh's
    /// density per-point rather than repeated.
    pub(super) fn pair() -> [Function; 2] {
        [
            Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]),
            Function::new(&[Primitive::s([1.2, 0.0, 0.0], 1.0)], &[1.0]),
        ]
    }

    /// **One mesh point is the zone-centre solve.** `order = 1` has a single point, every transfer is zero, and the
    /// mesh loop must land on the fixed point of `periodic_scf` — a different loop (DIIS, molecular mixing, a real
    /// eigensolver) on the same assembly. The energy is asserted non-vacuous first, and the band is printed either
    /// way.
    #[test]
    fn the_single_point_mesh_is_the_zero_wavevector_solve() {
        let side = 5.0;
        let split = cheap();
        let (basis, sites) = cell();
        let mut density = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
        let mesh = MonkhorstPack::new(1, side).unwrap();
        let scf = mesh_scf(&basis, &mut density, &sites, mesh, side, split, 2, 60).unwrap();
        assert!(
            scf.converged,
            "the mesh loop used {} passes and stopped",
            scf.iterations
        );
        let reference = periodic_scf(&basis, &sites, side, split, 2, 60).unwrap();
        assert!(
            reference.converged,
            "the zone-centre loop used {} iterations and stopped",
            reference.iterations
        );
        assert!(
            fabs(scf.energy) > 1e-2,
            "the energy is {:.3e}, too small for the comparison to mean anything",
            scf.energy
        );
        let band = fabs(scf.energy - reference.energy);
        assert!(
            band < 1e-8,
            "the mesh gives {:.15} against the zone-centre solve {:.15} (band {band:.3e})",
            scf.energy,
            reference.energy
        );
        assert!(
            fabs(scf.electrons - 2.0) < 1e-10,
            "the density holds {:.15} electrons",
            scf.electrons
        );
        assert!(
            scf.stationarity < 1e-8,
            "the returned density is {:.3e} from stationary",
            scf.stationarity
        );
        assert_eq!(scf.points, 1);
        assert_eq!(scf.occupied, 1);
    }

    /// **The eight-point mesh is not the zone centre.** A mesh whose energy equals the `k = 0` energy is a mesh that
    /// is not carrying the wavevector: this asserts the difference and prints it, so the next rung can see how much
    /// the mesh is worth rather than being told that it is worth something.
    #[test]
    fn the_eight_point_mesh_is_not_the_zone_centre() {
        let side = 5.0;
        let split = cheap();
        let (basis, sites) = cell();
        let mut one = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
        let gamma = mesh_scf(
            &basis,
            &mut one,
            &sites,
            MonkhorstPack::new(1, side).unwrap(),
            side,
            split,
            2,
            60,
        )
        .unwrap();
        let mut eight = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
        let mesh = MonkhorstPack::new(2, side).unwrap();
        let whole = mesh_scf(&basis, &mut eight, &sites, mesh, side, split, 2, 60).unwrap();
        assert!(gamma.converged && whole.converged, "a loop stopped early");
        let gap = fabs(whole.energy - gamma.energy);
        assert!(
            gap > 1e-6,
            "the mesh {:.15} against the zone centre {:.15} (gap {gap:.3e})",
            whole.energy,
            gamma.energy
        );
        assert!(
            fabs(whole.electrons - 2.0) < 1e-10,
            "the mesh density holds {:.15} electrons",
            whole.electrons
        );
        assert_eq!(whole.points, 8);
    }

    /// **The converged density is stationary, and the gate builds the number rather than reading it.** The loop's own
    /// convergence test looks at the density at the start of the pass that broke; this calls [`mesh_report`] on the
    /// returned density, which is the claim a caller would like to trust, and it also checks that the density is not
    /// the same matrix at every point — otherwise "self-consistent on a mesh" would mean "self-consistent at Γ, eight
    /// times".
    #[allow(clippy::needless_range_loop)] // the indices run over the mesh and over matrix positions
    #[test]
    fn the_converged_density_is_stationary_and_point_dependent() {
        let side = 5.0;
        let split = cheap();
        let basis = pair();
        let sites = [Site {
            at: [0.0; 3],
            charge: 2.0,
        }];
        let mesh = MonkhorstPack::new(2, side).unwrap();
        let mut density = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
        let scf = mesh_scf(&basis, &mut density, &sites, mesh, side, split, 2, 80).unwrap();
        assert!(
            scf.converged,
            "the loop used {} passes and stopped",
            scf.iterations
        );
        let reported = mesh_report(&basis, &density, &sites, mesh, side, split).unwrap();
        let residue = fabs(reported.stationarity - scf.stationarity);
        assert!(
            residue < 1e-15,
            "the loop reported {:.3e} and the assembly gives {:.3e}",
            scf.stationarity,
            reported.stationarity
        );
        assert!(
            reported.stationarity < 1e-8,
            "the returned density is {:.3e} from stationary",
            reported.stationarity
        );
        let band = fabs(reported.energy - scf.energy);
        assert!(
            band < 1e-14,
            "the loop reported {:.15} and the assembly gives {:.15}",
            scf.energy,
            reported.energy
        );
        assert!(
            fabs(reported.electrons - 2.0) < 1e-10,
            "the density holds {:.15} electrons",
            reported.electrons
        );
        let mut spread = 0.0;
        for q in 1..mesh.points() {
            for i in 0..2 {
                for j in 0..2 {
                    let size = fabs(density[q][i][j].0 - density[0][i][j].0)
                        + fabs(density[q][i][j].1 - density[0][i][j].1);
                    if size > spread {
                        spread = size;
                    }
                }
            }
        }
        assert!(
            spread > 1e-6,
            "the density differs by {spread:.3e}: one matrix eight times"
        );
    }

    /// **Four electrons occupy two levels, and the occupation is what makes the density idempotent.** This is the
    /// gate for the embedding's doubling meeting the occupation rule: the solve returns every level twice, so the
    /// occupied orbitals are columns `0, 2, 4, …` — taking the first `occupied` columns would fill one level twice.
    /// The number that catches it is `tr[(DS)²]`, which is `2 N_e = 8` for a two-level closed shell and **16** for one
    /// level filled with four electrons. Two helium sites, four electrons, a neutral cell -- and one point, because
    /// the question is about the occupation of the embedding's doubled spectrum and not about the mesh, which is
    /// eight times the cost for none of the evidence.
    #[allow(clippy::needless_range_loop)] // the indices run over the mesh and over matrix positions
    #[test]
    fn two_sites_occupy_two_levels() {
        let side = 6.0;
        let split = cheap();
        let basis = [
            Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]),
            Function::new(&[Primitive::s([0.5 * side, 0.0, 0.0], 0.8)], &[1.0]),
        ];
        let sites = [
            Site {
                at: [0.0; 3],
                charge: 2.0,
            },
            Site {
                at: [0.5, 0.0, 0.0],
                charge: 2.0,
            },
        ];
        let mesh = MonkhorstPack::new(1, side).unwrap();
        let mut density = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
        let scf = mesh_scf(&basis, &mut density, &sites, mesh, side, split, 4, 80).unwrap();
        assert!(
            scf.converged,
            "the loop used {} passes and stopped",
            scf.iterations
        );
        assert_eq!(scf.occupied, 2);
        assert!(
            fabs(scf.electrons - 4.0) < 1e-10,
            "the density holds {:.15} electrons against four protons",
            scf.electrons
        );
        assert!(
            scf.stationarity < 1e-8,
            "the returned density is {:.3e} from stationary",
            scf.stationarity
        );
        let (_, home_overlap, _) = home_one_electron(&basis, &sites, side, split);
        let overlap = real_to_complex(&home_overlap, 2);
        let mut idempotency = 0.0;
        for d in 0..mesh.points() {
            let weight = mesh.point(d).unwrap().1;
            let weighted = complex_multiply(&density[d], &overlap, 2);
            let square = complex_multiply(&weighted, &weighted, 2);
            let trace = (0..2).fold(0.0, |acc, i| acc + square[i][i].0);
            idempotency += trace / weight;
        }
        let residue = fabs(idempotency - 8.0);
        assert!(
            residue < 1e-8,
            "tr[(DS)²] is {idempotency:.12} against 8 for two levels: {residue:.3e}"
        );
    }

    /// **The ceilings that are refusals.** An odd electron count has no closed shell; more occupied orbitals than the
    /// basis holds cannot be filled; a density slice that is not one matrix per point describes a cell the mesh does
    /// not; and nine shells will not fit the Hermitian embedding. Each is a number the caller gets instead of a
    /// matrix of nonsense.
    #[test]
    fn the_ceilings_are_refusals() {
        let side = 5.0;
        let split = cheap();
        let (basis, sites) = cell();
        let mesh = MonkhorstPack::new(2, side).unwrap();
        let mut one = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1];
        match mesh_scf(&basis, &mut one, &sites, mesh, side, split, 3, 10) {
            Err(EwaldError::Occupation { electrons }) => assert_eq!(electrons, 3),
            other => panic!("three electrons should be refused, got {other:?}"),
        }
        let wide = [
            Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]),
            Function::new(&[Primitive::s([0.0; 3], 1.7)], &[1.0]),
        ];
        match mesh_scf(&wide, &mut one, &sites, mesh, side, split, 6, 10) {
            Err(EwaldError::Occupation { electrons }) => assert_eq!(electrons, 6),
            other => panic!("three orbitals in two shells should be refused: {other:?}"),
        }
        match mesh_scf(&basis, &mut one, &sites, mesh, side, split, 2, 10) {
            Err(EwaldError::Mesh {
                points, density, ..
            }) => {
                assert_eq!(points, 8);
                assert_eq!(density, 1);
            }
            other => panic!("a one-matrix slice for eight points should be refused: {other:?}"),
        }
        let shell = Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]);
        let tall = [shell; 9];
        let mut eight = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 8];
        match mesh_scf(&tall, &mut eight, &sites, mesh, side, split, 2, 10) {
            Err(EwaldError::Complex { shells }) => assert_eq!(shells, 9),
            other => panic!("nine shells should be refused, got {other:?}"),
        }
    }
}

/// B3.25: the two ladders.
///
/// A single number cannot say whether it is converged, and this model has two independent axes: the `k`-mesh, which
/// is a quadrature of the zone, and the box, which is a physical change of the cell. The gates below run both and then
/// compare them — the comparison is the rung's claim, and it is what tells a later rung which axis to spend on.
///
/// Every rung uses one `s` shell. That is not a shortcut for the sake of speed: with one shell the density is fixed by
/// `S` alone, so the self-consistent part settles in a single pass and what the numbers below measure is the energy's
/// dependence on the mesh and on the box, with no mixing history in them. The self-consistency of a density that
/// actually moves is B3.24's gate, and this rung does not repeat it.
#[cfg(test)]
mod mesh_ladder_tests {
    use super::mesh_scf_tests::cheap;
    use super::*;

    /// The production split rule of B3.14, as the `k = 0` tests use it: derived, so two of them at different `α`
    /// differ in every count and the comparison between them is a comparison of two real summations. It is also the
    /// expensive way to build a split — a derived `α = 1.0` is eleven reciprocal shells, three images and the full
    /// quadrature against the cheap split's two, one and eight — so only the gate that is *about* the split uses it.
    fn derived(side: f64, alpha: f64) -> Split {
        periodic_fock_tests::split(side, alpha, 4.0)
    }

    fn cell() -> ([Function; 1], [Site; 1]) {
        (
            [Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0])],
            [Site {
                at: [0.0; 3],
                charge: 2.0,
            }],
        )
    }

    /// One rung of a ladder: the converged solve for a cell, a side and a mesh order.
    pub(super) fn rung(
        basis: &[Function],
        sites: &[Site],
        side: f64,
        order: usize,
        split: Split,
    ) -> MeshScf {
        let mesh = MonkhorstPack::new(order, side).expect("a mesh order in one to four");
        let points = mesh.points();
        let mut density = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_MESH_POINTS];
        mesh_scf(
            basis,
            &mut density[..points],
            sites,
            mesh,
            side,
            split,
            2,
            40,
        )
        .expect("a positive side, a split with images, and a closed shell")
    }

    /// **The mesh is the larger error — which is the opposite of what this rung predicted.** Two ladders on one cell:
    /// orders 1, 2, 3 at a fixed side, and sides 3, 4, 5 at a fixed order. The first version of this gate asserted
    /// that the box step between sides 4 and 5 would be the larger of the two, on the reasoning that a box is a
    /// physical change of the cell and a mesh is a quadrature of the zone; the gate printed both numbers and the
    /// prediction was wrong. At orders two to three the mesh moves this cell's energy by more than sides four to five
    /// do, so a later rung that wants one number to trust refines the **mesh** first, and the section says so.
    #[test]
    fn the_mesh_step_is_the_larger_error() {
        let (basis, sites) = cell();

        // The `k`-ladder at one box.
        let side = 5.0;
        let split = cheap();
        let mut orders = [0.0f64; 3];
        for (index, order) in [1usize, 2, 3].iter().enumerate() {
            let solved = rung(&basis, &sites, side, *order, split);
            assert!(
                solved.converged,
                "order {order} used {} passes and stopped",
                solved.iterations
            );
            assert!(
                solved.stationarity < 1e-8,
                "order {order}: the returned density is {:.3e} from stationary",
                solved.stationarity
            );
            assert!(
                fabs(solved.electrons - 2.0) < 1e-10,
                "order {order}: the density holds {:.15} electrons",
                solved.electrons
            );
            orders[index] = solved.energy;
        }
        let coarse = fabs(orders[1] - orders[0]);
        let fine = fabs(orders[2] - orders[1]);
        assert!(
            coarse > 1e-8,
            "orders one and two give {:.15} and {:.15}: the wavevector does nothing",
            orders[0],
            orders[1]
        );
        assert!(
            fine > 1e-8,
            "orders two and three give {:.15} and {:.15}: the finer mesh is doing nothing",
            orders[1],
            orders[2]
        );

        // The box ladder at one mesh.
        let mut boxes = [0.0f64; 3];
        for (index, edge) in [3.0f64, 4.0, 5.0].iter().enumerate() {
            let solved = rung(&basis, &sites, *edge, 2, cheap());
            assert!(
                solved.converged,
                "side {edge}: the loop used {} passes and stopped",
                solved.iterations
            );
            assert!(
                solved.stationarity < 1e-8,
                "side {edge}: the returned density is {:.3e} from stationary",
                solved.stationarity
            );
            boxes[index] = solved.energy;
        }
        for near in 0..3 {
            for far in (near + 1)..3 {
                let gap = fabs(boxes[near] - boxes[far]);
                assert!(
                    gap > 1e-8,
                    "sides {} and {} give {:.15} and {:.15}: the box is doing nothing",
                    near + 3,
                    far + 3,
                    boxes[near],
                    boxes[far]
                );
            }
        }
        let box_step = fabs(boxes[2] - boxes[1]);
        assert!(
            box_step > 1e-8,
            "the box step between sides four and five is {box_step:.3e}: the box is doing nothing"
        );
        assert!(
            fine > box_step,
            "the mesh step is {fine:.3e}, the box step {box_step:.3e}: the box is the larger error"
        );
    }

    /// **A converged energy does not depend on the Ewald split.** Two splits derived from the same rule at `α = 1.0`
    /// and `α = 0.8` differ in every count — real-space images, reciprocal shells and quadrature order — and the
    /// converged mesh energy must agree, because `α` is a way of writing one sum and not a property of the cell. This
    /// is the gate that says the number is about the cell rather than about the summation: a background term in the
    /// wrong place, a missing `κZS`, or the `charge_term` folded into the energy would all leave an `α`-dependence
    /// with nowhere to cancel.
    #[test]
    fn the_converged_energy_does_not_depend_on_the_split() {
        let side = 5.0;
        let (basis, sites) = cell();
        let first = derived(side, 1.0);
        let second = derived(side, 0.8);
        let differed = first.images != second.images
            || first.harmonics != second.harmonics
            || first.order != second.order;
        assert!(
            differed,
            "the two splits are the same rule at the same alpha: nothing is being compared"
        );
        let one = rung(&basis, &sites, side, 2, first);
        let two = rung(&basis, &sites, side, 2, second);
        assert!(one.converged && two.converged, "a loop stopped early");
        assert!(
            fabs(one.energy) > 1e-2,
            "the energy is {:.3e}, too small for the agreement to mean anything",
            one.energy
        );
        let band = fabs(one.energy - two.energy);
        assert!(
            band < 1e-6,
            "the splits give {:.15} and {:.15} (band {band:.3e}): the energy is a split's",
            one.energy,
            two.energy
        );
    }
}

/// B3.26: does the mesh error close at a rate? It does not close at a *power-law* rate.
///
/// B3.25 measured that the `k`-mesh is the tighter constraint on this cell's energy, so the question is not whether to
/// refine it but whether refining it converges, and how fast. The plan was to fit `E(n) = E∞ + A n^{−p}` on three
/// meshes and quote the extrapolated limit with a bar. The gate refuted the model: the two steps fall by a factor at
/// most `ln(4/3)/ln(3/2) ≈ 0.7095`, which is the value the algebraic family takes as `p → 0⁺` and the smallest factor
/// it can produce at all, so no exponent reproduces this pair.
///
/// Three points cannot say which of the two readings holds — oscillation across Monkhorst–Pack's even/odd split (odd
/// orders contain Γ, even orders are shifted by half a spacing) or a genuinely faster-than-algebraic decay — and the
/// section says so rather than choosing. What the rung *can* say is that the standard estimator has no root here, and
/// that is what it asserts: a Richardson limit computed from three differences that do not close algebraically would
/// be a number with no reach.
///
/// One `s` shell again, so the density is fixed by `S` and the three numbers carry no mixing history, and a split
/// crude enough that the ladder is about the quadrature of the zone: the same split on every rung, so every
/// difference is the mesh's.
#[cfg(test)]
mod mesh_refinement_tests {
    use super::mesh_ladder_tests::rung;
    use super::*;
    use helicity_dmath::{ln, pow};

    /// One reciprocal shell, one image and four quadrature nodes, identical on every rung. Convergence of the Ewald
    /// sums is B3.16–B3.20's and is gated there against published numbers; what this ladder must not do is confuse the
    /// height of an Ewald truncation with the rate of a mesh refinement.
    fn lean() -> Split {
        Split {
            alpha: 1.0,
            images: 1,
            harmonics: 1,
            order: 4,
        }
    }

    fn cell() -> ([Function; 1], [Site; 1]) {
        (
            [Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0])],
            [Site {
                at: [0.0; 3],
                charge: 2.0,
            }],
        )
    }

    /// The exponent and the limit of `E(n) = E∞ + A n^{−p}` from three mesh orders, by bisection on the ratio of
    /// consecutive differences. `None` when the ratio is outside what a power law with a real exponent can produce:
    /// below the `p → 0⁺` floor `ln(4/3)/ln(3/2) ≈ 0.7095`, or at or above one (the differences not shrinking), or
    /// negative (alternating). The three failures are different, and the gate's message says which happened rather
    /// than letting a curve fit absorb them.
    fn extrapolate(orders: &[f64; 3]) -> Option<(f64, f64)> {
        let first = orders[1] - orders[0];
        let second = orders[2] - orders[1];
        if first == 0.0 {
            return None;
        }
        let ratio = second / first;
        let floor = ln(4.0 / 3.0) / ln(3.0 / 2.0);
        if !(ratio > floor && ratio < 1.0) {
            return None;
        }
        let shape = |p: f64| (pow(4.0, -p) - pow(3.0, -p)) / (pow(3.0, -p) - pow(2.0, -p));
        let mut low = 0.0;
        let mut high = 40.0;
        for _ in 0..200 {
            let middle = 0.5 * (low + high);
            if shape(middle) < ratio {
                low = middle;
            } else {
                high = middle;
            }
        }
        let p = 0.5 * (low + high);
        let amplitude = second / (pow(4.0, -p) - pow(3.0, -p));
        Some((p, orders[2] - amplitude * pow(4.0, -p)))
    }

    /// **The ladder closes, and faster than any algebraic rate.** Orders 2, 3 and 4 at one box: each rung settles,
    /// the three energies are distinct, and the step from three to four is smaller than the step from two to three —
    /// so the quadrature is converging. What fails is the *rate*: the ratio of the two steps is at or below the
    /// algebraic floor, `ln(4/3)/ln(3/2)`, which is what `(4^{−p} − 3^{−p})/(3^{−p} − 2^{−p})` tends to as `p → 0⁺`
    /// and the smallest value it takes for any `p ≥ 0`. No `n^{−p}` fits these three numbers, so
    /// [`extrapolate`] — kept here because it is the estimator the rung tried — returns nothing, and the assertion
    /// says that instead of quoting a limit built from a model the data reject.
    ///
    /// The rung can see the floor and not the cause: an alternating pair of steps (the even/odd Monkhorst–Pack split)
    /// and a decay faster than algebraic both land below it, and three points cannot separate them.
    #[test]
    fn the_mesh_ladder_closes_faster_than_a_power_law() {
        let (basis, sites) = cell();
        let side = 5.0;
        let split = lean();
        let mut orders = [0.0f64; 3];
        for (index, order) in [2usize, 3, 4].iter().enumerate() {
            let solved = rung(&basis, &sites, side, *order, split);
            assert!(
                solved.converged,
                "order {order} used {} passes and stopped",
                solved.iterations
            );
            assert!(
                solved.stationarity < 1e-8,
                "order {order}: the returned density is {:.3e} from stationary",
                solved.stationarity
            );
            assert!(
                fabs(solved.electrons - 2.0) < 1e-10,
                "order {order}: the density holds {:.15} electrons",
                solved.electrons
            );
            orders[index] = solved.energy;
        }
        for near in 0..3 {
            for far in (near + 1)..3 {
                let gap = fabs(orders[near] - orders[far]);
                assert!(
                    gap > 1e-8,
                    "orders {} and {} give {:.15} and {:.15}: the mesh is doing nothing",
                    near + 2,
                    far + 2,
                    orders[near],
                    orders[far]
                );
            }
        }
        let coarse = fabs(orders[1] - orders[0]);
        let fine = fabs(orders[2] - orders[1]);
        assert!(
            fine < coarse,
            "orders two to three differ by {coarse:.3e} and three to four by {fine:.3e}: \
             the ladder is not closing"
        );
        let floor = ln(4.0 / 3.0) / ln(3.0 / 2.0);
        let ratio = fine / coarse;
        assert!(
            ratio <= floor,
            "the steps fall by {ratio:.6} against a floor of {floor:.6}: a power law fits, and the \
             claim that none does is wrong"
        );
        assert!(
            extrapolate(&orders).is_none(),
            "the estimator produced an exponent for a pair it cannot fit: its floor is wrong"
        );
    }
}

/// B3.27: the occupation is no longer fixed.
///
/// B3.24 filled the lowest `N_e/2` levels at every point, and every section since repeated the consequence: no band
/// could be partly filled, so no cell could be described as a metal. [`mesh_scf_smeared`] fills the same spectrum with
/// a Fermi–Dirac occupation and solves one chemical potential for the whole mesh.
///
/// The gates are written to catch the two ways that can go wrong quietly. A smearing that does nothing would leave the
/// fixed occupation's answer and a zero `fractional`; a smearing with no limit would give an energy that never reduces
/// to the closed shell as the width goes to zero. The first is a width large enough that the occupations must be
/// fractional, the second is a width far below the gap.
///
/// B3.28 adds the occupations' entropy and the Mermin functional `energy − σ·entropy`, and gates them as a
/// thermodynamic potential and not as a subtraction: the entropy is positive and bounded, the free energy is below the
/// energy, it rises as the width falls, and its slope in the width is minus the entropy at that width.
#[cfg(test)]
mod smearing_tests {
    use super::mesh_scf_tests::{cheap, pair};
    use super::*;
    use helicity_dmath::LN_2;

    fn sites() -> [Site; 1] {
        [Site {
            at: [0.0; 3],
            charge: 2.0,
        }]
    }

    /// One zero density for a single-point mesh, which is all these gates need: the question is the occupation rule
    /// and not the mesh, which B3.23–B3.26 gated.
    fn fresh() -> [[[(f64, f64); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1] {
        [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 1]
    }

    /// **A width that matters fills more than the lowest level.** With `σ = 2` hartree and a two-level cell holding
    /// two electrons, the occupations cannot be 0 and 1 whatever the cell's splitting is: the gate asserts that at
    /// least one of them is more than 0.05 away from a closed shell, that the mesh still holds exactly two electrons,
    /// and that the answer differs from the fixed occupation's — a smearing that changes nothing would satisfy the
    /// electron count alone.
    #[test]
    fn a_width_that_matters_fills_more_than_one_level() {
        let side = 5.0;
        let split = cheap();
        let basis = pair();
        let sites = sites();
        let mesh = MonkhorstPack::new(1, side).unwrap();
        // The fixed occupation runs first. Every claim in this gate is a comparison against it, so a reference that
        // did not settle would make the comparison meaningless -- and it is the cheap half of the pair, so running it
        // first costs nothing.
        let mut closed_density = fresh();
        let closed = mesh_scf(
            &basis,
            &mut closed_density,
            &sites,
            mesh,
            side,
            split,
            2,
            80,
        )
        .unwrap();
        assert!(
            closed.converged,
            "the fixed-occupation loop used {} passes on this cell and stopped",
            closed.iterations
        );
        let mut density = fresh();
        let scf =
            mesh_scf_smeared(&basis, &mut density, &sites, mesh, side, split, 2, 200, 2.0).unwrap();
        // The count and the finiteness are checked before convergence, so that a failure says which of the three
        // broke rather than only that the loop stopped.
        assert!(scf.energy.is_finite(), "the energy is {}", scf.energy);
        assert!(
            fabs(scf.electrons - 2.0) < 1e-6,
            "the density holds {:.15} electrons against two protons",
            scf.electrons
        );
        assert!(
            scf.converged,
            "the smeared loop used {} passes and stopped",
            scf.iterations
        );
        assert!(
            fabs(scf.electrons - 2.0) < 1e-8,
            "the density holds {:.15} electrons against two protons",
            scf.electrons
        );
        assert!(
            scf.stationarity < 1e-8,
            "the returned density is {:.3e} from stationary",
            scf.stationarity
        );
        assert!(
            scf.fractional > 0.05,
            "the occupations are {:.3e} from a closed shell: the width did nothing",
            scf.fractional
        );
        assert!(
            scf.chemical_potential.is_finite(),
            "the chemical potential is {}",
            scf.chemical_potential
        );
        let gap = fabs(scf.energy - closed.energy);
        assert!(
            gap > 1e-6,
            "smeared {:.15} against closed {:.15} (gap {gap:.3e}): the width is not doing anything",
            scf.energy,
            closed.energy
        );
    }

    /// **A width far below the gap returns the closed shell.** `σ = 1e-6` hartree against a level spacing of order a
    /// tenth: every occupation saturates to 0 or 1, the density is B3.24's, and the energy must agree with the fixed
    /// occupation's to a band this ladder supports. This is the gate that says the smearing has the right limit rather
    /// than merely a plausible one.
    #[test]
    fn a_width_below_the_gap_returns_the_closed_shell() {
        let side = 5.0;
        let split = cheap();
        let basis = pair();
        let sites = sites();
        let mesh = MonkhorstPack::new(1, side).unwrap();
        let mut closed_density = fresh();
        let closed = mesh_scf(
            &basis,
            &mut closed_density,
            &sites,
            mesh,
            side,
            split,
            2,
            80,
        )
        .unwrap();
        assert!(
            closed.converged,
            "the fixed-occupation loop used {} passes at a width of zero and stopped",
            closed.iterations
        );
        let mut density = fresh();
        let scf = mesh_scf_smeared(
            &basis,
            &mut density,
            &sites,
            mesh,
            side,
            split,
            2,
            200,
            1e-6,
        )
        .unwrap();
        assert!(scf.energy.is_finite(), "the energy is {}", scf.energy);
        assert!(
            fabs(scf.electrons - 2.0) < 1e-6,
            "the density holds {:.15} electrons at a width of 1e-6",
            scf.electrons
        );
        assert!(
            scf.converged,
            "the loop used {} passes and stopped",
            scf.iterations
        );
        assert!(
            scf.fractional < 1e-9,
            "the occupations are {:.3e} from a closed shell at a width of 1e-6",
            scf.fractional
        );
        assert!(
            fabs(scf.electrons - 2.0) < 1e-10,
            "the density holds {:.15} electrons",
            scf.electrons
        );
        assert!(
            scf.stationarity < 1e-8,
            "the returned density is {:.3e} from stationary",
            scf.stationarity
        );
        let band = fabs(scf.energy - closed.energy);
        assert!(
            band < 1e-8,
            "the smeared energy {:.15} and the closed-shell energy {:.15} differ by {band:.3e}",
            scf.energy,
            closed.energy
        );
    }

    /// **A width that is not a width is refused.** Zero is the fixed occupation, which has its own entry point, and a
    /// negative width is a different rule that no gate here describes: both are named rather than silently treated as
    /// a smearing.
    #[test]
    fn a_width_that_is_not_a_width_is_refused() {
        let side = 5.0;
        let split = cheap();
        let basis = pair();
        let sites = sites();
        let mesh = MonkhorstPack::new(1, side).unwrap();
        for width in [0.0f64, -0.1, f64::INFINITY] {
            let mut density = fresh();
            match mesh_scf_smeared(
                &basis,
                &mut density,
                &sites,
                mesh,
                side,
                split,
                2,
                10,
                width,
            ) {
                Err(EwaldError::Width { width: refused }) => {
                    assert!(
                        refused == width,
                        "the refusal reports {refused} for a width of {width}"
                    );
                }
                other => panic!("a width of {width} should be refused: {other:?}"),
            }
        }
    }

    /// **The entropy is the slope of the free energy.** A number that was `energy − σ·entropy` would satisfy every
    /// arithmetic check by construction, so the gates here are thermodynamic rather than arithmetic. At three widths
    /// around two hartree, where the occupations are as far from a closed shell as this cell allows: every solve
    /// settles, the entropy is positive and below `2 N ln 2` (four levels' worth of `ln 2` at one point), the free
    /// energy sits below the energy, it *rises* as the width falls, and the secant of the free energy across the two
    /// outer widths is minus the entropy at the middle one — the Gibbs–Helmholtz relation `dF/dσ = −S`, which is what
    /// separates a potential from a bookkeeping entry.
    ///
    /// The fixed occupation is checked in the same place, because the two fields have to be *exactly* degenerate there
    /// and not merely close: at `σ = 0` every filling is 0 or 1, the bracket is empty by definition, and a free energy
    /// that differed from the energy would be a term that does not vanish at zero temperature.
    ///
    /// What this does not prove is that the loop found the *global* minimum of the functional — only that the
    /// functional it reports is the one its stationarity conditions belong to.
    #[test]
    fn the_entropy_is_the_slope_of_the_free_energy() {
        let side = 5.0;
        let split = cheap();
        let basis = pair();
        let sites = sites();
        let mesh = MonkhorstPack::new(1, side).unwrap();
        let mut closed_density = fresh();
        let closed = mesh_scf(
            &basis,
            &mut closed_density,
            &sites,
            mesh,
            side,
            split,
            2,
            80,
        )
        .unwrap();
        assert!(
            closed.converged,
            "the fixed-occupation loop used {} passes and stopped",
            closed.iterations
        );
        assert!(
            closed.entropy == 0.0,
            "the fixed occupation reports an entropy of {:.3e}",
            closed.entropy
        );
        assert!(
            closed.free_energy == closed.energy,
            "the fixed occupation reports a free energy of {:.15} against an energy of {:.15}",
            closed.free_energy,
            closed.energy
        );
        let mut narrow_density = fresh();
        let narrow = mesh_scf_smeared(
            &basis,
            &mut narrow_density,
            &sites,
            mesh,
            side,
            split,
            2,
            200,
            1.9,
        )
        .unwrap();
        let mut middle_density = fresh();
        let middle = mesh_scf_smeared(
            &basis,
            &mut middle_density,
            &sites,
            mesh,
            side,
            split,
            2,
            200,
            2.0,
        )
        .unwrap();
        let mut wide_density = fresh();
        let wide = mesh_scf_smeared(
            &basis,
            &mut wide_density,
            &sites,
            mesh,
            side,
            split,
            2,
            200,
            2.1,
        )
        .unwrap();
        assert!(
            narrow.converged && middle.converged && wide.converged,
            "the three widths used {} {} {} passes and stopped",
            narrow.iterations,
            middle.iterations,
            wide.iterations
        );
        assert!(
            middle.entropy > 1e-3,
            "the entropy is {:.3e} at a width of two: a smeared occupation with no entropy",
            middle.entropy
        );
        // Two levels, two spins each, one point: the ceiling is `4 ln 2`, reached only if every level is half filled.
        assert!(
            middle.entropy < 4.0 * LN_2,
            "the entropy is {:.15}, above the {:.15} a one-point two-level cell can hold",
            middle.entropy,
            4.0 * LN_2
        );
        assert!(
            middle.free_energy < middle.energy,
            "the free energy {:.15} is above the energy {:.15}: the sign is wrong",
            middle.free_energy,
            middle.energy
        );
        // `dF/dσ = −S ≤ 0`, so the free energy rises as the width falls. The two outer widths are compared rather
        // than either against the closed shell, so the assertion does not rest on how large the smeared energy's
        // difference from the closed shell happens to be.
        assert!(
            narrow.free_energy > wide.free_energy,
            "the free energy falls from {:.15} at 1.9 to {:.15} at 2.1",
            narrow.free_energy,
            wide.free_energy
        );
        let slope = (wide.free_energy - narrow.free_energy) / (2.1 - 1.9);
        assert!(
            fabs(slope + middle.entropy) < 1e-2,
            "the secant is {slope:.9} and minus the entropy at the middle width is {:.9}",
            -middle.entropy
        );
    }
}
