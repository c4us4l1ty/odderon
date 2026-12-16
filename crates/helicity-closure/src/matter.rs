//! B3.1, B3.2 and B3.3: two-electron atoms, then shells, then angular momentum.
//!
//! B3.1 solved helium and Li⁺ with a single doubly occupied orbital ([`helicity_laws::scf`]). B3.2 adds
//! beryllium, which needs two shells and the exchange between them. B3.3 adds neon, which needs a real `p` shell
//! and therefore the angular `R^k` coupling over the four spherical harmonics that an all-`s` basis never touches.
//! The rows keep every answer, because they answer different questions: B3.1's rows say the shooting solver is
//! right, B3.2's say a basis expansion of *several* functions agrees with it, B3.3's say the coupling between
//! components of one radial function is the operator's and not the basis's.
//!
//! Eighteen rows:
//!
//! * **`helium-hf-energy`** — the self-consistent two-electron energy against the analytic Hartree–Fock limit,
//!   gated at 5×10⁻⁴. Our value sits 1.5×10⁻⁴ *below* the limit, because the discretized functional is not
//!   variational even though the exact one is; that is the declared grid error, not a bug.
//! * **`lithium-plus-hf`** — the same code at Z = 3. A Z-scaling error that cancelled at Z = 2 would show here.
//! * **`helium-correlation`** — the exact non-relativistic energy minus ours: −0.0416 Ha against a published
//!   −0.04204, 1 per cent small because our HF energy is 1.5×10⁻⁴ low.
//! * **`helium-ie`** — Koopmans' ionisation energy, 24.98 eV, against the measured 24.587. The 1.6 per cent is
//!   *the same quantity* as the row above, viewed from the other end.
//! * **`helium-basis-energy`** — helium again, but from five Slater functions and a Roothaan loop. Two methods
//!   with nothing in common landing on the same limit is the check that neither is self-consistently wrong.
//! * **`beryllium-hf-energy`** — four electrons, two shells, and the exchange coupling between them: the number
//!   B3.1 could not produce at all.
//! * **`beryllium-correlation`** — its counterpart, measured the same way.
//! * **`neon-hf-energy`** — 1s²2s²2p⁶, ten electrons over a genuine `p` shell. The two-electron integrals are
//!   `Σ_k A_k R^k` here rather than a single `R⁰`; the three `2p` components must come out degenerate, which is
//!   the check that the angular factor is the operator's symmetry and not a coincidence of the basis.
//! * **`helium-mp2`**, **`lithium-plus-mp2`**, **`beryllium-mp2`**, **`hydrogen-anion-mp2`**, **`neon-mp2`** —
//!   the second-order total, `E_HF + E₂`: the same determinant plus the correlation the basis can carry. Measured
//!   against the exact non-relativistic energy, except for neon, which is measured against the 83-term CI-Hy of
//!   Clary and Handy — *not* the exact limit (73.5 per cent of the correlation) and labelled as such in the row.
//!   The anion is the row that matters most: its determinant is above a proton and a free electron, and second
//!   order is what takes it below.
//! * **`hydrogen-anion-hf`** — H⁻, where the single determinant is *unbound*: −0.4875 Ha against the proton's
//!   −0.5, so one determinant cannot hold two electrons, and the real anion is a correlation effect. It is in the
//!   battery because a method that gets every bound system right and misses this would look complete.
//! * **`helium-gaussian-energy`**, **`lithium-plus-gaussian-energy`**, **`beryllium-gaussian-energy`** — the same
//!   three limits again, from sixteen even-tempered Gaussians ([`helicity_laws::gaussian_rhf`], B3.11c) instead of
//!   from Slater functions in spheroidal coordinates. A third method on the same limit is the cheapest test this
//!   table has, and it is the one that puts the many-centre machinery — the basis water will need — into the
//!   battery at all.
//! * **`water-mp2-vs-pyscf`** — many-centre MP2 against a same-basis PySCF calculation, not a basis limit. **This
//!   is the one row in the table that is not a measurement of nature:** it is agreement between two programs at a
//!   fixed geometry and a fixed sixteen-function basis, which validates the integrals and the transform and says
//!   nothing about water. The id says so because the printed table cannot print this paragraph, and a reader of
//!   the table is the person this matters to.

