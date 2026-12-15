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
//! The linear algebra is not new. [`crate::rhf`] has had the symmetric orthonormaliser, the cyclic Jacobi
//! eigensolver and the generalised solve since B3.7, written for the spheroidal engine. Reusing them means the two
//! engines share exactly the part that has no chemistry in it.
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
    orthonormaliser, pair_index, solve_generalised, Eri, Matrix, MAX_FUNCTIONS, PAIRS,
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
#[allow(clippy::needless_range_loop)] // labels, not iterator positions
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

/// `F = H + Σ_λσ P_λσ [(μν|λσ) − ½(μλ|νσ)]`, symmetric by construction.
#[allow(clippy::needless_range_loop)] // labels, not iterator positions
fn fock(h: &Matrix, tensor: &Eri, density: &Matrix, n: usize) -> Matrix {
    let mut f = *h;
    for i in 0..n {
        for j in 0..=i {
            let mut acc = h[i][j];
            for k in 0..n {
                for l in 0..n {
                    let weight = density[k][l];
                    if weight == 0.0 {
                        continue;
                    }
                    acc += weight
                        * (tensor[pair_index(i, j)][pair_index(k, l)]
                            - 0.5 * tensor[pair_index(i, k)][pair_index(j, l)]);
                }
            }
            f[i][j] = acc;
            f[j][i] = acc;
        }
    }
    f
}

/// Run the closed-shell Roothaan loop for `electrons` electrons in `basis`, with nuclei at `(centre, charge)`.
///
/// # Panics
///
/// If the basis is empty or larger than [`MAX_FUNCTIONS`], if `electrons` is odd or exceeds twice the number of
/// functions, or if the overlap matrix is not positive definite.
#[allow(clippy::needless_range_loop)] // labels, not iterator positions
pub fn solve(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Solution {
    let n = basis.len();
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    assert!(electrons % 2 == 0, "closed shells only, got {}", electrons);
    let occupied = electrons / 2;
    assert!(
        (1..=n).contains(&occupied),
        "occupation {} in a basis of {}",
        electrons,
        n
    );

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

    let x = orthonormaliser(&s, n);
    let mut density = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut eigenvalues = [0.0; MAX_FUNCTIONS];
    let mut used = 0;
    for iteration in 0..iterations {
        let current = fock(&h, &tensor, &density, n);
        let (values, c) = solve_generalised(&current, &x, n);
        eigenvalues = values;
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
            break;
        }
    }

    let final_fock = fock(&h, &tensor, &density, n);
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
    let energy = 0.5 * (one + two) + nuclear_repulsion;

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

    Solution {
        energy,
        iterations: used,
        idempotency,
        stationarity: stationarity(&final_fock, &density, &s, n),
        kinetic: kin,
        attraction: attr,
        repulsion: 0.5 * (two - one),
        nuclear: nuclear_repulsion,
        eigenvalues,
        occupied,
    }
}

#[cfg(test)]
mod tests {
    use helicity_dmath::pow;

    use super::*;

    /// A basis under construction: fixed storage, because the crate is `no_std` and the tests keep its habits.
    #[derive(Clone, Copy)]
    struct Basis {
        functions: [Primitive; MAX_FUNCTIONS],
        used: usize,
    }

    impl Basis {
        fn new() -> Self {
            Self {
                functions: [Primitive::s([0.0, 0.0, 0.0], 1.0); MAX_FUNCTIONS],
                used: 0,
            }
        }

        fn s(mut self, centre: [f64; 3], alpha: f64) -> Self {
            self.functions[self.used] = Primitive::s(centre, alpha);
            self.used += 1;
            self
        }

        fn p(mut self, centre: [f64; 3], alpha: f64, axis: u8) -> Self {
            self.functions[self.used] = Primitive::p(centre, alpha, axis);
            self.used += 1;
            self
        }

        fn slice(&self) -> &[Primitive] {
            &self.functions[..self.used]
        }
    }

    /// An even-tempered `s` basis `a·b^i`: no basis-set data, and so no licence question.
    fn even_tempered(count: usize, a: f64, b: f64, centre: [f64; 3]) -> Basis {
        let mut basis = Basis::new();
        for i in 0..count {
            basis = basis.s(centre, a * pow(b, i as f64));
        }
        basis
    }

