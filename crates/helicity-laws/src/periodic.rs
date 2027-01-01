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

use alloc::vec;
use alloc::vec::Vec;

use helicity_dmath::{erfc, exp, fabs, fmax, ln, sqrt, PI};

use crate::contraction::Function;
use crate::gaussian::{eri, gradient_overlap, kinetic, nuclear, overlap, Primitive};
use crate::gaussian_rhf::{
    extrapolate, residual, stationarity, CONVERGED, DIIS_DEPTH, MIX, STATIONARY,
};
use crate::rhf::{
    canonical_orthonormaliser, fock, pair_index, project_error, projected_stationarity,
    solve_generalised_subspace, total, zeroed_box, Matrix, MAX_FUNCTIONS,
};

/// A point charge in a cell, in fractional coordinates of the cell's lattice vectors.
pub struct Site {
    /// Position in fractional coordinates of the lattice rows, each component in `[0, 1)`.
    pub at: [f64; 3],
    /// Charge in units of the elementary charge; positive is a cation. At an ECP-carrying site this is the
    /// *reduced* charge `Z − core` (see [`crate::ecp`]): every attraction, Madelung and nuclear-repulsion sum
    /// in this module reads it as given, so the reduction is the caller's one-line act, not a silent branch here.
    pub charge: f64,
    /// An effective core potential seated at this site, if any. Its matrix elements are short-ranged (Gaussian
    /// projectors), so they enter only the real-space attraction sums — [`lattice_potential`] and the screened
    /// kernel behind [`screened_nuclear`] — never the reciprocal pieces.
    pub ecp: Option<crate::ecp::Ecp>,
}

/// The cell a crystal is periodic in: three lattice vectors (rows, in bohr) and the reciprocal
/// rows they imply (`b_i · a_j = 2π δij`). Fractional coordinates are with respect to the rows;
/// a cubic cell of side `s` is the special case [`Lattice::cubic`], and every lattice sum in
/// this module is written against the rows, so the cubic path and a primitive
/// fcc/rhombohedral/hexagonal path are the same code. Right-handed cells only (`det > 0`): a
/// degenerate or left-handed triple is refused at construction (`Lattice::new`) rather than
/// summed with a reciprocal lattice that does not exist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lattice {
    rows: [[f64; 3]; 3],
    recip: [[f64; 3]; 3],
    inv: [[f64; 3]; 3],
    volume: f64,
}

fn det3(a: [[f64; 3]; 3]) -> f64 {
    a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
}

/// The inverse of a 3×3 matrix by the adjugate formula, `det` already known.
fn inv3(a: [[f64; 3]; 3], det: f64) -> [[f64; 3]; 3] {
    let adj = [
        [
            a[1][1] * a[2][2] - a[1][2] * a[2][1],
            a[0][2] * a[2][1] - a[0][1] * a[2][2],
            a[0][1] * a[1][2] - a[0][2] * a[1][1],
        ],
        [
            a[1][2] * a[2][0] - a[1][0] * a[2][2],
            a[0][0] * a[2][2] - a[0][2] * a[2][0],
            a[0][2] * a[1][0] - a[0][0] * a[1][2],
        ],
        [
            a[1][0] * a[2][1] - a[1][1] * a[2][0],
            a[0][1] * a[2][0] - a[0][0] * a[2][1],
            a[0][0] * a[1][1] - a[0][1] * a[1][0],
        ],
    ];
    adj.map(|row| row.map(|v| v / det))
}

impl Lattice {
    /// A cubic cell of the given side (bohr). Unchecked, as the `side: f64` parameters this
    /// replaces were: the `Result`-returning sums validate via [`Lattice::is_valid`] and refuse
    /// with [`EwaldError::Lattice`]; the plain sums inherit the old contract.
    pub fn cubic(side: f64) -> Self {
        let recip = 2.0 * PI / side;
        let inv = 1.0 / side;
        Self {
            rows: [[side, 0.0, 0.0], [0.0, side, 0.0], [0.0, 0.0, side]],
            recip: [[recip, 0.0, 0.0], [0.0, recip, 0.0], [0.0, 0.0, recip]],
            inv: [[inv, 0.0, 0.0], [0.0, inv, 0.0], [0.0, 0.0, inv]],
            volume: side * side * side,
        }
    }

    /// A cell from its three lattice vectors (rows, bohr). Refused unless every component is
    /// finite and the determinant is positive.
    pub fn new(rows: [[f64; 3]; 3]) -> Result<Self, EwaldError> {
        let det = det3(rows);
        if !(det.is_finite() && det > 0.0) || rows.iter().flatten().any(|v| !v.is_finite()) {
            return Err(EwaldError::Lattice { determinant: det });
        }
        let inv = inv3(rows, det);
        // Reciprocal row `i` is `2π` times column `i` of the inverse, so `b_i · a_j = 2π δij`.
        let recip = [
            [
                2.0 * PI * inv[0][0],
                2.0 * PI * inv[1][0],
                2.0 * PI * inv[2][0],
            ],
            [
                2.0 * PI * inv[0][1],
                2.0 * PI * inv[1][1],
                2.0 * PI * inv[2][1],
            ],
            [
                2.0 * PI * inv[0][2],
                2.0 * PI * inv[1][2],
                2.0 * PI * inv[2][2],
            ],
        ];
        Ok(Self {
            rows,
            recip,
            inv,
            volume: det,
        })
    }

    /// Whether the cell can be summed over: finite rows and a positive finite volume.
    pub fn is_valid(&self) -> bool {
        self.volume.is_finite()
            && self.volume > 0.0
            && self.rows.iter().flatten().all(|v| v.is_finite())
    }

    /// The cell volume (determinant), in bohr³.
    pub fn volume(&self) -> f64 {
        self.volume
    }

    /// The lattice vectors (rows), in bohr.
    pub fn rows(&self) -> [[f64; 3]; 3] {
        self.rows
    }

    /// The reciprocal lattice vectors (rows), in bohr⁻¹: `b_i · a_j = 2π δij`.
    pub fn recip(&self) -> [[f64; 3]; 3] {
        self.recip
    }

    /// Whether the cell is cubic (equal orthogonal rows): the special case every pre-existing
    /// caller described with a bare side.
    pub fn is_cubic(&self) -> bool {
        let r = self.rows;
        r[0][1] == 0.0
            && r[0][2] == 0.0
            && r[1][0] == 0.0
            && r[1][2] == 0.0
            && r[2][0] == 0.0
            && r[2][1] == 0.0
            && r[0][0] == r[1][1]
            && r[1][1] == r[2][2]
    }

    fn combine(rows: [[f64; 3]; 3], c: [f64; 3]) -> [f64; 3] {
        [
            c[0] * rows[0][0] + c[1] * rows[1][0] + c[2] * rows[2][0],
            c[0] * rows[0][1] + c[1] * rows[1][1] + c[2] * rows[2][1],
            c[0] * rows[0][2] + c[1] * rows[1][2] + c[2] * rows[2][2],
        ]
    }

    /// The Cartesian translation `n₁a₁ + n₂a₂ + n₃a₃` for integer cell indices `n`.
    pub fn translation(&self, n: [i32; 3]) -> [f64; 3] {
        Self::combine(self.rows, [n[0] as f64, n[1] as f64, n[2] as f64])
    }

    /// Fractional coordinates to Cartesian (bohr): `Σ fracᵢ aᵢ`.
    pub fn to_cartesian(&self, frac: [f64; 3]) -> [f64; 3] {
        Self::combine(self.rows, frac)
    }

    /// Cartesian (bohr) to fractional coordinates: `cart · A⁻¹`.
    pub fn to_fractional(&self, cart: [f64; 3]) -> [f64; 3] {
        [
            cart[0] * self.inv[0][0] + cart[1] * self.inv[1][0] + cart[2] * self.inv[2][0],
            cart[0] * self.inv[0][1] + cart[1] * self.inv[1][1] + cart[2] * self.inv[2][1],
            cart[0] * self.inv[0][2] + cart[1] * self.inv[1][2] + cart[2] * self.inv[2][2],
        ]
    }

    /// The reciprocal lattice vector `m₁b₁ + m₂b₂ + m₃b₃` (bohr⁻¹) for integer indices `m`.
    pub fn recip_vector(&self, m: [i32; 3]) -> [f64; 3] {
        Self::combine(self.recip, [m[0] as f64, m[1] as f64, m[2] as f64])
    }

    /// The shortest nonzero reciprocal vector among the nearest index neighbours — the length
    /// scale the `G + k = 0` band in [`ewald_eri_at_ruled`] is measured against. For a cubic cell
    /// this is `2π/side`.
    pub(crate) fn reciprocal_spacing(&self) -> f64 {
        let mut best = f64::INFINITY;
        for a in -1..=1 {
            for b in -1..=1 {
                for c in -1..=1 {
                    if a == 0 && b == 0 && c == 0 {
                        continue;
                    }
                    let g = self.recip_vector([a, b, c]);
                    let len = sqrt(g[0] * g[0] + g[1] * g[1] + g[2] * g[2]);
                    if len < best {
                        best = len;
                    }
                }
            }
        }
        best
    }