use helicity_dmath::pow;
use helicity_laws::gaussian::Primitive;
use helicity_laws::{gaussian_rhf, mp2, rhf, scf};

use crate::rules::{write_table, Gate, Row};

/// The exact non-relativistic energy of helium, Hartree (Drake 1999). Used only as the reference the correlation
/// row is measured against, never inside the solve.
pub const HELIUM_EXACT: f64 = -2.903_724_377;

/// The exact non-relativistic energy of beryllium, Hartree.
pub const BERYLLIUM_EXACT: f64 = -14.667_356;

/// The self-consistent helium solution (Z = 2), one orbital, shooting.
pub fn helium_energy() -> f64 {
    scf::solve(2.0, -3.0, -0.55).energy
}

/// The same solution at Z = 3.
pub fn lithium_plus_energy() -> f64 {
    scf::solve(3.0, -7.0, -1.5).energy
}

/// Helium's correlation energy, Hartree.
pub fn helium_correlation() -> f64 {
    scf::solve(2.0, -3.0, -0.55).correlation(HELIUM_EXACT)
}

/// Koopmans' ionisation energy of helium, eV.
pub fn helium_ionisation_ev() -> f64 {
    scf::solve(2.0, -3.0, -0.55).ionisation_ev()
}

/// Helium from the five-function basis expansion, Hartree.
pub fn helium_basis_energy() -> f64 {
    rhf::solve(2.0, 2, &rhf::HELIUM).energy
}

/// Beryllium, two shells and four electrons, Hartree.
pub fn beryllium_energy() -> f64 {
    rhf::solve(4.0, 4, &rhf::BERYLLIUM).energy
}

/// Beryllium's correlation energy, Hartree.
pub fn beryllium_correlation() -> f64 {
    rhf::solve(4.0, 4, &rhf::BERYLLIUM).correlation(BERYLLIUM_EXACT)
}

/// Helium's second-order total, `E_HF + E₂`, Hartree.
pub fn helium_mp2_energy() -> f64 {
    mp2::correlation(2.0, 2, &rhf::HELIUM).total()
}

/// The share of helium's exact correlation that second order recovered in this basis.
pub fn helium_mp2_share() -> f64 {
    mp2::correlation(2.0, 2, &rhf::HELIUM).recovered(HELIUM_EXACT)
}

/// Beryllium's second-order total, Hartree.
pub fn beryllium_mp2_energy() -> f64 {
    mp2::correlation(4.0, 4, &rhf::BERYLLIUM).total()
}

/// The share of beryllium's exact correlation that second order recovered in six functions.
pub fn beryllium_mp2_share() -> f64 {
    mp2::correlation(4.0, 4, &rhf::BERYLLIUM).recovered(BERYLLIUM_EXACT)
}

/// The CI-Hy total of Clary and Handy (1976), 83 terms, Hartree: 73.5 per cent of neon's correlation. A published
/// number of a real calculation — not the exact limit, which no search in this repository has located, and which
/// is why neon's second-order row is measured against a truncated CI and says so.
pub const NEON_CI_HY: f64 = -128.829_8;

/// Lithium-plus's second-order total, Hartree.
pub fn lithium_plus_mp2_energy() -> f64 {
    mp2::correlation(3.0, 2, &rhf::LITHIUM_PLUS).total()
}

/// The hydrogen anion's second-order total, Hartree.
pub fn hydrogen_anion_mp2_energy() -> f64 {
    mp2::correlation(1.0, 2, &rhf::HYDROGEN_MINUS).total()
}

/// Neon's second-order total, Hartree.
pub fn neon_mp2_energy() -> f64 {
    mp2::correlation(10.0, 10, &rhf::NEON).total()
}

/// The share of the correlation *that CI recovered* that second order recovered: not a share of the exact residue,
/// because the exact residue is not a published number here.
pub fn neon_mp2_share_of_ci_hy() -> f64 {
    let second = mp2::correlation(10.0, 10, &rhf::NEON);
    second.e2 / (NEON_CI_HY - second.e_hf)
}

/// Neon, 1s²2s²2p⁶, Hartree — the first row whose basis carries `l = 1`.
pub fn neon_energy() -> f64 {
    rhf::solve(10.0, 10, &rhf::NEON).energy
}

