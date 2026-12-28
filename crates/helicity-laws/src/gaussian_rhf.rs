//! Closed-shell RHF over the Gaussian basis — B3.11c, where a basis becomes a calculation.
//!
//! Everything before this rung was a *basis*: [`crate::gaussian`] integrates, and B3.11a and B3.11b gated the
//! integrals against quadrature. A basis that is only gated is machinery. This is the first thing it computes
//! that a published number can be held against, and the comparison is the old one — the Hartree–Fock limit of an
//! atom.
//!
//! ## What the loop is, and what it is not
//!
//! Roothaan's equations `F C = S C ε` with `F = H + J − ½K`, density `P = 2 C_occ C_occᵀ`, and Pulay's
//! extrapolation between iterations: six Fock matrices kept beside the stationarity residuals that produced them,
//! the `c` minimising `|Σ c_i e_i|` subject to `Σ c_i = 1` applied to the *Fock* matrices, and a first guess that is
//! the core Hamiltonian rather than the zero matrix — a zero density has a zero error vector, and an extrapolation
//! cannot start from a direction that is identically nothing.
//!
//! Convergence needs both a settled density and `max|F P S − S P F| < 1e−9`. The second is not a consequence of the
//! first once steps are extrapolated: a blend can leave a density that moved by less than the threshold while the
//! residual is still large, and the first version of this loop reported He at −2.7499 Ha in two iterations for
//! exactly that reason.
//!
//! What the extrapolation is worth is measured, not claimed. Water in STO-3G goes from 71 iterations to **12** and in
//! 6-31G from 78 to **18**, with the energies unchanged to the last printed digit; helium's sixteen-function atom does
//! not improve at all (48 either way), because a one-orbital density makes the stored error vectors nearly collinear
//! and the small system nearly singular. And the wall clock this saves is small next to what it does not touch: on
//! this tree a gradient costs about twenty-five solves, so the gated files barely move, and the next performance
//! rung is integral reuse rather than a faster SCF.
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

use alloc::boxed::Box;
use helicity_dmath::{fabs, fmax, sqrt};

use crate::gaussian::{eri, kinetic, nuclear, overlap, Primitive};
use crate::rhf::{
    fock, fock_unrestricted, orthonormaliser, pair_index, solve_generalised, total, Eri, Matrix,
    MAX_FUNCTIONS,
};

/// Linear mixing of successive densities, used only until there is enough history to extrapolate. Stiff enough for
/// the gated atoms from a zero density.
pub(crate) const MIX: f64 = 0.5;

/// How many Fock matrices and error vectors Pulay's extrapolation keeps. Six is the usual depth: enough to resolve a
/// four-dimensional near-degeneracy without letting a stale direction from a bad early iterate vote.
pub(crate) const DIIS_DEPTH: usize = 6;

/// Density change below which the loop is called converged; the energies at this threshold are stable to 1e−12.
pub(crate) const CONVERGED: f64 = 1e-11;

