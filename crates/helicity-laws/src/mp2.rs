//! Second-order electron correlation on top of the Hartree–Fock determinant — B3.4.
//!
//! [`crate::rhf`] ends with one determinant, and one determinant is above the exact non-relativistic energy by an
//! amount it cannot name: 0.042 Ha on helium, 0.094 on beryllium, and 0.283 on neon before an 83-term CI stops
//! finding more. That residue is *correlation*, the part of the Coulomb repulsion that a product of orbitals
//! cannot express, because each electron has to stay out of the other's way and a single product gives it no room
//! to.
//!
//! The cheapest correction that produces a number rather than a slogan is second-order Rayleigh–Schrödinger
//! perturbation theory. The reference is the converged Roothaan determinant, the perturbation is `V − (V)`, and
//! the only intermediate states that couple to a closed shell are *doubly* excited ones. For a closed shell the sum
//! collapses to
//!
//! ```text
//! E₂ = Σ_ij^occ Σ_ab^vir [2 (ia|jb) − (ib|ja)] (ia|jb) / (ε_i + ε_j − ε_a − ε_b)
//! ```
//!
//! and every object in it already exists: `(ia|jb)` is a four-index transform of the same pair-indexed table
//! [`crate::rhf`] builds for the Fock matrix, and `ε` is the orbital energy vector it returns. No new integral
//! class, no new quadrature, no new equation to solve — which is why this rung is cheap, and why it is worth
//! climbing before anything that needs a molecular geometry.
//!
//! ## The index trap, written down once
//!
//! The amplitude is `(ia|jb)` — *occupied in the first and third slots, virtual in the second and fourth*. It is
//! tempting to write `(ij|ab)`, which is the same integral with the pairs the other way round, and it is wrong:
//! `(ia|jb)` is the Hamiltonian matrix element between the reference determinant and the doubly excited one, and
//! `(ij|ab)` is not. The wrong pairing does not produce a small error either; on helium it inflates `E₂` by a
//! factor of twenty-one, and it does so while still returning a plausible-looking negative number. The clutter is
//! in the slot order, so the transform is written to make the slot order impossible to misread: `block` fills
//! `t[(i,a)][(j,b)]`, and the direct and the exchange term are both read out of that one array.
//!
//! ## What it costs
//!
//! The transform is two half-transforms over the pair table rather than four quarter-transforms over functions,
//! because the table is already pair-indexed and half the work is done before the first loop starts:
//! `occ·vir × PAIRS²` to reach `(ia|λσ)` and `(occ·vir)² × PAIRS` to finish. For neon that is 50 × 18 496 plus
//! 2 500 × 136 ≈ 1.3 million operations, less than a single SCF iteration — and the whole array it needs is
//! `64 × 136` doubles, 70 kB, because `occ·vir ≤ 64` for any basis this crate admits.
//!
//! ## What the numbers are, and how far they can be trusted
//!
//! | system | `E_HF` | `E₂` | share of the residue it leaves | `E_HF + E₂` against exact |
//! |---|---|---|---|---|
//! | He, 5 functions | −2.861 546 090 | −0.013 433 885 | 31.9 % of the 0.042 178 it leaves | 0.99 % high |
//! | Be, 6 functions | −14.572 082 921 | −0.015 214 973 | 16.0 % of the 0.095 273 it leaves | 0.55 % high |
//! | Ne, 15 functions | −128.543 074 467 | −0.155 212 224 | 54.1 % of what an 83-term CI reaches | 0.10 % high |
//!
//! The shares are not the method's accuracy, they are the *basis's*, and the beryllium row says so out loud: add a
//! single `2p` set to that same six-function basis and `E₂` goes from −0.015 215 to −0.036 550, 16 % to 38 %, with
//! the Hartree–Fock energy unchanged to nine digits because a `p` function cannot enter an `s`-only occupied set.
//! What the basis was missing was `2s² → 2p²`, which is where beryllium's correlation lives. Neon, which has a
//! real `p` shell to start from, recovers four times helium's correlation from ten virtual orbitals.
//!
//! The scale is fixed by a check rather than by taste: a three-function helium basis is small enough to
//! diagonalise exactly, and `second_order_stays_above_the_in_basis_exact_answer` does it over the fifteen
//! two-electron determinants. The in-basis answer is −2.877 445 against `E_HF` = −2.861 159; second order
//! recovers 78.3 % of that 0.0163 Ha and lands 0.0035 Ha *above* it, which is the direction a non-variational
//! theory is allowed to err in but is not obliged to. That is the test that separates "small because the basis is
//! small" from "wrong", and it is why the percentages above are reported with their basis attached.
//!
//! ## The same method at two centres, and the answer it is held to — B3.11d
//!
//! Everything above is one nucleus. [`gaussian_correlation`] is the same transform over the many-centre integrals,
//! and the gate is the one the helium row uses: diagonalise the problem exactly and make second order stand above
//! it. Two electrons in four functions across two centres is sixteen determinants `|p α, q β⟩` — small enough for
//! the SCF's own Jacobi — and the diagonalisation is Slater–Condon's rules in three cases, with no exchange term
//! between α and β and no two-electron term when a determinant shares a spin-orbital.
//!
//! | R (bohr) | `E_HF` | `E₂` | in-basis exact | share | MP2 above the exact answer by |
//! |---|---|---|---|---|---|
//! | 1.4 | −0.892 892 274 | −0.006 978 756 | −0.923 427 081 | 22.9 % | 2.36×10⁻² |
//! | 4.0 | −0.805 541 609 | −0.026 478 220 | −0.899 815 185 | 28.1 % | 6.78×10⁻² |
//!
//! The share *rises* as the bond stretches while the answer gets further away, and that is the single-reference
//! trouble stated as a number: at 4 bohr the exact answer within this basis has found the correlation a product of
//! orbitals cannot express — two determinants, one per centre — and second order is integrating dynamical
//! correlation beside it. What the gate forbids is the wrong direction becoming a wrong sign, and MP2 stays above
//! the exact answer at both distances.
//!
//! One thing is checked first, because everything else would inherit its error: the closed-shell determinant's own
//! expectation, `2h₀₀ + (00|00)`, must come back as the electronic energy the SCF returned — with `h` rebuilt from
//! `ε` and the two-electron part rather than transformed from `gaussian_rhf`'s core Hamiltonian, so the check does
//! not share code with the thing it checks.
//!
//! ## Two atoms far apart are twice one atom: size consistency, measured
//!
//! MP2 is size-consistent — correlation is a sum of independent contributions when the systems are independent —
//! and a two-centre implementation is exactly where that would break silently. Two helium atoms in this crate's
//! even-tempered basis, taken apart:
//!
//! | R (bohr) | `E₂` pair / `E₂` atom | `E_HF` pair / `E_HF` atom |
//! |---|---|---|
//! | 3 | 1.952 364 | 1.992 717 |
//! | 5 | 1.998 587 | 2.000 029 |
//! | 8 | 2.000 365 | 2.000 025 |
//! | 12 | 2.000 001 | 2.000 000 |
//!
//! At 12 bohr the method is size-consistent to 1.5×10⁻⁶ and the Hartree–Fock energy to 8×10⁻⁹: what is left is
//! the overlap of one atom's diffuse functions with the other's, not an error in the method. The row that carries
//! information is 3 bohr, where the atoms interact — the pair's correlation is 4.8 % short of twice the atom's
//! while its Hartree–Fock energy is 0.7 % short, a factor of six. Correlation is the more overlap-sensitive
//! quantity, which is why a supermolecular binding energy needs counterpoise and a Hartree–Fock one needs it far
//! less.
//!
//! ## What is not done
//!
//! Third order and beyond are not here, and neither is coupled cluster: MP2 is the rung that names the residue,
//! not the one that converges it. The reference is a single determinant, so anything where one determinant is
//! already unbound — H⁻, F⁻ — will be worse here than the same formula is on a closed-shell atom, and the module
//! reports a number anyway rather than refusing. There is no density fitting and no integral-direct path: the
//! transform reads the whole pair table, which is 150 kB and fine at sixteen functions and would not be at four
//! hundred.