/// The hydrogen anion's single-determinant energy, Hartree.
pub fn hydrogen_anion_energy() -> f64 {
    rhf::solve(1.0, 2, &rhf::HYDROGEN_MINUS).energy
}

/// Sixteen even-tempered `s` functions on the nucleus, `α_i = a·2.3^i` — the basis B3.11c gates on, built here
/// rather than stored so the row and the test that gates it cannot drift apart.
fn gaussian_basis(a: f64) -> [Primitive; rhf::MAX_FUNCTIONS] {
    let mut basis = [Primitive::s([0.0, 0.0, 0.0], a); rhf::MAX_FUNCTIONS];
    for (i, function) in basis.iter_mut().enumerate() {
        *function = Primitive::s([0.0, 0.0, 0.0], a * pow(2.3, i as f64));
    }
    basis
}

/// One closed-shell Gaussian RHF energy in Hartree, electronic plus nuclear.
fn gaussian_energy(charge: f64, electrons: usize, a: f64) -> f64 {
    let basis = gaussian_basis(a);
    gaussian_rhf::solve(&basis, &[([0.0, 0.0, 0.0], charge)], electrons, 300).energy
}

/// He, Li⁺ and Be from a Gaussian basis, Hartree — B3.11c's rows, and the first ones in this table whose integrals
/// come from the many-centre machinery rather than from prolate spheroidal coordinates.
pub fn helium_gaussian_energy() -> f64 {
    gaussian_energy(2.0, 2, 0.10)
}

/// Li⁺, the same solve at Z = 3.
pub fn lithium_plus_gaussian_energy() -> f64 {
    gaussian_energy(3.0, 2, 0.10)
}

/// Be, four electrons in two shells, from sixteen Gaussian functions with a tighter innermost exponent.
pub fn beryllium_gaussian_energy() -> f64 {
    gaussian_energy(4.0, 4, 0.03)
}

/// All-electron MP2 correction for fixed water geometry (95.72 pm, 104.45°).
/// The custom uncontracted O 5s3p / H 1s basis is a numerical benchmark,
/// not a chemically accurate model. Coordinates and exponents are in atomic units.
pub fn water_mp2_correlation() -> f64 {
    water_mp2().e2
}

fn water_mp2() -> mp2::Mp2 {
    let o = [0.0; 3];
    let h1 = [1.429_752_218_846_707_3, 0.0, 1.108_030_637_440_69];
    let h2 = [-h1[0], 0.0, h1[2]];
    let mut basis = [Primitive::s(o, 0.59121); 16];
    for (i, alpha) in [0.59121, 7.4535, 27.744, 123.19, 815.94]
        .into_iter()
        .enumerate()
    {
        basis[i] = Primitive::s(o, alpha);
    }
    for (i, alpha) in [0.27227, 1.3603, 6.7355].into_iter().enumerate() {
        for axis in 0..3 {
            basis[5 + 3 * i + axis] = Primitive::p(o, alpha, axis as u8);
        }
    }
    basis[14] = Primitive::s(h1, 0.85562);
    basis[15] = Primitive::s(h2, 0.85562);
    mp2::gaussian_correlation(&basis, &[(o, 8.0), (h1, 1.0), (h2, 1.0)], 10, 300)
}

