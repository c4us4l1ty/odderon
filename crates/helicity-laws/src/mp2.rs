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

use crate::rhf::{self, pair_index, Eri, Function, Matrix, Solution, MAX_FUNCTIONS, PAIRS};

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
    second_order(solution, c, &reference.eri, n)
}

/// The MP2 step proper: transform, then sum.
fn second_order(solution: &Solution, c: &Matrix, eri: &Eri, n: usize) -> Mp2 {
    let occupied = solution.occupied;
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
    let eps = &solution.orbitals;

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
        e_hf: solution.energy,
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
fn block(eri: &Eri, c: &Matrix, n: usize, occupied: usize) -> [[f64; BLOCK]; BLOCK] {
    let mut half = [[0.0; PAIRS]; BLOCK];
    let mut t = [[0.0; BLOCK]; BLOCK];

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
mod tests {
    extern crate std;

    use helicity_dmath::fabs;

    use super::*;

    const HE_EXACT: f64 = -2.903_724_377;
    const BE_EXACT: f64 = -14.667_356;

    /// The one in-basis exact answer this module can afford: three helium functions, six spin-orbitals, fifteen
    /// determinants.
    const THREE: usize = 3;

    /// Four-index molecular integrals over [`THREE`] functions, flattened as `((p·3 + q)·3 + r)·3 + s`.
    type Four = [f64; THREE * THREE * THREE * THREE];

    #[test]
    fn helium_recovers_a_third_of_its_correlation() {
        let he = correlation(2.0, 2, &rhf::HELIUM);
        assert_eq!(he.occupied, 1);
        assert_eq!(he.virtuals, 4);
        assert_eq!(he.amplitudes, 16);
        // An independent implementation of the same sum — spin-orbital, unrestricted, summed over determinants —
        // returns this to 1e-15; it is the number the closure row is built on.
        let e2 = -0.013_433_885_367;
        assert!(fabs(he.e2 - e2) < 1e-10, "E2 = {:.12}", he.e2);

        let share = he.recovered(HE_EXACT);
        assert!((0.31..0.33).contains(&share), "share = {share}");
        // Still above the exact energy, and nearer to it than the determinant was: a gap of 0.0287 Ha against
        // 0.0422, which is the 0.99 % and 1.45 % the rows quote. The gaps are compared as magnitudes because the
        // energies are negative and a signed relative deviation would reverse the inequality.
        assert!(he.total() > HE_EXACT, "below the exact energy");
        let gap = fabs(he.total() - HE_EXACT);
        let determinant = fabs(he.e_hf - HE_EXACT);
        assert!(gap < 0.75 * determinant, "{gap} {determinant}");
    }

    #[test]
    fn beryllium_and_neon_match_the_independent_sum() {
        let be = correlation(4.0, 4, &rhf::BERYLLIUM);
        let e2 = -0.015_214_972_926;
        assert!(fabs(be.e2 - e2) < 1e-10, "Be E2 = {:.12}", be.e2);
        assert_eq!(be.amplitudes, 64);
        assert!((0.15..0.17).contains(&be.recovered(BE_EXACT)));

        let ne = correlation(10.0, 10, &rhf::NEON);
        let e2 = -0.155_212_224_111;
        assert!(fabs(ne.e2 - e2) < 1e-9, "Ne E2 = {:.12}", ne.e2);
        assert_eq!(ne.occupied, 5);
        assert_eq!(ne.virtuals, 10);
        assert_eq!(ne.amplitudes, 2_500);
        // More than four times helium's, and ten times beryllium's: the 2p shell is where there is something to
        // correlate, and the p functions in the basis are what let it be found.
        assert!(ne.e2 < 4.0 * -0.013_433_885_367, "Ne E2 = {}", ne.e2);
    }

    /// A `2p` set entering an `s`-only occupied space cannot change the determinant, and it more than doubles what
    /// second order finds: beryllium's 16 per cent is the basis, not the method. Measured here, not asserted in
    /// prose.
    #[test]
    fn a_polarisation_function_is_what_beryllium_was_missing() {
        let bare = correlation(4.0, 4, &rhf::BERYLLIUM);
        let mut polarised = [rhf::BERYLLIUM[0]; 9];
        polarised[..6].copy_from_slice(&rhf::BERYLLIUM);
        polarised[6] = p(1.0, 1);
        polarised[7] = p(1.0, 0);
        polarised[8] = p(1.0, -1);
        let dressed = correlation(4.0, 4, &polarised);

        assert!(fabs(dressed.e_hf - bare.e_hf) < 1e-8, "moved");
        let e2 = -0.036_549_853;
        assert!(fabs(dressed.e2 - e2) < 1e-8, "E2 = {:.9}", dressed.e2);
        assert!((0.38..0.40).contains(&dressed.recovered(BE_EXACT)));
    }

    /// The block transform must reproduce the atomic table when the molecular orbitals *are* the atomic ones.
    #[test]
    fn the_block_transform_is_the_identity_when_the_orbitals_are() {
        let n = 4;
        let occupied = 2;
        let mut eri = [[0.0; PAIRS]; PAIRS];
        for p in 0..PAIRS {
            for q in 0..PAIRS {
                eri[p][q] = ((p * 7 + q * 13) % 11) as f64 - 5.0;
            }
        }
        let mut c = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for k in 0..n {
            c[k][k] = 1.0;
        }
        let t = block(&eri, &c, n, occupied);
        for i in 0..occupied {
            for a in occupied..n {
                for j in 0..occupied {
                    for b in occupied..n {
                        let got = t[slot_of(i, a, occupied, n)][slot_of(j, b, occupied, n)];
                        let want = eri[pair_index(i, a)][pair_index(j, b)];
                        assert!(fabs(got - want) < 1e-12, "{got} {want}");
                    }
                }
            }
        }
    }

    /// Three helium functions: one occupied spatial orbital and two virtual, so six spin-orbitals, fifteen
    /// determinants, and a Hamiltonian small enough for the same Jacobi the SCF uses. Second order must recover
    /// most of the in-basis correlation and must not fall below it.
    #[test]
    fn second_order_stays_above_the_in_basis_exact_answer() {
        let basis = &rhf::HELIUM[..THREE];
        let reference = rhf::reference(2.0, 2, basis);
        let solution = &reference.solution;
        let c = &reference.coefficients;
        let mp2 = second_order(solution, c, &reference.eri, THREE);

        let mo = molecular_integrals(c, &reference.eri);
        let h = one_electron(basis, c);
        let (states, count) = determinants();
        let operator = many_body(&h, &mo, &states[..count]);

        // The reference determinant's own expectation is the Hartree–Fock energy the SCF returned. That is what
        // says the one- and two-body conventions below are the conventions the SCF used.
        let row = states[..count].iter().position(|s| *s == 0b11).unwrap();
        let diagonal = operator[row][row];
        assert!(fabs(diagonal - solution.energy) < 1e-9, "{diagonal}");

        let ground = lowest(&operator, count);
        assert!(fabs(ground + 2.877_445) < 1e-5, "{ground:.6}");
        assert!(ground < solution.energy - 1e-3, "no correlation");
        assert!(ground > HE_EXACT, "FCI below the exact energy");

        let share = mp2.recovered(ground);
        assert!((0.75..0.82).contains(&share), "share = {share}");
        assert!(mp2.total() > ground, "below the in-basis answer");
    }

    /// A `p` function in one real direction, as [`crate::rhf`] builds one.
    const fn p(zeta: f64, m: i8) -> Function {
        Function {
            zeta,
            power: 1,
            l: 1,
            m,
        }
    }

    /// `Σ_μνλσ C_μp C_νq C_λr C_σs (μν|λσ)`, naively, so the exact check does not share the transform it checks.
    fn molecular_integrals(c: &Matrix, eri: &Eri) -> Four {
        let mut mo = [0.0; THREE * THREE * THREE * THREE];
        for p in 0..THREE {
            for q in 0..THREE {
                for r in 0..THREE {
                    for s in 0..THREE {
                        let left = (p, q);
                        let right = (r, s);
                        mo[index(p, q, r, s)] = transform(c, eri, left, right);
                    }
                }
            }
        }
        mo
    }

    /// Position of `(p, q, r, s)` in a [`Four`].
    fn index(p: usize, q: usize, r: usize, s: usize) -> usize {
        ((p * THREE + q) * THREE + r) * THREE + s
    }

    fn transform(c: &Matrix, eri: &Eri, left: (usize, usize), right: (usize, usize)) -> f64 {
        let mut acc = 0.0;
        for mu in 0..THREE {
            for nu in 0..THREE {
                for lam in 0..THREE {
                    for sig in 0..THREE {
                        let dense = c[mu][left.0] * c[nu][left.1];
                        let other = c[lam][right.0] * c[sig][right.1];
                        let two = eri[pair_index(mu, nu)][pair_index(lam, sig)];
                        acc += dense * other * two;
                    }
                }
            }
        }
        acc
    }

    /// `H_μν` in the molecular basis: kinetic plus nuclear attraction, the pair the SCF assembles.
    fn one_electron(basis: &[Function], c: &Matrix) -> Matrix {
        let mut h = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for p in 0..THREE {
            for q in 0..THREE {
                let mut acc = 0.0;
                for mu in 0..THREE {
                    for nu in 0..THREE {
                        let core = rhf::kinetic(basis[mu], basis[nu]);
                        let attraction = rhf::attraction(basis[mu], basis[nu], 2.0);
                        acc += c[mu][p] * c[nu][q] * (core + attraction);
                    }
                }
                h[p][q] = acc;
            }
        }
        h
    }

    /// Every two-electron determinant over six spin-orbitals, as occupation bitmasks.
    fn determinants() -> ([u32; 16], usize) {
        let mut states = [0u32; 16];
        let mut count = 0;
        for a in 0..6u32 {
            for b in (a + 1)..6 {
                states[count] = (1 << a) | (1 << b);
                count += 1;
            }
        }
        (states, count)
    }

    fn many_body(h: &Matrix, mo: &Four, states: &[u32]) -> Matrix {
        let mut operator = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        for (row, state) in states.iter().enumerate() {
            for (col, other) in states.iter().enumerate() {
                operator[row][col] = element(h, mo, *state, *other);
            }
        }
        operator
    }

    /// The matrix element of one operator string between two determinants: its sign when the string carries
    /// `state` onto `other`, and zero when it does not.
    fn matrix_element(ops: &[(bool, usize)], state: u32, other: u32) -> f64 {
        match apply(state, ops) {
            Some((sign, target)) if target == other => sign,
            _ => 0.0,
        }
    }

    /// `⟨state|H|other⟩`, the one-body part and the antisymmetrised repulsion, in second quantisation so the
    /// fermionic signs are counted rather than claimed.
    fn element(h: &Matrix, mo: &Four, state: u32, other: u32) -> f64 {
        let mut value = 0.0;
        for p in 0..THREE {
            for q in 0..THREE {
                for spin in 0..2 {
                    let ops = [(true, 2 * p + spin), (false, 2 * q + spin)];
                    let term = matrix_element(&ops, state, other);
                    value += h[p][q] * term;
                }
            }
        }
        for p in 0..THREE {
            for q in 0..THREE {
                for r in 0..THREE {
                    for s in 0..THREE {
                        value += repulsion(mo, (p, q, r, s), state, other);
                    }
                }
            }
        }
        value
    }

    fn repulsion(mo: &Four, at: (usize, usize, usize, usize), state: u32, other: u32) -> f64 {
        let (p, q, r, s) = at;
        let v = mo[index(p, q, r, s)];
        if v == 0.0 {
            return 0.0;
        }
        let mut sum = 0.0;
        for spin in 0..2 {
            for tau in 0..2 {
                let ops = [
                    (true, 2 * p + spin),
                    (true, 2 * r + tau),
                    (false, 2 * s + tau),
                    (false, 2 * q + spin),
                ];
                let term = matrix_element(&ops, state, other);
                sum += 0.5 * v * term;
            }
        }
        sum
    }

    /// Ground eigenvalue, with the residual of its eigenpair checked: a spectrum that had not converged would
    /// still return a number, and the number would be the wrong one.
    fn lowest(operator: &Matrix, count: usize) -> f64 {
        let mut values = *operator;
        let mut vectors = [[0.0; MAX_FUNCTIONS]; MAX_FUNCTIONS];
        let spectrum = rhf::jacobi(&mut values, count, &mut vectors);
        let mut worst: f64 = 0.0;
        for row in 0..count {
            let mut acc = 0.0;
            for col in 0..count {
                acc += operator[row][col] * vectors[col][0];
            }
            let residual = fabs(acc - spectrum[0] * vectors[row][0]);
            if residual > worst {
                worst = residual;
            }
        }
        assert!(worst < 1e-8, "residual {worst:e}");
        spectrum[0]
    }

    /// Fermionic creation and annihilation on an occupation bitmask: `None` when the operator kills the state,
    /// otherwise the sign and the new state. Applied right to left, as an operator string is written.
    fn apply(state: u32, ops: &[(bool, usize)]) -> Option<(f64, u32)> {
        let mut sign = 1.0;
        let mut current = state;
        for &(is_create, orbital) in ops.iter().rev() {
            let bit = 1u32 << orbital;
            let occupied = current & bit != 0;
            if occupied == is_create {
                return None;
            }
            let below = (current & (bit - 1)).count_ones();
            if below % 2 == 1 {
                sign = -sign;
            }
            if is_create {
                current |= bit;
            } else {
                current ^= bit;
            }
        }
        Some((sign, current))
    }
}
