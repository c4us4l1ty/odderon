//! Closed-shell RHF over the Gaussian basis — B3.11c, where a basis becomes a calculation.
//!
//! Everything before this rung was a *basis*: [`crate::gaussian`] integrates, and B3.11a and B3.11b gated the
//! integrals against quadrature. A basis that is only gated is machinery. This is the first thing it computes
//! that a published number can be held against, and the comparison is the old one — the Hartree–Fock limit of an
//! atom.
//!
//! ## What the loop is, and what it is not
//!
//! Roothaan's equations `F C = S C ε` with `F = H + J − ½K`, density `P = 2 C_occ C_occᵀ`, mixed linearly between
//! iterations. No DIIS, no extrapolation, and no claim that this scales: the mixing is 0.5 and every gated system
//! converges in under sixty iterations from a zero density, which is said plainly because a solver that needs a
//! good guess would make the convergence part of the physics.
//!
//! Almost nothing here is new. [`crate::rhf`] has had the symmetric orthonormaliser, the cyclic Jacobi eigensolver
//! and the generalised solve since B3.7, written for the spheroidal engine, and the Fock build and the Roothaan
//! energy now live there too. What is left in this file is what a Gaussian basis needs on top: many centres, a
//! basis that is not a set of hydrogenic radial functions, and the gates that follow. The two engines differ in
//! where their integrals come from, not in what they do with them.
//!
//! ## The gates, and why these
//!
//! He, Li⁺ and Be are the atoms whose Hartree–Fock limits are both published and reachable with `s` functions
//! alone, so a hand-built even-tempered basis — no basis-set data, therefore no licence question — lands within
//! 1e−4 Ha. The residue is *basis incompleteness*: measured, stated per atom, and the thing B3.11e shrinks when it
//! replaces these hand-built exponents with real basis sets.
//!
//! Two gates carry no published number and are the stronger for it.
//!
//! * **Stationarity.** A converged SCF is stationary, and in a non-orthonormal basis that is `F P S − S P F = 0`,
//!   not `[F, P] = 0`. The second is the orthonormal statement, is of order 0.3 for a perfect fixed point here,
//!   and was this file's first mistake. The stationarity is checked on the Fock matrix rebuilt from the
//!   *reported* density, which was the second.
//! * **Parity.** Adding `p` functions to an atom whose occupied space is `s`-only cannot change the energy: the
//!   one-electron Hamiltonian is parity-diagonal and every integral coupling `s` to `p` vanishes, so the `F_sp`
//!   block stays exactly zero and the energy is unchanged to the last bit. A sign error in a `(pp|pp)` integral,
//!   or a `p` overlap that is not `1/(2α)`, breaks it.
//!
//! A third gate needs no data either and uses two centres: the H₂ energy must fall monotonically as the basis
//! grows and must never go below the Hartree–Fock limit at that separation.

use helicity_dmath::{fabs, sqrt};

use crate::gaussian::{eri, kinetic, nuclear, overlap, Primitive};
use crate::rhf::{
    fock, orthonormaliser, pair_index, solve_generalised, total, Eri, Matrix, MAX_FUNCTIONS, PAIRS,
};

/// Linear mixing of successive densities. Stiff enough for the gated atoms from a zero density, and one number
/// rather than a scheme, because a scheme would be a claim this rung does not make.
const MIX: f64 = 0.5;

/// Density change below which the loop is called converged; the energies at this threshold are stable to 1e−12.
const CONVERGED: f64 = 1e-11;

/// A converged closed-shell solution, with everything the gates look at.
pub struct Solution {
    /// Total energy: electronic plus nuclear repulsion.
    pub energy: f64,
    /// Self-consistent iterations actually used.
    pub iterations: u32,
    /// `max |P S P − 2P|`, zero for an idempotent density.
    pub idempotency: f64,
    /// `max |F P S − S P F|`, zero at a stationary point.
    pub stationarity: f64,
    /// Electronic kinetic energy, `tr(P T)`.
    pub kinetic: f64,
    /// Electron–nucleus attraction, `tr(P V)`, negative.
    pub attraction: f64,
    /// Electron–electron repulsion, `½ tr(P (F − H))` — the half because `tr(P (F − H))` counts each pair twice.
    pub repulsion: f64,
    /// Nuclear repulsion.
    pub nuclear: f64,
    /// Orbital energies, ascending.
    pub eigenvalues: [f64; MAX_FUNCTIONS],
    /// Number of occupied orbitals.
    pub occupied: usize,
}