    /// The longest lattice vector's length (bohr) — the cell's own length scale, for tolerances
    /// stated against a side. For a cubic cell this is the side.
    pub(crate) fn longest_row(&self) -> f64 {
        let mut best = 0.0;
        for row in self.rows {
            best = fmax(
                best,
                sqrt(row[0] * row[0] + row[1] * row[1] + row[2] * row[2]),
            );
        }
        best
    }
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
    /// An Ewald splitting parameter that is not finite and positive.
    Split {
        /// The splitting parameter that was given.
        alpha: f64,
    },
    /// A cell whose determinant is not finite and positive: degenerate or left-handed, so no
    /// reciprocal lattice exists to sum over.
    Lattice {
        /// The determinant that was found (bohr³; the signed volume).
        determinant: f64,
    },
    /// No images in one of the two sums: the answer would be a single term of something that is not a lattice sum.
    NoImages,
    /// A basis larger than [`MAX_FUNCTIONS`]: a Fock matrix here is a fixed array, not a heap allocation.
    Basis {
        /// The number of shells that was asked for.
        shells: usize,
    },
    /// An occupation no density can hold: an odd electron count under a fixed (closed-shell) occupation,
    /// no electrons at all, or more electrons than the basis has functions — where, for a lattice overlap
    /// whose near-null directions canonical orthogonalisation dropped, "the basis" is the kept subspace
    /// (twice over: a smeared filling caps at two electrons per kept level).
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
/// vectors the same way. Both are converged at the parameters the tests use, and
/// `the_split_does_not_matter` in `tests/ewald_tests.rs` is what says so rather than this sentence.
pub fn ewald(
    sites: &[Site],
    lattice: &Lattice,
    alpha: f64,
    images: i32,
    harmonics: i32,
) -> Result<Ewald, EwaldError> {
    if sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    if !(alpha.is_finite() && alpha > 0.0) {
        return Err(EwaldError::Split { alpha });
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

    let volume = lattice.volume;
    let mut real = 0.0;
    for (i, first) in sites.iter().enumerate() {
        for (j, second) in sites.iter().enumerate() {
            for nx in -images..=images {
                for ny in -images..=images {
                    for nz in -images..=images {
                        if i == j && nx == 0 && ny == 0 && nz == 0 {
                            continue;
                        }
                        let delta = lattice.to_cartesian([
                            second.at[0] - first.at[0] + nx as f64,
                            second.at[1] - first.at[1] + ny as f64,
                            second.at[2] - first.at[2] + nz as f64,
                        ]);
                        let distance2 =
                            delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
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
                let g = lattice.recip_vector([mx, my, mz]);
                let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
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

/// `cos` and `sin` through the crate's own kernel, so the phase sum cannot pick up a host libm call.
fn cos_of(phase: f64) -> f64 {
    helicity_dmath::cos(phase)
}

fn sin_of(phase: f64) -> f64 {
    helicity_dmath::sin(phase)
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
/// somewhere else — so that `tests/lattice_tests.rs` can hold it to a closed form rather than to a table.
///
/// Returned per unit volume is not what is wanted here: the sum is a density of one Gaussian in the cell's images,
/// and the caller divides by the volume if it wants a mean. `side` is the cubic cell's side in bohr, `alpha` the
/// Gaussian exponent in bohr⁻², and `r` the offset from the source in bohr.
pub fn gaussian_lattice_direct(alpha: f64, r: [f64; 3], lattice: &Lattice, images: i32) -> f64 {
    let mut total = 0.0;
    for nx in -images..=images {
        for ny in -images..=images {
            for nz in -images..=images {
                let t = lattice.translation([nx, ny, nz]);
                let delta = [r[0] + t[0], r[1] + t[1], r[2] + t[2]];
                let distance2 = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
                total += exp(-alpha * distance2);
            }
        }
    }
    total
}

/// The same sum through Poisson summation — the reciprocal-space form of [`gaussian_lattice_direct`]. `harmonics`
/// counts reciprocal lattice vectors in each direction; the imaginary part cancels by the `m ↔ −m` pairing, which is
/// why a cosine is the whole of it for a real offset.
pub fn gaussian_lattice_reciprocal(
    alpha: f64,
    r: [f64; 3],
    lattice: &Lattice,
    harmonics: i32,
) -> f64 {
    let mut total = 0.0;
    for mx in -harmonics..=harmonics {
        for my in -harmonics..=harmonics {
            for mz in -harmonics..=harmonics {
                let g = lattice.recip_vector([mx, my, mz]);
                let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
                let phase = g[0] * r[0] + g[1] * r[1] + g[2] * r[2];
                total += exp(-g2 / (4.0 * alpha)) * cos_of(phase);
            }
        }
    }
    total * pow_of(PI / alpha, 1.5) / lattice.volume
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

// ---------------------------------------------------------------------------------------------------------------------
// Lattice sums of real basis functions: what a Fock matrix in a crystal is made of.
// ---------------------------------------------------------------------------------------------------------------------

/// A primitive translated by `n` whole cells.
pub(crate) fn translated(primitive: &Primitive, n: [i32; 3], lattice: &Lattice) -> Primitive {
    let t = lattice.translation(n);
    Primitive {
        centre: [
            primitive.centre[0] + t[0],
            primitive.centre[1] + t[1],
            primitive.centre[2] + t[2],
        ],
        ..*primitive
    }
}

/// **`S_{ab}` over every image of the cell** — the overlap of a function in the home cell with one in cell `n`,
/// summed over `n`. This converges absolutely, and fast: the product of two Gaussians is one Gaussian, so the sum
/// falls off like `e^{−μ|n a|²}` with `μ = α_a α_b/(α_a + α_b)`.
pub fn lattice_overlap(a: &Function, b: &Function, lattice: &Lattice, images: i32) -> f64 {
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
                                &translated(b.primitive(j), [nx, ny, nz], lattice),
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
pub fn lattice_kinetic(a: &Function, b: &Function, lattice: &Lattice, images: i32) -> f64 {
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
                                &translated(b.primitive(j), [nx, ny, nz], lattice),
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
    lattice: &Lattice,
    images: i32,
) -> f64 {
    let mut total = 0.0;
    for nx in -images..=images {
        for ny in -images..=images {
            for nz in -images..=images {
                for site in sites {
                    let centre = lattice.to_cartesian([
                        site.at[0] + nx as f64,
                        site.at[1] + ny as f64,
                        site.at[2] + nz as f64,
                    ]);
                    for i in 0..a.count() {
                        for j in 0..b.count() {
                            total += a.coefficient(i)
                                * b.coefficient(j)
                                * nuclear(a.primitive(i), b.primitive(j), site.charge, centre);
                            if let Some(ecp) = &site.ecp {
                                total += a.coefficient(i)
                                    * b.coefficient(j)
                                    * crate::ecp::matrix_element(
                                        a.primitive(i),
                                        b.primitive(j),
                                        ecp,
                                        centre,
                                    );
                            }
                        }
                    }
                }
            }
        }
    }
    total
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

/// A built Gauss–Legendre rule, carried through a sum that needs it at every image instead of rebuilding it at
/// each one. Building the rule is the expensive part of a screened integral at small order — a Newton iteration
/// behind every node — and a lattice sum asks for the same rule at every image and every primitive quadruple,
/// so whoever owns the sum builds it once (`ewald_eri_at`'s image loop, `lattice_eri`'s primitive loop,
/// `attraction_piece`'s site loop, `s_attraction_piece`, `ewald_pair_potential`) and threads it through the
/// `*_ruled` variants. The public screened integrals keep their `order` argument and build one per call,
/// exactly as before; a ruled variant read with the rule its caller built returns the same bits, node for node.
struct Rule {
    nodes: [f64; MAX_QUADRATURE],
    weights: [f64; MAX_QUADRATURE],
    order: usize,
}

impl Rule {
    fn build(order: usize) -> Rule {
        let mut rule = Rule {
            nodes: [0.0; MAX_QUADRATURE],
            weights: [0.0; MAX_QUADRATURE],
            order,
        };
        gauss_legendre(order, &mut rule.nodes, &mut rule.weights);
        rule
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
/// cylindrical-coordinate quadrature of the same integral, which is also why its gate in `tests/screen_tests.rs` is a
/// *different* integral rather than a table of this function's own values.
///
/// **The ceiling, stated here rather than implied:** this is a two-centre integral of an `s` pair. A `p` or `d`
/// pair is a product with polynomial factors, and that is [`screened_moment`] — the same split with the polynomial
/// expanded about the merged centre. This function takes exponents and a distance rather than functions, so it
/// cannot be called on one, and it does not pretend to.
pub fn screened_pair(alpha: f64, gamma: f64, beta: f64, order: usize) -> f64 {
    if gamma <= 0.0 {
        panic!("a pair density with exponent {}", gamma);
    }
    let rule = Rule::build(order);
    screened_pair_ruled(alpha, gamma, beta, &rule)
}

/// `screened_pair` with its rule already built — see `Rule`.
fn screened_pair_ruled(alpha: f64, gamma: f64, beta: f64, rule: &Rule) -> f64 {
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
    // [0, α] in geometric pieces from the peak outward. For β large the integrand lives in t ≲ 1/β at
    // the origin — narrower than this rule's node spacing on the whole interval — and the unsplit rule
    // returns noise that *grows* with β (measured: 6e-4 at β = 50, α = 0.6, order 12, where the true
    // value is erfc(αβ)/β ≈ 0), so far images of a lattice sum contribute garbage instead of nothing.
    // Pieces of width 2/β, then ×2 each, keep a few widths per piece at every scale the integrand
    // varies on; at small β the first piece is the whole interval and this is the old rule.
    let mut integral = 0.0;
    let mut lo = 0.0;
    let mut width = if beta > 0.0 { 2.0 / beta } else { alpha };
    loop {
        let hi = if lo + width < alpha {
            lo + width
        } else {
            alpha
        };
        let mid = 0.5 * (lo + hi);
        let half = 0.5 * (hi - lo);
        for (node, weight) in rule.nodes.iter().zip(rule.weights.iter()).take(rule.order) {
            let t = mid + half * *node;
            let q = gamma + t * t;
            integral +=
                half * *weight * pow_of(PI / q, 1.5) * exp(-gamma * t * t * beta * beta / q);
        }
        if hi >= alpha {
            break;
        }
        lo = hi;
        width *= 2.0;
    }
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
/// the same integral. The shapes in `tests/moment_tests.rs` are graded against a three-dimensional Gauss–Hermite that
/// shares no arithmetic with either. A `p` or `d` pair adds only a polynomial, and the polynomial is expanded about `P`
/// in monomials by [`pair_monomials`], so the three-dimensional integral separates into three one-dimensional ones.
/// With `erf(αr)/r = (2/√π)∫_0^α e^{−r²t²}dt`, `q = γ + t²` and `D = P − C`:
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
/// out by `e^{−α_aα_b|A−B|²/γ}` — 4.4 per cent at the first reference case there.
///
/// The ceiling: two centres, no lattice, no contraction. `a` and `b` may carry any compiled angular momentum.
#[allow(clippy::needless_range_loop)] // the axis indexes three arrays at once
pub fn screened_moment(a: &Primitive, b: &Primitive, c: [f64; 3], alpha: f64, order: usize) -> f64 {
    if a.alpha + b.alpha <= 0.0 {
        panic!("a pair density with exponent {}", a.alpha + b.alpha);
    }
    let rule = Rule::build(order);
    screened_moment_ruled(a, b, c, alpha, &rule)
}

/// `screened_moment` with its rule already built — see `Rule`.
fn screened_moment_ruled(
    a: &Primitive,
    b: &Primitive,
    c: [f64; 3],
    alpha: f64,
    rule: &Rule,
) -> f64 {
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
    // [0, α] in geometric pieces from the peak outward, as in [`screened_pair_ruled`]: for a site far
    // from the pair centre the integrand lives in t ≲ 1/β at the origin, narrower than this rule's node
    // spacing on the whole interval, and the unsplit rule returns noise that grows with β instead of the
    // true ~0 — far images of a lattice sum would contribute garbage. Pieces of width 2/β, then ×2 each,
    // keep a few widths per piece at every scale; at small β the first piece is the whole interval and
    // this is the old rule.
    let beta = sqrt(square);
    let mut integral = 0.0;
    let mut lo = 0.0;
    let mut width = if beta > 0.0 { 2.0 / beta } else { alpha };
    loop {
        let hi = if lo + width < alpha {
            lo + width
        } else {
            alpha
        };
        let mid = 0.5 * (lo + hi);
        let half = 0.5 * (hi - lo);
        for (node, weight) in rule.nodes.iter().zip(rule.weights.iter()).take(rule.order) {
            let t = mid + half * *node;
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
            integral += half * *weight * value;
        }
        if hi >= alpha {
            break;
        }
        lo = hi;
        width *= 2.0;
    }
    2.0 / sqrt(PI) * integral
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
    let rule = Rule::build(order);
    screened_nuclear_ruled(a, b, charge, c, alpha, &rule, None)
}

/// `screened_nuclear` with its rule already built — see `Rule`.
fn screened_nuclear_ruled(
    a: &Primitive,
    b: &Primitive,
    charge: f64,
    c: [f64; 3],
    alpha: f64,
    rule: &Rule,
    ecp: Option<&crate::ecp::Ecp>,
) -> f64 {
    // The ECP element is short-ranged and unscreened: it rides the real-space sum whole, beside the
    // erfc-screened part of the nuclear attraction, and the reciprocal sum never sees it.
    let ecp_part = match ecp {
        Some(ecp) => crate::ecp::matrix_element(a, b, ecp, c),
        None => 0.0,
    };
    // Both nuclear terms are proportional to the charge, so a zero charge (the ECP-only calls past the
    // nuclear window in [`attraction_piece`]) is the ECP element alone — and skipping the screened moment
    // there is the cost control that makes the wider ECP window affordable.
    if charge == 0.0 {
        return ecp_part;
    }
    let gamma = a.alpha + b.alpha;
    let mut separation = 0.0;
    for axis in 0..3 {
        let delta = a.centre[axis] - b.centre[axis];
        separation += delta * delta;
    }
    let k = exp(-a.alpha * b.alpha / gamma * separation);
    nuclear(a, b, charge, c)
        + ecp_part
        + charge * a.norm() * b.norm() * k * screened_moment_ruled(a, b, c, alpha, rule)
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
    let rule = Rule::build(order);
    screened_eri_general_ruled(a, b, c, d, alpha, &rule)
}

/// `screened_eri_general` with its rule already built — see `Rule`.
fn screened_eri_general_ruled(
    a: &Primitive,
    b: &Primitive,
    c: &Primitive,
    d: &Primitive,
    alpha: f64,
    rule: &Rule,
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
    let mut table = [[0.0; MAX_PAIR_MOMENT + 1]; MAX_PAIR_MOMENT + 1];
    // The `screened_eri_s_ruled` split, for the same reason: the moment damping in `t` concentrates
    // at the origin when the pair centres are far apart, and the unsplit rule's error there is noise
    // at exactly the separations where the screened integral is the small difference of two halves.
    let square = (p[0] - q[0]) * (p[0] - q[0])
        + (p[1] - q[1]) * (p[1] - q[1])
        + (p[2] - q[2]) * (p[2] - q[2]);
    let mut integral = 0.0;
    let mut lo = 0.0;
    let mut width = if square > 0.0 {
        2.0 / sqrt(square)
    } else {
        alpha
    };
    loop {
        let hi = if lo + width < alpha {
            lo + width
        } else {
            alpha
        };
        let mid = 0.5 * (lo + hi);
        let half = 0.5 * (hi - lo);
        for (node, weight) in rule.nodes.iter().zip(rule.weights.iter()).take(rule.order) {
            let t = mid + half * *node;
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
            integral += half * *weight * value;
        }
        if hi >= alpha {
            break;
        }
        lo = hi;
        width *= 2.0;
    }
    let scale = a.norm()
        * b.norm()
        * c.norm()
        * d.norm()
        * exp(-a.alpha * b.alpha / gamma * separation_ab)
        * exp(-c.alpha * d.alpha / rho * separation_cd);
    whole - scale * (2.0 / sqrt(PI)) * integral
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
/// tests' frozen rows were measured against — and `the_s_case_is_the_closed_form` holds the general path to it, so the
/// two cannot drift apart.
///
/// The `α = 0` end is [`eri`] exactly, and that is not the gate — a function that returned `eri` at every `α` would
/// pass it. The gate that matters is a value from elsewhere: three independent routes to the same number, in
/// `tests/eri_tests.rs`.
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
    let rule = Rule::build(order);
    screened_eri_s_ruled(a, b, c, d, alpha, whole, &rule)
}

/// `screened_eri` with its rule already built — see `Rule`.
fn screened_eri_ruled(
    a: &Primitive,
    b: &Primitive,
    c: &Primitive,
    d: &Primitive,
    alpha: f64,
    rule: &Rule,
) -> f64 {
    if a.angular() + b.angular() + c.angular() + d.angular() > 0 {
        return screened_eri_general_ruled(a, b, c, d, alpha, rule);
    }
    let whole = eri(a, b, c, d);
    if alpha <= 0.0 {
        return whole;
    }
    screened_eri_s_ruled(a, b, c, d, alpha, whole, rule)
}

/// The four-`s` screened integral with its rule and its whole (unscreened) value already in hand — the closed
/// form both `screened_eri` paths share, so they cannot drift apart.
fn screened_eri_s_ruled(
    a: &Primitive,
    b: &Primitive,
    c: &Primitive,
    d: &Primitive,
    alpha: f64,
    whole: f64,
    rule: &Rule,
) -> f64 {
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
    // The same split as [`screened_pair_ruled`]: for widely separated pair densities the integrand
    // lives in t ≲ 1/√square at the origin and the unsplit rule's error there is the answer's noise
    // floor at large separation, where the screened integral is exactly the small quantity the
    // `whole − correction` cancellation is reaching for.
    let mut integral = 0.0;
    let mut lo = 0.0;
    let mut width = if square > 0.0 {
        2.0 / sqrt(square)
    } else {
        alpha
    };
    loop {
        let hi = if lo + width < alpha {
            lo + width
        } else {
            alpha
        };
        let mid = 0.5 * (lo + hi);
        let half = 0.5 * (hi - lo);
        for (node, weight) in rule.nodes.iter().zip(rule.weights.iter()).take(rule.order) {
            let t = mid + half * *node;
            let t2 = t * t;
            let shifted = rho + t2;
            let sigma = rho * t2 / shifted;
            integral += half
                * *weight
                * pow_of(PI / shifted, 1.5)
                * pow_of(PI / (gamma + sigma), 1.5)
                * exp(-gamma * sigma * square / (gamma + sigma));
        }
        if hi >= alpha {
            break;
        }
        lo = hi;
        width *= 2.0;
    }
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
    lattice: &Lattice,
    split: Split,
) -> Result<f64, EwaldError> {
    if sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    let alpha = split.alpha;
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    if !(alpha.is_finite() && alpha > 0.0) {
        return Err(EwaldError::Split { alpha });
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
    let volume = lattice.volume;
    let rule = Rule::build(split.order);

    // Centred on the density's own cell, exactly as in [`s_attraction_piece`] — the same set of nuclei in
    // the same order, so the two sums stay the same sum.
    let base = cell_of(lattice, centre);
    let mut potential = 0.0;
    for nx in base[0] - split.images..=base[0] + split.images {
        for ny in base[1] - split.images..=base[1] + split.images {
            for nz in base[2] - split.images..=base[2] + split.images {
                for site in sites {
                    let c = lattice.to_cartesian([
                        site.at[0] + nx as f64,
                        site.at[1] + ny as f64,
                        site.at[2] + nz as f64,
                    ]);
                    let d0 = centre[0] - c[0];
                    let d1 = centre[1] - c[1];
                    let d2 = centre[2] - c[2];
                    let square = d0 * d0 + d1 * d1 + d2 * d2;
                    let screened = screened_pair_ruled(alpha, gamma, sqrt(square), &rule);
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
                let g = lattice.recip_vector([mx, my, mz]);
                let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
                let mut structure = 0.0;
                for site in sites {
                    let sc = lattice.to_cartesian(site.at);
                    let phase = g[0] * (centre[0] - sc[0])
                        + g[1] * (centre[1] - sc[1])
                        + g[2] * (centre[2] - sc[2]);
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
/// implementations of an unrelated pair of formulas landing on the same term is what
/// `the_lattice_sum_agrees_with_the_point_charge_route` measures, and it is not something either could pass by
/// construction.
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
/// bohr, which is what the tests pass.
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
    lattice: &Lattice,
    split: Split,
) -> Result<EwaldEri, EwaldError> {
    let at = ewald_eri_at(a, b, c, d, lattice, split, [0.0; 3])?;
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
    lattice: &Lattice,
    split: Split,
    k: [f64; 3],
) -> Result<BlochEri, EwaldError> {
    // The order is refused before the rule is built, so an unbuildable order stays the `Err` it always was
    // on this path rather than becoming `gauss_legendre`'s panic.
    if split.order < 1 || split.order > MAX_QUADRATURE {
        return Err(EwaldError::Order { order: split.order });
    }
    let rule = Rule::build(split.order);
    ewald_eri_at_ruled(a, b, c, d, lattice, split, k, &rule)
}

/// `ewald_eri_at` with its rule already built — see `Rule`. The validations are the public function's, kept
/// whole so a ruled caller through `lattice_eri` gets the same refusals `ewald_eri`'s `expect` has always
/// turned into a panic there.
#[allow(clippy::too_many_arguments)] // four primitives, the cell, the split, the wavevector and the rule
fn ewald_eri_at_ruled(
    a: &Primitive,
    b: &Primitive,
    c: &Primitive,
    d: &Primitive,
    lattice: &Lattice,
    split: Split,
    k: [f64; 3],
    rule: &Rule,
) -> Result<BlochEri, EwaldError> {
    let alpha = split.alpha;
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    if !(alpha.is_finite() && alpha > 0.0) {
        return Err(EwaldError::Split { alpha });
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
                let image_c = translated(c, [nx, ny, nz], lattice);
                let image_d = translated(d, [nx, ny, nz], lattice);
                let value = screened_eri_ruled(a, b, &image_c, &image_d, alpha, rule);
                let t = lattice.translation([nx, ny, nz]);
                let phase = t[0] * k[0] + t[1] * k[1] + t[2] * k[2];
                real.0 += value * cos_of(phase);
                real.1 += value * sin_of(phase);
            }
        }
    }

    let volume = lattice.volume;
    let reciprocal_spacing = lattice.reciprocal_spacing();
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
                let gv = lattice.recip_vector([mx, my, mz]);
                let g = [gv[0] + k[0], gv[1] + k[1], gv[2] + k[2]];
                let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
                let phase = g[0] * (p[0] - q[0]) + g[1] * (p[1] - q[1]) + g[2] * (p[2] - q[2]);
                let mut shape_ab = (1.0, 0.0);
                let mut shape_cd = (1.0, 0.0);
                for axis in 0..3 {
                    shape_ab = complex_product(
                        shape_ab,
                        pair_shape(count_ab[axis], &coef_ab[axis], gamma, g[axis]),
                    );
                    shape_cd = complex_product(
                        shape_cd,
                        pair_shape(count_cd[axis], &coef_cd[axis], rho, -g[axis]),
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

/// **One primitive pair density's Fourier transform at one reciprocal vector**, `⟨a|e^{−iG·r}|b⟩` as a complex
/// pair: the centre phase times the product over axes of [`pair_shape`] — the same monomial algebra
/// [`ewald_eri_at_ruled`] uses, read as a transform instead of a screened kernel. [`pair_density`] supplies the
/// `(centre, gamma, envelope)`; the envelope is also the caller's screen, since a pair density whose envelope
/// has decayed contributes nothing at any `G`.
fn pair_fourier_shape(
    a: &Primitive,
    b: &Primitive,
    centre: [f64; 3],
    gamma: f64,
    envelope: f64,
    g: [f64; 3],
) -> (f64, f64) {
    let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
    let mut shape = (1.0, 0.0);
    let pa = [a.i, a.j, a.k];
    let pb = [b.i, b.j, b.k];
    for axis in 0..3 {
        let mut coeffs = [0.0; MAX_MOMENT + 1];
        let count = pair_monomials(
            pa[axis],
            pb[axis],
            centre[axis] - a.centre[axis],
            centre[axis] - b.centre[axis],
            &mut coeffs,
        );
        shape = complex_product(shape, pair_shape(count, &coeffs, gamma, g[axis]));
    }
    let phase = g[0] * centre[0] + g[1] * centre[1] + g[2] * centre[2];
    let amp = envelope * exp(-g2 / (4.0 * gamma));
    (
        amp * (shape.0 * cos_of(phase) - shape.1 * sin_of(phase)),
        amp * (shape.0 * sin_of(phase) + shape.1 * cos_of(phase)),
    )
}

/// The index of the cell holding a coordinate, `⌊x / side⌋`, written without a host float method: the cast
/// truncates toward zero, which is the floor for `x ≥ 0` and one too high for a negative non-integer, and the
/// comparison puts that case back. The attraction pieces centre their image cube on it — a cube fixed to the
/// origin cell includes a different set of nuclei for a pair centre and for the same centre one cell over, which
/// is a truncation that depends on where the centre sits, and a one-electron matrix element computed from the
/// two ends (`one[i][j]` against `one[j][i]`, the two centres a lattice vector apart) would then disagree with
/// itself by that much, and no density built from it could be stationary. Coordinates within `1e-12` of an
/// integer snap to it first: an equal-exponent pair on dyadic sites (an `s` and a `p` sharing a shell's
/// exponents, in a cell whose sites sit at quarters and halves) averages to a centre *exactly* on a cell face,
/// and a rounding error below the integer floors one cell lower there while the same centre a lattice vector
/// away rounds above it — the cube differs by a layer between the two ends of one matrix element, at
/// boundary-term size for a diffuse pair. Snapping makes the choice a function of the centre's cell rather
/// than of its last bit.
fn cell_of(lattice: &Lattice, cart: [f64; 3]) -> [i32; 3] {
    lattice.to_fractional(cart).map(|t| {
        let snapped = nearest_int(t);
        if fabs(t - snapped as f64) < 1e-12 {
            return snapped;
        }
        let mut base = t as i32;
        if (base as f64) > t {
            base -= 1;
        }
        base
    })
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
    lattice: &Lattice,
    split: Split,
) -> f64 {
    s_attraction_piece_ruled(
        centre,
        gamma,
        sites,
        lattice,
        split,
        &Rule::build(split.order),
    )
}

/// [`s_attraction_piece`] with its quadrature rule already built — the assembly evaluates a quarter of a
/// million of these pieces against one rule, and building it per piece priced a Gauss–Legendre tabulation
/// into every call.
fn s_attraction_piece_ruled(
    centre: [f64; 3],
    gamma: f64,
    sites: &[Site],
    lattice: &Lattice,
    split: Split,
    rule: &Rule,
) -> f64 {
    let alpha = split.alpha;
    // The image cube is centred on the pair density's own cell ([`cell_of`]), not on the origin cell, so the
    // sum is invariant under translating the centre by a lattice vector.
    let base = cell_of(lattice, centre);
    // The window follows the pair's reach ([`image_radius`] at the screened kernel's reduced exponent
    // `γα²/(γ+α²)`), floored at the caller's `split.images`: a diffuse pair density reaches sites shells
    // past a tight pair's, and a window sized by shells alone truncates its attraction by percent.
    let shortest = shortest_vector(lattice);
    let half = image_radius(
        gamma * alpha * alpha / (gamma + alpha * alpha),
        shortest,
        split.images,
    );
    let mut real = 0.0;
    for nx in base[0] - half..=base[0] + half {
        for ny in base[1] - half..=base[1] + half {
            for nz in base[2] - half..=base[2] + half {
                for site in sites {
                    let c = lattice.to_cartesian([
                        site.at[0] + nx as f64,
                        site.at[1] + ny as f64,
                        site.at[2] + nz as f64,
                    ]);
                    let d0 = centre[0] - c[0];
                    let d1 = centre[1] - c[1];
                    let d2 = centre[2] - c[2];
                    let square = d0 * d0 + d1 * d1 + d2 * d2;
                    real += site.charge * screened_pair_ruled(alpha, gamma, sqrt(square), rule);
                }
            }
        }
    }
    let volume = lattice.volume;
    let mut reciprocal = 0.0;
    for mx in -split.harmonics..=split.harmonics {
        for my in -split.harmonics..=split.harmonics {
            for mz in -split.harmonics..=split.harmonics {
                if mx == 0 && my == 0 && mz == 0 {
                    continue;
                }
                let g = lattice.recip_vector([mx, my, mz]);
                let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
                let mut structure = 0.0;
                for site in sites {
                    let sc = lattice.to_cartesian(site.at);
                    let phase = g[0] * (centre[0] - sc[0])
                        + g[1] * (centre[1] - sc[1])
                        + g[2] * (centre[2] - sc[2]);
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
    lattice: &Lattice,
    split: Split,
) -> f64 {
    let (centre, gamma, envelope) = pair_density(a, b);
    // The `s`–`s` shortcut evaluates the screened attraction through [`s_attraction_piece`], which knows
    // nothing of ECPs; an ECP-carrying site there would silently drop its term (for gold's 1s diagonal, 232 Ha
    // of it), so the shortcut is taken only when no site carries one.
    if a.angular() == 0 && b.angular() == 0 && sites.iter().all(|site| site.ecp.is_none()) {
        return envelope * s_attraction_piece(centre, gamma, sites, lattice, split);
    }
    attraction_piece_ruled(a, b, sites, lattice, split, &Rule::build(split.order))
}

/// [`attraction_piece`] with its quadrature rule already built — see [`s_attraction_piece_ruled`].
fn attraction_piece_ruled(
    a: &Primitive,
    b: &Primitive,
    sites: &[Site],
    lattice: &Lattice,
    split: Split,
    rule: &Rule,
) -> f64 {
    let (centre, gamma, envelope) = pair_density(a, b);
    if a.angular() == 0 && b.angular() == 0 && sites.iter().all(|site| site.ecp.is_none()) {
        return envelope * s_attraction_piece_ruled(centre, gamma, sites, lattice, split, rule);
    }

    let alpha = split.alpha;
    // Centred on the pair's own cell, as in [`s_attraction_piece`].
    let base = cell_of(lattice, centre);
    // The nuclear window follows the pair's reach at the screened kernel's reduced exponent (floored at
    // the caller's `split.images`); an ECP rides the real-space sum unscreened, so its window reaches as
    // far as its Gaussians do ([`ecp_halfwidth`]). The two parts are gated separately below — the nuclear
    // part by its window and reach, the ECP part by its own — and a site past one window but inside the
    // other contributes only the part that reaches it.
    let shortest = shortest_vector(lattice);
    let mut betas = alloc::vec![1e300; sites.len()];
    let mut beta_min = 1e300;
    let mut any_ecp = false;
    for (idx, site) in sites.iter().enumerate() {
        if let Some(ecp) = &site.ecp {
            any_ecp = true;
            betas[idx] = ecp_beta_min(ecp);
            if betas[idx] < beta_min {
                beta_min = betas[idx];
            }
        }
    }
    // The nuclear window follows the same reach rule as [`s_attraction_piece`] (the screened kernel's
    // reduced exponent against the pair), and the loop window is the wider of the two parts'.
    let nuc_half = image_radius(
        gamma * alpha * alpha / (gamma + alpha * alpha),
        shortest,
        split.images,
    );
    let half = if any_ecp {
        let ecp_hw = ecp_halfwidth(gamma, beta_min, shortest, split.images);
        if ecp_hw > nuc_half {
            ecp_hw
        } else {
            nuc_half
        }
    } else {
        nuc_half
    };
    let mut real = 0.0;
    for nx in base[0] - half..=base[0] + half {
        for ny in base[1] - half..=base[1] + half {
            for nz in base[2] - half..=base[2] + half {
                let in_nuclear = nx - base[0] >= -nuc_half
                    && nx - base[0] <= nuc_half
                    && ny - base[1] >= -nuc_half
                    && ny - base[1] <= nuc_half
                    && nz - base[2] >= -nuc_half
                    && nz - base[2] <= nuc_half;
                for (idx, site) in sites.iter().enumerate() {
                    let c = lattice.to_cartesian([
                        site.at[0] + nx as f64,
                        site.at[1] + ny as f64,
                        site.at[2] + nz as f64,
                    ]);
                    // The same reach cut as [`s_attraction_piece`]: past the pair density's `8/√γ` reach
                    // and a further `α·gap > 8`, the image's screened contribution is under `1e-25` of the
                    // pair scale, and evaluating it would only re-add cancellation noise.
                    let d0 = centre[0] - c[0];
                    let d1 = centre[1] - c[1];
                    let d2 = centre[2] - c[2];
                    let dist2 = d0 * d0 + d1 * d1 + d2 * d2;
                    let gap = sqrt(dist2) - 8.0 / sqrt(gamma);
                    let nuclear_dead = gap > 0.0 && alpha * gap > 8.0;
                    // The ECP part's own reach: past `exp(−35)` of the pair–ECP envelope the element is
                    // dead, and the call drops to whichever part still reaches.
                    let ecp_live = site.ecp.is_some()
                        && gamma * betas[idx] / (gamma + betas[idx]) * dist2 <= 35.0;
                    if (!in_nuclear || nuclear_dead) && !ecp_live {
                        continue;
                    }
                    real += screened_nuclear_ruled(
                        a,
                        b,
                        if in_nuclear && !nuclear_dead {
                            site.charge
                        } else {
                            0.0
                        },
                        c,
                        alpha,
                        rule,
                        if ecp_live { site.ecp.as_ref() } else { None },
                    );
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
                let g = lattice.recip_vector([mx, my, mz]);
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
                    let sc = lattice.to_cartesian(site.at);
                    let phase = g[0] * (centre[0] - sc[0])
                        + g[1] * (centre[1] - sc[1])
                        + g[2] * (centre[2] - sc[2]);
                    structure += site.charge * (shape.0 * cos_of(phase) - shape.1 * sin_of(phase));
                }
                let damped = exp(-g2 / (4.0 * alpha * alpha)) * exp(-g2 / (4.0 * gamma));
                reciprocal += damped * structure / g2;
            }
        }
    }
    real - (4.0 * PI / lattice.volume * envelope) * reciprocal
}

/// **The Ewald energy of a lattice of point charges, with no `G = 0` term** — [`ewald`]'s three sums without its
/// refusal, for the same reason [`attraction_piece`] exists.
#[allow(clippy::needless_range_loop)] // the axis indexes the two sites' fractional coordinates
pub fn nuclear_piece(sites: &[Site], lattice: &Lattice, split: Split) -> f64 {
    let alpha = split.alpha;
    let images = split.images;
    let harmonics = split.harmonics;
    let volume = lattice.volume;
    let mut real = 0.0;
    for (i, first) in sites.iter().enumerate() {
        for (j, second) in sites.iter().enumerate() {
            for nx in -images..=images {
                for ny in -images..=images {
                    for nz in -images..=images {
                        if i == j && nx == 0 && ny == 0 && nz == 0 {
                            continue;
                        }
                        let delta = lattice.to_cartesian([
                            second.at[0] - first.at[0] + nx as f64,
                            second.at[1] - first.at[1] + ny as f64,
                            second.at[2] - first.at[2] + nz as f64,
                        ]);
                        let distance2 =
                            delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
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
                let g = lattice.recip_vector([mx, my, mz]);
                let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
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

/// **The Ewald probe-charge constant of the cell**, `M = −2E` for `E` the gated lattice energy of one unit charge
/// per cell at the origin — [`nuclear_piece`] of that charge with its `−π/(2Ωα²)` background restored. This is the
/// `G = 0` term the Bloch reciprocal sum omits and no one-electron term telescopes with: the exchange carries
/// `M·SDS` in its place (the prescription PySCF's `pbc.tools.madelung` evaluates the same way, at one `k` point as
/// at a mesh). Alpha-free when the gated sums are converged, like every other piece of the assembly.
fn madelung_const(lattice: &Lattice, split: Split) -> f64 {
    let probe = [Site {
        at: [0.0; 3],
        charge: 1.0,
        ecp: None,
    }];
    let kappa = PI / (lattice.volume * split.alpha * split.alpha);
    -2.0 * (nuclear_piece(&probe, lattice, split) - 0.5 * kappa)
}

/// **One lattice ERI between two contracted functions**: the four-primitive contraction over [`ewald_eri`], `total`
/// and all. The integral is a well-defined object on its own — `α` moves work between its halves and changes nothing —
/// so the assembly takes it whole and adds only the `G = 0` terms of the two lattice sums that cannot be called on a
/// cell of bare nuclei at all.
#[allow(clippy::needless_range_loop)] // four contraction indices into four primitive lists
#[allow(dead_code)] // the assembly builds its tensor from the Bloch transform now; this home-pair sum stays for the
                    // tests that pin it and as the readable form of the integral the transform replaces
fn lattice_eri(
    a: &Function,
    b: &Function,
    c: &Function,
    d: &Function,
    lattice: &Lattice,
    split: Split,
) -> f64 {
    let rule = Rule::build(split.order);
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
                    let integral = ewald_eri_at_ruled(
                        a.primitive(i),
                        b.primitive(j),
                        c.primitive(k),
                        d.primitive(l),
                        lattice,
                        split,
                        [0.0; 3],
                        &rule,
                    )
                    .expect("a valid cell and split");
                    total += weight * integral.total().0;
                }
            }
        }
    }
    total
}

/// The shortest lattice vector's length, in bohr — the spacing the image-radius rule below prices a shell
/// boundary at. Twenty-six neighbours, no search: the shortest vector of a lattice is among the
/// `{-1,0,1}³` combinations of its rows unless the cell is pathological, and every cell this crate builds
/// (cubic, primitive fcc, the rung-1 skewed set) is not.
fn shortest_vector(lattice: &Lattice) -> f64 {
    let mut best = 1e300;
    for nx in -1..=1 {
        for ny in -1..=1 {
            for nz in -1..=1 {
                if nx == 0 && ny == 0 && nz == 0 {
                    continue;
                }
                let v = lattice.to_cartesian([nx as f64, ny as f64, nz as f64]);
                let len2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
                if len2 < best {
                    best = len2;
                }
            }
        }
    }
    sqrt(best)
}

/// The image radius a pair with reduced exponent `mu = αa·αb/(αa+αb)` needs, in shells: the smallest radius
/// at or above the caller's `floor` whose box holds every translate whose pair envelope `exp(−μr²)` exceeds
/// `1e-13` — priced at the first excluded shell, `(R+1)` shortest vectors out, where the envelope is
/// `exp(−32)` ≈ 1.3e-14 at the boundary the rule solves for. A box sized by shells alone truncates a diffuse
/// pair's Bloch sum by percent (gold's `α ≈ 0.05` `s` at one shell is 30% short, measured against the
/// converged sum); this rule is the per-pair version of the envelope skip the loops already apply, so the
/// loops stop cutting what they would not have skipped. Capped at 24 shells — past that the basis, not the
/// box, is the problem.
fn image_radius(mu: f64, shortest: f64, floor: i32) -> i32 {
    if !(mu.is_finite() && mu > 0.0 && shortest.is_finite() && shortest > 0.0) {
        return floor;
    }
    let reach = sqrt(32.0 / mu) / shortest;
    let mut radius = reach as i32;
    if (radius as f64) < reach {
        radius += 1;
    }
    if radius < floor {
        radius = floor;
    }
    if radius > 24 {
        radius = 24;
    }
    radius
}

/// The smallest exponent in an ECP — the longest-ranged of its Gaussians, which sets how far from a pair
/// density the operator can still be felt.
fn ecp_beta_min(ecp: &crate::ecp::Ecp) -> f64 {
    let mut best = 1e300;
    for k in 0..ecp.local.count {
        let (beta, coeff) = ecp.local.terms[k];
        if coeff != 0.0 && beta < best {
            best = beta;
        }
    }
    for channel in &ecp.semilocal {
        for k in 0..channel.count {
            let (beta, coeff) = channel.terms[k];
            if coeff != 0.0 && beta < best {
                best = beta;
            }
        }
    }
    best
}

/// The site-image halfwidth an ECP term needs around a pair density of exponent sum `gamma`: the same
/// envelope rule as [`image_radius`] with the pair–ECP reduced exponent `γβ/(γ+β)` — the ECP Gaussian's
/// reach from the density, in cells, never under the caller's `floor`.
fn ecp_halfwidth(gamma: f64, beta_min: f64, shortest: f64, floor: i32) -> i32 {
    image_radius(gamma * beta_min / (gamma + beta_min), shortest, floor)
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
    lattice: &Lattice,
    split: Split,
) -> (Matrix, Matrix, f64) {
    let shells = basis.len();
    let mut one: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut home_overlap: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    // Only the lower triangle is evaluated and both entries are filled from it: the two directed evaluations
    // sum images of opposite functions, and for a pair centre on a cell face their image cubes can differ by a
    // layer ([`cell_of`]), which leaves the core matrix asymmetric at boundary-term size — and a density built
    // from an asymmetric core cannot be stationary at any mixing, because `F P S = S P F` has no solution with
    // symmetric `P`. One evaluation per unordered pair makes the symmetry a property of the assignment, not of
    // two truncations agreeing.
    let shortest = shortest_vector(lattice);
    // One quadrature rule for every attraction piece below: the piece builders tabulate it per call
    // (`Rule::build` is a Gauss–Legendre tabulation, tens of microseconds), and this loop evaluates a
    // quarter of a million pieces against the same order.
    let rule = Rule::build(split.order);
    for i in 0..shells {
        for j in 0..=i {
            // The radius this pair needs: the smallest reduced exponent among its primitive pairs sets the
            // box ([`image_radius`]); the caller's `split.images` is the floor, never the whole rule.
            let mut mu_min = 1e300;
            for a in 0..basis[i].count() {
                for b in 0..basis[j].count() {
                    let aa = basis[i].primitive(a).alpha;
                    let ab = basis[j].primitive(b).alpha;
                    let mu = aa * ab / (aa + ab);
                    if mu < mu_min {
                        mu_min = mu;
                    }
                }
            }
            let radius = image_radius(mu_min, shortest, split.images);
            let mut value = lattice_kinetic(&basis[i], &basis[j], lattice, radius);
            for a in 0..basis[i].count() {
                for b in 0..basis[j].count() {
                    let first = basis[i].primitive(a);
                    let second = basis[j].primitive(b);
                    let weight = basis[i].coefficient(a) * basis[j].coefficient(b);
                    let mu = first.alpha * second.alpha / (first.alpha + second.alpha);
                    let pair_radius = image_radius(mu, shortest, split.images);
                    // The Γ attraction is a lattice sum like the kinetic energy and the overlap:
                    // `Σ_R ∫φ_first^R φ_second V` over the images of the first function. The home pair
                    // alone misses every image term, which in a small cell with diffuse functions is
                    // not a correction but the larger half of the matrix element.
                    for nx in -pair_radius..=pair_radius {
                        for ny in -pair_radius..=pair_radius {
                            for nz in -pair_radius..=pair_radius {
                                let shifted = translated(first, [nx, ny, nz], lattice);
                                // The shifted pair's envelope carries the shift's decay: a shift whose pair
                                // density has decayed under `1e-13` contributes under that of the attraction's
                                // scale at every nucleus image, so the whole shift is skipped here rather
                                // than inside the piece. (At sixteen image shells this is the difference
                                // between one screened shift and thirty-six thousand.)
                                let (_, _, envelope) = pair_density(&shifted, second);
                                if envelope * fabs(weight) < 1e-13 {
                                    continue;
                                }
                                if first.angular() == 0
                                    && second.angular() == 0
                                    && sites.iter().all(|site| site.ecp.is_none())
                                {
                                    // Keep the old multiplication order for contracted s pairs as well.
                                    let (centre, gamma, envelope) = pair_density(&shifted, second);
                                    value += weight
                                        * envelope
                                        * s_attraction_piece_ruled(
                                            centre, gamma, sites, lattice, split, &rule,
                                        );
                                } else {
                                    value += weight
                                        * attraction_piece_ruled(
                                            &shifted, second, sites, lattice, split, &rule,
                                        );
                                }
                            }
                        }
                    }
                }
            }
            // The Γ overlap is a lattice sum, like the kinetic energy above: `⟨μ|ν⟩` over the home pair alone
            // misses every image of ν, which in a small cell with diffuse functions is a percent-level error —
            // and it is the same `S` the `κ` term below multiplies, whose `G = 0` origin is the Bloch sum's.
            let home = lattice_overlap(&basis[i], &basis[j], lattice, radius);
            one[i][j] = value;
            one[j][i] = value;
            home_overlap[i][j] = home;
            home_overlap[j][i] = home;
        }
    }
    let mut charge = 0.0;
    for site in sites {
        charge += site.charge;
    }
    let volume = lattice.volume;
    let kappa = PI / (volume * split.alpha * split.alpha);
    for i in 0..shells {
        for j in 0..shells {
            one[i][j] += kappa * charge * home_overlap[i][j];
        }
    }
    (one, home_overlap, charge)
}

/// Relative cutoff for [`canonical_orthonormaliser`] in the Γ loop: overlap eigenvalues below this
/// fraction of the largest are dropped before the solve. The value is set by the Au+H cell
/// (def2-SVP, 42 functions), whose truncated Bloch overlap has four eigenvalues at ~1e-7 absolute against a
/// largest of ~29 — a relative ~4e-9, three orders below the smallest genuine eigenvalue (~3e-4 absolute,
/// ~1e-5 relative) — so 1e-6 sits in the gap with margin on both sides. A Cholesky factorisation refuses
/// that overlap outright (one eigenvalue is negative at every truncation radius up to four shells); see
/// [`canonical_orthonormaliser`]. The mesh paths drop by the *home* overlap's spectrum too, one
/// k-independent subspace for every point, but at their own tighter cutoff ([`MESH_CANONICAL_TOL`]):
/// the Γ assembly Fock is bounded in the directions 1e-6 keeps, and the off-Γ home-pair Fock is not.
const CANONICAL_TOL: f64 = 1e-6;

/// Relative cutoff for [`canonical_orthonormaliser`] in the mesh paths (`mesh_solve`, `mesh_bands`,
/// `mesh_report`), one home-overlap subspace for every point. Set by primitive Au (def2-SVP, 37
/// functions), whose home overlap spectrum runs 4.15e-8 (×3), 7.61e-6, 2.05e-5, 9.19e-5, 5.66e-4 (×3), …
/// against its largest: at [`CANONICAL_TOL`] the 7.61e-6 direction is kept, the off-Γ `point_fock`
/// spectrum puts a level at −10.47 Ha there (and +320.7 Ha at the top of the same subspace), the
/// σ = 0.01 filling occupies the deep level, and the MP2 mesh loop collapses onto it — 30 passes to
/// a spurious fixed point at E = −347067.567 Ha, μ = −95.9 Ha, density entries to 440, at exactly
/// 19 electrons. At 1e-4 (31 kept) that direction is dropped, the guess spectrum's minimum is a
/// sane −4.78 Ha, and the first five passes run physical (E = −140.94 Ha mid-flight, μ = 0.4626 Ha,
/// largest density entry 2.85). The dropped directions are diffuse-shell near-cancellations no
/// density could occupy without coefficients of order 1/√λ — the same argument as
/// [`canonical_orthonormaliser`]'s — so the tighter mesh cutoff costs subspace, not physics.
const MESH_CANONICAL_TOL: f64 = 1e-4;

/// What a mesh's bands came to, and the number that says how much of the model is actually doing work.
#[derive(Debug)]
pub struct MeshBands {
    /// Points the solve ran on.
    pub points: usize,
    /// Levels each point produced: the kept count of [`canonical_orthonormaliser`] applied to the home
    /// overlap. When canonical orthogonalisation dropped near-null overlap directions the kept count is
    /// below the shell count, and `values` rows carry zeros past `levels`.
    pub levels: usize,
    /// The largest imaginary part of any Fock element on the mesh. Zero at `k = 0`; **not** zero anywhere else,
    /// which is why the spectrum needs a Hermitian solve rather than a real one with the imaginary part dropped.
    pub biggest_imaginary: f64,
}

/// Eigenvalues and eigenvectors of a Hermitian problem `F C = S C ε` with real `S`, in the kept subspace.
///
/// The first `kept` columns of `X` orthonormalise `S` (`Xᵀ S X = 1` there — canonical orthonormalisation,
/// see [`CANONICAL_TOL`]), so `Xᵀ F X` is a standard Hermitian problem in `kept` dimensions and cyclic
/// Jacobi rotations diagonalise it where it stands. This replaces the real embedding the mesh used while
/// its cap was thirty-three shells: the embedding doubles every level into a matrix twice the width, and
/// at Au+H scale (42 shells, 41 kept) neither the doubled width nor the doubled output fits the
/// fixed-size buffers — every level came back twice over a row too narrow to hold the pairs. Eigenvalues
/// are ascending, each once, in `values[0..kept]`; coefficients are `C = X U` in the shell basis,
/// `S`-orthonormal (`C† S C = 1`), at `[i][o]` for shell `i` and level `o`.
///
/// The rotations are the textbook ones: a diagonal phase first makes the `(p, q)` element real, then a
/// real rotation annihilates it, sweeps running to a scaled off-norm floor. Cyclic Jacobi converges
/// quadratically once the elements are small; a hundred sweeps is orders of magnitude past any dimension
/// this crate diagonalises, and the floor is reached long before it.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
fn hermitian_eigen(
    re: &Matrix,
    im: &Matrix,
    x: &Matrix,
    shells: usize,
    kept: usize,
) -> (
    [f64; MAX_FUNCTIONS],
    [[(f64, f64); MAX_FUNCTIONS]; MAX_FUNCTIONS],
) {
    let mut values = [0.0; MAX_FUNCTIONS];
    let mut coefficients = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    if kept == 0 {
        return (values, coefficients);
    }
    // `F' = Xᵀ F X` over the kept columns: `F X` first, then the transpose product.
    let mut fre = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut fim = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for a in 0..kept {
            let mut sr = 0.0;
            let mut si = 0.0;
            for j in 0..shells {
                sr += re[i][j] * x[j][a];
                si += im[i][j] * x[j][a];
            }
            fre[i][a] = sr;
            fim[i][a] = si;
        }
    }
    let mut are = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut aim = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for a in 0..kept {
        for b in 0..kept {
            let mut sr = 0.0;
            let mut si = 0.0;
            for i in 0..shells {
                sr += x[i][a] * fre[i][b];
                si += x[i][a] * fim[i][b];
            }
            are[a][b] = sr;
            aim[a][b] = si;
        }
    }
    // Hermiticity enforced against rounding: the real block symmetric, the imaginary antisymmetric,
    // the diagonal imaginary exactly zero (the rotations read the diagonal as real).
    for a in 0..kept {
        aim[a][a] = 0.0;
        for b in (a + 1)..kept {
            let (r_ab, r_ba) = (are[a][b], are[b][a]);
            are[a][b] = 0.5 * (r_ab + r_ba);
            are[b][a] = are[a][b];
            let (i_ab, i_ba) = (aim[a][b], aim[b][a]);
            aim[a][b] = 0.5 * (i_ab - i_ba);
            aim[b][a] = -aim[a][b];
        }
    }
    // `U` accumulates the rotations; its columns are the eigenvectors of `F'` once it is diagonal.
    let mut ure = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut uim = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut scale = 0.0f64;
    for a in 0..kept {
        ure[a][a] = 1.0;
        scale = fmax(scale, fabs(are[a][a]));
    }
    for _sweep in 0..100 {
        let mut off = 0.0f64;
        for p in 0..kept {
            for q in (p + 1)..kept {
                off += are[p][q] * are[p][q] + aim[p][q] * aim[p][q];
            }
        }
        if sqrt(off) <= 1e-15 * scale {
            break;
        }
        for p in 0..kept {
            for q in (p + 1)..kept {
                let beta = sqrt(are[p][q] * are[p][q] + aim[p][q] * aim[p][q]);
                if beta <= 1e-16 * scale {
                    continue;
                }
                // Phase `u = F'[p][q]/β` on row and column `q`: `D† F' D` with `D[q][q] = conj(u)`
                // makes the element real (`β`), and `U` takes the same phase on its `q` column.
                let u = (are[p][q] / beta, aim[p][q] / beta);
                let ubar = (u.0, -u.1);
                for k in 0..kept {
                    let col = complex_product((are[k][q], aim[k][q]), ubar);
                    are[k][q] = col.0;
                    aim[k][q] = col.1;
                    let row = complex_product((are[q][k], aim[q][k]), u);
                    are[q][k] = row.0;
                    aim[q][k] = row.1;
                    let ucol = complex_product((ure[k][q], uim[k][q]), ubar);
                    ure[k][q] = ucol.0;
                    uim[k][q] = ucol.1;
                }
                // The real rotation annihilating the now-real element: `t` the small root of
                // `t² + 2τt − 1 = 0`, applied as `A ← Rᵀ A R` and `U ← U R`, `R = [[c, s], [−s, c]]`.
                let app = are[p][p];
                let aqq = are[q][q];
                let apq = are[p][q];
                let tau = (aqq - app) / (2.0 * apq);
                let sign = if tau >= 0.0 { 1.0 } else { -1.0 };
                let t = sign / (fabs(tau) + sqrt(1.0 + tau * tau));
                let c = 1.0 / sqrt(1.0 + t * t);
                let s = t * c;
                for k in 0..kept {
                    let (akp_re, akp_im) = (are[k][p], aim[k][p]);
                    let (akq_re, akq_im) = (are[k][q], aim[k][q]);
                    are[k][p] = c * akp_re - s * akq_re;
                    aim[k][p] = c * akp_im - s * akq_im;
                    are[k][q] = s * akp_re + c * akq_re;
                    aim[k][q] = s * akp_im + c * akq_im;
                    let (ukp_re, ukp_im) = (ure[k][p], uim[k][p]);
                    let (ukq_re, ukq_im) = (ure[k][q], uim[k][q]);
                    ure[k][p] = c * ukp_re - s * ukq_re;
                    uim[k][p] = c * ukp_im - s * ukq_im;
                    ure[k][q] = s * ukp_re + c * ukq_re;
                    uim[k][q] = s * ukp_im + c * ukq_im;
                }
                for k in 0..kept {
                    let (apk_re, apk_im) = (are[p][k], aim[p][k]);
                    let (aqk_re, aqk_im) = (are[q][k], aim[q][k]);
                    are[p][k] = c * apk_re - s * aqk_re;
                    aim[p][k] = c * apk_im - s * aqk_im;
                    are[q][k] = s * apk_re + c * aqk_re;
                    aim[q][k] = s * apk_im + c * aqk_im;
                }
            }
        }
    }
    // Ascending order, columns of `U` permuted with their values.
    let mut order: [usize; MAX_FUNCTIONS] = [0; MAX_FUNCTIONS];
    for a in 0..kept {
        values[a] = are[a][a];
        order[a] = a;
    }
    for a in 0..kept {
        for b in (a + 1)..kept {
            if values[order[b]] < values[order[a]] {
                order.swap(a, b);
            }
        }
    }
    let mut sorted = [0.0; MAX_FUNCTIONS];
    for a in 0..kept {
        sorted[a] = values[order[a]];
    }
    values = sorted;
    // `C = X U` in the shell basis.
    for i in 0..shells {
        for o in 0..kept {
            let a = order[o];
            let mut sr = 0.0;
            let mut si = 0.0;
            for k in 0..kept {
                sr += x[i][k] * ure[k][a];
                si += x[i][k] * uim[k][a];
            }
            coefficients[i][o] = (sr, si);
        }
    }
    (values, coefficients)
}

/// How far past a pair's own reach the Poisson grid stops: the transform of a pair of exponent sum `γ`
/// carries `exp(−G²/4γ)`, down by `e^{−17.5}` at `G² = 70γ` — the same seventy and the
/// same reasoning as the assembly's Bloch grid (see `LatticeAssembly::build`), where it was measured against a
/// tight partner's still-undied transform. The mesh integrals read the identical rule because they are the
/// identical sums, moved to where the mesh needs them.
const POISSON_TAIL: f64 = 70.0;

/// One primitive pair of a contracted pair, with everything about it that does not depend on the reciprocal
/// vector: the monomial expansion's centre and envelope are formed once per assembly rather than once per
/// grid point.
struct PreparedPair {
    a: Primitive,
    b: Primitive,
    centre: [f64; 3],
    gamma: f64,
    envelope: f64,
    weight: f64,
}

/// The prepared pairs of every pair slot, the per-slot largest `γ`, and the largest `γ` overall.
///
/// Slots are the assembly's compact ones: slot `μ(μ+1)/2 + ν` for `ν ≤ μ`, and the slot list is
/// returned beside the pairs so a contraction never re-derives which shells a slot holds. Representability is
/// refused here, before any monomial expansion touches a primitive the expansion cannot hold — the kernel
/// refused it per quartet, and a mesh assembly refuses it once, in basis order.
/// The prepared-pair bundle [`prepare_pairs`] returns: per-slot pair lists, the shells each slot
/// holds, each slot's largest `γ`, and the largest `γ` overall.
type PreparedPairs = (Vec<Vec<PreparedPair>>, Vec<(usize, usize)>, Vec<f64>, f64);

#[allow(clippy::type_complexity)] // the bundle is pairs-by-first-shell plus the slot list and grid scalars
fn prepare_pairs(basis: &[Function]) -> Result<PreparedPairs, EwaldError> {
    for shell in basis {
        for c in 0..shell.count() {
            let primitive = shell.primitive(c);
            if !primitive_is_representable(primitive) {
                return Err(EwaldError::Primitive {
                    alpha: primitive.alpha,
                    powers: [primitive.i, primitive.j, primitive.k],
                });
            }
        }
    }
    let shells = basis.len();
    let slots = shells * (shells + 1) / 2;
    let mut prepared: Vec<Vec<PreparedPair>> = Vec::with_capacity(slots);
    let mut slot_shells: Vec<(usize, usize)> = Vec::with_capacity(slots);
    let mut pair_gamma: Vec<f64> = Vec::with_capacity(slots);
    let mut gamma_global = 0.0f64;
    for mu in 0..shells {
        for nu in 0..=mu {
            let mut list: Vec<PreparedPair> = Vec::new();
            let mut gamma_max = 0.0f64;
            for ca in 0..basis[mu].count() {
                for cb in 0..basis[nu].count() {
                    let weight = basis[mu].coefficient(ca) * basis[nu].coefficient(cb);
                    if weight == 0.0 {
                        continue;
                    }
                    let a = basis[mu].primitive(ca);
                    let b = basis[nu].primitive(cb);
                    let (centre, gamma, envelope) = pair_density(a, b);
                    if gamma > gamma_max {
                        gamma_max = gamma;
                    }
                    list.push(PreparedPair {
                        a: *a,
                        b: *b,
                        centre,
                        gamma,
                        envelope,
                        weight,
                    });
                }
            }
            if gamma_max > gamma_global {
                gamma_global = gamma_max;
            }
            prepared.push(list);
            slot_shells.push((mu, nu));
            pair_gamma.push(gamma_max);
        }
    }
    Ok((prepared, slot_shells, pair_gamma, gamma_global))
}

/// The shifted reciprocal grid `(G + k, |G + k|²)`, ascending in `|G + k|²`.
///
/// The cube is sized by the reach the largest pair exponent needs, widened by the shift itself, through the
/// identity `m = G\u{b7}a/(2π)` that bounds every index of a vector of that length by the longest lattice
/// row — a bound that needs no assumption on the cell's shape. Sorting by length is what lets a contraction
/// sweep the grid once, retiring each pair as the sweep passes its own reach.
fn poisson_vectors(lattice: &Lattice, shift: [f64; 3], gamma_global: f64) -> Vec<([f64; 3], f64)> {
    let reach = sqrt(POISSON_TAIL * gamma_global)
        + sqrt(shift[0] * shift[0] + shift[1] * shift[1] + shift[2] * shift[2]);
    let harm = (reach * lattice.longest_row() / (2.0 * PI)) as i32 + 2;
    let mut vectors: Vec<([f64; 3], f64)> = Vec::new();
    for mx in -harm..=harm {
        for my in -harm..=harm {
            for mz in -harm..=harm {
                let base = lattice.recip_vector([mx, my, mz]);
                let g = [base[0] + shift[0], base[1] + shift[1], base[2] + shift[2]];
                let g2 = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
                vectors.push((g, g2));
            }
        }
    }
    vectors.sort_by(|left, right| {
        left.1
            .partial_cmp(&right.1)
            .expect("a squared length is finite")
    });
    vectors
}

/// One slot's contracted pair transform at one reciprocal vector, over the slot's prepared pairs within reach.
fn poisson_shape(list: &[PreparedPair], g: [f64; 3], g2: f64) -> (f64, f64) {
    let mut acc = (0.0, 0.0);
    for pair in list {
        if g2 > POISSON_TAIL * pair.gamma {
            continue;
        }
        let shape = pair_fourier_shape(&pair.a, &pair.b, pair.centre, pair.gamma, pair.envelope, g);
        acc.0 += pair.weight * shape.0;
        acc.1 += pair.weight * shape.1;
    }
    acc
}

/// The direct contraction `Σμν = Σ_{λσ} D_{λσ} (μν|λσ)` at zero transfer, by the Poisson sum.
///
/// The kernel's three pieces — the screened real sum, the damped reciprocal sum and the `G = 0` background —
/// are one sum in Fourier dress, and this is that sum undressed: `(4π/Ω) Σ_{G≠0} T_{μν}(G)
/// conj(T_{λσ}(G))/G²` with `T` the home pair
/// transforms, factorised so the density contracts against one grid point at a time:
/// `Σ_g D` against `T(g)`. It is the B3.21 kernel's contraction to the last bit the two summations share
/// (`the_poisson_sum_is_the_kernel` in the mesh-band tests), at the cost of one grid sweep instead of an
/// `n⁴` quartet walk through the screened kernel. The `G = 0` term is skipped under the kernel's own band:
/// its finite value is the background the kernel adds by hand, and the sweep's remaining terms already carry it,
/// as the identity gate measures.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in several matrices at once
fn poisson_direct(
    basis: &[Function],
    density: &Matrix,
    lattice: &Lattice,
) -> Result<Matrix, EwaldError> {
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    let prepared = prepare_pairs(basis)?;
    Ok(poisson_direct_prepared(&prepared, lattice, density))
}

/// [`poisson_direct`]'s sweep over an already-prepared bundle, so a loop that contracts many
/// densities prepares its pairs once. The mesh-SCF loop's complex-density sibling is
/// [`poisson_direct_complex_prepared`].
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in several matrices at once
fn poisson_direct_prepared(
    prepared: &PreparedPairs,
    lattice: &Lattice,
    density: &Matrix,
) -> Matrix {
    let (prepared, slot_shells, pair_gamma, gamma_global) = prepared;
    let vectors = poisson_vectors(lattice, [0.0; 3], *gamma_global);
    let spacing = lattice.reciprocal_spacing();
    let band = 1e-28 * spacing * spacing;
    let scale = 4.0 * PI / lattice.volume;
    let mut direct: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut active: Vec<(usize, usize, (f64, f64))> = Vec::new();
    for &(g, g2) in &vectors {
        if g2 <= band {
            continue;
        }
        active.clear();
        let mut summed = (0.0, 0.0);
        for slot in 0..prepared.len() {
            if g2 > POISSON_TAIL * pair_gamma[slot] {
                continue;
            }
            let (mu, nu) = slot_shells[slot];
            let shape = poisson_shape(&prepared[slot], g, g2);
            // `Σ_{λσ} D_{λσ} T_{λσ}`: both triangles of the symmetric transform, the diagonal once.
            if mu == nu {
                summed.0 += density[mu][mu] * shape.0;
                summed.1 += density[mu][mu] * shape.1;
            } else {
                summed.0 += (density[mu][nu] + density[nu][mu]) * shape.0;
                summed.1 += (density[mu][nu] + density[nu][mu]) * shape.1;
            }
            active.push((mu, nu, shape));
        }
        let w = scale / g2;
        // `conj(summed)` against this grid point's transform: the outer product the factorisation bought.
        let (sr, si) = (w * summed.0, -w * summed.1);
        for &(mu, nu, shape) in &active {
            let value = sr * shape.0 - si * shape.1;
            direct[mu][nu] += value;
            if mu != nu {
                direct[nu][mu] += value;
            }
        }
    }
    direct
}

/// The exchange contraction `Σ_{λσ} D_{λσ} K(k)_{μλ,νσ}` at one transfer, by the same Poisson sum.
///
/// Per grid point the contraction is `T(k) D T(k)†` — the density between the point's pair transforms —
/// accumulated over the shifted grid `G + k`. The summand is finite at every grid point of a mesh (no `G + k`
/// vanishes off the reciprocal lattice), and the band guard is the kernel's, kept for a transfer that does land
/// on one. The result is the contracted exchange before the closed-shell `−\u{bd}`: `F = h + J − \u{bd}K`
/// applies it with its sign.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in several matrices at once
fn poisson_exchange(
    basis: &[Function],
    density: &Matrix,
    lattice: &Lattice,
    transfer: [f64; 3],
) -> Result<(Matrix, Matrix), EwaldError> {
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    if !(transfer[0].is_finite() && transfer[1].is_finite() && transfer[2].is_finite()) {
        return Err(EwaldError::Wavevector { k: transfer });
    }
    let prepared = prepare_pairs(basis)?;
    Ok(poisson_exchange_prepared(
        &prepared,
        basis.len(),
        lattice,
        density,
        transfer,
    ))
}

/// [`poisson_exchange`]'s sweep over an already-prepared bundle; see [`poisson_direct_prepared`].
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in several matrices at once
fn poisson_exchange_prepared(
    prepared: &PreparedPairs,
    shells: usize,
    lattice: &Lattice,
    density: &Matrix,
    transfer: [f64; 3],
) -> (Matrix, Matrix) {
    let (prepared, slot_shells, pair_gamma, gamma_global) = prepared;
    let vectors = poisson_vectors(lattice, transfer, *gamma_global);
    let spacing = lattice.reciprocal_spacing();
    let band = 1e-28 * spacing * spacing;
    let scale = 4.0 * PI / lattice.volume;
    let mut re: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut im: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    // `A = T D` at the current grid point, complex over the shells in play.
    let mut mixed: [[(f64, f64); MAX_FUNCTIONS]; MAX_FUNCTIONS] =
        [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut active: Vec<(usize, usize, (f64, f64))> = Vec::new();
    for &(g, g2) in &vectors {
        if g2 <= band {
            continue;
        }
        active.clear();
        for slot in 0..prepared.len() {
            if g2 > POISSON_TAIL * pair_gamma[slot] {
                continue;
            }
            let (mu, nu) = slot_shells[slot];
            active.push((mu, nu, poisson_shape(&prepared[slot], g, g2)));
        }
        if active.is_empty() {
            continue;
        }
        for row in mixed.iter_mut().take(shells) {
            for entry in row.iter_mut().take(shells) {
                *entry = (0.0, 0.0);
            }
        }
        for &(mu, nu, shape) in &active {
            for m in 0..shells {
                mixed[mu][m].0 += shape.0 * density[nu][m];
                mixed[mu][m].1 += shape.1 * density[nu][m];
                if mu != nu {
                    mixed[nu][m].0 += shape.0 * density[mu][m];
                    mixed[nu][m].1 += shape.1 * density[mu][m];
                }
            }
        }
        let w = scale / g2;
        for &(mu, nu, shape) in &active {
            // `w · conj(T_{μν})`: `(a + ib)e^{iφ}` bookkeeping is the caller's; here the conjugate is the
            // transform's own, `T` being symmetric in its shells.
            let (tr, ti) = (w * shape.0, -w * shape.1);
            for i in 0..shells {
                re[i][mu] += tr * mixed[i][nu].0 - ti * mixed[i][nu].1;
                im[i][mu] += tr * mixed[i][nu].1 + ti * mixed[i][nu].0;
                if mu != nu {
                    re[i][nu] += tr * mixed[i][mu].0 - ti * mixed[i][mu].1;
                    im[i][nu] += tr * mixed[i][mu].1 + ti * mixed[i][mu].0;
                }
            }
        }
    }
    (re, im)
}

/// Whether every entry of a complex density over the shells in play is exactly zero — the mesh
/// loop's opening guess, and the case where a grid sweep would contract nothing at full price.
fn density_is_zero(density: &HomeCellMatrix, shells: usize) -> bool {
    density
        .iter()
        .take(shells)
        .all(|row| row.iter().take(shells).all(|entry| *entry == (0.0, 0.0)))
}

/// The direct contraction from a complex Hermitian density, by the same Poisson sum as
/// [`poisson_direct_prepared`]: `J = Σ_G w_G T(G) A(G)` with `A(G) = Σ_{λσ} conj(T_{λσ}(G)) D_{λσ}`,
/// an outer product a grid point at a time. The result is symmetric under `μ ↔ ν` — the kernel's own
/// symmetry at zero transfer — and its imaginary part cancels between `G` and `−G` to rounding, as
/// the kernel's does. Gated against [`home_cell_direct`]'s walk in the mesh-band tests.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in several matrices at once
fn poisson_direct_complex_prepared(
    prepared: &PreparedPairs,
    lattice: &Lattice,
    density: &HomeCellMatrix,
    shells: usize,
) -> HomeCellMatrix {
    let mut direct: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    if density_is_zero(density, shells) {
        return direct;
    }
    let (prepared, slot_shells, pair_gamma, gamma_global) = prepared;
    let vectors = poisson_vectors(lattice, [0.0; 3], *gamma_global);
    let spacing = lattice.reciprocal_spacing();
    let band = 1e-28 * spacing * spacing;
    let scale = 4.0 * PI / lattice.volume;
    let mut active: Vec<(usize, usize, (f64, f64))> = Vec::new();
    for &(g, g2) in &vectors {
        if g2 <= band {
            continue;
        }
        active.clear();
        let mut summed = (0.0, 0.0);
        for slot in 0..prepared.len() {
            if g2 > POISSON_TAIL * pair_gamma[slot] {
                continue;
            }
            let (mu, nu) = slot_shells[slot];
            let shape = poisson_shape(&prepared[slot], g, g2);
            // `conj(T)` against both triangles of the Hermitian density: `(tr, −ti) · D`.
            let (tr, ti) = (shape.0, -shape.1);
            let first = density[mu][nu];
            summed.0 += tr * first.0 - ti * first.1;
            summed.1 += tr * first.1 + ti * first.0;
            if mu != nu {
                let second = density[nu][mu];
                summed.0 += tr * second.0 - ti * second.1;
                summed.1 += tr * second.1 + ti * second.0;
            }
            active.push((mu, nu, shape));
        }
        let w = scale / g2;
        for &(mu, nu, shape) in &active {
            // `w · T · summed`: the outer product at this grid point, written to both triangles.
            let value = (
                w * (shape.0 * summed.0 - shape.1 * summed.1),
                w * (shape.0 * summed.1 + shape.1 * summed.0),
            );
            direct[mu][nu].0 += value.0;
            direct[mu][nu].1 += value.1;
            if mu != nu {
                direct[nu][mu].0 += value.0;
                direct[nu][mu].1 += value.1;
            }
        }
    }
    direct
}

/// The exchange contraction `Σ_q Σ_{λσ} D_q,λσ K(t)_{μλ,νσ}` for several source densities at one
/// (already folded) transfer, before the closed-shell `−½`: per grid point each source forms
/// `T D_q` against the point's transforms — computed once for the group — and accumulates
/// `w · conj(T) · (T D_q)`. The grouped form is what [`point_fock`] spends per destination: sources
/// sharing a folded transfer share the sweep. Gated against [`home_cell_exchange`]'s walk (with its
/// `−½` restored for the comparison) in the mesh-band tests.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in several matrices at once
fn poisson_exchange_complex_grouped(
    prepared: &PreparedPairs,
    lattice: &Lattice,
    shells: usize,
    densities: &[&HomeCellMatrix],
    transfer: [f64; 3],
) -> HomeCellMatrix {
    let mut total: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let (prepared, slot_shells, pair_gamma, gamma_global) = prepared;
    let vectors = poisson_vectors(lattice, transfer, *gamma_global);
    let spacing = lattice.reciprocal_spacing();
    let band = 1e-28 * spacing * spacing;
    let scale = 4.0 * PI / lattice.volume;
    let mut mixed: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut active: Vec<(usize, usize, (f64, f64))> = Vec::new();
    for &(g, g2) in &vectors {
        if g2 <= band {
            continue;
        }
        active.clear();
        for slot in 0..prepared.len() {
            if g2 > POISSON_TAIL * pair_gamma[slot] {
                continue;
            }
            let (mu, nu) = slot_shells[slot];
            active.push((mu, nu, poisson_shape(&prepared[slot], g, g2)));
        }
        if active.is_empty() {
            continue;
        }
        let w = scale / g2;
        for density in densities {
            for row in mixed.iter_mut().take(shells) {
                for entry in row.iter_mut().take(shells) {
                    *entry = (0.0, 0.0);
                }
            }
            for &(mu, nu, shape) in &active {
                for m in 0..shells {
                    let from_nu = density[nu][m];
                    mixed[mu][m].0 += shape.0 * from_nu.0 - shape.1 * from_nu.1;
                    mixed[mu][m].1 += shape.0 * from_nu.1 + shape.1 * from_nu.0;
                    if mu != nu {
                        let from_mu = density[mu][m];
                        mixed[nu][m].0 += shape.0 * from_mu.0 - shape.1 * from_mu.1;
                        mixed[nu][m].1 += shape.0 * from_mu.1 + shape.1 * from_mu.0;
                    }
                }
            }
            for &(mu, nu, shape) in &active {
                let (tr, ti) = (w * shape.0, -w * shape.1);
                for i in 0..shells {
                    total[i][mu].0 += tr * mixed[i][nu].0 - ti * mixed[i][nu].1;
                    total[i][mu].1 += tr * mixed[i][nu].1 + ti * mixed[i][nu].0;
                    if mu != nu {
                        total[i][nu].0 += tr * mixed[i][mu].0 - ti * mixed[i][mu].1;
                        total[i][nu].1 += tr * mixed[i][mu].1 + ti * mixed[i][mu].0;
                    }
                }
            }
        }
    }
    total
}

/// `floor` for the bounded coordinates [`fold_transfer`] folds: core's `f64` has no `floor`, and
/// the values here are transfer fractions (`|c| ≲ 1` in every caller), where `as i64`'s truncation
/// toward zero plus the negative adjustment is the whole function.
fn floor_bounded(x: f64) -> f64 {
    let truncated = x as i64 as f64;
    if x < 0.0 && truncated != x {
        truncated - 1.0
    } else {
        truncated
    }
}

/// Round half away from zero at the same bounded magnitudes; see [`floor_bounded`].
fn round_bounded(x: f64) -> f64 {
    if x >= 0.0 {
        floor_bounded(x + 0.5)
    } else {
        -floor_bounded(0.5 - x)
    }
}

/// Fold a transfer into the first Brillouin zone and name the fold: the representative actually
/// swept, and a quantised key of its fractional coordinates (`c_i = t·a_i / 2π`, wrapped to
/// `[−½, ½)` with `+½` and `−½` identified). Two transfers differing by a reciprocal lattice vector
/// fold to the same key, and their Poisson sums are the same sum relabelled — equal to the tail the
/// grid already truncates at (`POISSON_TAIL` decades past each pair's reach). [`point_fock`] groups
/// its sources by this key so folded-equal transfers sweep once.
fn fold_transfer(lattice: &Lattice, transfer: [f64; 3]) -> ((i64, i64, i64), [f64; 3]) {
    let rows = lattice.rows();
    let mut frac = [0.0f64; 3];
    let mut key = [0i64; 3];
    for axis in 0..3 {
        let c = (transfer[0] * rows[axis][0]
            + transfer[1] * rows[axis][1]
            + transfer[2] * rows[axis][2])
            / (2.0 * PI);
        let folded = c - floor_bounded(c + 0.5);
        frac[axis] = folded;
        // Quantise on a 1/8192 grid, with +½ and −½ identified (the wrap above sends both to −½
        // modulo fp rounding at the seam, which this modulo absorbs).
        let grid = round_bounded(folded * 8192.0) as i64;
        key[axis] = (grid + 4096).rem_euclid(8192) - 4096;
    }
    (
        (key[0], key[1], key[2]),
        Lattice::combine(lattice.recip, frac),
    )
}

/// One fold group in [`point_fock`]: the fold key, the folded transfer actually swept, and the
/// source points sharing it.
type TransferGroup = ((i64, i64, i64), [f64; 3], Vec<usize>);

/// The mesh loop's direct term: the Poisson contraction of the mesh-summed density
/// `Σ_q D_q`, which is the `J` every destination shares. (The kernel walk this replaces is
/// [`home_cell_direct`], kept as the public oracle the mesh-band tests gate against.)
fn summed_direct(
    prepared: &PreparedPairs,
    lattice: &Lattice,
    density: &[HomeCellMatrix],
    shells: usize,
) -> HomeCellMatrix {
    let mut summed: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for point in density {
        for i in 0..shells {
            for j in 0..shells {
                summed[i][j].0 += point[i][j].0;
                summed[i][j].1 += point[i][j].1;
            }
        }
    }
    poisson_direct_complex_prepared(prepared, lattice, &summed, shells)
}

/// The Fock matrix at one wavevector from a fixed density: `h + J - \u{bd}K(k)`, as real and imaginary parts.
///
/// The density is the closed-shell `k = 0` one, so the direct term does not know the destination and is the same at
/// every point; only the exchange carries `k`. Both halves are the B3.21 kernel's contraction, reached by the
/// Poisson factorisation above rather than by walking its quartets: `J` is [`poisson_direct`], `K(k)` is
/// [`poisson_exchange`], and `the_poisson_sum_is_the_kernel` gates the two against the kernel's own arithmetic.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
#[cfg(test)] // the gates' per-point assembly; production points go through `fock_from_direct`
fn fock_at_transfer(
    basis: &[Function],
    density: &Matrix,
    one: &Matrix,
    lattice: &Lattice,
    split: Split,
    transfer: [f64; 3],
) -> Result<(Matrix, Matrix), EwaldError> {
    // The split's refusals, in the kernel's order: order before lattice arithmetic, then the split itself.
    // The Poisson sums use neither the order nor the cutoffs — they are converged by the pair reaches — but a
    // split that was refused on the way in stays refused, for the same reason the assembly refuses it.
    if split.order < 1 || split.order > MAX_QUADRATURE {
        return Err(EwaldError::Order { order: split.order });
    }
    if !(split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split { alpha: split.alpha });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    let direct = poisson_direct(basis, density, lattice)?;
    fock_from_direct(basis, density, one, lattice, &direct, transfer)
}

/// Assemble `h + J − ½K(k)` from an already-contracted direct term `J` and one point's exchange:
/// the shared tail of `fock_at_transfer` (test-only) and of every off-Γ point in
/// [`bands_at_points`], which
/// contracts `J` once and reuses it — the arithmetic is the per-point one, bit for bit.
fn fock_from_direct(
    basis: &[Function],
    density: &Matrix,
    one: &Matrix,
    lattice: &Lattice,
    direct: &Matrix,
    transfer: [f64; 3],
) -> Result<(Matrix, Matrix), EwaldError> {
    let (exchange_re, exchange_im) = poisson_exchange(basis, density, lattice, transfer)?;
    let shells = basis.len();
    let mut re = *one;
    let mut im = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            re[i][j] += direct[i][j] - 0.5 * exchange_re[i][j];
            im[i][j] = -0.5 * exchange_im[i][j];
        }
    }
    Ok((re, im))
}

/// **The Fock spectrum at every point of a mesh, at a fixed density.**
///
/// `F(k) = h + J - ½K(k)`: the one-electron matrix and the direct term are the `k = 0` ones — they do not know where
/// the electron is going — and the exchange carries the wavevector. The density is held fixed, so this is a band
/// structure in the gated operator rather than a self-consistent one: self-consistency is the next rung, and it will
/// reuse [`hermitian_eigen`] and this assembly rather than repeat them.
///
/// The assembly is the Poisson factorisation of the B3.21 kernel ([`poisson_direct`] /
/// [`poisson_exchange`], gated against the kernel's own quartet walk by `the_poisson_sum_is_the_kernel`):
/// one reciprocal-grid sweep per point contracts the density, instead of an `n⁴` walk through the screened
/// kernel per point — the difference, at Au+H scale, between a mesh that runs in minutes and one that does
/// not run. The direct term is contracted once and shared; a mesh containing Γ builds the Bloch assembly
/// once and reads the zone centre from it.
///
/// Levels are written to `values[q][0..m]`, ascending, where `m` is the kept subspace canonical
/// orthogonalisation leaves of the home overlap (see [`CANONICAL_TOL`]); entries past `m` are untouched
/// (callers zero-initialise the buffer). Returns, besides the counts, the number the model is worth: how
/// large the imaginary part gets off `k = 0`.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in two matrices at once
pub fn mesh_bands(
    basis: &[Function],
    sites: &[Site],
    density: &Matrix,
    mesh: MonkhorstPack,
    lattice: &Lattice,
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
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    if !(split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split { alpha: split.alpha });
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
    // The order is refused here, after the buffer that used to be checked first: the Poisson sums converge by
    // the pair reaches and never consult the quadrature, but a split that was refused on the way in stays
    // refused — at Γ through the assembly, off it through the kernel this assembly replaces.
    if split.order < 1 || split.order > MAX_QUADRATURE {
        return Err(EwaldError::Order { order: split.order });
    }
    // One assembly serves the whole mesh when Γ is in it: its one-electron matrix and home overlap are the
    // mesh's, and its Fock matrix at this density is the Γ point's — where a per-point `periodic_fock` call
    // rebuilt the assembly, one-electron sums included, behind the mesh's own. A mesh without Γ never builds
    // the tensor it would not read, and takes the one-electron pieces from `home_one_electron` directly.
    let gamma_in_mesh =
        (0..mesh.points()).any(|q| mesh.point(q).is_some_and(|(k, _weight)| k == [0.0; 3]));
    let assembly = if gamma_in_mesh {
        Some(LatticeAssembly::build(basis, sites, lattice, split)?)
    } else {
        None
    };
    let (one, home_overlap) = match &assembly {
        Some(built) => (built.one, built.overlap),
        None => {
            let (one, overlap, _charge) = home_one_electron(basis, sites, lattice, split);
            (one, overlap)
        }
    };
    let (x, kept) = canonical_orthonormaliser(&home_overlap, shells, MESH_CANONICAL_TOL);
    let mut bands = MeshBands {
        points: mesh.points(),
        levels: kept,
        biggest_imaginary: 0.0,
    };
    // The direct term is the same at every point, so it is contracted once, on the first point that needs it.
    let mut direct: Option<Matrix> = None;
    for q in 0..mesh.points() {
        let (wavevector, _weight) = mesh.point(q).ok_or(EwaldError::Levels {
            points: mesh.points(),
            slots: values.len(),
        })?;
        // At the zone centre the transfer Fock is the Bloch assembly's matrix, Madelung term included — the
        // home-pair kernel there is a different `G = 0` bookkeeping, and a mesh that contains Γ should say so
        // once, through the assembly, rather than twice.
        let (re, im) = if wavevector == [0.0; 3] {
            let built = assembly.as_ref().expect("Γ in the mesh built the assembly");
            (
                built.fock(density, shells).matrix,
                [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS],
            )
        } else {
            let direct = match &direct {
                Some(contracted) => *contracted,
                None => {
                    let contracted = poisson_direct(basis, density, lattice)?;
                    direct = Some(contracted);
                    contracted
                }
            };
            let (exchange_re, exchange_im) = poisson_exchange(basis, density, lattice, wavevector)?;
            let mut re = one;
            let mut im = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            for i in 0..shells {
                for j in 0..shells {
                    re[i][j] += direct[i][j] - 0.5 * exchange_re[i][j];
                    im[i][j] = -0.5 * exchange_im[i][j];
                }
            }
            (re, im)
        };
        for i in 0..shells {
            for j in 0..shells {
                let size = fabs(im[i][j]);
                if size > bands.biggest_imaginary {
                    bands.biggest_imaginary = size;
                }
            }
        }
        let (eigenvalues, _vectors) = hermitian_eigen(&re, &im, &x, shells, kept);
        values[q][..kept].copy_from_slice(&eigenvalues[..kept]);
    }
    Ok(bands)
}

/// **The `k = 0` periodic Fock matrix for one density, and the energy that goes with it.**
///
/// The third engine on [`crate::rhf::fock`]: a crystal differs from a molecule in where its integrals come from, not in
/// what is done with them, so `H + J − ½K` and `½ tr[D(H + F)]` are the same two loops as the molecular solve's and
/// what is new here is the lattice sums and the `G = 0` bookkeeping.
///
/// The two-electron tensor is the Bloch reciprocal sum — both pairs lattice-summed, `G ≠ 0` — so it carries no
/// `G = 0` piece at all, and the remaining `G = 0` terms are added where they belong, each to the object it is a
/// function of: the attraction's `+κ Z S_μν` to the matrix elements of `one` (density-independent, so the attraction
/// stays a function of the density and not of the cell), the lattice's `−κZ²/2` to `nuclear`, and the exchange's —
/// which is not a divergence to be cancelled but a finite-size correction to be prescribed — as the probe-charge
/// Madelung term `M·SDS` in the matrix, [`madelung_const`]. [`PeriodicFock::charge_term`] reports their sum:
/// `κ Z N_e − κZ²/2 − M tr[(DS)²]/4`.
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
    /// What the `G = 0` terms add up to, in hartree: `κ Z N_e − κZ²/2 − M tr[(DS)²]/4` with `κ = π/(Ωα²)` — the
    /// attraction's term in `one`, the lattice's background in `nuclear`, and the exchange's Madelung term in the
    /// matrix. Derived, and the last is the price of one `k` point.
    pub charge_term: f64,
    /// `molecular + nuclear`, the Hartree–Fock energy of the cell per cell, in hartree.
    pub total: f64,
    /// `N_e = Σ_μν D_μν S_μν` over the home cell: the electrons the density actually holds.
    pub electrons: f64,
}

/// **Assemble the `k = 0` Fock matrix of a cell from its density.** See [`PeriodicFock`] for what the pieces are and
/// `tests/periodic_fock_tests.rs` for what holds them together.
///
/// The density is not required to be idempotent, symmetric, or to hold a whole number of electrons: an SCF iterate is
/// none of those in its first step, and the charge-term test there needs a density that is deliberately off. Whatever
/// it is, `electrons` reports what it holds and `charge_term` reports what that implies.
///
/// # Errors
///
/// [`EwaldError::Empty`] for no shells or no sites, [`EwaldError::Basis`] above [`MAX_FUNCTIONS`] shells, and
/// [`EwaldError::Split`] or [`EwaldError::NoImages`] for a split that is not a split.
/// The density-independent half of the `k = 0` assembly: the one-electron matrix, the home-cell
/// overlap, the lattice ERI tensor and the nuclear energy of a cell — everything [`periodic_fock`]
/// builds except the contraction against a density. The tensor does not know the density, so an SCF
/// loop that rebuilds it every iteration pays the lattice sums `N` times for one answer; building it
/// once and contracting per iteration is the same arithmetic, bit for bit, at `1/N` of the integral
/// work. [`periodic_fock`] is `build` + `fock`, unchanged in value.
#[allow(clippy::needless_range_loop)] // density and shell indices, four of them in the integral block
/// Quartets whose Schwarz bound falls under this (hartree) are taken as zero in the tensor build.
const SCHWARZ_TOLERANCE: f64 = 1e-12;

struct LatticeAssembly {
    one: Matrix,
    overlap: Matrix,
    charge: f64,
    nuclear: f64,
    kappa: f64,
    madelung: f64,
    eri: alloc::boxed::Box<crate::rhf::Eri>,
}

/// A fractional coordinate wrapped into `[0, 1)` by whole cells. The only wrappings ever asked for here are of
/// coordinates already within a cell of the interval, so subtraction — not a floor — is the whole algorithm.
fn wrap_unit(x: f64) -> f64 {
    let mut wrapped = x;
    while wrapped >= 1.0 {
        wrapped -= 1.0;
    }
    while wrapped < 0.0 {
        wrapped += 1.0;
    }
    wrapped
}

/// The nearest integer to `x`, for `x` already known to sit within rounding of one — the lattice-vector
/// components the orbit search records. Half-step truncation, since no floor is at hand in the kernel.
fn nearest_int(x: f64) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        -((-x + 0.5) as i32)
    }
}

/// Whether two shells are translates of one another: the same primitives — powers exactly, exponents,
/// coefficients and centres relative to the shell centre to the rounding a translation can cost.
fn same_shell(a: &Function, b: &Function, lattice: &Lattice) -> bool {
    if a.count() != b.count() {
        return false;
    }
    let centre_a = a.centre();
    let centre_b = b.centre();
    for k in 0..a.count() {
        let (pa, pb) = (a.primitive(k), b.primitive(k));
        if pa.i != pb.i || pa.j != pb.j || pa.k != pb.k {
            return false;
        }
        if fabs(pa.alpha - pb.alpha) > 1e-11 * fmax(1.0, fabs(pa.alpha)) {
            return false;
        }
        if fabs(a.coefficient(k) - b.coefficient(k)) > 1e-11 * fmax(1.0, fabs(a.coefficient(k))) {
            return false;
        }
        for axis in 0..3 {
            let rel_a = pa.centre[axis] - centre_a[axis];
            let rel_b = pb.centre[axis] - centre_b[axis];
            if fabs(rel_a - rel_b) > 1e-11 * fmax(1.0, lattice.longest_row()) {
                return false;
            }
        }
    }
    true
}

/// Whether two fractional positions are the same place in the cell, to the rounding of a centre divided by the
/// side and shifted by whole cells.
fn same_place(x: [f64; 3], y: [f64; 3]) -> bool {
    (0..3).all(|axis| {
        let gap = wrap_unit(x[axis] - y[axis]);
        gap <= 1e-13 || gap >= 1.0 - 1e-13
    })
}

/// The site a shell sits on, if it sits on one: its centre, in cell fractions, against every site's.
fn shell_site(shell: &Function, sites: &[Site], lattice: &Lattice) -> Option<usize> {
    let centre = shell.centre();
    let at = lattice.to_fractional(centre).map(wrap_unit);
    sites.iter().position(|site| same_place(site.at, at))
}

/// **`translations[from][to][f]` — the shell `f` lands on when the whole cell is shifted by
/// `pos(site to) − pos(site from)`, with the lattice vector that re-homes it, or `None` where no shell of the
/// same kind sits at the shifted centre.**
///
/// A lattice integral is invariant under translating all four of its shells by any one shift: translate the
/// whole sum back and it is term for term the integral as posed. It is likewise invariant under translating
/// one *pair* by a lattice vector (the image sum reindexes, the reciprocal phases turn by whole turns) —
/// but not under translating one shell of a pair alone, whose reciprocal shape carries the shift as a phase
/// that need not turn by whole turns. So a shifted quartet is the same integral exactly when the two shells
/// of each pair were re-homed by the *same* lattice vector, and that equality is what [`LatticeAssembly::build`]
/// checks before it copies a representative: `translations` records each shell's own vector, the caller
/// compares within pairs, and a mismatch declines the orbit exactly as a missing translate does. Where no
/// shift carries a quartet onto basis shells pair-wise — a molecule in a box, two unlike atoms — every
/// candidate is declined and the quartet is computed directly. The reduction declines; it never approximates.
///
/// The search is `sites² × shells` centre matches, which a pathological posing (sites in the thousands over a
/// small basis) would make the build's dominant cost for no benefit — past a work bound the map is all `None`
/// and every quartet is computed as posed.
#[allow(clippy::type_complexity)] // the table is sites-by-sites-by-shells of cells; an alias would only rename it
fn translations(
    basis: &[Function],
    sites: &[Site],
    lattice: &Lattice,
) -> Vec<Vec<Vec<Option<(usize, [i32; 3])>>>> {
    const WORK_BOUND: usize = 4_000_000;
    let home: Vec<Option<usize>> = basis
        .iter()
        .map(|s| shell_site(s, sites, lattice))
        .collect();
    let mut map = alloc::vec![
        alloc::vec![alloc::vec![None; basis.len()]; sites.len()];
        sites.len()
    ];
    if sites.is_empty() || sites.len() * sites.len() * basis.len() > WORK_BOUND {
        return map;
    }
    for from in 0..sites.len() {
        for to in 0..sites.len() {
            let shift = [
                sites[to].at[0] - sites[from].at[0],
                sites[to].at[1] - sites[from].at[1],
                sites[to].at[2] - sites[from].at[2],
            ];
            for (f, shell) in basis.iter().enumerate() {
                let centre = shell.centre();
                let frac = lattice.to_fractional(centre).map(wrap_unit);
                let target = [
                    wrap_unit(frac[0] + shift[0]),
                    wrap_unit(frac[1] + shift[1]),
                    wrap_unit(frac[2] + shift[2]),
                ];
                let Some(s) = sites.iter().position(|site| same_place(site.at, target)) else {
                    continue;
                };
                for (g, candidate) in basis.iter().enumerate() {
                    if home[g] == Some(s) && same_shell(shell, candidate, lattice) {
                        let gc = candidate.centre();
                        let gcf = lattice.to_fractional(gc).map(wrap_unit);
                        let cell = [0usize, 1, 2]
                            .map(|axis| nearest_int(gcf[axis] - frac[axis] - shift[axis]));
                        map[from][to][f] = Some((g, cell));
                        break;
                    }
                }
            }
        }
    }
    map
}

impl LatticeAssembly {
    fn build(
        basis: &[Function],
        sites: &[Site],
        lattice: &Lattice,
        split: Split,
    ) -> Result<Self, EwaldError> {
        Self::validate(basis, sites, lattice, split)?;
        let (one, overlap, charge) = home_one_electron(basis, sites, lattice, split);
        Self::build_with_parts(basis, sites, lattice, split, one, overlap, charge)
    }

    /// The refusals both assembly doors share, checked before any integral is evaluated — and, on the
    /// [`Self::build`] path, before `home_one_electron` runs, exactly as the single body once did.
    fn validate(
        basis: &[Function],
        sites: &[Site],
        lattice: &Lattice,
        split: Split,
    ) -> Result<(), EwaldError> {
        let shells = basis.len();
        if shells == 0 || sites.is_empty() {
            return Err(EwaldError::Empty);
        }
        if shells > MAX_FUNCTIONS {
            return Err(EwaldError::Basis { shells });
        }
        if !lattice.is_valid() {
            return Err(EwaldError::Lattice {
                determinant: lattice.volume,
            });
        }
        if !(split.alpha.is_finite() && split.alpha > 0.0) {
            return Err(EwaldError::Split { alpha: split.alpha });
        }
        if split.images < 1 || split.harmonics < 1 {
            return Err(EwaldError::NoImages);
        }
        if split.order < 1 || split.order > MAX_QUADRATURE {
            return Err(EwaldError::Order { order: split.order });
        }
        Ok(())
    }

    /// [`Self::build`] from one-electron pieces the caller already holds — the mesh loop, which pays
    /// for `home_one_electron` once for its own `one`/`overlap`/`charge` and would otherwise pay a
    /// second time for the `Γ` assembly [`gamma_assembly_for_parts`] builds from the same pieces.
    /// Validation runs here too, so both doors refuse identically.
    fn build_with_parts(
        basis: &[Function],
        sites: &[Site],
        lattice: &Lattice,
        split: Split,
        one: Matrix,
        overlap: Matrix,
        charge: f64,
    ) -> Result<Self, EwaldError> {
        Self::validate(basis, sites, lattice, split)?;
        let shells = basis.len();

        // The pair-indexed block the molecular assembly reads, filled from the lattice ERIs whole — their `G = 0` terms
        // included, since a periodic integral is a well-defined object on its own: half the storage, and the pair
        // symmetries a property of the index rather than eight assignments that have to agree.
        //
        // Schwarz screening: `|(μν|λσ)| ≤ √[(μν|μν)(λσ|λσ)]` for the lattice sums (the Ewald kernel is positive on the
        // lattice, as the Coulomb kernel is in a molecule), so a quartet whose bound sits under
        // [`SCHWARZ_TOLERANCE`] is zero to that tolerance and never evaluated. In a large cell most pairs are distant
        // and the saving is orders of magnitude; in the toy cells the bounds are O(1) and nothing is skipped — the
        // pinned tests there exercise the unscreened arithmetic exactly as before. The diagonal blocks the bound
        // needs are `shells(shells+1)/2` lattice ERIs, negligible against the quartets they triage.
        // `pair_index` addresses the full `MAX_FUNCTIONS` pair space, so the scratch is sized to that, not to
        // `shells`: the unused tail costs nothing and the indexing needs no translation.
        //
        // Translational orbits: translating all four shells of a quartet by one shift leaves its lattice
        // integral unchanged, so quartets fall into orbits under the shifts `translations` verifies — every
        // shift carrying the first shell's site onto another site — and one representative is evaluated for the
        // whole orbit. In a one-site cell the orbits are singletons and nothing changes; in diamond's
        // conventional cell the four fcc translations (and, for quartets on one sublattice, the shift to the
        // other) collapse the build several-fold, from hours to a gate that finishes. Where no shift carries a
        // quartet onto basis shells the lookup is `None` and it is computed as posed: the reduction declines,
        // it never approximates. A `computed` mask over the pair space is what remembers which representatives
        // have been evaluated — screening alone cannot say so, since a screened zero and a computed zero are
        // both `0.0` in the tensor.
        let orbit = translations(basis, sites, lattice);
        let home: Vec<Option<usize>> = basis
            .iter()
            .map(|s| shell_site(s, sites, lattice))
            .collect();
        // A pair under the earliest shift carrying both its shells onto basis shells *by the same lattice
        // vector* — the condition `translations`' note lays out: `(pair index, μ', ν')`.
        let canonical_pair = |mu: usize, nu: usize| -> Option<(usize, usize, usize)> {
            let a = home[mu]?;
            (0..sites.len()).find_map(|to| {
                let (x, lx) = orbit[a][to][mu]?;
                let (y, ly) = orbit[a][to][nu]?;
                if lx != ly {
                    return None;
                }
                Some((pair_index(x, y), x, y))
            })
        };
        let pairs = MAX_FUNCTIONS * (MAX_FUNCTIONS + 1) / 2;
        // The Bloch-Fourier pair transforms the tensor is built from: for every pair, the lattice sum
        // `M̄_μν(G) = Σ_T ⟨μ|e^{−iG·r}|ν_T⟩` over one reciprocal half-grid — the other half is its conjugate and
        // contributes the same real part again. The tensor entry is `(8π/Ω) Σ_{G>0} Re[M̄_μν(G) conj(M̄_λσ(G))]/G²`:
        // the `G ≠ 0` reciprocal sum with both pairs lattice-summed, which is the Bloch form of the integral the
        // home-pair Ewald sum [`lattice_eri`] approximates by summing only the second pair's images. The `G = 0`
        // exchange this sum omits is restored in [`LatticeAssembly::fock`] as the probe-charge Madelung term.
        // Image terms whose pair envelope has decayed under `1e-13` contribute nothing at any `G` and are skipped
        // before the shape algebra runs.
        //
        // The grid is laid out in Chebyshev shells (`(2πs/side)² ≤ G²` on shell `s`), and a pair density's
        // transform carries `exp(−G²/(4γ))`: past `G² = 70γ` the transform is down by `e^{−17.5}`. The factor
        // is seventy and not thirty because the tail an ERI feels is the *product* transform's, and against a
        // tight partner — whose transform is still ~1 where this one has died — the product is down by only
        // the dying factor once, leaving an `erfc(√70/2)·√γ` tail of ~1e-3 at thirty (`√γ`-scaled, measured
        // on Au+H at the tightest `s` diagonal) against ~1e-10 here. So the fill stops at a pair's own shell
        // and the tensor sum stops at the smaller of its two pairs' — at any split harmonics. The grid itself extends
        // to `max(split.harmonics, √(70γ_max)·side/2π)`: the Bloch sum has no `α` damping to converge at a
        // handful of harmonics the way the Ewald sums do, and a grid truncated under a pair's own reach is
        // not a cheap split but a wrong tensor. Storage is ragged — one transform row per pair, cut at its
        // own shell — so a stiff core pair's long row does not rent the whole grid for every pair.
        let volume = lattice.volume;
        let pair_slots = shells * (shells + 1) / 2;
        let mut pair_gamma_max = alloc::vec![0.0f64; pair_slots];
        let mut gamma_global = 0.0f64;
        for mu in 0..shells {
            for nu in 0..=mu {
                let slot = mu * (mu + 1) / 2 + nu;
                for ca in 0..basis[mu].count() {
                    for cb in 0..basis[nu].count() {
                        let gamma = basis[mu].primitive(ca).alpha + basis[nu].primitive(cb).alpha;
                        if gamma > pair_gamma_max[slot] {
                            pair_gamma_max[slot] = gamma;
                        }
                        if gamma > gamma_global {
                            gamma_global = gamma;
                        }
                    }
                }
            }
        }
        let spacing = lattice.reciprocal_spacing();
        let shell_of = |g2cut: f64, harm: i32| -> i32 {
            let mut slim = harm;
            while slim > 0 {
                let gs = spacing * slim as f64;
                if gs * gs <= g2cut {
                    break;
                }
                slim -= 1;
            }
            slim
        };
        let harm_float = sqrt(70.0 * gamma_global) / spacing;
        let harm_needed = harm_float as i32
            + if harm_float > harm_float as i32 as f64 {
                1
            } else {
                0
            };
        let harm = if split.harmonics > harm_needed {
            split.harmonics
        } else {
            harm_needed
        };
        let mut gvec: Vec<[f64; 3]> = Vec::new();
        let mut g2s: Vec<f64> = Vec::new();
        let mut shell_bounds: Vec<usize> = Vec::new();
        // Shell `s` is the cube surface `max|n| = s`, enumerated by its faces — `O(s²)` per shell, where
        // scanning the filled cube for its surface would be `O(s³)` and the whole grid `O(harm⁴)`.
        for sh in 0..=harm {
            shell_bounds.push(gvec.len());
            let push = |mx: i32, my: i32, mz: i32, gvec: &mut Vec<[f64; 3]>, g2s: &mut Vec<f64>| {
                let half = mx > 0 || (mx == 0 && my > 0) || (mx == 0 && my == 0 && mz > 0);
                if !half {
                    return;
                }
                let g = lattice.recip_vector([mx, my, mz]);
                gvec.push(g);
                g2s.push(g[0] * g[0] + g[1] * g[1] + g[2] * g[2]);
            };
            for mx in -sh..=sh {
                for my in -sh..=sh {
                    push(mx, my, -sh, &mut gvec, &mut g2s);
                    if sh > 0 {
                        push(mx, my, sh, &mut gvec, &mut g2s);
                    }
                }
            }
            for my in -sh..=sh {
                for mz in -(sh - 1)..=(sh - 1) {
                    push(-sh, my, mz, &mut gvec, &mut g2s);
                    if sh > 0 {
                        push(sh, my, mz, &mut gvec, &mut g2s);
                    }
                }
            }
            // The y faces, their edges riding with the z and x faces above.
            if sh > 0 {
                for mz in -(sh - 1)..=(sh - 1) {
                    for mx in -(sh - 1)..=(sh - 1) {
                        push(mx, -sh, mz, &mut gvec, &mut g2s);
                        push(mx, sh, mz, &mut gvec, &mut g2s);
                    }
                }
            }
        }
        shell_bounds.push(gvec.len());
        let mut pair_limit = alloc::vec![0usize; pair_slots];
        let mut pair_offset = alloc::vec![0usize; pair_slots + 1];
        for slot in 0..pair_slots {
            let slim = shell_of(70.0 * pair_gamma_max[slot], harm);
            pair_limit[slot] = shell_bounds[(slim + 1) as usize];
            pair_offset[slot + 1] = pair_offset[slot] + pair_limit[slot];
        }
        let shortest = shortest_vector(lattice);
        let mut mbar = alloc::vec![0.0; pair_offset[pair_slots] * 2];
        for mu in 0..shells {
            for nu in 0..=mu {
                let slot = mu * (mu + 1) / 2 + nu;
                let base = pair_offset[slot];
                for ca in 0..basis[mu].count() {
                    for cb in 0..basis[nu].count() {
                        let weight = basis[mu].coefficient(ca) * basis[nu].coefficient(cb);
                        if weight == 0.0 {
                            continue;
                        }
                        let first = basis[mu].primitive(ca);
                        let gamma = first.alpha + basis[nu].primitive(cb).alpha;
                        let g2cut = 70.0 * gamma;
                        let glimit = shell_bounds[(shell_of(g2cut, harm) + 1) as usize];
                        // The translate box is per-pair ([`image_radius`]): a diffuse pair's Bloch sum
                        // reaches shells past the caller's floor, and the envelope skip below then costs
                        // only the shifts that survive it.
                        let reduced = first.alpha * basis[nu].primitive(cb).alpha / gamma;
                        let pair_radius = image_radius(reduced, shortest, split.images);
                        for nx in -pair_radius..=pair_radius {
                            for ny in -pair_radius..=pair_radius {
                                for nz in -pair_radius..=pair_radius {
                                    let second =
                                        translated(basis[nu].primitive(cb), [nx, ny, nz], lattice);
                                    let (centre, _gamma, envelope) = pair_density(first, &second);
                                    if envelope * fabs(weight) < 1e-13 {
                                        continue;
                                    }
                                    for gi in 0..glimit {
                                        if g2s[gi] > g2cut {
                                            continue;
                                        }
                                        let (re, im) = pair_fourier_shape(
                                            first, &second, centre, gamma, envelope, gvec[gi],
                                        );
                                        mbar[(base + gi) * 2] += weight * re;
                                        mbar[(base + gi) * 2 + 1] += weight * im;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let bloch_eri = |mu: usize, nu: usize, lam: usize, sig: usize| -> f64 {
            let (a1, b1) = if mu >= nu { (mu, nu) } else { (nu, mu) };
            let (a2, b2) = if lam >= sig { (lam, sig) } else { (sig, lam) };
            let p1 = a1 * (a1 + 1) / 2 + b1;
            let p2 = a2 * (a2 + 1) / 2 + b2;
            let glimit = if pair_limit[p1] < pair_limit[p2] {
                pair_limit[p1]
            } else {
                pair_limit[p2]
            };
            let (o1, o2) = (pair_offset[p1], pair_offset[p2]);
            let mut acc = 0.0;
            for gi in 0..glimit {
                let a = (mbar[(o1 + gi) * 2], mbar[(o1 + gi) * 2 + 1]);
                let b = (mbar[(o2 + gi) * 2], mbar[(o2 + gi) * 2 + 1]);
                acc += (a.0 * b.0 + a.1 * b.1) / g2s[gi];
            }
            8.0 * PI / volume * acc
        };
        let mut diagonal = alloc::vec![0.0; pairs];
        let mut diagonal_done = alloc::vec![false; pairs];
        for mu in 0..shells {
            for nu in 0..=mu {
                let p = pair_index(mu, nu);
                let (pc, cmu, cnu) = canonical_pair(mu, nu).unwrap_or((p, mu, nu));
                if !diagonal_done[pc] {
                    diagonal[pc] = fmax(0.0, bloch_eri(cmu, cnu, cmu, cnu));
                    diagonal_done[pc] = true;
                }
                diagonal[p] = diagonal[pc];
            }
        }
        let mut eri: alloc::boxed::Box<crate::rhf::Eri> = crate::rhf::zeroed_box();
        let mut computed = alloc::vec![false; pairs * pairs];
        #[allow(clippy::needless_range_loop)]
        // mu indexes the basis, its sites and the pair space at once
        for mu in 0..shells {
            for nu in 0..=mu {
                let p = pair_index(mu, nu);
                for lambda in 0..shells {
                    for sigma in 0..=lambda {
                        let q = pair_index(lambda, sigma);
                        // The orbit representative (pair-ordered, so the mask key is one key per orbit), or the
                        // quartet as posed where no verified shift carries it.
                        let representative = home[mu].and_then(|a| {
                            (0..sites.len()).find_map(|to| {
                                let (x, lx) = orbit[a][to][mu]?;
                                let (y, ly) = orbit[a][to][nu]?;
                                let (u, lu) = orbit[a][to][lambda]?;
                                let (v, lv) = orbit[a][to][sigma]?;
                                if lx != ly || lu != lv {
                                    return None;
                                }
                                let (p1, q1) = (pair_index(x, y), pair_index(u, v));
                                Some(if p1 >= q1 {
                                    (p1, q1, x, y, u, v)
                                } else {
                                    (q1, p1, u, v, x, y)
                                })
                            })
                        });
                        let (cp, cq, cmu, cnu, clam, csig) =
                            representative.unwrap_or((p, q, mu, nu, lambda, sigma));
                        if computed[cp * pairs + cq] {
                            let value = eri[cp][cq];
                            eri[p][q] = value;
                            eri[q][p] = value;
                            computed[p * pairs + q] = true;
                            continue;
                        }
                        if sqrt(diagonal[cp] * diagonal[cq]) < SCHWARZ_TOLERANCE {
                            computed[cp * pairs + cq] = true;
                            computed[cq * pairs + cp] = true;
                            computed[p * pairs + q] = true;
                            continue;
                        }
                        let value = bloch_eri(cmu, cnu, clam, csig);
                        eri[cp][cq] = value;
                        eri[cq][cp] = value;
                        computed[cp * pairs + cq] = true;
                        computed[cq * pairs + cp] = true;
                        eri[p][q] = value;
                        eri[q][p] = value;
                        computed[p * pairs + q] = true;
                    }
                }
            }
        }

        let kappa = PI / (volume * split.alpha * split.alpha);
        let nuclear = nuclear_piece(sites, lattice, split) - 0.5 * kappa * charge * charge;
        Ok(Self {
            one,
            overlap,
            charge,
            nuclear,
            kappa,
            madelung: madelung_const(lattice, split),
            eri,
        })
    }

    /// Contract the cached integrals against `density`: [`periodic_fock`]'s density-dependent half.
    #[allow(clippy::needless_range_loop)] // density and shell indices, four of them in the integral block
    fn fock(&self, density: &Matrix, shells: usize) -> PeriodicFock {
        let mut electrons = 0.0;
        for i in 0..shells {
            for j in 0..shells {
                electrons += density[i][j] * self.overlap[i][j];
            }
        }
        // The attraction's `G = 0` term is in `one` already -- `+κ Z S_μν`, from [`home_one_electron`] -- because it is
        // proportional to the home-cell overlap and therefore density-independent: it enters the matrix element by
        // element, and the attraction stays a function of the density rather than of the cell.
        let mut matrix = fock(&self.eri, &self.one, density, shells);
        // The exchange's `G = 0` term, which the Bloch reciprocal sum omits outright: the probe-charge Madelung
        // constant times `S D S`, halved with the rest of the exchange. No one-electron term telescopes with it —
        // it is the finite-size price of one `k` point, and the reason the tensor below stays `G ≠ 0` pure.
        for i in 0..shells {
            for j in 0..shells {
                let mut sps = 0.0;
                for k in 0..shells {
                    for l in 0..shells {
                        sps += self.overlap[i][k] * density[k][l] * self.overlap[l][j];
                    }
                }
                matrix[i][j] -= 0.5 * self.madelung * sps;
            }
        }
        let molecular = total(&self.one, &matrix, density, shells);

        // `tr[(DS)²]`, what the exchange's Madelung term comes to after the trace. A converged closed-shell density
        // has `(DS)² = 2DS`, so this is `2N_e` there; a density in flight has whatever it has.
        let mut product: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..shells {
            for j in 0..shells {
                for k in 0..shells {
                    product[i][j] += density[i][k] * self.overlap[k][j];
                }
            }
        }
        let mut idempotent = 0.0;
        for i in 0..shells {
            for j in 0..shells {
                idempotent += product[i][j] * product[j][i];
            }
        }
        let charge_term = self.kappa * self.charge * electrons
            - 0.5 * self.kappa * self.charge * self.charge
            - 0.25 * self.madelung * idempotent;

        PeriodicFock {
            one: self.one,
            matrix,
            molecular,
            nuclear: self.nuclear,
            overlap: self.overlap,
            charge_term,
            total: molecular + self.nuclear,
            electrons,
        }
    }
}

#[allow(clippy::needless_range_loop)] // density and shell indices, four of them in the integral block
pub fn periodic_fock(
    basis: &[Function],
    density: &Matrix,
    sites: &[Site],
    lattice: &Lattice,
    split: Split,
) -> Result<PeriodicFock, EwaldError> {
    let assembly = LatticeAssembly::build(basis, sites, lattice, split)?;
    Ok(assembly.fock(density, basis.len()))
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
    /// What the `G = 0` terms come to at this density, in hartree: the `k = 0` price, reported and never folded
    /// into [`PeriodicScf::energy`].
    pub charge_term: f64,
    /// Orbital energies, ascending. `k = 0` only, so these are the band edges of one point and not a band structure.
    /// When canonical orthogonalisation dropped near-null overlap directions, only the kept subspace has
    /// eigenvalues; the entries past it are zero, like the matching columns of `vectors`.
    pub eigenvalues: [f64; MAX_FUNCTIONS],
    /// The orbitals themselves, as the columns of the generalised eigenproblem: `S`-orthonormal, so
    /// `c_μi S_μν c_νj = δ_ij`. A rotation between two of them is the density direction the energy is stationary
    /// along, which is Brillouin's theorem and the only direction it is stationary along. Columns past the kept
    /// subspace (see `eigenvalues`) are zero.
    pub vectors: Matrix,
    /// Occupied orbitals, `N_e/2`.
    pub occupied: usize,
    /// `N_e = tr[D S]` measured from the converged density.
    pub electrons: f64,
    /// Iterations actually used.
    pub iterations: u32,
    /// `max |D S D − 2D|`: zero for a closed-shell density.
    pub idempotency: f64,
    /// `max |F D S − S D F|`: zero at a stationary point. When canonical orthogonalisation dropped
    /// near-null directions it is the same maximum over the kept subspace instead: the full-space
    /// residual at a subspace solution is the coupling to the dropped directions and does not vanish
    /// there, so the full-space number could never certify the solution the loop actually found.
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
    lattice: &Lattice,
    split: Split,
    electrons: usize,
    iterations: usize,
) -> Result<PeriodicScf, EwaldError> {
    let zero: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    periodic_scf_from(basis, sites, lattice, split, electrons, iterations, &zero)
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
    lattice: &Lattice,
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
    let assembly = LatticeAssembly::build(basis, sites, lattice, split)?;
    let core = assembly.fock(&zero, shells);
    let overlap = core.overlap;
    let n = shells;
    // Canonical, not Cholesky: a truncated Bloch overlap need not be positive definite (see `CANONICAL_TOL`),
    // and the directions it drops are ones no density in this basis could occupy anyway. The loop below runs
    // in the kept subspace; every density, Fock matrix and residual stays a full-basis matrix.
    let (x, kept) = canonical_orthonormaliser(&overlap, n, CANONICAL_TOL);
    if kept < occupied {
        return Err(EwaldError::Occupation { electrons });
    }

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
        let (values, c) = solve_generalised_subspace(&current, &x, n, kept);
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
        // The tensor is built once (`assembly`); an iteration only contracts it.
        fock = assembly.fock(&density, shells);
        let error = residual(&fock.matrix, &density, &overlap, n);
        // Where canonical orthogonalisation dropped directions, DIIS and the convergence certificate work
        // with the projected error: the full-space residual at a subspace solution is the coupling to the
        // dropped directions (see `projected_stationarity`), which no density in the kept subspace can
        // answer, so certifying against it would never fire — the loop would sit on its solution reporting
        // unconverged forever. With nothing dropped both are exactly the quantities the molecular loop uses.
        let deviation = if kept < n {
            projected_stationarity(&error, &x, n, kept)
        } else {
            stationarity(&fock.matrix, &density, &overlap, n)
        };
        let error = if kept < n {
            project_error(&error, &x, n, kept)
        } else {
            error
        };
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
        if change < CONVERGED && deviation < STATIONARY {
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
    // In the kept subspace when directions were dropped, for the reason given in the loop.
    let deviation = if kept < n {
        projected_stationarity(&residual(&fock.matrix, &density, &overlap, n), &x, n, kept)
    } else {
        stationarity(&fock.matrix, &density, &overlap, n)
    };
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

/// A uniform Monkhorst–Pack grid in the reciprocal rows of a [`Lattice`], with lexicographic
/// point order. Odd orders contain Γ, even orders are shifted by half a grid spacing.
#[derive(Clone, Copy, Debug)]
pub struct MonkhorstPack {
    order: usize,
    recip: [[f64; 3]; 3],
    scale: f64,
}

impl MonkhorstPack {
    /// Construct a mesh with 1–4 points along each axis, for a valid lattice.
    pub fn new(order: usize, lattice: &Lattice) -> Option<Self> {
        if (1..=4).contains(&order) && lattice.is_valid() {
            Some(Self {
                order,
                recip: lattice.recip,
                scale: lattice.reciprocal_spacing(),
            })
        } else {
            None
        }
    }

    /// Number of points, before any symmetry reduction.
    pub const fn points(self) -> usize {
        self.order * self.order * self.order
    }

    /// The shortest reciprocal vector's length, which is what a caller outside this module needs in order to describe
    /// a mesh it has rejected. For a cubic cell it is `2π/side`.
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
        let frac = digits.map(|i| (2.0 * i as f64 + 1.0 - n as f64) / (2.0 * n as f64));
        Some((self.combine(frac), 1.0 / self.points() as f64))
    }

    fn combine(self, frac: [f64; 3]) -> [f64; 3] {
        [
            frac[0] * self.recip[0][0] + frac[1] * self.recip[1][0] + frac[2] * self.recip[2][0],
            frac[0] * self.recip[0][1] + frac[1] * self.recip[1][1] + frac[2] * self.recip[2][1],
            frac[0] * self.recip[0][2] + frac[1] * self.recip[1][2] + frac[2] * self.recip[2][2],
        ]
    }

    /// The transfer grid is unshifted even when the underlying MP grid is shifted. By reducing the
    /// integer difference before combining the reciprocal rows, identical grid transfers are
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
        let frac = core::array::from_fn(|axis| {
            let mut d = a[axis] as i32 - b[axis] as i32;
            if 2 * d > n {
                d -= n;
            } else if 2 * d < -n {
                d += n;
            }
            d as f64 / n as f64
        });
        Some(self.combine(frac))
    }
}

/// Home-cell contracted pair-density kernel at one momentum transfer. The orbital images of
/// either pair and two-wavevector momentum conservation are not part of this kernel.
///
/// The quadrature rule is a property of the split, not of the primitive quartet, so this builds it once and
/// hands it down — [`ewald_eri_at`] per primitive quartet would rebuild the identical rule hundreds of times
/// per contracted quartet. The order is refused exactly where the per-primitive call refused it, before any
/// lattice arithmetic, and only when a primitive quartet exists to refuse it for: an empty shell sums to zero,
/// as it always has.
#[allow(clippy::too_many_arguments)] // four contracted functions and the Ewald parameters
pub fn home_cell_pair_kernel(
    a: &Function,
    b: &Function,
    c: &Function,
    d: &Function,
    lattice: &Lattice,
    split: Split,
    transfer: [f64; 3],
) -> Result<BlochEri, EwaldError> {
    if a.count() * b.count() * c.count() * d.count() == 0 {
        return Ok(BlochEri {
            real: (0.0, 0.0),
            reciprocal: (0.0, 0.0),
            background: 0.0,
        });
    }
    if split.order < 1 || split.order > MAX_QUADRATURE {
        return Err(EwaldError::Order { order: split.order });
    }
    let rule = Rule::build(split.order);
    home_cell_pair_kernel_ruled(a, b, c, d, lattice, split, transfer, &rule)
}

/// [`home_cell_pair_kernel`] with its rule already built — see `Rule`. The validations are the ruled
/// primitive call's, kept whole, so a caller through a mesh assembly gets the same refusals the public
/// kernel gives.
#[allow(clippy::too_many_arguments)] // four contracted functions, the Ewald parameters and the rule
fn home_cell_pair_kernel_ruled(
    a: &Function,
    b: &Function,
    c: &Function,
    d: &Function,
    lattice: &Lattice,
    split: Split,
    transfer: [f64; 3],
    rule: &Rule,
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
                    let value = ewald_eri_at_ruled(
                        a.primitive(i),
                        b.primitive(j),
                        c.primitive(k),
                        d.primitive(l),
                        lattice,
                        split,
                        transfer,
                        rule,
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
/// These are caller errors, not cases to report as "nothing to do", so they are refused. The lattice's reciprocal
/// rows are compared against the mesh's with a band rather than an exact equality: `2π/side` computed by the caller
/// and by the mesh agree to the last bit only by luck, and an equality test would refuse a correct caller for a
/// reason that has nothing to do with the cell.
fn mesh_agrees(
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    lattice: &Lattice,
) -> Result<(), EwaldError> {
    let disagrees = !lattice.is_valid()
        || (0..3).any(|i| {
            (0..3).any(|j| fabs(lattice.recip[i][j] - mesh.recip[i][j]) > 1e-12 * mesh.scale)
        });
    if density.len() != mesh.points() || destination >= mesh.points() || disagrees {
        return Err(EwaldError::Mesh {
            points: mesh.points(),
            density: density.len(),
            destination,
            scale: lattice.reciprocal_spacing(),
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
    lattice: &Lattice,
    split: Split,
) -> Result<HomeCellInteraction, EwaldError> {
    let n = basis.len();
    if n == 0 {
        return Err(EwaldError::Empty);
    }
    if n > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells: n });
    }
    mesh_agrees(density, mesh, 0, lattice)?;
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
                        &basis[i], &basis[j], &basis[l], &basis[s], lattice, split, [0.0; 3],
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
    lattice: &Lattice,
    split: Split,
) -> Result<HomeCellInteraction, EwaldError> {
    let n = basis.len();
    if n == 0 {
        return Err(EwaldError::Empty);
    }
    if n > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells: n });
    }
    mesh_agrees(density, mesh, destination, lattice)?;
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
                            &basis[i], &basis[l], &basis[j], &basis[s], lattice, split, transfer,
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
    lattice: &Lattice,
    split: Split,
) -> Result<HomeCellInteraction, EwaldError> {
    let mut whole = home_cell_direct(basis, density, mesh, lattice, split)?;
    let exchange = home_cell_exchange(basis, density, mesh, destination, lattice, split)?;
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
    /// When canonical orthogonalisation dropped near-null directions of the home overlap it is the same
    /// maximum over the kept subspace: the full-space defect at a subspace solution is the coupling to the
    /// dropped directions and does not vanish there, so it could never certify the solution found.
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
    /// weighted one. When canonical orthogonalisation dropped near-null directions of the home overlap it is
    /// the same maximum over the kept subspace (see [`MeshScf::stationarity`]).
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

/// [`share_defect`] over the kept subspace: the largest element of `Xᵀ(FDS − SDF)X` for the first `kept`
/// columns of `X` (`Xᵀ S X = 1` there), in the same component-sum magnitude. At a subspace solution the
/// full-space defect is the coupling to the dropped directions and does not vanish — the mesh analogue of
/// the Γ loop's projected stationarity (see `projected_stationarity` in `rhf`) — while this projection is
/// zero by construction of the per-point solves. The mesh loop and its report certify against this where
/// canonical orthogonalisation dropped directions, and against [`share_defect`] where it did not.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
fn share_defect_projected(
    fock: &HomeCellMatrix,
    density: &HomeCellMatrix,
    overlap: &HomeCellMatrix,
    x: &Matrix,
    shells: usize,
    kept: usize,
) -> f64 {
    let left = complex_multiply(fock, &complex_multiply(density, overlap, shells), shells);
    let right = complex_multiply(overlap, &complex_multiply(density, fock, shells), shells);
    let mut worst = 0.0;
    for i in 0..kept {
        for j in 0..kept {
            let mut re = 0.0;
            let mut im = 0.0;
            for p in 0..shells {
                let mut inner_re = 0.0;
                let mut inner_im = 0.0;
                for q in 0..shells {
                    inner_re += (left[p][q].0 - right[p][q].0) * x[q][j];
                    inner_im += (left[p][q].1 - right[p][q].1) * x[q][j];
                }
                re += x[p][i] * inner_re;
                im += x[p][i] * inner_im;
            }
            let size = fabs(re) + fabs(im);
            if size > worst {
                worst = size;
            }
        }
    }
    worst
}

/// One mesh point's DIIS error matrix: `FDS − SDF` at that point's Fock and density — the matrix
/// [`share_defect`] takes its largest element from, projected by `Xᵀ(·)X` over the kept columns where
/// the canonical subspace dropped directions, exactly as [`share_defect_projected`] projects it. The
/// mesh loop's Pulay extrapolation minimises this error summed over every point at once, so the error
/// it drives down is the one the loop certifies.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions in three matrices at once
fn mesh_point_error(
    fock: &HomeCellMatrix,
    density: &HomeCellMatrix,
    overlap: &HomeCellMatrix,
    x: &Matrix,
    shells: usize,
    kept: usize,
) -> HomeCellMatrix {
    let left = complex_multiply(fock, &complex_multiply(density, overlap, shells), shells);
    let right = complex_multiply(overlap, &complex_multiply(density, fock, shells), shells);
    let mut error: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    if kept < shells {
        for i in 0..kept {
            for j in 0..kept {
                let mut re = 0.0;
                let mut im = 0.0;
                for p in 0..shells {
                    let mut inner_re = 0.0;
                    let mut inner_im = 0.0;
                    for q in 0..shells {
                        inner_re += (left[p][q].0 - right[p][q].0) * x[q][j];
                        inner_im += (left[p][q].1 - right[p][q].1) * x[q][j];
                    }
                    re += x[p][i] * inner_re;
                    im += x[p][i] * inner_im;
                }
                error[i][j] = (re, im);
            }
        }
    } else {
        for i in 0..shells {
            for j in 0..shells {
                error[i][j] = (left[i][j].0 - right[i][j].0, left[i][j].1 - right[i][j].1);
            }
        }
    }
    error
}

/// Pulay's coefficients for the mesh loop: the `c` minimising `|Σ cᵢ Eᵢ|²` subject to `Σ cᵢ = 1`, the
/// inner product summed over every point's error at once, applied to the per-point Fock matrices —
/// [`extrapolate`]'s mesh-shaped sibling (real and single there, complex and one-per-point here), under
/// the same refusals: `None` when the small system is singular or the coefficients' absolute sum says
/// the blend leans on a direction no honest step would take.
#[allow(clippy::needless_range_loop)] // history, point and matrix indices at once
fn extrapolate_mesh(
    focks: &[Vec<HomeCellMatrix>],
    errors: &[Vec<HomeCellMatrix>],
    points: usize,
    shells: usize,
) -> Option<Vec<HomeCellMatrix>> {
    let m = focks.len();
    let mut system = [[0.0f64; DIIS_DEPTH + 1]; DIIS_DEPTH + 1];
    for i in 0..m {
        for j in 0..m {
            let mut acc = 0.0;
            for d in 0..points {
                for p in 0..shells {
                    for q in 0..shells {
                        let a = errors[i][d][p][q];
                        let b = errors[j][d][p][q];
                        acc += a.0 * b.0 + a.1 * b.1;
                    }
                }
            }
            system[i][j] = acc;
        }
        system[i][m] = 1.0;
        system[m][i] = 1.0;
    }
    let mut solution = [0.0f64; DIIS_DEPTH + 1];
    solution[m] = 1.0;
    if !solve_mesh_system(&mut system, &mut solution, m + 1) {
        return None;
    }
    let mut weight = 0.0;
    for value in solution.iter().take(m) {
        weight += fabs(*value);
    }
    if weight > 8.0 {
        return None;
    }
    let mut blended: Vec<HomeCellMatrix> =
        alloc::vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; points];
    for i in 0..m {
        for d in 0..points {
            for p in 0..shells {
                for q in 0..shells {
                    blended[d][p][q].0 += solution[i] * focks[i][d][p][q].0;
                    blended[d][p][q].1 += solution[i] * focks[i][d][p][q].1;
                }
            }
        }
    }
    Some(blended)
}

/// Gaussian elimination with partial pivoting on the `(m+1)×(m+1)` DIIS system: `false` if a pivot
/// vanishes. `solve_small` in `gaussian_rhf` is the same elimination for the real loop; this twin
/// keeps the mesh loop's history shapes local to this file rather than widening that one's.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions, not iterator positions
fn solve_mesh_system(
    system: &mut [[f64; DIIS_DEPTH + 1]; DIIS_DEPTH + 1],
    solution: &mut [f64; DIIS_DEPTH + 1],
    size: usize,
) -> bool {
    for column in 0..size {
        let mut pivot = column;
        for row in column + 1..size {
            if fabs(system[row][column]) > fabs(system[pivot][column]) {
                pivot = row;
            }
        }
        if fabs(system[pivot][column]) < 1e-30 {
            return false;
        }
        if pivot != column {
            system.swap(pivot, column);
            solution.swap(pivot, column);
        }
        for row in column + 1..size {
            let factor = system[row][column] / system[column][column];
            if factor == 0.0 {
                continue;
            }
            for slot in column..size {
                system[row][slot] -= factor * system[column][slot];
            }
            solution[row] -= factor * solution[column];
        }
    }
    for row in (0..size).rev() {
        let mut acc = solution[row];
        for slot in row + 1..size {
            acc -= system[row][slot] * solution[slot];
        }
        solution[row] = acc / system[row][row];
    }
    true
}

/// The Fock matrix at one mesh point, from a density that already carries its mesh weight: `h + J − ½K_d`.
#[allow(clippy::too_many_arguments)] // the cell, the mesh point, and the two halves of the interaction
/// The Bloch assembly, built once when a mesh contains the zone centre and `None` where it does not: the
/// `point_fock` branch above reads it at `Γ` and never rebuilds it.
fn gamma_assembly_for(
    basis: &[Function],
    sites: &[Site],
    mesh: MonkhorstPack,
    lattice: &Lattice,
    split: Split,
) -> Result<Option<LatticeAssembly>, EwaldError> {
    gamma_assembly_for_parts(basis, sites, mesh, lattice, split, None)
}

/// [`gamma_assembly_for`] with the one-electron pieces supplied by a caller that already holds them —
/// the mesh loop, whose `home_one_electron` pieces would otherwise be computed twice over: once for
/// the loop itself and once inside [`LatticeAssembly::build`] here. `None` builds them as before.
fn gamma_assembly_for_parts(
    basis: &[Function],
    sites: &[Site],
    mesh: MonkhorstPack,
    lattice: &Lattice,
    split: Split,
    prepaid: Option<(Matrix, Matrix, f64)>,
) -> Result<Option<LatticeAssembly>, EwaldError> {
    for d in 0..mesh.points() {
        if let Some((wavevector, _)) = mesh.point(d) {
            if wavevector == [0.0; 3] {
                let assembly = match prepaid {
                    Some((one, overlap, charge)) => LatticeAssembly::build_with_parts(
                        basis, sites, lattice, split, one, overlap, charge,
                    ),
                    None => LatticeAssembly::build(basis, sites, lattice, split),
                };
                return assembly.map(Some);
            }
        }
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
// the nine are the mesh point, the cell and the assembly; a parameter object would hide which is which
#[allow(clippy::needless_range_loop)] // i and j index the share and the point density at once
fn point_fock(
    basis: &[Function],
    density: &[HomeCellMatrix],
    mesh: MonkhorstPack,
    destination: usize,
    lattice: &Lattice,
    one: &Matrix,
    prepared: &PreparedPairs,
    direct: &HomeCellMatrix,
    gamma_assembly: Option<&LatticeAssembly>,
) -> Result<HomeCellMatrix, EwaldError> {
    let shells = basis.len();
    // At the zone centre the assembly's matrix *is* the point's Fock matrix — Bloch tensor, Madelung exchange
    // and all — where the off-Γ path below is the home-pair model factorised, with its own
    // `G = 0` bookkeeping. The mesh
    // density at a point carries its weight, so the assembly contracts the unweighted share, and the exchange
    // it builds is the zone-centre one: a mesh containing `Γ` says so at `Γ`, through the assembly, exactly as
    // [`bands_at_points`] does. The imaginary part at `Γ` is identically zero in both models.
    if let Some(assembly) = gamma_assembly {
        if let Some((wavevector, weight)) = mesh.point(destination) {
            if wavevector == [0.0; 3] && weight > 0.0 {
                let mut share: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
                for i in 0..shells {
                    for j in 0..shells {
                        share[i][j] = density[destination][i][j].0 / weight;
                    }
                }
                let assembled = assembly.fock(&share, shells).matrix;
                let mut fock: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
                for i in 0..shells {
                    for j in 0..shells {
                        fock[i][j] = (assembled[i][j], 0.0);
                    }
                }
                return Ok(fock);
            }
        }
    }
    // Off Γ: `h + J − ½ Σ_q K(k_d − k_q)`, with `J` the summed-density direct contracted once per
    // pass ([`summed_direct`], handed in) and each exchange the Poisson sum at its transfer.
    // Sources group by folded transfer ([`fold_transfer`]) so each distinct grid sweeps once per
    // group, transforms shared; an exactly-zero source density contributes nothing and is skipped
    // whole, as the kernel walk skipped it entry by entry.
    let mut fock: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..shells {
        for j in 0..shells {
            fock[i][j] = (one[i][j] + direct[i][j].0, direct[i][j].1);
        }
    }
    let mut groups: Vec<TransferGroup> = Vec::new();
    for source in 0..mesh.points() {
        if density_is_zero(&density[source], shells) {
            continue;
        }
        let transfer = mesh.transfer(destination, source).ok_or(EwaldError::Mesh {
            points: mesh.points(),
            density: density.len(),
            destination,
            scale: mesh.scale,
        })?;
        let (key, folded) = fold_transfer(lattice, transfer);
        match groups.iter_mut().find(|group| group.0 == key) {
            Some(group) => group.2.push(source),
            None => {
                groups.push((key, folded, vec![source]));
            }
        }
    }
    for (_, folded, sources) in &groups {
        let mut members: Vec<&HomeCellMatrix> = Vec::new();
        for &source in sources {
            members.push(&density[source]);
        }
        let exchange =
            poisson_exchange_complex_grouped(prepared, lattice, shells, &members, *folded);
        for i in 0..shells {
            for j in 0..shells {
                fock[i][j].0 -= 0.5 * exchange[i][j].0;
                fock[i][j].1 -= 0.5 * exchange[i][j].1;
            }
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
/// disagrees with the mesh's scale), [`EwaldError::Split`], [`EwaldError::NoImages`], [`EwaldError::Order`]
/// and [`EwaldError::Primitive`].
pub fn mesh_report(
    basis: &[Function],
    density: &[HomeCellMatrix],
    sites: &[Site],
    mesh: MonkhorstPack,
    lattice: &Lattice,
    split: Split,
) -> Result<MeshReport, EwaldError> {
    let shells = basis.len();
    if shells == 0 || sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    if shells > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells });
    }
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    if !(split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split { alpha: split.alpha });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    mesh_agrees(density, mesh, 0, lattice)?;

    let (one, home_overlap, charge) = home_one_electron(basis, sites, lattice, split);
    let volume = lattice.volume;
    let kappa = PI / (volume * split.alpha * split.alpha);
    let nuclear = nuclear_piece(sites, lattice, split) - 0.5 * kappa * charge * charge;
    let overlap = real_to_complex(&home_overlap, shells);
    let (x, kept) = canonical_orthonormaliser(&home_overlap, shells, MESH_CANONICAL_TOL);
    // The order and representability are refused here, where the kernel refused them per quartet:
    // the Poisson sums consult neither, but a split refused on the way in stays refused.
    if split.order < 1 || split.order > MAX_QUADRATURE {
        return Err(EwaldError::Order { order: split.order });
    }
    let prepared = prepare_pairs(basis)?;
    let direct = summed_direct(&prepared, lattice, density, shells);
    let gamma_assembly = gamma_assembly_for(basis, sites, mesh, lattice, split)?;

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
        let fock = point_fock(
            basis,
            density,
            mesh,
            d,
            lattice,
            &one,
            &prepared,
            &direct,
            gamma_assembly.as_ref(),
        )?;
        // `h + F`, which is what `½ tr[D(h + F)]` needs: `F` already carries `h` once.
        let mut half = fock;
        for i in 0..shells {
            for j in 0..shells {
                half[i][j].0 += one[i][j];
            }
        }
        energy += 0.5 * trace_product(&half, &density[d], shells);
        electrons += trace_product(&overlap, &density[d], shells);
        let local = if kept < shells {
            share_defect_projected(&fock, &density[d], &overlap, &x, shells, kept) / weight
        } else {
            share_defect(&fock, &density[d], &overlap, shells) / weight
        };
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

/// **The self-consistent mesh solve: B3.24.**
///
/// The pass is the whole loop, and it is one sentence long: `J` does not know the destination, so it is built once;
/// the exchange carries the transfer, so it is built per point; `F_d = h + J − ½K_d` is diagonalised in the kept
/// subspace by [`hermitian_eigen`]; the lowest `N_e/2` levels are occupied **at every point**; the
/// resulting weighted densities
/// are damped and the mix goes back into `density`.
///
/// `density` is the caller's: it enters as the guess and leaves as the converged one, one matrix per mesh point with
/// the mesh weight and the closed-shell factor of two already in it — the convention [`home_cell_direct`] documents,
/// so `Σ_d tr[P_d S]` is the electron count and no weight appears twice.
///
/// Two ceilings are structural rather than conventional, and both are stated as refusals or as fields:
///
/// - **One occupation for the whole mesh.** Every point fills the same number of levels, so no band can be partly
///   filled and this cell cannot be a metal. A metal needs an occupation that depends on `k`, which is a different
///   solve and not a switch here.
/// - **The home-cell model of B3.21.** The orbital images of both pairs and momentum conservation between two
///   independent wavevectors are absent, and B3.22's measured offset size is the size of that omission.
///
/// # Errors
///
/// [`EwaldError::Empty`], [`EwaldError::Basis`], [`EwaldError::Order`], [`EwaldError::Primitive`],
/// [`EwaldError::Occupation`] (an odd electron count under the fixed occupation, or more occupied orbitals
/// than the basis holds — or than its kept subspace holds where canonical orthogonalisation dropped
/// near-null directions), [`EwaldError::Split`], [`EwaldError::NoImages`], and
/// [`EwaldError::Mesh`] for a density slice that is not one matrix per mesh point or a side that disagrees with the
/// mesh's scale.
#[allow(clippy::too_many_arguments)] // the cell, the mesh, the occupation and the caller's density
pub fn mesh_scf(
    basis: &[Function],
    density: &mut [HomeCellMatrix],
    sites: &[Site],
    mesh: MonkhorstPack,
    lattice: &Lattice,
    split: Split,
    electrons: usize,
    iterations: usize,
) -> Result<MeshScf, EwaldError> {
    mesh_solve(
        basis, density, sites, mesh, lattice, split, electrons, iterations, 0.0,
    )
}

/// The two boxed tensors the mesh loop carries, aliased so the signatures stay legible
/// (a 64-point mesh of 66x66 complex matrices is the whole story, in two lines).
type MeshDensityArray = [[[(f64, f64); MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_MESH_POINTS];
type MeshCoefficientArray = [[[(f64, f64); MAX_FUNCTIONS]; MAX_FUNCTIONS]; MAX_MESH_POINTS];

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
/// converge. The fillings read the distinct spectrum [`hermitian_eigen`] returns in the kept subspace, each level once.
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
    lattice: &Lattice,
    split: Split,
    electrons: usize,
    iterations: usize,
    width: f64,
) -> Result<MeshScf, EwaldError> {
    if !(width.is_finite() && width > 0.0) {
        return Err(EwaldError::Width { width });
    }
    mesh_solve(
        basis, density, sites, mesh, lattice, split, electrons, iterations, width,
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
    lattice: &Lattice,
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
    // An odd count has no closed shell, so the fixed occupation refuses it; the smeared solve fills
    // fractionally to a chemical potential and holds any count the kept subspace can cap (checked below,
    // once the subspace is known) — primitive Au's nineteen valence electrons are the case that matters.
    if electrons == 0 || occupied > shells || (width == 0.0 && (electrons % 2 != 0 || occupied < 1))
    {
        return Err(EwaldError::Occupation { electrons });
    }
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    if !(split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split { alpha: split.alpha });
    }
    if split.images < 1 || split.harmonics < 1 {
        return Err(EwaldError::NoImages);
    }
    mesh_agrees(density, mesh, 0, lattice)?;

    let (one, home_overlap, charge) = home_one_electron(basis, sites, lattice, split);
    let volume = lattice.volume;
    let kappa = PI / (volume * split.alpha * split.alpha);
    let nuclear = nuclear_piece(sites, lattice, split) - 0.5 * kappa * charge * charge;
    let overlap = real_to_complex(&home_overlap, shells);
    // Canonical, not Cholesky — the same refusal and the same cutoff as the Γ loop (`CANONICAL_TOL`), here
    // on the home overlap, one subspace for every point. Where directions were dropped the loop's defect is
    // the projected one (see `share_defect_projected`).
    let (x, kept) = canonical_orthonormaliser(&home_overlap, shells, MESH_CANONICAL_TOL);
    if kept < occupied || (width > 0.0 && electrons > 2 * kept) {
        return Err(EwaldError::Occupation { electrons });
    }
    let points = mesh.points();
    // A mesh containing the zone centre reads its `Γ` Fock from the Bloch assembly (see [`point_fock`]);
    // the assembly is built once, here, and contracted per pass — from the pieces above, so
    // `home_one_electron` is paid for once, not once here and once inside the assembly.
    let gamma_assembly = gamma_assembly_for_parts(
        basis,
        sites,
        mesh,
        lattice,
        split,
        Some((one, home_overlap, charge)),
    )?;
    // One point at the zone centre with the fixed occupation *is* the `k = 0` solve, and is delegated to it
    // outright: the mesh loop's plain mixing is not contractive enough on every cell to reach the zone-centre
    // fixed point in a honest pass count, where the Γ loop's DIIS is. The smeared one-point mesh keeps the
    // loop below — it has no `periodic_scf` counterpart, and its `Γ` Fock comes from the same assembly.
    if width == 0.0 && points == 1 {
        if let Some((wavevector, _)) = mesh.point(0) {
            if wavevector == [0.0; 3] {
                let mut guess: Matrix = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
                for i in 0..shells {
                    for j in 0..shells {
                        guess[i][j] = density[0][i][j].0;
                    }
                }
                let solved =
                    periodic_scf_from(basis, sites, lattice, split, electrons, iterations, &guess)?;
                for i in 0..shells {
                    for j in 0..shells {
                        density[0][i][j] = (solved.density[i][j], 0.0);
                    }
                }
                return Ok(MeshScf {
                    energy: solved.energy,
                    nuclear,
                    charge_term: solved.charge_term,
                    electrons: solved.electrons,
                    occupied,
                    points,
                    iterations: solved.iterations,
                    stationarity: solved.stationarity,
                    converged: solved.converged,
                    chemical_potential: 0.0,
                    fractional: 0.0,
                    entropy: 0.0,
                    free_energy: solved.energy,
                });
            }
        }
    }
    // The quadrature order is refused here, where the kernel refused it per quartet: the Poisson
    // sums never consult it, but a split refused on the way in stays refused (see `fock_at_transfer`).
    if split.order < 1 || split.order > MAX_QUADRATURE {
        return Err(EwaldError::Order { order: split.order });
    }
    let prepared = prepare_pairs(basis)?;
    // Zeroed on the heap without a stack temporary: each of `next` and `coefficients` is
    // 64 × 66² complexes (~4.5 MB) — `Box::new(array)` would materialise each on
    // a two-MiB test-thread stack first, which is the overflow `the_converged_energy_does_not_depend_on_the_split`
    // hit in CI. `zeroed_box` goes straight to `alloc_zeroed`. `levels` stays an array: 64 × 66 f64 is
    // 34 kB.
    let mut next: alloc::boxed::Box<MeshDensityArray> = zeroed_box();
    let mut levels = [[0.0f64; MAX_FUNCTIONS]; MAX_MESH_POINTS];
    let mut coefficients: alloc::boxed::Box<MeshCoefficientArray> = zeroed_box();
    let mut chemical = 0.0;
    let mut fractional = 0.0;
    let mut previous = f64::MAX;
    let mut converged = false;
    let mut used = 0u32;
    let mut plateau = 0u32;

    // Pulay DIIS over the mesh, mirroring the Γ loop (`gaussian_rhf`): the true per-point Focks and
    // their stationarity errors are kept six deep, extrapolated once three iterations of history
    // exist, with linear `MIX` until then and never on an extrapolated step. `true_focks[d]` is
    // `point_fock` at the density the loop currently holds — built from the guess density before the
    // first pass and rebuilt from each pass's new density at its end — the matrices the pass's energy
    // and defect certify; `current[d]` is what the pass diagonalises, the true Fock or its blend.
    let mut true_focks: Vec<HomeCellMatrix> =
        alloc::vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; points];
    let mut current: Vec<HomeCellMatrix> =
        alloc::vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; points];
    let mut fock_history: Vec<Vec<HomeCellMatrix>> = Vec::new();
    let mut error_history: Vec<Vec<HomeCellMatrix>> = Vec::new();
    let mut extrapolated = false;

    for iteration in 0..iterations {
        if iteration == 0 {
            // The guess density's own Focks: the first pass's `true_focks` and its `current` alike —
            // no history exists to extrapolate from, so the core guess opens the loop as it always has.
            let direct = summed_direct(&prepared, lattice, density, shells);
            for d in 0..points {
                true_focks[d] = point_fock(
                    basis,
                    density,
                    mesh,
                    d,
                    lattice,
                    &one,
                    &prepared,
                    &direct,
                    gamma_assembly.as_ref(),
                )?;
                current[d] = true_focks[d];
            }
        }
        let mut energy = nuclear;
        // Phase one: every point's spectrum from the Fock matrix this pass diagonalises, and the
        // coefficients of each level. With a Fermi occupation a pass cannot be decided one point at a
        // time, because the chemical potential is one number for the whole mesh -- so the spectrum is
        // collected first and the densities are built second. The energy is the *input* density's,
        // taken on its true Fock: the number that decides whether this pass moved.
        for d in 0..points {
            let fock = &current[d];
            let mut half = true_focks[d];
            let mut re = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            let mut im = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            for i in 0..shells {
                for j in 0..shells {
                    half[i][j].0 += one[i][j];
                    re[i][j] = fock[i][j].0;
                    im[i][j] = fock[i][j].1;
                }
            }
            energy += 0.5 * trace_product(&half, &density[d], shells);
            let (values, vectors) = hermitian_eigen(&re, &im, &x, shells, kept);
            for o in 0..kept {
                levels[d][o] = values[o];
                for i in 0..shells {
                    coefficients[d][o][i] = vectors[i][o];
                }
            }
        }
        used = iteration as u32 + 1;
        // One number in the pass is not a property of a point: the chemical potential. It is solved from the pass's
        // whole spectrum, so every filling below is consistent with the levels it came from.
        if width > 0.0 {
            chemical = chemical_potential(&levels, mesh, kept, electrons as f64, width);
        }
        // Phase two: occupations, and the density each of them contributes.
        fractional = 0.0;
        for d in 0..points {
            let weight = match mesh.point(d) {
                Some((_, weight)) => weight,
                None => 0.0,
            };
            let mut built: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
            for o in 0..kept {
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
        // Damping, and never on the first pass or an extrapolated one: the first pass turns the guess
        // into a density built from `h` alone, which is the core guess the molecular loop opens with
        // and for the same reason; an extrapolated step has already spent its damping in the blend.
        for d in 0..points {
            for i in 0..shells {
                for j in 0..shells {
                    let built = next[d][i][j];
                    let old = density[d][i][j];
                    density[d][i][j] = if iteration == 0 || extrapolated {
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
        // The new density's true Focks, one `point_fock` set per pass as ever — it has only moved to
        // the end of the pass, where the Γ loop builds its `built`: the defect certified below is
        // taken on them against the density they were built from, and they seed both the DIIS history
        // and the next pass's energy.
        let direct = summed_direct(&prepared, lattice, density, shells);
        let mut defect = 0.0;
        let mut errors: Vec<HomeCellMatrix> =
            alloc::vec![[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; points];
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
            true_focks[d] = point_fock(
                basis,
                density,
                mesh,
                d,
                lattice,
                &one,
                &prepared,
                &direct,
                gamma_assembly.as_ref(),
            )?;
            let local = if kept < shells {
                share_defect_projected(&true_focks[d], &density[d], &overlap, &x, shells, kept)
                    / weight
            } else {
                share_defect(&true_focks[d], &density[d], &overlap, shells) / weight
            };
            if local > defect {
                defect = local;
            }
            let mut error =
                mesh_point_error(&true_focks[d], &density[d], &overlap, &x, shells, kept);
            for i in 0..shells {
                for j in 0..shells {
                    error[i][j].0 /= weight;
                    error[i][j].1 /= weight;
                }
            }
            errors[d] = error;
        }
        // A smeared DIIS pass can limit-cycle around the fixed point: at Γ on Au the energy is
        // constant to 1e-12 while the defect bounces between 1e-8 and 3e-8, dipping under
        // STATIONARY only by luck (and, on another compiler's trajectory, perhaps not within
        // the pass cap at all). Three consecutive extrapolated smeared passes with the energy
        // flat to CONVERGED and the defect within a hundredfold of stationarity certify the
        // same fixed point the strict pair certifies; the fixed occupation keeps the strict
        // pair alone.
        if iteration > 0
            && width > 0.0
            && extrapolated
            && change < CONVERGED
            && defect < 100.0 * STATIONARY
        {
            plateau += 1;
        } else {
            plateau = 0;
        }
        if iteration > 0 && ((change < CONVERGED && defect < STATIONARY) || plateau >= 3) {
            converged = true;
            break;
        }
        // The Γ loop's order: the true Focks join the history and stand as the next `current`; a
        // blend, where one is trusted, replaces them.
        if fock_history.len() == DIIS_DEPTH {
            fock_history.remove(0);
            error_history.remove(0);
        }
        fock_history.push(true_focks.clone());
        error_history.push(errors);
        current.clone_from(&true_focks);
        extrapolated = false;
        if fock_history.len() >= 3 {
            if let Some(blend) = extrapolate_mesh(&fock_history, &error_history, points, shells) {
                current = blend;
                extrapolated = true;
            }
        }
    }

    // The reported numbers are the returned density's, recomputed by the assembly rather than carried out of the
    // loop: a loop that broke on a stale matrix would pass its own check and fail the gate that recomputes.
    let report = mesh_report(basis, density, sites, mesh, lattice, split)?;

    // The entropy is the returned density's, like every other reported number, so the fills are re-solved from that
    // density's spectrum rather than taken from the last pass -- the last pass built a density from the pass before it.
    // This is one extra Fock build and one extra diagonalisation per point, and only when the width is not zero.
    let mut entropy = 0.0;
    if width > 0.0 {
        let direct = summed_direct(&prepared, lattice, density, shells);
        for d in 0..points {
            let fock = point_fock(
                basis,
                density,
                mesh,
                d,
                lattice,
                &one,
                &prepared,
                &direct,
                gamma_assembly.as_ref(),
            )?;
            let mut re = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            let mut im = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
            for i in 0..shells {
                for j in 0..shells {
                    re[i][j] = fock[i][j].0;
                    im[i][j] = fock[i][j].1;
                }
            }
            let (values, _) = hermitian_eigen(&re, &im, &x, shells, kept);
            levels[d][..kept].copy_from_slice(&values[..kept]);
        }
        chemical = chemical_potential(&levels, mesh, kept, electrons as f64, width);
        for d in 0..points {
            let weight = match mesh.point(d) {
                Some((_, weight)) => weight,
                None => 0.0,
            };
            for o in 0..kept {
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

// ───────────────────────── Bloch sums, band points, and the dielectric instrument ─────────────────────────
//
// B3.25: the optical rung. Everything above builds the Fock operator on a mesh; this section reads
// transitions off it. The band structure here is the B3.23 protocol taken seriously at general k:
// F(k) = h_Bloch(k) + J[PΓ] − ½K(k)[PΓ] from the converged Γ density, with S(k) the Bloch overlap —
// where B3.23's mesh_bands held h at its Γ value, the one-electron part is phased properly below.
//
// h_Bloch(k) is assembled as h_Ewald(Γ) + Δh(k): the Ewald Γ core Hamiltonian [`home_one_electron`]
// (converged, background terms and all) plus the direct-sum difference
// Σ_R (e^{ik·R} − 1)·(T_R + V_R), whose terms decay with the Gaussian overlap of the pair densities.
// The difference is what makes direct sums honest here: their conditional-convergence tail is
// k-independent to leading order and cancels, the same trick the screened kernel plays elsewhere.

/// Which two-centre kernel a Bloch sum accumulates.
#[derive(Clone, Copy)]
enum BlochKernel {
    Overlap,
    Gradient(usize),
}

/// One Bloch lattice sum of a two-centre kernel over the home cell's functions, `Σ_R e^{ik·R} K_R`,
/// returned as a complex home-cell matrix. The gradient sum returns `Σ e^{ik·R}⟨φ|∂α|φ_R⟩`; the
/// momentum operator's `-i` is applied by [`bloch_momentum`], which owns that convention in one place.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions and image shells at once
fn bloch_kernel_sum(
    basis: &[Function],
    lattice: &Lattice,
    wavevector: [f64; 3],
    images: i32,
    kernel: BlochKernel,
) -> HomeCellMatrix {
    let shells = basis.len();
    let mut out: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for mu in 0..shells {
        for nu in 0..shells {
            let (mut re, mut im) = (0.0, 0.0);
            for nx in -images..=images {
                for ny in -images..=images {
                    for nz in -images..=images {
                        let t = lattice.translation([nx, ny, nz]);
                        let phase =
                            wavevector[0] * t[0] + wavevector[1] * t[1] + wavevector[2] * t[2];
                        let (cosine, sine) = (cos_of(phase), sin_of(phase));
                        for i in 0..basis[mu].count() {
                            for j in 0..basis[nu].count() {
                                let shifted =
                                    translated(basis[nu].primitive(j), [nx, ny, nz], lattice);
                                let value = basis[mu].coefficient(i)
                                    * basis[nu].coefficient(j)
                                    * match kernel {
                                        BlochKernel::Overlap => {
                                            overlap(basis[mu].primitive(i), &shifted)
                                        }
                                        BlochKernel::Gradient(axis) => {
                                            gradient_overlap(basis[mu].primitive(i), &shifted, axis)
                                        }
                                    };
                                re += value * cosine;
                                im += value * sine;
                            }
                        }
                    }
                }
            }
            out[mu][nu] = (re, im);
        }
    }
    out
}

/// `S(k) = Σ_R e^{ik·R} ⟨φ_μ0|φ_νR⟩`, the Bloch overlap at `wavevector`.
pub fn bloch_overlap(
    basis: &[Function],
    lattice: &Lattice,
    wavevector: [f64; 3],
    images: i32,
) -> HomeCellMatrix {
    bloch_kernel_sum(basis, lattice, wavevector, images, BlochKernel::Overlap)
}

/// `Pα(k) = ⟨χ_μk|−i∂α|χ_νk⟩`, the Bloch momentum matrices: with `A + iB = Σ_R e^{ik·R}⟨φ_μ0|∂α|φ_νR⟩`,
/// the operator `-i∂α` gives `B − iA`, entry by entry.
#[allow(clippy::needless_range_loop)] // axis and shell indices are matrix positions
pub fn bloch_momentum(
    basis: &[Function],
    lattice: &Lattice,
    wavevector: [f64; 3],
    images: i32,
) -> [HomeCellMatrix; 3] {
    let shells = basis.len();
    let mut momenta: [HomeCellMatrix; 3] = [[[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS]; 3];
    for axis in 0..3 {
        let sum = bloch_kernel_sum(
            basis,
            lattice,
            wavevector,
            images,
            BlochKernel::Gradient(axis),
        );
        for mu in 0..shells {
            for nu in 0..shells {
                let (a, b) = sum[mu][nu];
                momenta[axis][mu][nu] = (b, -a);
            }
        }
    }
    momenta
}

/// `Δh(k) = h_direct(k) − h_direct(0)`: the Bloch correction to the Γ core Hamiltonian, by direct
/// lattice sums. The `R = 0` image cancels identically; every surviving term carries a Gaussian
/// overlap of a pair density, so `images` shells of direct sums are a converged difference where
/// the absolute sums would need the Ewald split. A pair whose overlap underflows the nuclear sum's
/// relevance (`< 1e-12`) skips its nuclear part only — the kinetic part is cheap and kept.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions and image shells at once
fn bloch_delta_h(
    basis: &[Function],
    sites: &[Site],
    lattice: &Lattice,
    wavevector: [f64; 3],
    images: i32,
) -> HomeCellMatrix {
    let shells = basis.len();
    let mut out: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for mu in 0..shells {
        for nu in 0..shells {
            let (mut re, mut im) = (0.0, 0.0);
            for nx in -images..=images {
                for ny in -images..=images {
                    for nz in -images..=images {
                        if nx == 0 && ny == 0 && nz == 0 {
                            continue;
                        }
                        let t = lattice.translation([nx, ny, nz]);
                        let phase =
                            wavevector[0] * t[0] + wavevector[1] * t[1] + wavevector[2] * t[2];
                        let (cosine, sine) = (cos_of(phase), sin_of(phase));
                        let mut direct = 0.0;
                        for i in 0..basis[mu].count() {
                            for j in 0..basis[nu].count() {
                                let first = basis[mu].primitive(i);
                                let shifted =
                                    translated(basis[nu].primitive(j), [nx, ny, nz], lattice);
                                let weight = basis[mu].coefficient(i) * basis[nu].coefficient(j);
                                direct += weight * kinetic(first, &shifted);
                                if fabs(overlap(first, &shifted)) < 1e-12 {
                                    continue;
                                }
                                for site in sites {
                                    for mx in -images..=images {
                                        for my in -images..=images {
                                            for mz in -images..=images {
                                                let centre = lattice.to_cartesian([
                                                    site.at[0] + mx as f64,
                                                    site.at[1] + my as f64,
                                                    site.at[2] + mz as f64,
                                                ]);
                                                direct += weight
                                                    * nuclear(first, &shifted, site.charge, centre);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        re += (cosine - 1.0) * direct;
                        im += sine * direct;
                    }
                }
            }
            out[mu][nu] = (re, im);
        }
    }
    out
}

/// The generalised Hermitian eigenproblem `F C = S C ε` for one Bloch point, by a real embedding
/// on the heap, so a forty-function cell (diamond's conventional cell in a minimal basis) is not
/// refused by the fixed-matrix cap. The mesh path solves its kept subspace directly
/// ([`hermitian_eigen`]); this heap embedding is what [`bands_at_points`]' `S(k)`-metric levels use.
///
/// Eigenvalues come back ascending, each once: on the complex path the embedding doubles every
/// level, and one representative is taken per consecutive pair in the sorted spectrum (a genuine
/// degeneracy then correctly yields several levels at one energy), whose complex vector
/// `u + iv` is defined up to the phase the embedding leaves free. On the `S(k)`-metric paths the
/// near-null directions of the truncated Bloch overlap are dropped first, so the count can fall
/// short of `shells`. Coefficients are `S(k)`-orthonormal on the kept subspace.
fn bloch_eigen(
    fock: &HomeCellMatrix,
    overlap: &HomeCellMatrix,
    shells: usize,
) -> (Vec<f64>, Vec<Vec<(f64, f64)>>) {
    // At the zone centre every sine vanishes: the problem is real, and the embedding is a needless detour
    // whose doubled eigenvalues are also *true* degeneracies (a cubic triplet reads as six embedded
    // levels), so the grouping below would collapse them. Solve the real problem directly there.
    let mut imaginary = 0.0;
    for i in 0..shells {
        for j in 0..shells {
            imaginary = fmax(imaginary, fabs(fock[i][j].1));
            imaginary = fmax(imaginary, fabs(overlap[i][j].1));
        }
    }
    if imaginary == 0.0 {
        let mut real_f = vec![0.0; shells * shells];
        let mut real_s = vec![0.0; shells * shells];
        for i in 0..shells {
            for j in 0..shells {
                real_f[i * shells + j] = fock[i][j].0;
                real_s[i * shells + j] = overlap[i][j].0;
            }
        }
        // Canonical filter, the same subspace the solves keep (see [`canonical_orthonormaliser`]):
        // a truncated Bloch sum is indefinite on diffuse bases, so a Cholesky factorisation refuses
        // the wavevector — but keeping a near-null direction hands the spectrum a 1/sqrt(lambda)
        // amplification. Diagonalise S, keep its eigenvalues above [`CANONICAL_TOL`] of the largest,
        // and solve F C = S C eps in that kept subspace alone.
        let mut s_work = real_s.clone();
        let (s_values, s_columns) = crate::tda::diagonalise(&mut s_work, shells);
        let largest = s_values[shells - 1];
        let mut kept: Vec<f64> = Vec::new();
        for (col, &value) in s_values.iter().enumerate() {
            if value > CANONICAL_TOL * largest && value > 0.0 {
                kept.push(col as f64);
            }
        }
        let kept_count = kept.len();
        // X (shells x kept): the kept eigenvectors scaled by 1/sqrt(lambda), orthonormalising S.
        let mut reduced = vec![0.0; kept_count * kept_count];
        for a in 0..kept_count {
            for b in 0..kept_count {
                let mut sum = 0.0;
                for i in 0..shells {
                    for j in 0..shells {
                        sum += s_columns[i * shells + kept[a] as usize]
                            * real_f[i * shells + j]
                            * s_columns[j * shells + kept[b] as usize];
                    }
                }
                reduced[a * kept_count + b] =
                    sum / sqrt(s_values[kept[a] as usize] * s_values[kept[b] as usize]);
            }
        }
        for i in 0..kept_count {
            for j in (i + 1)..kept_count {
                let mean = 0.5 * (reduced[i * kept_count + j] + reduced[j * kept_count + i]);
                reduced[i * kept_count + j] = mean;
                reduced[j * kept_count + i] = mean;
            }
        }
        let (eigenvalues, columns) = crate::tda::diagonalise(&mut reduced, kept_count);
        let mut energies = Vec::with_capacity(kept_count);
        let mut coefficients = Vec::with_capacity(kept_count);
        for col in 0..kept_count {
            let mut column = vec![(0.0, 0.0); shells];
            for mu in 0..shells {
                let mut sum = 0.0;
                for a in 0..kept_count {
                    sum += s_columns[mu * shells + kept[a] as usize]
                        * columns[a * kept_count + col]
                        / sqrt(s_values[kept[a] as usize]);
                }
                column[mu] = (sum, 0.0);
            }
            energies.push(eigenvalues[col]);
            coefficients.push(column);
        }
        return (energies, coefficients);
    }
    let n = shells;
    let m = 2 * n;
    let mut big_f = vec![0.0; m * m];
    let mut big_s = vec![0.0; m * m];
    for i in 0..n {
        for j in 0..n {
            let (fr, fi) = fock[i][j];
            let (sr, si) = overlap[i][j];
            big_f[i * m + j] = fr;
            big_f[i * m + j + n] = -fi;
            big_f[(i + n) * m + j] = fi;
            big_f[(i + n) * m + j + n] = fr;
            big_s[i * m + j] = sr;
            big_s[i * m + j + n] = -si;
            big_s[(i + n) * m + j] = si;
            big_s[(i + n) * m + j + n] = sr;
        }
    }
    // Canonical filter of the embedded overlap, as on the real path above: the embedded S-hat has
    // every eigenvalue of S(k) doubled, so keeping its eigenvalues above [`CANONICAL_TOL`] of the
    // largest keeps the same Hermitian-problem subspace, in doubled pairs.
    let mut s_work = big_s.clone();
    let (s_values, s_columns) = crate::tda::diagonalise(&mut s_work, m);
    let largest = s_values[m - 1];
    let mut kept: Vec<f64> = Vec::new();
    for (col, &value) in s_values.iter().enumerate() {
        if value > CANONICAL_TOL * largest && value > 0.0 {
            kept.push(col as f64);
        }
    }
    let kept_count = kept.len();
    let mut reduced = vec![0.0; kept_count * kept_count];
    for a in 0..kept_count {
        for b in 0..kept_count {
            let mut sum = 0.0;
            for i in 0..m {
                for j in 0..m {
                    sum += s_columns[i * m + kept[a] as usize]
                        * big_f[i * m + j]
                        * s_columns[j * m + kept[b] as usize];
                }
            }
            reduced[a * kept_count + b] =
                sum / sqrt(s_values[kept[a] as usize] * s_values[kept[b] as usize]);
        }
    }
    for i in 0..kept_count {
        for j in (i + 1)..kept_count {
            let mean = 0.5 * (reduced[i * kept_count + j] + reduced[j * kept_count + i]);
            reduced[i * kept_count + j] = mean;
            reduced[j * kept_count + i] = mean;
        }
    }
    let (eigenvalues, columns) = crate::tda::diagonalise(&mut reduced, kept_count);
    // Back-transform through the kept subspace: C-hat = X Y, columns reshaped by the embedding.
    let mut vectors = vec![0.0; m * m];
    for col in 0..kept_count {
        for mu in 0..m {
            let mut sum = 0.0;
            for a in 0..kept_count {
                sum += s_columns[mu * m + kept[a] as usize] * columns[a * kept_count + col]
                    / sqrt(s_values[kept[a] as usize]);
            }
            vectors[mu * m + col] = sum;
        }
    }
    // Undo the doubling by taking one representative per consecutive pair: the embedding doubles
    // every eigenvalue of the Hermitian problem, pairs stay adjacent under the ascending sort,
    // and a genuine degeneracy (a cubic triplet stacks six embedded eigenvalues at one energy)
    // yields one level per pair — three levels at that energy, as the band count requires.
    // (Tolerance-grouping instead would fuse a true degeneracy into one level, silently dropping
    // bands a dielectric sum must count; on Au at the half-grid points it collapsed 36 kept
    // levels to 24 grouped energies.)
    debug_assert_eq!(
        kept_count % 2,
        0,
        "the embedded kept count {kept_count} is odd, so its eigenvalues cannot pair"
    );
    let mut energies = Vec::with_capacity(kept_count / 2);
    let mut coefficients = Vec::with_capacity(kept_count / 2);
    let mut index = 0;
    while index < kept_count {
        let first = eigenvalues[index];
        let mut column = vec![0.0; n];
        for mu in 0..n {
            column[mu] = vectors[mu * m + index];
        }
        let mut imag = vec![0.0; n];
        for mu in 0..n {
            imag[mu] = vectors[(mu + n) * m + index];
        }
        energies.push(first);
        coefficients.push(column.into_iter().zip(imag.into_iter()).collect());
        index += 2;
    }
    (energies, coefficients)
}

/// One mesh point's band structure: energies ascending, `S(k)`-orthonormal complex coefficients,
/// and the three Bloch momentum matrices the dielectric sum contracts.
pub struct BandPoint {
    /// The wavevector, cartesian, in bohr⁻¹.
    pub wavevector: [f64; 3],
    /// The mesh weight (the points sum to one).
    pub weight: f64,
    /// Band energies, ascending, hartree.
    pub energies: Vec<f64>,
    /// `coefficients[band][mu]`, complex.
    pub coefficients: Vec<Vec<(f64, f64)>>,
    /// `momenta[axis][mu][nu] = ⟨χ_μk|−i∂axis|χ_νk⟩`.
    pub momenta: [HomeCellMatrix; 3],
}

/// **The band structure at every point of a mesh, at the converged Γ density** — B3.23's protocol
/// with the one-electron part phased: `F(k) = F_transfer(k) + Δh(k)` where `F_transfer` is
/// [`mesh_bands`]' assembly (Γ `h`, Γ `J`, `K(k)`) and `Δh` is [`bloch_delta_h`]'s direct-sum
/// correction. The metric is the Bloch overlap `S(k)`, not the Γ home overlap, and the eigensolve
/// is heap-sized, so cells up to [`MAX_FUNCTIONS`] — diamond's conventional cell is the case that
/// matters — are admitted.
///
/// `images` truncates both direct Bloch sums (the `Δh` difference and `S(k)`/`P(k)`); convergence
/// in it is the caller's to demonstrate, as everywhere in this module.
#[allow(clippy::needless_range_loop)] // the indices are mesh points and matrix positions at once
pub fn bands_at_points(
    basis: &[Function],
    sites: &[Site],
    density: &Matrix,
    mesh: MonkhorstPack,
    lattice: &Lattice,
    split: Split,
    images: i32,
) -> Result<Vec<BandPoint>, EwaldError> {
    let shells = basis.len();
    if shells == 0 || sites.is_empty() {
        return Err(EwaldError::Empty);
    }
    if shells > MAX_FUNCTIONS {
        return Err(EwaldError::Basis { shells });
    }
    if !lattice.is_valid() {
        return Err(EwaldError::Lattice {
            determinant: lattice.volume,
        });
    }
    if !(split.alpha.is_finite() && split.alpha > 0.0) {
        return Err(EwaldError::Split { alpha: split.alpha });
    }
    if split.images < 1 || split.harmonics < 1 || images < 0 {
        return Err(EwaldError::NoImages);
    }
    let (one, _home_overlap, _charge) = home_one_electron(basis, sites, lattice, split);
    // The Γ reference, built once: at `k = 0` the transfer Fock *is* this matrix (Δh vanishes and
    // the exchange is at zero transfer), so the zone centre never pays for a lattice-sum rebuild —
    // `periodic_fock`'s cached tensor against the Poisson sums. Other points assemble through
    // `fock_from_direct` on the Poisson factorisation of the kernel (see `mesh_bands`): the direct
    // term does not know the wavevector, so it is contracted once — lazily, at the first off-Γ
    // point, so an all-Γ mesh never pays for it — and shared across points.
    let reference = periodic_fock(basis, density, sites, lattice, split)?;
    let mut direct: Option<Matrix> = None;
    let mut points = Vec::with_capacity(mesh.points());
    for d in 0..mesh.points() {
        let (wavevector, weight) = match mesh.point(d) {
            Some(point) => point,
            None => {
                return Err(EwaldError::Mesh {
                    points: mesh.points(),
                    density: 0,
                    destination: d,
                    scale: mesh.scale,
                })
            }
        };
        let (re, im) = if wavevector == [0.0; 3] {
            (reference.matrix, [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS])
        } else {
            let shared = match direct {
                Some(contracted) => contracted,
                None => {
                    let contracted = poisson_direct(basis, density, lattice)?;
                    direct = Some(contracted);
                    contracted
                }
            };
            fock_from_direct(basis, density, &one, lattice, &shared, wavevector)?
        };
        let delta = bloch_delta_h(basis, sites, lattice, wavevector, images);
        let mut fock: HomeCellMatrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..shells {
            for j in 0..shells {
                fock[i][j] = (re[i][j] + delta[i][j].0, im[i][j] + delta[i][j].1);
            }
        }
        let overlap = bloch_overlap(basis, lattice, wavevector, images);
        let (energies, coefficients) = bloch_eigen(&fock, &overlap, shells);
        let momenta = bloch_momentum(basis, lattice, wavevector, images);
        points.push(BandPoint {
            wavevector,
            weight,
            energies,
            coefficients,
            momenta,
        });
    }
    Ok(points)
}

/// The imaginary dielectric function in the independent-particle sum, atomic units:
///
/// `ε₂(ω) = (8π²/(Vω²)) Σ_k w_k Σ_{v≤occ≤c} (1/3)Σ_α |⟨ck|p_α|vk⟩|² δσ(ω − (E_c − E_v))`
///
/// (the `8π²` is `4π²` times the spin factor 2 for spatial bands; `δσ` is a normalised Gaussian of
/// width `sigma`, and the polarisation average is the trace form appropriate to a cubic cell).
/// `ε₂(0) = 0` by the limit, whatever the grid says. This is the sum over band pairs of the
/// converged-density Fock spectrum — no electron–hole interaction, which is the same statement
/// TDA makes molecularly, and why the peaks sit high against measurement on every row that has one.
#[allow(clippy::needless_range_loop)] // band, orbital and axis indices are matrix positions
pub fn dielectric_e2(
    points: &[BandPoint],
    occupied: usize,
    volume: f64,
    omegas: &[f64],
    sigma: f64,
) -> Vec<f64> {
    let shells = points.first().map_or(0, |p| p.energies.len());
    assert!(
        occupied <= shells,
        "occupied {occupied} past the band count {shells}"
    );
    assert!(
        sigma > 0.0,
        "a zero-width delta function is a distribution, not a number"
    );
    let normalisation = 1.0 / (sigma * sqrt(2.0 * PI));
    let mut out = vec![0.0; omegas.len()];
    for point in points {
        let n = point.energies.len();
        for v in 0..occupied {
            for c in occupied..n {
                let gap = point.energies[c] - point.energies[v];
                if gap <= 0.0 {
                    continue;
                }
                let mut strength = 0.0;
                for axis in 0..3 {
                    let p = &point.momenta[axis];
                    let (mut re, mut im) = (0.0, 0.0);
                    for mu in 0..n {
                        let (cr, ci) = point.coefficients[c][mu];
                        for nu in 0..n {
                            let (pr, pi) = p[mu][nu];
                            let (vr, vi) = point.coefficients[v][nu];
                            // conj(C_cμ) · P_μν · C_vν
                            let ar = pr * vr - pi * vi;
                            let ai = pr * vi + pi * vr;
                            re += cr * ar + ci * ai;
                            im += cr * ai - ci * ar;
                        }
                    }
                    strength += re * re + im * im;
                }
                strength /= 3.0;
                if strength == 0.0 {
                    continue;
                }
                for (slot, omega) in omegas.iter().enumerate() {
                    if *omega <= 0.0 {
                        continue;
                    }
                    let x = (*omega - gap) / sigma;
                    if fabs(x) > 8.0 {
                        continue;
                    }
                    out[slot] += point.weight * strength * normalisation * exp(-0.5 * x * x);
                }
            }
        }
    }
    let prefactor = 8.0 * PI * PI / volume;
    for (slot, omega) in omegas.iter().enumerate() {
        out[slot] = if *omega > 0.0 {
            prefactor * out[slot] / (*omega * *omega)
        } else {
            0.0
        };
    }
    out
}

/// Trapezoid integral of `values` sampled on the uniform grid `omegas` (the gate's KK grids).
fn trapezoid(omegas: &[f64], values: &[f64]) -> f64 {
    let mut total = 0.0;
    for i in 1..omegas.len() {
        total += 0.5 * (omegas[i] - omegas[i - 1]) * (values[i] + values[i - 1]);
    }
    total
}

/// `ε₁(ω) = 1 + (2/π) P∫₀^∞ ω'ε₂(ω')/(ω'² − ω²) dω'` by Kramers–Kronig on a uniform grid, with the
/// singularity subtracted analytically: writing `f = ω'ε₂(ω')` and `W` the grid top,
/// `P∫ f(ω')/(ω'²−ω²) = ∫ [f(ω')−f(ω)]/(ω'²−ω²) + f(ω)·P∫ dω'/(ω'²−ω²)`, the subtracted
/// integrand taking its limit `f'(ω)/(2ω)` at `ω' = ω` and the bracketed integral in closed form.
/// The tail beyond the grid contributes nothing here because `ε₂` has decayed there — the f-sum
/// rule in the gate is the check that it has. At `ω = 0` the direct form
/// `1 + (2/π)∫ ε₂(ω')/ω' dω'` is used. Targets below the grid start see no singularity and take
/// the plain integral.
pub fn kk_eps1(omegas: &[f64], eps2: &[f64], targets: &[f64]) -> Vec<f64> {
    assert_eq!(
        omegas.len(),
        eps2.len(),
        "the KK grid and its values disagree"
    );
    assert!(
        omegas.len() >= 3,
        "a KK quadrature needs a grid, not a gesture"
    );
    let step = omegas[1] - omegas[0];
    assert!(step > 0.0, "the KK grid must ascend");
    let lo = omegas[0];
    let top = *omegas.last().unwrap();
    let f: Vec<f64> = omegas.iter().zip(eps2.iter()).map(|(w, e)| w * e).collect();
    let interpolate = |omega: f64| -> f64 {
        if omega <= lo {
            return f[0];
        }
        if omega >= top {
            return *f.last().unwrap();
        }
        let mut index = 0;
        while index + 1 < omegas.len() && omegas[index + 1] < omega {
            index += 1;
        }
        let frac = (omega - omegas[index]) / step;
        f[index] * (1.0 - frac) + f[index + 1] * frac
    };
    let mut out = Vec::with_capacity(targets.len());
    for &omega in targets {
        if omega == 0.0 {
            let integrand: Vec<f64> = omegas
                .iter()
                .zip(eps2.iter())
                .map(|(w, e)| if *w > 0.0 { e / w } else { 0.0 })
                .collect();
            out.push(1.0 + 2.0 / PI * trapezoid(omegas, &integrand));
            continue;
        }
        let fw = interpolate(omega);
        let mut values = vec![0.0; omegas.len()];
        if omega > lo && omega < top {
            // The subtracted integrand, with its limit at the singular grid point.
            let mut near = 0;
            let mut best = f64::INFINITY;
            for (i, w) in omegas.iter().enumerate() {
                let dist = fabs(w - omega);
                if dist < best {
                    best = dist;
                    near = i;
                }
            }
            let slope = if near == 0 {
                (f[1] - f[0]) / step
            } else if near + 1 == omegas.len() {
                (f[near] - f[near - 1]) / step
            } else {
                (f[near + 1] - f[near - 1]) / (2.0 * step)
            };
            for (i, w) in omegas.iter().enumerate() {
                values[i] = if i == near {
                    slope / (2.0 * omega)
                } else {
                    (f[i] - fw) / (*w * *w - omega * omega)
                };
            }
            let principal = (ln((top - omega) / (top + omega))
                - ln(fabs(lo - omega) / (lo + omega)))
                / (2.0 * omega);
            out.push(1.0 + 2.0 / PI * (trapezoid(omegas, &values) + fw * principal));
        } else {
            for (i, w) in omegas.iter().enumerate() {
                values[i] = f[i] / (*w * *w - omega * omega);
            }
            out.push(1.0 + 2.0 / PI * trapezoid(omegas, &values));
        }
    }
    out
}

#[cfg(test)]
mod tests;