    fn atom(charge: f64) -> [([f64; 3], f64); 1] {
        [([0.0, 0.0, 0.0], charge)]
    }

    /// The three atoms whose Hartree–Fock limits are published and reachable with `s` functions: He, Li⁺, Be.
    ///
    /// The limits are `−2.861 680 0`, `−7.236 415 2` and `−14.573 023`. The residues measured here are 5.5e−7,
    /// 3.2e−6 and 5.3e−5 Ha — *basis incompleteness*, since a larger even-tempered set keeps shrinking them — so
    /// the gate is 1e−4 rather than the 1e−11 the SCF itself reaches. A solution below the limit would violate the
    /// variational principle and is checked for separately.
    #[test]
    fn the_hartree_fock_limits_are_reached() {
        let cases = [
            ("He", 2.0, 1, 0.10, -2.861_680_0),
            ("Li+", 3.0, 1, 0.10, -7.236_415_2),
            ("Be", 4.0, 2, 0.03, -14.573_023),
        ];
        for (label, charge, occupied, a, limit) in cases {
            let basis = even_tempered(16, a, 2.3, [0.0, 0.0, 0.0]);
            let solution = solve(basis.slice(), &atom(charge), 2 * occupied, 300);
            let gap = fabs(solution.energy - limit);
            assert!(
                gap < 1e-4,
                "{}: {} vs limit {}, gap {:.1e}",
                label,
                solution.energy,
                limit,
                gap
            );
            assert!(
                solution.energy >= limit,
                "{} fell below the Hartree-Fock limit: {} < {}",
                label,
                solution.energy,
                limit
            );
        }
    }

    /// A converged SCF is a stationary point of the energy and its density is idempotent. Both are exact
    /// statements about the reported solution, so both are checked on the Fock matrix rebuilt from the reported
    /// density — the distinction this file got wrong first, reporting an energy that trailed its own density.
    #[test]
    fn the_solution_is_a_stationary_point() {
        let basis = even_tempered(12, 0.10, 2.3, [0.0, 0.0, 0.0]);
        let solution = solve(basis.slice(), &atom(2.0), 2, 300);
        assert!(
            solution.stationarity < 1e-9,
            "stationarity {:.2e} after {} iterations",
            solution.stationarity,
            solution.iterations
        );
        assert!(
            solution.idempotency < 1e-10,
            "idempotency {:.2e}",
            solution.idempotency
        );
        assert!(
            solution.energy < -2.86,
            "the helium energy is {}",
            solution.energy
        );
        // the energy is consistent with its parts, which catches a matrix used in one place and not another
        let parts = solution.kinetic + solution.attraction + solution.repulsion + solution.nuclear;
        assert!(
            fabs(parts - solution.energy) < 1e-10,
            "{} vs its parts {}",
            solution.energy,
            parts
        );
        assert!(solution.kinetic > 0.0 && solution.attraction < 0.0);
        assert!(solution.repulsion > 0.0 && fabs(solution.nuclear) < 1e-15);
        // the orbital energies ascend, and the occupied one is the lower
        assert!(solution.eigenvalues[0] < solution.eigenvalues[1]);
        assert!(solution.eigenvalues[0] < 0.0);
    }

    /// Parity: `p` functions cannot change the energy of an atom whose occupied space is `s`-only. Every integral
    /// coupling `s` to `p` vanishes by parity, so the `F_sp` block stays exactly zero and the two calculations
    /// agree to rounding — measured 1.1e−14, the last bits of two sums and not a physical residue.
    ///
    /// The basis is deliberately small. The identity does not depend on its size, and the angular two-electron
    /// integrals are the expensive ones in an unoptimised test build: sixteen functions with nine `p` on one centre
    /// cost 18 496 quadruples of the dearest kind — the largest single cost this file could add to CI, for a gate
    /// that seven functions state just as well. Beryllium with four `s` functions is nowhere near converged, and that is the
    /// point: the gate is an identity, not an accuracy claim.
    #[test]
    fn parity_keeps_p_functions_out_of_an_s_only_atom() {
        let plain = even_tempered(4, 0.05, 2.3, [0.0, 0.0, 0.0]);
        let mut extended = plain;
        for axis in 0..3u8 {
            extended = extended.p([0.0, 0.0, 0.0], 0.9, axis);
        }
        let s_only = solve(plain.slice(), &atom(4.0), 4, 300);
        let with_p = solve(extended.slice(), &atom(4.0), 4, 300);
        assert!(
            fabs(with_p.energy - s_only.energy) < 1e-13,
            "p functions moved an s-only atom: {} vs {}",
            with_p.energy,
            s_only.energy
        );
    }

