//! The gates second-order perturbation theory was held to: helium's correlation fraction, beryllium and neon
//! against an independent sum, the block transform's identity on orthonormal orbitals, and the guarantee that
//! second order stays above the in-basis exact answer.
//!
//! Nothing here imports `std`, for the reason given in `spheroid/tests.rs`.

use helicity_dmath::{fabs, pow};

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
    let mut eri = alloc::boxed::Box::new([[0.0; PAIRS]; PAIRS]);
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
    let mp2 = second_order(
        solution.energy,
        solution.occupied,
        &solution.orbitals,
        c,
        &reference.eri,
        THREE,
    );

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

#[test]
fn gaussian_virtual_p_shell_changes_correlation_not_hf() {
    let origin = [0.0; 3];
    let mut basis = [Primitive::s(origin, 0.05); 7];
    for i in 1..4 {
        basis[i] = Primitive::s(origin, basis[i - 1].alpha * 2.3);
    }
    for axis in 0..3 {
        basis[4 + axis] = Primitive::p(origin, 0.9, axis as u8);
    }
    let nuclei = [(origin, 4.0)];
    let s = gaussian_correlation(&basis[..4], &nuclei, 4, 300);
    let p = gaussian_correlation(&basis, &nuclei, 4, 300);
    assert!(fabs(s.e_hf - p.e_hf) < 1e-9);
    // PySCF 2.15.1, all-electron Cartesian RHF/MP2 in exactly these bases.
    assert!(fabs(s.e2 - (-0.001_588_822_159_9)) < 1e-9);
    assert!(fabs(p.e2 - (-0.016_933_927_446_2)) < 1e-9);
}

#[test]
#[should_panic(expected = "Gaussian RHF reference did not converge")]
fn gaussian_mp2_requires_a_converged_reference() {
    let origin = [0.0; 3];
    let basis = [Primitive::s(origin, 0.5), Primitive::s(origin, 2.0)];
    gaussian_correlation(&basis, &[(origin, 2.0)], 2, 1);
}

// ---------------------------------------------------------------------------------------------------------------
// B3.11d, the two-centre gate: many-centre MP2 held against the in-basis exact answer.
//
// The atom gates above say the transform and the sum are right when every function sits on one nucleus. A
// molecule is the case the machinery was built for and the one it has not been tested on: `gaussian` supplies
// the integrals, `gaussian_rhf` the determinant, and neither has been asked for a correlation energy at two
// centres. Four functions, two electrons, sixteen determinants `|p α, q β⟩` — small enough to diagonalise with
// the same Jacobi the SCF uses, which is the only way to say "second order recovered this share of the problem"
// without a published number standing in for the problem.
// ---------------------------------------------------------------------------------------------------------------

/// The largest two-electron problem this file can diagonalise: `MAX_FUNCTIONS` determinants.
const QUAD: usize = 4;

/// `t[p][q][r][s] = (pq|rs)` in the molecular basis, for [`QUAD`] functions.
type Tensor = [[[[f64; QUAD]; QUAD]; QUAD]; QUAD];

/// `(pq|rs)` for every quadruple, by two half-transforms over the pair table.
///
/// The same density [`pair_density`] builds for the MP2 block is what a transform needs here, for the same
/// reason: the table stores `μ ≤ ν` once, so the density carries both orderings and the symmetry is used rather
/// than assumed away.
fn mo_tensor(eri: &Eri, c: &Matrix, n: usize) -> Tensor {
    let mut half = [[0.0f64; PAIRS]; QUAD * QUAD];
    for p in 0..n {
        for q in 0..n {
            let density = pair_density(c, n, p, q);
            let slot = p * n + q;
            for a in 0..PAIRS {
                let weight = density[a];
                if weight == 0.0 {
                    continue;
                }
                for b in 0..PAIRS {
                    half[slot][b] += weight * eri[a][b];
                }
            }
        }
    }
    let mut t = [[[[0.0f64; QUAD]; QUAD]; QUAD]; QUAD];
    for p in 0..n {
        for q in 0..n {
            let left = p * n + q;
            for r in 0..n {
                for s in 0..n {
                    let density = pair_density(c, n, r, s);
                    let mut acc = 0.0;
                    for b in 0..PAIRS {
                        acc += density[b] * half[left][b];
                    }
                    t[p][q][r][s] = acc;
                }
            }
        }
    }
    t
}