/// The B3.1 to B3.4 and B3.11c–d rows.
pub const ROWS: [Row; 18] = [
    Row {
        id: "helium-hf-energy",
        quantity: "He Hartree-Fock energy, Ha",
        measure: helium_energy,
        published: -2.861_679_996,
        sigma: 1e-6,
        gate: Gate::Relative(1e-4),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "self-consistent 1s-SCF on a 4000-point grid; measured 8e-6, and the gate is twelve times that",
    },
    Row {
        id: "lithium-plus-hf",
        quantity: "Li+ Hartree-Fock energy, Ha",
        measure: lithium_plus_energy,
        published: -7.236_415,
        sigma: 1e-6,
        gate: Gate::Relative(1e-4),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "the same solve at Z = 3, measured 1.5e-5; a scaling error that cancelled at Z = 2 would surface here",
    },
    Row {
        id: "helium-correlation",
        quantity: "He correlation energy, Ha",
        measure: helium_correlation,
        published: -0.042_044,
        sigma: 1e-6,
        gate: Gate::Relative(1e-3),
        dataset: "drake-1999",
        revision: "1999",
        note: "exact non-relativistic energy minus ours: what a single determinant cannot carry",
    },
    Row {
        id: "helium-ie",
        quantity: "He ionisation energy, eV",
        measure: helium_ionisation_ev,
        published: 24.587_389,
        sigma: 1e-6,
        gate: Gate::Relative(3e-2),
        dataset: "nist-asd",
        revision: "2024",
        note: "Koopmans' -epsilon; the 1.6 per cent is correlation, i.e. the row above seen from the other end",
    },
    Row {
        id: "helium-basis-energy",
        quantity: "He Hartree-Fock energy, Ha",
        measure: helium_basis_energy,
        published: -2.861_679_996,
        sigma: 1e-6,
        gate: Gate::Relative(2e-4),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "same limit, five Slater functions and a Roothaan loop: method-independent; above the limit, \
               as variational",
    },
    Row {
        id: "beryllium-hf-energy",
        quantity: "Be Hartree-Fock energy, Ha",
        measure: beryllium_energy,
        published: -14.573_023,
        sigma: 1e-6,
        gate: Gate::Relative(5e-4),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "two shells, four electrons: the coupling B3.1 could not produce; the residue is basis, not grid",
    },
    Row {
        id: "beryllium-correlation",
        quantity: "Be correlation energy, Ha",
        measure: beryllium_correlation,
        published: -0.094_333,
        sigma: 1e-6,
        gate: Gate::Relative(2e-2),
        dataset: "drake-1999",
        revision: "1999",
        note: "exact minus ours: our HF energy is 9.4e-4 high, which is 1.0 per cent of a 0.094 Ha difference",
    },
    Row {
        id: "neon-hf-energy",
        quantity: "Ne Hartree-Fock energy, Ha",
        measure: neon_energy,
        published: -128.547_098,
        sigma: 1e-6,
        gate: Gate::Relative(2e-4),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "1s2 2s2 2p6: the R^k coupling on real p functions, three zeta per shell, residue basis not grid",
    },
    Row {
        id: "hydrogen-anion-hf",
        quantity: "H- Hartree-Fock energy, Ha",
        measure: hydrogen_anion_energy,
        published: -0.487_930,
        sigma: 1e-6,
        gate: Gate::Relative(2e-3),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "above -0.5: one determinant cannot bind two electrons, so the bound anion is correlation",
    },
    Row {
        id: "helium-mp2",
        quantity: "He second-order total, Ha",
        measure: helium_mp2_energy,
        published: -2.903_724_377,
        sigma: 1e-6,
        gate: Gate::Relative(1.5e-2),
        dataset: "drake-1999",
        revision: "1999",
        note: "one determinant leaves 1.45 per cent; second order carries 32 per cent of the residue to 0.99 per cent",
    },
    Row {
        id: "beryllium-mp2",
        quantity: "Be second-order total, Ha",
        measure: beryllium_mp2_energy,
        published: -14.667_356,
        sigma: 1e-6,
        gate: Gate::Relative(1e-2),
        dataset: "drake-1999",
        revision: "1999",
        note: "16 per cent of it, because the basis has no 2p; one p set takes the same sum to 38 per cent",
    },
    Row {
        id: "lithium-plus-mp2",
        quantity: "Li+ second-order total, Ha",
        measure: lithium_plus_mp2_energy,
        published: -7.279_913,
        sigma: 1e-6,
        gate: Gate::Relative(1e-2),
        dataset: "drake-1999",
        revision: "1999",
        note: "the same two-electron sum at Z = 3 in three functions: 30 per cent of the correlation against \
               helium's 32",
    },
    Row {
        id: "hydrogen-anion-mp2",
        quantity: "H- second-order total, Ha",
        measure: hydrogen_anion_mp2_energy,
        published: -0.527_751_016_5,
        sigma: 1e-6,
        gate: Gate::Relative(8e-2),
        dataset: "drake-1999",
        revision: "1999",
        note: "-0.4875 to -0.5004: the determinant could not bind the anion, second order does, 5 per cent short",
    },
    Row {
        id: "neon-mp2",
        quantity: "Ne second-order total, Ha",
        measure: neon_mp2_energy,
        published: NEON_CI_HY,
        sigma: 1e-6,
        gate: Gate::Relative(2e-3),
        dataset: "clary-handy-1976",
        revision: "1976",
        note: "published value is an 83-term CI-Hy, 73.5 per cent of the correlation, not the exact limit: a bound",
    },
    Row {
        id: "helium-gaussian-energy",
        quantity: "He Hartree-Fock energy, Ha",
        measure: helium_gaussian_energy,
        published: -2.861_679_996,
        sigma: 1e-6,
        gate: Gate::Relative(1e-4),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "sixteen even-tempered Gaussians: measured 1.9e-7 relative, and the residue is the basis, not the loop",
    },
    Row {
        id: "lithium-plus-gaussian-energy",
        quantity: "Li+ Hartree-Fock energy, Ha",
        measure: lithium_plus_gaussian_energy,
        published: -7.236_415_2,
        sigma: 1e-6,
        gate: Gate::Relative(1e-4),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "Z = 3 in the same Gaussian basis: measured 4.4e-7 relative, so the Gaussian integrals scale \
               as they should",
    },
    Row {
        id: "beryllium-gaussian-energy",
        quantity: "Be Hartree-Fock energy, Ha",
        measure: beryllium_gaussian_energy,
        published: -14.573_023,
        sigma: 1e-6,
        gate: Gate::Relative(1e-4),
        dataset: "froese-fischer-1977",
        revision: "1977",
        note: "two shells on a Gaussian basis: measured 3.6e-6 relative, the tightest the even-tempered set allows",
    },
    Row {
        id: "water-mp2-vs-pyscf",
        quantity: "H₂O MP2 correction, Ha",
        measure: water_mp2_correlation,
        published: -0.126_831_750_952_2,
        sigma: 0.0,
        gate: Gate::Relative(1e-7),
        dataset: "pyscf-water-5s3p-1s",
        revision: "2.15.1",
        note: "PySCF Cartesian all-electron RHF/MP2 at fixed geometry and the same 16-function basis; 1e-7 \
               relative allows numerical differences, not chemical accuracy or complete-basis agreement",
    },
];

