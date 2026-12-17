//! The gates the Gaussian RHF engine was held to: the Hartree–Fock limits for helium, the cation, beryllium and
//! H₂, that the converged solution is a stationary point, that parity keeps `p` functions out of an `s`-only
//! atom, and that a converged energy does not care which way the molecule is turned.
//!
//! Nothing here imports `std`, for the reason given in `spheroid/tests.rs`.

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
/// The basis is deliberately small. The identity does not depend on its size, and angular two-electron
/// integrals are the dearest kind this file works in: sixteen functions with nine `p` on one centre is 18 496
/// quadruples of them, for a statement seven functions make just as sharply. Beryllium with four `s` functions
/// is nowhere near converged, and that is the point: the gate is an identity, not an accuracy claim.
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

/// The loop's length is a gate, and this atom is its *floor* rather than its showcase.
///
/// Helium here is sixteen functions with one occupied orbital, and it takes **48** iterations with the extrapolation
/// and 48 without: a one-orbital density makes the stored error vectors nearly collinear, so the small system is
/// close to singular and the blend adds nothing. What the gate catches is a regression that makes it *worse* — plain
/// mixing from a zero density was the sixty-odd this file used to print. The number the extrapolation actually buys
/// is a molecule's, and it is gated where the molecule is: water in 6-31G, **78 → 18** iterations, in
/// `tests/basis_offline.rs`.
#[test]
fn the_extrapolation_keeps_the_loop_short() {
    for (label, charge, occupied, a) in [("He", 2.0, 1, 0.10), ("Be", 4.0, 2, 0.03)] {
        let basis = even_tempered(16, a, 2.3, [0.0, 0.0, 0.0]);
        let solution = solve(basis.slice(), &atom(charge), 2 * occupied, 300);
        assert!(
            solution.iterations < 60,
            "{}: the loop took {} iterations, above the sixty plain mixing needs",
            label,
            solution.iterations
        );
    }
}