/// The one-electron matrix in the molecular basis, rebuilt from the orbital energies and the two-electron part.
///
/// `F = h + Σ_i [2 (pq|ii) − (pi|iq)]` and `F` is diagonal in its own basis, so `h` follows from `ε`, the
/// occupied orbitals and the tensor. Rebuilding it this way rather than transforming the core Hamiltonian keeps
/// this file's check independent of `gaussian_rhf`'s internals — if the Fock build and this arithmetic disagreed,
/// the determinant's own expectation below would not come back as the SCF's energy.
fn one_electron_from(eigenvalues: &[f64], t: &Tensor, occupied: usize, n: usize) -> Matrix {
    let mut h = [[0.0f64; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for p in 0..n {
        for q in 0..n {
            let mut acc = if p == q { eigenvalues[p] } else { 0.0 };
            for i in 0..occupied {
                acc -= 2.0 * t[p][q][i][i] - t[p][i][i][q];
            }
            h[p][q] = acc;
        }
    }
    h
}

/// The Hamiltonian over the `n²` determinants `|p α, q β⟩`, by Slater–Condon's rules for two electrons.
///
/// Three cases, and the two that are missing are missing for a reason: a determinant with one spin-orbital in
/// common has no two-electron term, and a determinant with none in common has no exchange term, because the two
/// electrons are on opposite spins and cannot be exchanged.
fn two_electron(h: &Matrix, t: &Tensor, n: usize) -> (Matrix, usize) {
    let mut operator = [[0.0f64; MAX_FUNCTIONS]; MAX_FUNCTIONS];
    for p in 0..n {
        for q in 0..n {
            for r in 0..n {
                for s in 0..n {
                    operator[p * n + q][r * n + s] = if p == r && q == s {
                        h[p][p] + h[q][q] + t[p][p][q][q]
                    } else if p == r {
                        h[q][s]
                    } else if q == s {
                        h[p][r]
                    } else {
                        t[p][r][q][s]
                    };
                }
            }
        }
    }
    (operator, n * n)
}

/// A two-function-per-centre `s` basis on two protons `r` bohr apart, the basis the RHF gate uses.
fn hydrogen(r: f64) -> ([Primitive; QUAD], [([f64; 3], f64); 2]) {
    let nuclei = [([0.0, 0.0, 0.0], 1.0), ([0.0, 0.0, r], 1.0)];
    let mut basis = [Primitive::s([0.0, 0.0, 0.0], 0.10); QUAD];
    for (k, centre) in [nuclei[0].0, nuclei[1].0].iter().enumerate() {
        for i in 0..2 {
            basis[2 * k + i] = Primitive::s(*centre, 0.10 * pow(2.3, i as f64));
        }
    }
    (basis, nuclei)
}

#[test]
fn the_determinant_expectation_is_the_scf_energy_at_two_centres() {
    let (basis, nuclei) = hydrogen(1.4);
    let reference = gaussian_rhf::reference(&basis, &nuclei, 2, 300);
    assert!(reference.converged, "the reference did not converge");
    let s = &reference.solution;
    let t = mo_tensor(&reference.eri, &reference.coefficients, QUAD);
    let h = one_electron_from(&s.eigenvalues, &t, s.occupied, QUAD);

    // The closed-shell determinant is `|0 α, 0 β⟩`, its element is `2h₀₀ + (00|00)`, and that has to be the
    // electronic energy the SCF returned — otherwise one of the two conventions is off by a term, and every
    // number below inherits it.
    let (operator, _) = two_electron(&h, &t, QUAD);
    let electronic = s.energy - s.nuclear;
    assert!(
        fabs(operator[0][0] - electronic) < 1e-9,
        "{} against {electronic}",
        operator[0][0]
    );
}

/// The in-basis exact energy, the SCF energy, and the MP2 correction for H₂ at `r` bohr, from one reference.
fn hydrogen_at(r: f64) -> (Mp2, f64) {
    let (basis, nuclei) = hydrogen(r);
    let reference = gaussian_rhf::reference(&basis, &nuclei, 2, 500);
    assert!(reference.converged, "the reference did not converge at {r}");
    let s = &reference.solution;
    let t = mo_tensor(&reference.eri, &reference.coefficients, QUAD);
    let h = one_electron_from(&s.eigenvalues, &t, s.occupied, QUAD);
    let (operator, count) = two_electron(&h, &t, QUAD);
    let mp2 = gaussian_correlation(&basis, &nuclei, 2, 500);
    (mp2, lowest(&operator, count) + s.nuclear)
}

/// Second order must stay above the in-basis exact answer, and the distance over which it stops being a small
/// correction is the measured statement.
///
/// | R (bohr) | `E_HF` | `E₂` | in-basis exact | share of the residue | MP2 above the exact answer by |
/// |---|---|---|---|---|---|
/// | 1.4 | −0.892 892 274 | −0.006 978 756 | −0.923 427 081 | 22.9 % | 2.36×10⁻² |
/// | 4.0 | −0.805 541 609 | −0.026 478 220 | −0.899 815 185 | 28.1 % | 6.78×10⁻² |
///
/// The share *rises* with separation while the answer gets further away, which is the whole trouble with a
/// single reference: at 4 bohr the exact answer within this basis has found the correlation a product of
/// orbitals cannot express (two determinants, one per centre), and second order is integrating a plateau of
/// dynamical correlation beside it. The gate is that the wrong direction never becomes a wrong sign: MP2 stays
/// above the exact answer at both distances, and its residue nearly triples — measured, not asserted from
/// theory.
#[test]
fn many_centre_mp2_stays_above_the_in_basis_exact_answer() {
    let (near, exact_near) = hydrogen_at(1.4);
    let (far, exact_far) = hydrogen_at(4.0);

    for (mp2, exact, at) in [(near, exact_near, 1.4), (far, exact_far, 4.0)] {
        // Variational, and not by a rounding: four functions on two centres leave a real residue behind.
        assert!(exact < mp2.e_hf - 1e-3, "no correlation at {at}");
        // Not a theorem — second order is not variational — which is why it is a measurement at two distances
        // rather than a claim.
        assert!(mp2.total() > exact, "MP2 fell below FCI at {at}");
        let share = mp2.recovered(exact);
        assert!((0.2..0.3).contains(&share), "share at {at} = {share}");
    }

    let near_gap = near.total() - exact_near;
    let far_gap = far.total() - exact_far;
    assert!(
        near_gap > 0.0 && far_gap > 2.0 * near_gap,
        "{near_gap} {far_gap}"
    );
}

/// An even-tempered `s` basis on one centre, the basis every gate in this section uses.
fn even_tempered(count: usize, centre: [f64; 3], a: f64) -> [Primitive; 8] {
    let mut basis = [Primitive::s(centre, a); 8];
    for i in 0..count {
        basis[i] = Primitive::s(centre, a * pow(2.3, i as f64));
    }
    basis
}

/// Size consistency, measured rather than assumed: two helium atoms taken apart must carry twice the correlation
/// of one, and the distance at which that becomes true is the basis's answer rather than the method's.
///
/// | R (bohr) | `E₂` pair / `E₂` atom | `E_HF` pair / `E_HF` atom |
/// |---|---|---|
/// | 3 | 1.952 364 | 1.992 717 |
/// | 5 | 1.998 587 | 2.000 029 |
/// | 8 | 2.000 365 | 2.000 025 |
/// | 12 | 2.000 001 | 2.000 000 |
///
/// At 12 bohr the method is size-consistent to 1.5×10⁻⁶ and the Hartree–Fock energy to 8×10⁻⁹, so neither
/// number is a method error: what is left is the overlap of one atom's diffuse functions with the other's. The row
/// that says something is 3 bohr, where the atoms genuinely interact — the pair's correlation is 4.8 % short of
/// twice the atom's while its Hartree–Fock energy is 0.7 % short, and the two residues differ by a factor of six.
/// Correlation is the more overlap-sensitive quantity, which is the reason a supermolecular binding energy needs a
/// counterpoise correction and a Hartree–Fock one needs it far less.
///
/// Nothing here needs a published number or a basis set: the law is the test, and the basis only sets the
/// distance at which it becomes visible.
#[test]
fn two_helium_atoms_are_twice_one_helium_atom_when_they_are_far_enough_apart() {
    let atom = even_tempered(4, [0.0, 0.0, 0.0], 0.10);
    let single = gaussian_correlation(&atom[..4], &[([0.0, 0.0, 0.0], 2.0)], 2, 500);

    let mut worst = f64::INFINITY;
    for r in [3.0, 5.0, 8.0, 12.0] {
        let nuclei = [([0.0, 0.0, 0.0], 2.0), ([0.0, 0.0, r], 2.0)];
        let mut pair = even_tempered(8, [0.0, 0.0, 0.0], 0.10);
        for (k, centre) in [0.0, r].iter().enumerate() {
            let shifted = even_tempered(4, [0.0, 0.0, *centre], 0.10);
            for i in 0..4 {
                pair[4 * k + i] = shifted[i];
            }
        }
        let together = gaussian_correlation(&pair[..8], &nuclei, 4, 800);
        let residue = fabs(together.e2 / single.e2 - 2.0);
        let hartree = fabs(together.e_hf / single.e_hf - 2.0);

        // The interaction dies with distance, so the residue has to fall with it — monotonically, in this basis,
        // which is the honest form of the statement: it is a measurement, not a theorem.
        assert!(residue < worst, "R = {r}: residue {residue} above {worst}");
        worst = residue;
        // And correlation is the more overlap-sensitive of the two numbers at every distance measured.
        assert!(residue > hartree, "R = {r}: {residue} against {hartree}");
    }
    assert!(worst < 1e-5, "the pair never became two atoms: {worst}");
}
