//! The gates second-order perturbation theory was held to: helium's correlation fraction, beryllium and neon
//! against an independent sum, the block transform's identity on orthonormal orbitals, and the guarantee that
//! second order stays above the in-basis exact answer.
//!
//! Nothing here imports `std`, for the reason given in `spheroid/tests.rs`.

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