// The transform is index arithmetic: which slot of the pair table meets which. Iterators would hide the slot.
#![allow(clippy::needless_range_loop)]

use crate::rhf::{self, pair_index, Eri, Function, Matrix, MAX_FUNCTIONS, PAIRS};
use crate::{gaussian::Primitive, gaussian_rhf};

/// Largest `occ × vir` block. For a closed shell `occ ≤ MAX/2`, so the product peaks at `8 × 8` in the middle —
/// the same bound the Fock loop gets for free, written down here because here it sizes an array.
const BLOCK: usize = (MAX_FUNCTIONS / 2) * (MAX_FUNCTIONS - MAX_FUNCTIONS / 2);

/// A second-order correlation energy, with the reference it was computed from.
#[derive(Clone, Copy, Debug)]
pub struct Mp2 {
    /// The Hartree–Fock energy the perturbation is taken about, Hartree.
    pub e_hf: f64,
    /// The second-order correction, Hartree. Negative for every closed shell found so far, but the sum is not
    /// sign-definite in general and this module does not pretend it is.
    pub e2: f64,
    /// Doubly occupied orbitals.
    pub occupied: usize,
    /// Empty orbitals available to the excitation.
    pub virtuals: usize,
    /// Number of `(i,a,j,b)` terms summed: `occ² · vir²`.
    pub amplitudes: usize,
}