/// Stationarity `max|F P S − S P F|` the loop must also reach. With plain mixing a settled density implies it; with
/// extrapolation it does not, so it is a second condition rather than a consequence.
pub(crate) const STATIONARY: f64 = 1e-9;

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
pub(crate) fn stationarity(fock: &Matrix, density: &Matrix, s: &Matrix, n: usize) -> f64 {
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

/// [`solve`] with effective core potentials on the uncontracted surface: `nuclei` carry reduced charges at
/// ECP centres and `ecps` seat the potentials, as in [`crate::contraction::solve_ecp`].
///
/// # Panics
///
/// As [`solve`], and as [`crate::ecp::matrix_element`].
pub fn solve_ecp(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    ecps: &[([f64; 3], crate::ecp::Ecp)],
    electrons: usize,
    iterations: usize,
) -> Solution {
    reference_ecp(basis, nuclei, ecps, electrons, iterations).solution
}

pub struct Reference {
    pub solution: Solution,
    pub coefficients: Matrix,
    /// Whether the walk that produced this reference held unequal spin counts (`walk_polarized`). The
    /// closed-shell instruments refuse such a reference outright: the coefficients above are the alpha
    /// columns only, and a singlet TDA that read them as a paired density would produce numbers about
    /// nothing instead of stopping.
    pub spin_polarized: bool,
    /// Boxed, never a stack local: at twenty-seven functions the packed tensor is 1.1 MB, and a caller
    /// three frames deep holding three of them would blow a test thread's stack. (See the contraction
    /// module's own history: the walk used to assemble whole integrals in nested frames and paid for it.)
    pub eri: Box<Eri>,
    pub converged: bool,
}

/// An uncontracted basis's integrals, assembled and then solved.
pub(crate) fn reference(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Reference {
    reference_inner(basis, nuclei, &[], electrons, iterations)
}

/// [`reference`] with ECP terms in the assembled core Hamiltonian.
pub(crate) fn reference_ecp(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    ecps: &[([f64; 3], crate::ecp::Ecp)],
    electrons: usize,
    iterations: usize,
) -> Reference {
    reference_inner(basis, nuclei, ecps, electrons, iterations)
}

fn reference_inner(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    ecps: &[([f64; 3], crate::ecp::Ecp)],
    electrons: usize,
    iterations: usize,
) -> Reference {
    // The seed builder speaks `Function`, and a one-primitive contraction *is* the primitive bit-for-bit
    // (`Function::new` leaves the no-op contraction alone), so the uncontracted path seeds exactly as the
    // contracted one does.
    let mut wrapped =
        [crate::contraction::Function::new(&[Primitive::s([0.0; 3], 1.0)], &[1.0]); MAX_FUNCTIONS];
    assert!(
        basis.len() <= MAX_FUNCTIONS,
        "the uncontracted surface carries {} functions; {} were asked",
        MAX_FUNCTIONS,
        basis.len()
    );
    for (slot, primitive) in basis.iter().enumerate() {
        wrapped[slot] = crate::contraction::Function::new(&[*primitive], &[1.0]);
    }
    let seed = crate::contraction::superposed_atomic_density(&wrapped[..basis.len()], nuclei);
    roothaan(
        &assemble_ecp(basis, nuclei, ecps),
        electrons,
        iterations,
        seed.as_ref(),
    )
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
    /// Boxed for the same reason [`Reference`]'s is: `assemble` builds this in the box and the walks
    /// borrow it, so no frame ever carries 1.1 MB of stack at twenty-seven functions.
    pub eri: Box<Eri>,
    pub nuclear: f64,
    pub n: usize,
}

/// Assemble the integrals of an *uncontracted* basis: one primitive, one function.
///
/// A contracted basis assembles the same six quantities by summing over primitives inside each function; see
/// [`crate::contraction::assemble`].
/// [`assemble`] with ECP terms added to the one-electron attractions; `nuclei` charges are the reduced
/// charges at ECP centres, as in [`crate::contraction::solve_ecp`].
#[allow(clippy::needless_range_loop)]
pub(crate) fn assemble_ecp(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    ecps: &[([f64; 3], crate::ecp::Ecp)],
) -> Integrals {
    assemble_with_ecp(basis, nuclei, ecps)
}

#[allow(clippy::needless_range_loop)]
fn assemble_with_ecp(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    ecps: &[([f64; 3], crate::ecp::Ecp)],
) -> Integrals {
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
            for &(centre, ecp) in ecps {
                at += crate::ecp::matrix_element(&basis[i], &basis[j], &ecp, centre);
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

    #[cfg(test)]
    rebuild_trace::one_electron();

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

    let mut tensor: Box<Eri> = crate::rhf::zeroed_box();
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

    #[cfg(test)]
    rebuild_trace::eri();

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

/// `F P S − S P F`: the residual DIIS extrapolates on, and the reason it is this matrix rather than `F P − P F`.
///
/// In a non-orthonormal basis a converged reference satisfies `F P S = S P F`; the orthonormal-looking `[F, P]` is
/// of order 0.3 at a perfect fixed point here, because `P` is not idempotent until it is multiplied by `S`. Using
/// the wrong one makes every error vector large and dominated by `S` rather than by the iteration.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions, not iterator positions
pub(crate) fn residual(f: &Matrix, p: &Matrix, s: &Matrix, n: usize) -> Matrix {
    let mut fps = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut spf = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            let mut left = 0.0;
            let mut right = 0.0;
            for k in 0..n {
                for l in 0..n {
                    left += f[i][k] * p[k][l] * s[l][j];
                    right += s[i][k] * p[k][l] * f[l][j];
                }
            }
            fps[i][j] = left;
            spf[i][j] = right;
        }
    }
    let mut error = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            error[i][j] = fps[i][j] - spf[i][j];
        }
    }
    error
}