/// `max |F P S − S P F|`, the stationarity condition of a density in a non-orthonormal basis.
///
/// `[F, P] = 0` is the orthonormal-basis statement and is *not* the condition here: with `S ≠ 1` the requirement
/// is `F P S = S P F`. Writing the simpler one gives a number of order 0.3 for a converged calculation, which is
/// how this file discovered the difference.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions, not iterator positions
fn stationarity(fock: &Matrix, density: &Matrix, s: &Matrix, n: usize) -> f64 {
    let mut worst = 0.0;
    for i in 0..n {
        for j in 0..n {
            let mut left = 0.0;
            let mut right = 0.0;
            for k in 0..n {
                for l in 0..n {
                    left += fock[i][k] * density[k][l] * s[l][j];
                    right += s[i][k] * density[k][l] * fock[l][j];
                }
            }
            let deviation = fabs(left - right);
            if deviation > worst {
                worst = deviation;
            }
        }
    }
    worst
}

/// Run the closed-shell Roothaan loop for `electrons` electrons in `basis`, with nuclei at `(centre, charge)`.
///
/// # Panics
///
/// If the basis is empty or larger than [`MAX_FUNCTIONS`], if `electrons` is odd or exceeds twice the number of
/// functions, or if the overlap matrix is not positive definite.
pub fn solve(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Solution {
    reference(basis, nuclei, electrons, iterations).solution
}

pub(crate) struct Reference {
    pub solution: Solution,
    pub coefficients: Matrix,
    pub eri: Eri,
    pub converged: bool,
}

/// An uncontracted basis's integrals, assembled and then solved.
pub(crate) fn reference(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Reference {
    roothaan(&assemble(basis, nuclei), electrons, iterations)
}

/// Every integral the closed-shell loop needs, in whatever basis was asked for.
///
/// The loop below does not know what a primitive is: it is handed `S`, `T`, `V`, `H`, the ERI tensor and the
/// nuclear repulsion, and it solves. That is what lets a contracted basis ([`crate::contraction`]) reuse it
/// unchanged — the two basis kinds differ in how the integrals are assembled, not in what is done with them.
pub(crate) struct Integrals {
    pub s: Matrix,
    pub t: Matrix,
    pub v: Matrix,
    pub h: Matrix,
    pub eri: Eri,
    pub nuclear: f64,
    pub n: usize,
}

/// Assemble the integrals of an *uncontracted* basis: one primitive, one function.
///
/// A contracted basis assembles the same six quantities by summing over primitives inside each function; see
/// [`crate::contraction::assemble`].
#[allow(clippy::needless_range_loop)]
pub(crate) fn assemble(basis: &[Primitive], nuclei: &[([f64; 3], f64)]) -> Integrals {
    let n = basis.len();
    let mut s = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut t = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut v = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut h = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..=i {
            let ov = overlap(&basis[i], &basis[j]);
            let tk = kinetic(&basis[i], &basis[j]);
            let mut at = 0.0;
            for &(centre, charge) in nuclei {
                at += nuclear(&basis[i], &basis[j], charge, centre);
            }
            s[i][j] = ov;
            s[j][i] = ov;
            t[i][j] = tk;
            t[j][i] = tk;
            v[i][j] = at;
            v[j][i] = at;
            h[i][j] = tk + at;
            h[j][i] = tk + at;
        }
    }

    let mut nuclear_repulsion = 0.0;
    for a in 0..nuclei.len() {
        for b in 0..a {
            let mut distance2 = 0.0;
            for axis in 0..3 {
                let delta = nuclei[a].0[axis] - nuclei[b].0[axis];
                distance2 += delta * delta;
            }
            nuclear_repulsion += nuclei[a].1 * nuclei[b].1 / sqrt(distance2);
        }
    }

    let mut tensor = [[0.0; PAIRS]; PAIRS];
    for i in 0..n {
        for j in 0..=i {
            for k in 0..n {
                for l in 0..=k {
                    let value = eri(&basis[i], &basis[j], &basis[k], &basis[l]);
                    tensor[pair_index(i, j)][pair_index(k, l)] = value;
                    tensor[pair_index(k, l)][pair_index(i, j)] = value;
                }
            }
        }
    }

    Integrals {
        s,
        t,
        v,
        h,
        eri: tensor,
        nuclear: nuclear_repulsion,
        n,
    }
}

/// The closed-shell Roothaan loop over already-assembled integrals.
///
/// # Panics
///
/// If `n` is zero or above [`MAX_FUNCTIONS`], or if `electrons` is odd or does not fit `n` closed shells.
#[allow(clippy::needless_range_loop)]
pub(crate) fn roothaan(integrals: &Integrals, electrons: usize, iterations: usize) -> Reference {
    let n = integrals.n;
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    assert!(electrons % 2 == 0, "closed shells only, got {}", electrons);
    let occupied = electrons / 2;
    assert!(
        (1..=n).contains(&occupied),
        "occupation {} in a basis of {}",
        electrons,
        n
    );

    // By reference: `Integrals` carries a 120×120 ERI tensor and copying it would move a hundred kilobytes
    // per call.
    let s = &integrals.s;
    let t = &integrals.t;
    let v = &integrals.v;
    let h = &integrals.h;
    let tensor = &integrals.eri;
    let nuclear_repulsion = integrals.nuclear;

    let x = orthonormaliser(s, n);
    let mut density = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut converged = false;
    let mut used = 0;
    for iteration in 0..iterations {
        let current = fock(tensor, h, &density, n);
        let (_, c) = solve_generalised(&current, &x, n);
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
        if iteration > 0 {
            for i in 0..n {
                for j in 0..n {
                    next[i][j] = MIX * next[i][j] + (1.0 - MIX) * density[i][j];
                }
            }
        }
        density = next;
        used = iteration as u32 + 1;
        if change < CONVERGED {
            converged = true;
            break;
        }
    }

    let final_fock = fock(tensor, h, &density, n);
    let mut one = 0.0;
    let mut two = 0.0;
    let mut kin = 0.0;
    let mut attr = 0.0;
    for i in 0..n {
        for j in 0..n {
            one += density[i][j] * h[i][j];
            two += density[i][j] * final_fock[i][j];
            kin += density[i][j] * t[i][j];
            attr += density[i][j] * v[i][j];
        }
    }
    let energy = total(h, &final_fock, &density, n) + nuclear_repulsion;

    let mut idempotency = 0.0;
    for i in 0..n {
        for j in 0..n {
            let mut acc = 0.0;
            for k in 0..n {
                for l in 0..n {
                    acc += density[i][k] * s[k][l] * density[l][j];
                }
            }
            let deviation = fabs(acc - 2.0 * density[i][j]);
            if deviation > idempotency {
                idempotency = deviation;
            }
        }
    }

    let (eigenvalues, coefficients) = solve_generalised(&final_fock, &x, n);
    let solution = Solution {
        energy,
        iterations: used,
        idempotency,
        stationarity: stationarity(&final_fock, &density, s, n),
        kinetic: kin,
        attraction: attr,
        repulsion: 0.5 * (two - one),
        nuclear: nuclear_repulsion,
        eigenvalues,
        occupied,
    };
    Reference {
        solution,
        coefficients,
        // The one place the tensor is copied out: the caller (MP2) needs it after the loop, and there is nowhere
        // else for it to live.
        eri: *tensor,
        converged,
    }
}

#[cfg(test)]
mod tests;