impl Mp2 {
    /// The second-order total, `E_HF + E₂`, Hartree. Not variational: it may sit on either side of an exact
    /// answer, so it is a better number than `E_HF` but not a bound.
    pub fn total(&self) -> f64 {
        self.e_hf + self.e2
    }

    /// What share of the correlation this determinant left behind that second order recovered, given the exact
    /// non-relativistic total: `E₂` over `exact − E_HF`.
    ///
    /// The denominator is this solution's own residue, not the published correlation energy of the atom, so the
    /// number says how much of *this* problem was closed rather than how much of a textbook quantity was. Zero
    /// means the determinant was already exact; one means the whole residue was second order, which nothing this
    /// size is. A value outside `0..1` is not a rounding error — it means the reference, the basis or the
    /// exact anchor is wrong, and the caller should treat it as such.
    pub fn recovered(&self, exact_hartree: f64) -> f64 {
        self.e2 / (exact_hartree - self.e_hf)
    }
}

/// Run the Roothaan loop on `basis` and then second-order perturbation theory about its determinant.
///
/// `z` is the nuclear charge and `nelec` the electron count, exactly as in [`crate::rhf::solve`]; closed shells
/// only, for the same reason: a restricted reference is what the formula above is written for.
pub fn correlation(z: f64, nelec: usize, basis: &[Function]) -> Mp2 {
    let reference = rhf::reference(z, nelec, basis);
    let n = basis.len();
    let solution = &reference.solution;
    let c = &reference.coefficients;
    second_order(
        solution.energy,
        solution.occupied,
        &solution.orbitals,
        c,
        &reference.eri,
        n,
    )
}