/// Pulay's coefficients: the `c` that minimises `|Σ c_i e_i|` subject to `Σ c_i = 1`, applied to the Fock matrices.
///
/// `None` when the small system is singular or when the coefficients sum to something large in absolute value —
/// a blend that leans on a direction with a negative weight of ten is a symptom, and the loop is better off
/// taking the damped step it would have taken without any of this.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions, not iterator positions
pub(crate) fn extrapolate(
    focks: &[Matrix; DIIS_DEPTH],
    errors: &[Matrix; DIIS_DEPTH],
    history: usize,
    n: usize,
) -> Option<Matrix> {
    let m = history;
    let mut system = [[0.0f64; DIIS_DEPTH + 1]; DIIS_DEPTH + 1];
    for i in 0..m {
        for j in 0..m {
            let mut acc = 0.0;
            for k in 0..n {
                for l in 0..n {
                    acc += errors[i][k][l] * errors[j][k][l];
                }
            }
            system[i][j] = acc;
        }
        system[i][m] = 1.0;
        system[m][i] = 1.0;
    }
    let mut solution = [0.0f64; DIIS_DEPTH + 1];
    solution[m] = 1.0;
    if !solve_small(&mut system, &mut solution, m + 1) {
        return None;
    }
    let mut weight = 0.0;
    for value in solution.iter().take(m) {
        weight += fabs(*value);
    }
    if weight > 8.0 {
        return None;
    }
    let mut blended = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..m {
        for k in 0..n {
            for l in 0..n {
                blended[k][l] += solution[i] * focks[i][k][l];
            }
        }
    }
    Some(blended)
}