/// Write both tables: the gated rows, and the per-system fidelity table underneath them.
pub fn write_report<W: core::fmt::Write>(w: &mut W) -> core::fmt::Result {
    let head = "B3.1-B3.4 and B3.11c-d - atoms and water (reference values pinned per row)";
    write_table(w, head, &ROWS)?;
    write_basis_table(w)
}

/// The fidelity table: what each basis delivers against the exact non-relativistic energy, and how far the
/// basis is from the virial theorem it should satisfy exactly.
///
/// Only the four systems with a published reference are here. The Be-like isoelectronic series — B⁺, C²⁺,
/// N³⁺, which the same code computes — is left out on purpose: those would need basis sets scaled per Z, and a
/// table of numbers with no reference to be measured against is a newsletter, not a gate.
fn write_basis_table<W: core::fmt::Write>(w: &mut W) -> core::fmt::Result {
    writeln!(
        w,
        "\nB3.2 - basis against the exact non-relativistic energy, per system"
    )?;
    writeln!(
        w,
        "{:<4} {:>13} {:>13} {:>11} {:>9} {:>9} {:>8}",
        "sys", "E_rhf (Ha)", "E_exact (Ha)", "corr (Ha)", "virial", "IE (eV)", "fns"
    )?;
    let he = rhf::solve(2.0, 2, &rhf::HELIUM);
    basis_line(w, "He", &he, HELIUM_EXACT)?;
    let be = rhf::solve(4.0, 4, &rhf::BERYLLIUM);
    basis_line(w, "Be", &be, BERYLLIUM_EXACT)?;
    let li = rhf::solve(3.0, 2, &rhf::LITHIUM_PLUS);
    basis_line(w, "Li+", &li, -7.279_913)?;
    let hm = rhf::solve(1.0, 2, &rhf::HYDROGEN_MINUS);
    basis_line(w, "H-", &hm, -0.527_751)?;
    writeln!(
        w,
        "note: H- is above -0.5 at the HF level, so its -epsilon is a virtual level, not an ionisation energy"
    )
}