/// Closed-shell, all-electron MP2 in a many-centre Cartesian Gaussian basis.
///
/// Panics for invalid RHF inputs, an unconverged reference, or no virtual orbitals.
pub fn gaussian_correlation(
    basis: &[Primitive],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Mp2 {
    let reference = gaussian_rhf::reference(basis, nuclei, electrons, iterations);
    assert!(
        reference.converged,
        "Gaussian RHF reference did not converge"
    );
    let s = &reference.solution;
    second_order(
        s.energy,
        s.occupied,
        &s.eigenvalues,
        &reference.coefficients,
        &reference.eri,
        basis.len(),
    )
}

/// Closed-shell MP2 on a **contracted** basis: the same step, fed by [`crate::contraction`].
///
/// This is the function a basis set from [`crate::basis`] reaches MP2 through — the functions come from
/// [`crate::contraction::placement`], the reference from the same Roothaan loop the uncontracted path uses, and
/// the correlation sum below does not know which of the two produced the tensor it is handed. An uncontracted
/// basis run through here is the calculation [`gaussian_correlation`] does, to the last bit; that is the gate, and
/// it is the reason this is a second entry point rather than a second implementation.
///
/// Panics for invalid RHF inputs, an unconverged reference, or no virtual orbitals.
pub fn contracted_correlation(
    functions: &[crate::contraction::Function],
    nuclei: &[([f64; 3], f64)],
    electrons: usize,
    iterations: usize,
) -> Mp2 {
    let reference = gaussian_rhf::roothaan(
        &crate::contraction::assemble(functions, nuclei),
        electrons,
        iterations,
        crate::contraction::superposed_atomic_density(functions, nuclei).as_ref(),
    );
    assert!(
        reference.converged,
        "contracted RHF reference did not converge"
    );
    let s = &reference.solution;
    second_order(
        s.energy,
        s.occupied,
        &s.eigenvalues,
        &reference.coefficients,
        &reference.eri,
        functions.len(),
    )
}

/// The MP2 step proper: transform, then sum.
fn second_order(e_hf: f64, occupied: usize, eps: &[f64], c: &Matrix, eri: &Eri, n: usize) -> Mp2 {
    let virtuals = n - occupied;
    assert!(virtuals > 0, "no empty orbitals");
    assert!(
        occupied * virtuals <= BLOCK,
        "occupation {} × {} exceeds the {} slots sized for",
        occupied,
        virtuals,
        BLOCK
    );

    let t = block(eri, c, n, occupied);

    let mut e2 = 0.0;
    let mut amplitudes = 0;
    for i in 0..occupied {
        for j in 0..occupied {
            for a in occupied..n {
                for b in occupied..n {
                    let ia = i * virtuals + (a - occupied);
                    let jb = j * virtuals + (b - occupied);
                    let ib = i * virtuals + (b - occupied);
                    let ja = j * virtuals + (a - occupied);
                    let direct = t[ia][jb];
                    let exchange = t[ib][ja];
                    let denominator = eps[i] + eps[j] - eps[a] - eps[b];
                    // Two occupied orbitals lie below two virtual ones in a converged closed shell, so the
                    // denominator is negative and the correction is negative with it. A non-negative one here
                    // would mean the orbital ordering is not what this loop believes it is.
                    assert!(
                        denominator < 0.0,
                        "excitation {} {} to {} {} costs {}",
                        i,
                        j,
                        a,
                        b,
                        denominator
                    );
                    e2 += (2.0 * direct - exchange) * direct / denominator;
                    amplitudes += 1;
                }
            }
        }
    }

    Mp2 {
        e_hf,
        e2,
        occupied,
        virtuals,
        amplitudes,
    }
}

/// `t[(i,a)][(j,b)] = (ia|jb)`, with `i, j` occupied and `a, b` virtual — the only block of molecular integrals
/// second order needs.
///
/// Two half-transforms, each over the pair table: the first sums the `(i,a)` density against the first pair index,
/// the second sums the `(j,b)` density against the second. The density of a pair index has to carry both
/// orderings, because the table stores `μ ≤ ν` once: `C_μi C_νa + C_νi C_μa` off the diagonal, one term on it.
fn block(
    eri: &Eri,
    c: &Matrix,
    n: usize,
    occupied: usize,
) -> alloc::boxed::Box<[[f64; BLOCK]; BLOCK]> {
    // Boxed: `half` alone is PAIRS × BLOCK doubles (~0.5 MB at twenty-seven functions), and this frame
    // sits under an SCF that already holds an `Integrals`.
    let mut half = alloc::boxed::Box::new([[0.0; PAIRS]; BLOCK]);
    let mut t = alloc::boxed::Box::new([[0.0; BLOCK]; BLOCK]);

    for i in 0..occupied {
        for a in occupied..n {
            let slot = slot_of(i, a, occupied, n);
            let density = pair_density(c, n, i, a);
            for p in 0..PAIRS {
                let dp = density[p];
                if dp == 0.0 {
                    continue;
                }
                for q in 0..PAIRS {
                    half[slot][q] += dp * eri[p][q];
                }
            }
        }
    }

    for i in 0..occupied {
        for a in occupied..n {
            let slot = slot_of(i, a, occupied, n);
            for j in 0..occupied {
                for b in occupied..n {
                    let other = slot_of(j, b, occupied, n);
                    let density = pair_density(c, n, j, b);
                    let mut acc = 0.0;
                    for q in 0..PAIRS {
                        acc += density[q] * half[slot][q];
                    }
                    t[slot][other] = acc;
                }
            }
        }
    }
    t
}

/// Position of the pair `(i, a)` in a block shaped `occ × vir`.
fn slot_of(i: usize, a: usize, occupied: usize, n: usize) -> usize {
    i * (n - occupied) + (a - occupied)
}

/// `C_μi C_νa + C_νi C_μa`, laid out over the pair index — the coefficient an unrestricted pair carries when the
/// table below it stores only `μ ≤ ν`.
fn pair_density(c: &Matrix, n: usize, i: usize, a: usize) -> [f64; PAIRS] {
    let mut density = [0.0; PAIRS];
    for mu in 0..n {
        for nu in mu..n {
            let mut d = c[mu][i] * c[nu][a];
            if mu != nu {
                d += c[nu][i] * c[mu][a];
            }
            density[pair_index(mu, nu)] = d;
        }
    }
    density
}

#[cfg(test)]
mod tests;