/// Gaussian elimination with partial pivoting on the `(m+1)×(m+1)` DIIS system. `false` if a pivot vanishes.
#[allow(clippy::needless_range_loop)] // the indices are matrix positions, not iterator positions
fn solve_small(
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

/// The spin-polarized open-shell atom over already-assembled integrals: one nucleus, the Hund rule.
///
/// Each iteration's eigenvalues are filled ascending, two electrons per orbital's capacity, with a
/// degenerate group's electrons **Hund-allocated**: the first `min(e, g)` members take an alpha electron
/// each before any member takes a beta one — nitrogen's 2p trio is 2p¹x 2p¹y 2p¹z, carbon's two 2p
/// electrons are two alphas, oxygen's fourth is the beta opposite 2p¹x. The walk is the closed-shell
/// loop twice: two densities, two Fock matrices — Coulomb from both spins, exchange only with the
/// matching spin density, which is exactly [`fock_unrestricted`](crate::rhf::fock_unrestricted)'s
/// contract — one Pulay history per spin, and the same convergence pair taken over both spins at once.
/// This is the proper Hartree–Fock atom: a single electron carries no self-interaction, unlike any
/// fractional-occupation reading of the multiplet average (which puts a spurious ¼J on every
/// singly-occupied orbital and would land the H atom above its exact one-electron energy). That is what
/// makes the atomization rows physically honest — the measured dissociation energies printed beside the
/// gates sit in the right direction, because Hartree–Fock under-binds: correlation favours the molecule's
/// pairs over the separated atoms.
///
/// The energy is `½ Σ_σ tr[D_σ(H + F_σ)]`, which [`total`](crate::rhf::total) already is per spin; the
/// idempotency metric is the closed-shell statement per spin (`|D_σ S D_σ − D_σ|` — the spin densities
/// are occupation projectors with eigenvalues in {0, 1}, so the closed-shell `|P S P − 2P|` carries no
/// factor of two here).
///
/// # Panics
///
/// If `n` is zero or above [`MAX_FUNCTIONS`], or if `electrons` exceeds twice the basis size.
#[allow(clippy::needless_range_loop)]
pub(crate) fn roothaan_polarized(
    integrals: &Integrals,
    electrons: usize,
    iterations: usize,
) -> Reference {
    #[cfg(test)]
    rebuild_trace::scf();
    let n = integrals.n;
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    assert!(
        (1..=2 * n).contains(&electrons),
        "occupation {} in a basis of {}",
        electrons,
        n
    );

    // The Hund counts are a property of the atom's shell structure, read once off the core Hamiltonian:
    // at a single centre the core Hamiltonian is exactly spherical, so its degenerate groups are the
    // shells themselves (1s, 2s, the 2p trio, …), which is what the Hund rule needs. Reading them off the
    // *self-consistent* Fock instead would be a trap: a spin density that has already broken the atom's
    // symmetry splits its own degenerate shell into singletons, the group pass then pairs those
    // singletons, and the walk holds a spin=0 solution that is stationary but not the Hund ground state
    // (oxygen: 4α/4β at −73.7567 against the true 5α/3β at −73.8042 in STO-3G). A *molecule* must not use
    // this route at all — its core-Hamiltonian ordering is not its Aufbau ordering (O₂'s core guess puts
    // σg(2p) above the πu pair, so a Hund pass over core groups pairs the wrong shell and misses the
    // triplet's 9α/7β) — which is what [`roothaan_polarized_explicit`] is for: the caller states the
    // multiplicities, from the molecule's spectroscopic term, and the walk holds them fixed.
    let (core_eps, _) = solve_generalised(
        &integrals.h,
        &orthonormaliser(&integrals.s, integrals.n),
        integrals.n,
    );
    let (n_alpha, n_beta) = {
        let mut alphas = 0usize;
        let mut betas = 0usize;
        let mut remaining = electrons;
        let mut at = 0usize;
        while at < integrals.n && remaining > 0 {
            let mut group = 1usize;
            while at + group < integrals.n && core_eps[at + group] - core_eps[at] < 1e-8 {
                group += 1;
            }
            let e = if remaining < 2 * group {
                remaining
            } else {
                2 * group
            };
            let counted = if e < group { e } else { group };
            alphas += counted;
            betas += e - counted;
            remaining -= e;
            at += group;
        }
        (alphas, betas)
    };
    let (reference, _, _) = walk_polarized(integrals, n_alpha, n_beta, iterations, None);
    reference
}

/// The spin-polarized walk with **stated** multiplicities — the open-shell *molecule* entry ([`solve_atom`]
/// [`crate::contraction::solve_atom`]'s atoms go through [`roothaan_polarized`]'s Hund counting instead).
///
/// The triplet ground term of O₂ wants 9α/7β and no reading of a molecular core Hamiltonian should be
/// trusted to produce it (see [`roothaan_polarized`]'s comment); the spectroscopic term is the source of
/// truth, the walk holds the counts fixed for every iteration, each spin fills its own ascending
/// eigenvalues, and everything else — the Fock contract, the Pulay histories, the convergence pair, the
/// energy and its decomposition — is the atom walk's.
///
/// # Panics
///
/// If `n` is zero or above [`MAX_FUNCTIONS`], if either count is zero... no — if the counts do not fit
/// `n` functions or if `n_alpha + n_beta` is zero or exceeds twice the basis size.
#[allow(clippy::needless_range_loop)]
pub(crate) fn roothaan_polarized_explicit(
    integrals: &Integrals,
    n_alpha: usize,
    n_beta: usize,
    iterations: usize,
    seed: Option<&Matrix>,
) -> Reference {
    #[cfg(test)]
    rebuild_trace::scf();
    let n = integrals.n;
    assert!((1..=MAX_FUNCTIONS).contains(&n), "basis size {}", n);
    assert!(
        n_alpha + n_beta <= 2 * n && n_alpha >= n_beta && n_beta >= 1,
        "spin counts {}α/{}β in a basis of {}",
        n_alpha,
        n_beta,
        n
    );
    let (reference, _, _) = walk_polarized(integrals, n_alpha, n_beta, iterations, seed);
    reference
}

/// [`roothaan_polarized_explicit`] with the beta spin kept: the coefficients and orbital energies the
/// unrestricted gradient's weighted matrix needs alongside alpha's. Same counts, same walk, same solution —
/// the beta columns are simply not discarded.
pub(crate) fn roothaan_polarized_explicit_with_beta(
    integrals: &Integrals,
    n_alpha: usize,
    n_beta: usize,
    iterations: usize,
    seed: Option<&Matrix>,
) -> (Reference, Matrix, [f64; MAX_FUNCTIONS]) {
    walk_polarized(integrals, n_alpha, n_beta, iterations, seed)
}

/// The shared spin-polarized loop body: fixed per-spin counts, everything else the closed-shell walk's.
#[allow(clippy::needless_range_loop)]
fn walk_polarized(
    integrals: &Integrals,
    n_alpha: usize,
    n_beta: usize,
    iterations: usize,
    seed: Option<&Matrix>,
) -> (Reference, Matrix, [f64; MAX_FUNCTIONS]) {
    let n = integrals.n;

    // By reference: `Integrals` carries the packed ERI tensor and copying it would move a quarter
    // megabyte per call.
    let s = &integrals.s;
    let t = &integrals.t;
    let v = &integrals.v;
    let h = &integrals.h;
    let tensor: &Eri = &integrals.eri;
    let nuclear_repulsion = integrals.nuclear;

    let x = orthonormaliser(s, n);
    let mut density_alpha = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut density_beta = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    let mut current_alpha = *h;
    let mut current_beta = *h;
    // The starting densities, when a superposed-atomic seed is available: half the atomic density to each
    // spin. The total is what the seed carries — the walk's own occupation projector fixes each spin's
    // counts from the first orbital build — so the first Fock matrices are the seed density's, exactly the
    // closed-shell walk's seeding. The molecule's core guess is worse than a bad start here: it mis-orders
    // and miscounts (O₂'s σg(2p) lands above the πu pair), and a walk that starts from it enters a root
    // 0.37 Ha above the triplet. Without a seed the first guess is the core Hamiltonian for both spins —
    // the atom entries keep that: a spherical core's ordering is already the Hund fill.
    if let Some(seed) = seed {
        for p in 0..n {
            for q in 0..n {
                density_alpha[p][q] = 0.5 * seed[p][q];
                density_beta[p][q] = 0.5 * seed[p][q];
            }
        }
        let mut summed = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for p in 0..n {
            for q in 0..n {
                summed[p][q] = seed[p][q];
            }
        }
        current_alpha = fock_unrestricted(tensor, h, &summed, &density_alpha, n);
        current_beta = fock_unrestricted(tensor, h, &summed, &density_beta, n);
    }
    const DEPTH: usize = DIIS_DEPTH;
    let mut focks_alpha: [Matrix; DEPTH] = [[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; DEPTH];
    let mut errors_alpha: [Matrix; DEPTH] = [[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; DEPTH];
    let mut focks_beta: [Matrix; DEPTH] = [[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; DEPTH];
    let mut errors_beta: [Matrix; DEPTH] = [[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; DEPTH];
    let mut history = 0usize;
    let mut converged = false;
    let mut used = 0;
    let mut extrapolated = false;
    for iteration in 0..iterations {
        let (_, c_alpha) = solve_generalised(&current_alpha, &x, n);
        let (_, c_beta) = solve_generalised(&current_beta, &x, n);
        // Each spin fills its own ascending eigenvalues strictly, one electron per orbital, under the
        // fixed Hund counts: the two Fock matrices need not share an ordering once a spin density breaks
        // the atom's symmetry — oxygen's beta 2p¹x lifts its own trio, so the beta electron belongs on
        // *beta's* lowest p orbital, not on whichever member happens to sort first for alpha.
        let mut occupations_alpha = [0.0; MAX_FUNCTIONS];
        let mut occupations_beta = [0.0; MAX_FUNCTIONS];
        for slot in occupations_alpha.iter_mut().take(n_alpha) {
            *slot = 1.0;
        }
        for slot in occupations_beta.iter_mut().take(n_beta) {
            *slot = 1.0;
        }
        let mut next_alpha = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        let mut next_beta = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..n {
            for j in 0..n {
                let mut acc = 0.0;
                for (o, &weight) in occupations_alpha.iter().enumerate().take(n) {
                    if weight != 0.0 {
                        acc += weight * c_alpha[i][o] * c_alpha[j][o];
                    }
                }
                next_alpha[i][j] = acc;
                let mut acc = 0.0;
                for (o, &weight) in occupations_beta.iter().enumerate().take(n) {
                    if weight != 0.0 {
                        acc += weight * c_beta[i][o] * c_beta[j][o];
                    }
                }
                next_beta[i][j] = acc;
            }
        }
        let mut change = 0.0;
        for i in 0..n {
            for j in 0..n {
                let delta = fabs(next_alpha[i][j] - density_alpha[i][j]);
                if delta > change {
                    change = delta;
                }
                let delta = fabs(next_beta[i][j] - density_beta[i][j]);
                if delta > change {
                    change = delta;
                }
            }
        }
        // The closed-shell damping policy verbatim, applied to each spin density: never on an
        // extrapolated step or the first one, MIX otherwise.
        if iteration > 0 && !extrapolated {
            for i in 0..n {
                for j in 0..n {
                    next_alpha[i][j] = MIX * next_alpha[i][j] + (1.0 - MIX) * density_alpha[i][j];
                    next_beta[i][j] = MIX * next_beta[i][j] + (1.0 - MIX) * density_beta[i][j];
                }
            }
        }
        density_alpha = next_alpha;
        density_beta = next_beta;
        let mut total_density = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for i in 0..n {
            for j in 0..n {
                total_density[i][j] = density_alpha[i][j] + density_beta[i][j];
            }
        }
        let built_alpha = fock_unrestricted(tensor, h, &total_density, &density_alpha, n);
        let built_beta = fock_unrestricted(tensor, h, &total_density, &density_beta, n);
        let error_alpha = residual(&built_alpha, &density_alpha, s, n);
        let error_beta = residual(&built_beta, &density_beta, s, n);
        if history < DEPTH {
            focks_alpha[history] = built_alpha;
            errors_alpha[history] = error_alpha;
            focks_beta[history] = built_beta;
            errors_beta[history] = error_beta;
            history += 1;
        } else {
            for slot in 1..DEPTH {
                focks_alpha[slot - 1] = focks_alpha[slot];
                errors_alpha[slot - 1] = errors_alpha[slot];
                focks_beta[slot - 1] = focks_beta[slot];
                errors_beta[slot - 1] = errors_beta[slot];
            }
            focks_alpha[DEPTH - 1] = built_alpha;
            errors_alpha[DEPTH - 1] = error_alpha;
            focks_beta[DEPTH - 1] = built_beta;
            errors_beta[DEPTH - 1] = error_beta;
        }
        used = iteration as u32 + 1;
        if change < CONVERGED
            && stationarity(&built_alpha, &density_alpha, s, n) < STATIONARY
            && stationarity(&built_beta, &density_beta, s, n) < STATIONARY
        {
            converged = true;
            break;
        }
        current_alpha = built_alpha;
        current_beta = built_beta;
        extrapolated = false;
        if history >= 3 {
            if let Some(blend) = extrapolate(&focks_alpha, &errors_alpha, history, n) {
                current_alpha = blend;
                extrapolated = true;
            }
            if let Some(blend) = extrapolate(&focks_beta, &errors_beta, history, n) {
                current_beta = blend;
                extrapolated = true;
            }
        }
    }

    let mut summed = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for i in 0..n {
        for j in 0..n {
            summed[i][j] = density_alpha[i][j] + density_beta[i][j];
        }
    }
    let final_alpha = fock_unrestricted(tensor, h, &summed, &density_alpha, n);
    let final_beta = fock_unrestricted(tensor, h, &summed, &density_beta, n);
    let energy = total(h, &final_alpha, &density_alpha, n)
        + total(h, &final_beta, &density_beta, n)
        + nuclear_repulsion;
    let mut one = 0.0;
    let mut two = 0.0;
    let mut kin = 0.0;
    let mut attr = 0.0;
    for i in 0..n {
        for j in 0..n {
            one += summed[i][j] * h[i][j];
            two += density_alpha[i][j] * final_alpha[i][j] + density_beta[i][j] * final_beta[i][j];
            kin += summed[i][j] * t[i][j];
            attr += summed[i][j] * v[i][j];
        }
    }

    // Per-spin occupation projectors: `D_σ S D_σ` must return `D_σ` — the closed-shell metric with no
    // factor of two, because the spin densities' eigenvalues are the occupations themselves.
    let mut idempotency = 0.0;
    for spin in [&density_alpha, &density_beta] {
        for i in 0..n {
            for j in 0..n {
                let mut acc = 0.0;
                for k in 0..n {
                    for l in 0..n {
                        acc += spin[i][k] * s[k][l] * spin[l][j];
                    }
                }
                let deviation = fabs(acc - spin[i][j]);
                if deviation > idempotency {
                    idempotency = deviation;
                }
            }
        }
    }

    let (eigenvalues, coefficients) = solve_generalised(&final_alpha, &x, n);
    // The beta spin's own final solve: the reference keeps alpha's columns (the closed-shell callers read
    // one coefficient set), but the unrestricted gradient builds its weighted matrix from *both* spins'
    // orbitals and orbital energies, so the beta pair travels beside the reference.
    let (eigenvalues_beta, coefficients_beta) = solve_generalised(&final_beta, &x, n);
    let solution = Solution {
        energy,
        iterations: used,
        idempotency,
        stationarity: fmax(
            stationarity(&final_alpha, &density_alpha, s, n),
            stationarity(&final_beta, &density_beta, s, n),
        ),
        kinetic: kin,
        attraction: attr,
        repulsion: 0.5 * (two - one),
        nuclear: nuclear_repulsion,
        eigenvalues,
        occupied: n_alpha + n_beta,
    };
    let reference = Reference {
        solution,
        coefficients,
        spin_polarized: true,
        eri: integrals.eri.clone(),
        converged,
    };
    (reference, coefficients_beta, eigenvalues_beta)
}

/// The closed-shell Roothaan loop over already-assembled integrals.
///
/// `seed` is the starting density — [`superposed_atomic_density`](crate::contraction::superposed_atomic_density)
/// when the caller has the nuclei, `None` falling back to the core Hamiltonian. The seed is *not* counted as the
/// first iteration: the loop proper begins from the Fock matrix it builds, exactly as the core guess did, so
/// convergence bounds and iteration counts mean the same thing they always did.
///
/// # Panics
///
/// If `n` is zero or above [`MAX_FUNCTIONS`], or if `electrons` is odd or does not fit `n` closed shells.
#[allow(clippy::needless_range_loop)]
pub(crate) fn roothaan(
    integrals: &Integrals,
    electrons: usize,
    iterations: usize,
    seed: Option<&Matrix>,
) -> Reference {
    #[cfg(test)]
    rebuild_trace::scf();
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
    let tensor: &Eri = &integrals.eri;
    let nuclear_repulsion = integrals.nuclear;

    let x = orthonormaliser(s, n);
    let mut density = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    // The starting density, when a superposed-atomic one is available; the first Fock matrix is built from it and
    // the walk proper begins there. Without one the first guess is the core Hamiltonian rather than the zero
    // matrix: a zero density has a zero error vector, and Pulay's extrapolation cannot start from a direction that
    // is identically nothing.
    if let Some(seed) = seed {
        density.copy_from_slice(seed);
    }
    let mut current = if seed.is_some() {
        // The seeded walk begins from the Fock matrix of the atomic density — solving the bare core
        // Hamiltonian instead would discard the seed on the first orbital build, and with it the whole
        // point of carrying one.
        fock(tensor, h, &density, n)
    } else {
        *h
    };
    // Pulay's history: each Fock matrix beside the residual it produced. Both are kept because the extrapolation is
    // a blend of *Fock matrices* whose coefficients come from the *errors*, and the two are not interchangeable.
    let mut focks: [Matrix; DIIS_DEPTH] = [[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; DIIS_DEPTH];
    let mut errors: [Matrix; DIIS_DEPTH] = [[[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS]; DIIS_DEPTH];
    let mut history = 0usize;
    let mut converged = false;
    let mut used = 0;
    let mut extrapolated = false;
    for iteration in 0..iterations {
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
        // Damped mixing for every step that was not itself extrapolated, and never on the first step: blending an
        // orbital set back against the guess is half a step wasted, and halving a Pulay step would throw away what
        // the extrapolation was for. A seeded walk damps *never*: the atomic density is already in the right
        // basin, and halving every correction against it quadruples the iteration count where it matters (water,
        // STO-3G: fifty damped steps against ten undamped) while the extrapolation carries the walk alone. The
        // damping stays on the core-guess fallback, where the first steps are the wild ones.
        if iteration > 0 && !extrapolated && seed.is_none() {
            for i in 0..n {
                for j in 0..n {
                    next[i][j] = MIX * next[i][j] + (1.0 - MIX) * density[i][j];
                }
            }
        }
        density = next;
        let built = fock(tensor, h, &density, n);
        let error = residual(&built, &density, s, n);
        if history < DIIS_DEPTH {
            focks[history] = built;
            errors[history] = error;
            history += 1;
        } else {
            for slot in 1..DIIS_DEPTH {
                focks[slot - 1] = focks[slot];
                errors[slot - 1] = errors[slot];
            }
            focks[DIIS_DEPTH - 1] = built;
            errors[DIIS_DEPTH - 1] = error;
        }
        used = iteration as u32 + 1;
        // Two conditions, and the second is why the first cannot be trusted alone: extrapolation can leave a density
        // that moved by less than the threshold while the residual is still large, which is a stalled iterate and not
        // a converged one. The early version of this loop reported He at −2.7499 in two iterations precisely so.
        if change < CONVERGED && stationarity(&built, &density, s, n) < STATIONARY {
            converged = true;
            break;
        }
        // From the third iterate on, diagonalise the extrapolated matrix; fall back to the one the density produced
        // whenever the small system refuses to solve, which is what keeps a bad early history from becoming a step
        // nobody can explain.
        current = built;
        extrapolated = false;
        if history >= 3 {
            if let Some(blend) = extrapolate(&focks, &errors, history, n) {
                current = blend;
                extrapolated = true;
            }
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
        spin_polarized: false,
        // The one place the tensor is copied out: the caller (MP2) needs it after the loop, and there is nowhere
        // else for it to live.
        eri: integrals.eri.clone(),
        converged,
    }
}

#[cfg(test)]
mod tests;

// Thread-local so a concurrent test cannot contaminate a measurement.
#[cfg(test)]
pub(crate) mod rebuild_trace {
    extern crate std;

    // Slots: S, T, V, ERI, SCF; each snapshot is a cumulative count.
    pub(crate) type Counts = [usize; 5];
    std::thread_local! {
        static TRACE: core::cell::RefCell<Option<std::vec::Vec<Counts>>> = const {
            core::cell::RefCell::new(None)
        };
    }

    pub(crate) fn start() {
        TRACE.with(|trace| *trace.borrow_mut() = Some(std::vec![[0; 5]]));
    }

    pub(crate) fn finish() -> std::vec::Vec<Counts> {
        let mut snapshots = TRACE.with(|trace| trace.borrow_mut().take().expect("active trace"));
        for i in (1..snapshots.len()).rev() {
            for counter in 0..5 {
                snapshots[i][counter] -= snapshots[i - 1][counter];
            }
        }
        snapshots
    }

    fn record(slots: core::ops::Range<usize>) {
        TRACE.with(|trace| {
            if let Some(snapshots) = trace.borrow_mut().as_mut() {
                let counts = snapshots.last_mut().expect("one active snapshot");
                for slot in slots {
                    counts[slot] += 1;
                }
            }
        });
    }

    pub(crate) fn one_electron() {
        record(0..3);
    }

    pub(crate) fn eri() {
        record(3..4);
    }

    pub(crate) fn scf() {
        record(4..5);
    }

    pub(crate) fn next_step() {
        TRACE.with(|trace| {
            if let Some(snapshots) = trace.borrow_mut().as_mut() {
                let counts = *snapshots.last().expect("one active snapshot");
                snapshots.push(counts);
            }
        });
    }
}