/// One line of the fidelity table.
fn basis_line<W: core::fmt::Write>(
    w: &mut W,
    label: &str,
    s: &rhf::Solution,
    exact: f64,
) -> core::fmt::Result {
    writeln!(
        w,
        "{:<4} {:>13.9} {:>13.9} {:>11.6} {:>9.1e} {:>9.3} {:>8}",
        label,
        s.energy,
        exact,
        s.correlation(exact),
        s.virial_residual(),
        s.ionisation_ev(),
        s.count
    )
}

#[cfg(test)]
mod tests {
    extern crate std;

    use helicity_dmath::fabs;

    use crate::rules::{deviation, passes};

    use super::*;

    #[test]
    fn water_reference_has_the_expected_energy_and_partition() {
        let m = water_mp2();
        assert!(helicity_dmath::fabs(m.e_hf - (-75.690_578_011_469)) < 1e-8);
        assert_eq!((m.occupied, m.virtuals, m.amplitudes), (5, 11, 3025));
    }

    #[test]
    fn every_b3_row_is_inside_its_gate() {
        for row in &ROWS {
            let d = deviation(row);
            assert!(passes(row), "{} deviates by {:e}", row.id, d);
        }
    }

    #[test]
    fn the_gate_can_fail() {
        let mut row = ROWS[0];
        row.published *= 1.01;
        assert!(!passes(&row));
    }

    #[test]
    fn the_correlation_energy_is_negative_and_the_ionisation_is_positive() {
        // Sign errors are the failure mode that a magnitude-only gate cannot see.
        assert!(helium_correlation() < 0.0);
        assert!(helium_ionisation_ev() > 0.0);
        assert!(helium_energy() > HELIUM_EXACT);
    }

    #[test]
    fn the_two_methods_agree_across_atoms() {
        // Shooting and the basis expansion share no code path beyond the grid step; both must reach the same
        // limit for helium, and beryllium must land below it by more than helium does.
        let gap = scf::solve(2.0, -3.0, -0.55).energy - helium_basis_energy();
        assert!((-2e-3..2e-3).contains(&gap), "gap {:e}", gap);
        assert!(beryllium_energy() < -14.0);
        assert!(beryllium_correlation() < helium_correlation());
    }

    #[test]
    fn the_hydrogen_anion_row_records_an_unbound_determinant() {
        // The physical statement, at the closure level: one determinant puts H- above a proton plus a free
        // electron, so the anion that chemistry knows is entirely a correlation effect. Second order is the first
        // thing in this repository to put it below: -0.5004 against -0.5, and still 5 per cent short of -0.5278.
        assert!(hydrogen_anion_energy() > -0.5);
        let anion = hydrogen_anion_mp2_energy();
        assert!(anion < -0.5, "second order left the anion unbound: {anion}");
        assert!(
            anion > -0.527_751_016_5,
            "second order overshot the exact anion"
        );
    }

    #[test]
    fn second_order_recovers_the_share_it_claims() {
        // The rows gate the totals; these three numbers are the physical claim underneath them, and they are the
        // ones that move if the transform, the denominator or the spin bookkeeping is wrong. The helium figure sits
        // below the 41.3 per cent that radial correlation is known to be worth, which is what an s-only basis must
        // do; the beryllium figure is the missing 2p, and one 2p set is measured to lift it to 38 per cent in
        // `helicity_laws::mp2`.
        let helium = helium_mp2_share();
        assert!(fabs(helium - 0.3185) < 1e-3);
        let beryllium = beryllium_mp2_share();
        assert!(fabs(beryllium - 0.1597) < 1e-3);
        let neon = neon_mp2_share_of_ci_hy();
        assert!(fabs(neon - 0.5413) < 1e-3);
    }

    #[test]
    fn the_table_renders_every_row() {
        let mut out = std::string::String::new();
        write_report(&mut out).expect("writes to a String");
        for row in &ROWS {
            assert!(out.contains(row.id));
        }
        for label in ["He", "Be", "Li+", "H-"] {
            assert!(out.contains(label), "missing {}", label);
        }
    }
}