    /// Two centres. The variational principle in the form that needs no basis-set data: the energy must never go
    /// below the H₂ Hartree–Fock limit at `R = 1.4` bohr (`−1.1336`), and because each basis is a subset of the
    /// next it must fall monotonically towards it. Measured, as *total* energies with `1/R = 0.714 285 7`:
    /// `−0.892 892`, `−1.046 378` and `−1.097 664` for two, three and four functions per centre. The last row is
    /// pinned, so a change in the two-centre integrals or in the occupation shows up as a number and not as a
    /// drift inside a tolerance.
    #[test]
    fn two_centres_converge_from_above() {
        let r = 1.4;
        let nuclei = [([0.0, 0.0, 0.0], 1.0), ([0.0, 0.0, r], 1.0)];
        let mut previous = 0.0;
        for count in 2..=4 {
            let mut basis = Basis::new();
            for &centre in &[[0.0, 0.0, 0.0], [0.0, 0.0, r]] {
                for i in 0..count {
                    basis = basis.s(centre, 0.10 * pow(2.3, i as f64));
                }
            }
            let solution = solve(basis.slice(), &nuclei, 2, 300);
            assert!(
                solution.energy < previous + 1e-9,
                "{} functions per centre gave {}, above the previous {}",
                count,
                solution.energy,
                previous
            );
            assert!(
                solution.energy > -1.1336,
                "{} functions per centre fell below the HF limit: {}",
                count,
                solution.energy
            );
            previous = solution.energy;
        }
        assert!(
            fabs(previous + 1.097_664_460_5) < 1e-7,
            "four functions per centre gave {}",
            previous
        );
    }

    /// The energy of a molecule may depend neither on which axis it lies along nor on where it is. A general
    /// rotation is not expressible in this basis — a rotated `p` function is not an axis-aligned one — so the
    /// rotation here is the exact axis permutation `z → x`, which permutes the same integrals rather than
    /// re-deriving them, plus an arbitrary translation. This is the test that catches a nucleus coordinate used
    /// where a separation was meant.
    #[test]
    fn the_energy_is_invariant_under_rotation_and_translation() {
        let r = 1.4;
        let place = |axis: usize, z: f64, shift: [f64; 3]| {
            let mut point = shift;
            point[axis] += z;
            point
        };
        let build = |axis: usize, shift: [f64; 3]| {
            let (left, right) = (place(axis, 0.0, shift), place(axis, r, shift));
            let mut basis = Basis::new();
            for centre in [left, right] {
                basis = basis
                    .s(centre, 0.7)
                    .s(centre, 2.0)
                    .p(centre, 1.4, axis as u8);
            }
            (basis, [(left, 1.0), (right, 1.0)])
        };
        let (along_z, nuclei_z) = build(2, [0.0, 0.0, 0.0]);
        let (along_x, nuclei_x) = build(0, [0.0, 0.0, 0.0]);
        let (moved, nuclei_moved) = build(2, [0.3, -0.2, 0.5]);
        let z = solve(along_z.slice(), &nuclei_z, 2, 300);
        let x = solve(along_x.slice(), &nuclei_x, 2, 300);
        let t = solve(moved.slice(), &nuclei_moved, 2, 300);
        assert!(z.energy < 0.0);
        assert!(
            fabs(x.energy - z.energy) < 1e-10,
            "axis moved the energy: {} vs {}",
            x.energy,
            z.energy
        );
        assert!(
            fabs(t.energy - z.energy) < 1e-10,
            "origin moved the energy: {} vs {}",
            t.energy,
            z.energy
        );
        // and the two-centre nuclear repulsion is 1/R, which the total energy is built on
        assert!(fabs(z.nuclear - 1.0 / r) < 1e-15);
    }
}
