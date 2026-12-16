//! B3.5 to B3.10: the two-centre ladder for H₂, as battery rows.
//!
//! B3.1 to B3.4's rows are atoms, and the closure table has carried them since. The H₂ numbers that B3.5 to B3.10
//! produced were gated *inside* `helicity-laws`' tests — a real gate, but not the one the player or a reviewer
//! reads. This module puts them in the table, which is the product (`docs/BLOCKS.md`, part C).
//!
//! Three rows, and all three are **weak on purpose**, because H₂ is where the plan is honest about how far the
//! ladder reaches rather than where it is finished:
//!
//! * **`h2-total-energy`** — the correlated total against the exact non-relativistic energy at the same separation
//!   (Kolos–Wolniewicz, R = 1.4 a₀). We sit 1.5 × 10⁻² high: **89.9 %** of the binding energy, up from 84.4 % before
//!   the π channel existed. The published number is the *exact* answer, so this row cannot be made tight by better
//!   arithmetic — only by a better basis, and the residue is now a σ-basis residue: B3.10c measured what the π
//!   channel is worth and it is 24.8 kJ/mol of the 71 that were missing, not all of them.
//! * **`h2-binding-energy`** — `D_e` in kJ/mol, `2E(H) − E(H₂)` with the exact `E(H) = −0.5 Ha`, **411.6** against
//!   458.1. The same gap in the unit chemistry uses. This is the number `docs/BLOCKS.md` quotes as the ladder's
//!   current rung, and it is the one a reader should check against 458.1 rather than against our own prose.
//! * **`h2-r-e`** — the equilibrium separation, from the vertex of the parabola through three computed energies at
//!   1.37, 1.38 and 1.39 a₀ of the *polarized* solve, which is the model B3.6's 1.379 bohr came from. 1.379
//!   against the published 1.4009: 1.6 % short. This row is deliberately still the two-function solve — a π
//!   function is non-bonding and does not shorten a bond, so the number would not move, and the row would cost
//!   three correlated solves to say so.
//!
//! What is *not* here: the 298 K atomisation enthalpy (435.99 kJ/mol). `D_0` needs zero-point energy, which needs
//! a Hessian, which needs the second derivative of a surface this basis has not got. Quoting `D_e` against `D_0`
//! is the mistake `docs/BLOCKS.md` B3.5 was written to stop, so the row does not do it.

use core::sync::atomic::{AtomicU64, Ordering};

use helicity_laws::h2::{polarized, with_pi};
use helicity_laws::spheroid::DEFAULT;

use crate::rules::{write_table, Gate, Row};

/// The separation every published number below is quoted at, bohr. Kolos–Wolniewicz tabulate the exact energy
/// along the whole curve, so R = 1.4 is a comparison and not an extrapolation.
pub const R: f64 = 1.4;

/// The σ exponent, from B3.6's scan (ζ_s = 1.19 minimised the 1s-only energy at this separation).
pub const ZETA_S: f64 = 1.19;

/// The σ-polarisation exponent, from B3.6's scan.
pub const ZETA_P: f64 = 2.0;

/// The π exponent, from B3.10c's scan: 1.80 minimises the total energy at [`R`]. The scan was run at `MEDIUM` and
/// the curve is flat — `D_e` 411.7 kJ/mol at 1.40, 414.7 at 1.80, 412.8 at 2.20 — so the minimum's exact position
/// is worth under 2 kJ/mol. A chosen parameter, disclosed as one.
pub const ZETA_PI: f64 = 1.8;

/// Hartree in kJ/mol — the conversion `docs/BLOCKS.md` quotes D_e in, with every digit the constant has.
pub const HARTREE_KJ: f64 = 2_625.499_639_479_9;

/// The exact non-relativistic energy of H₂ at R = 1.4 a₀, Hartree (Kolos & Wolniewicz 1968).
pub const H2_EXACT_14: f64 = -1.174_475_6;

/// The exact `D_e` in kJ/mol: `2(−½) − E_exact`, with the hydrogen atom exact to all the digits it has.
pub const D_E_EXACT_KJ: f64 = -(1.0 + H2_EXACT_14) * HARTREE_KJ;

/// The published equilibrium separation, bohr (74.14 pm at 52.9177 pm/bohr).
pub const R_E_PUBLISHED: f64 = 1.400_9;

/// The B3.10c solve at [`R`] with the B3.6 and B3.10c exponents, computed at most once per process.
///
/// The σ solve plus the π block is the most expensive thing in the battery, and two rows plus the example plus the
/// tests would run it five times for one number. The memo is a bit-pattern in an atomic, not a stored claim: the
/// value is recomputable from the law at any moment, which is the condition `docs/PHYSICS.md` §7 puts on a cache.
fn correlated_total() -> f64 {
    static BITS: AtomicU64 = AtomicU64::new(0);
    let cached = BITS.load(Ordering::Relaxed);
    if cached != 0 {
        return f64::from_bits(cached);
    }
    let total = with_pi(R, ZETA_S, ZETA_P, ZETA_PI, DEFAULT).total;
    BITS.store(total.to_bits(), Ordering::Relaxed);
    total
}

/// The correlated total energy, Hartree.
pub fn total_energy() -> f64 {
    correlated_total()
}

/// `D_e` in kJ/mol: the binding energy against two free hydrogen atoms.
pub fn binding_kj() -> f64 {
    -(1.0 + correlated_total()) * HARTREE_KJ
}

/// The equilibrium separation from three computed energies, bohr.
///
/// The vertex of the parabola through three equally spaced points is `x₂ + h/2 · (y₁ − y₃)/(y₁ − 2y₂ + y₃)`,
/// which is exact for a quadratic and needs no search. The bracket and the model are B3.6's: the *two*-function
/// polarized solve, not the four-function correlated one. That is the model the 1.379 bohr value in
/// `docs/BLOCKS.md` B3.6 came from, so the row measures the same quantity the document quotes — and it costs
/// three cheap solves rather than three of the expensive ones.
pub fn equilibrium_bohr() -> f64 {
    let step = 0.01;
    let energy = |r: f64| polarized(r, ZETA_S, ZETA_P, DEFAULT).total;
    let first = energy(R - 3.0 * step);
    let middle = energy(R - 2.0 * step);
    let last = energy(R - step);
    0.5 * step * (first - last) / (first - 2.0 * middle + last) + (R - 2.0 * step)
}

/// The B3.5 to B3.9 rows.
pub const ROWS: [Row; 3] = [
    Row {
        id: "h2-total-energy",
        quantity: "H2 correlated total energy, Ha",
        measure: total_energy,
        published: H2_EXACT_14,
        sigma: 1e-6,
        gate: Gate::Relative(2e-2),
        dataset: "kolos-wolniewicz-1968",
        revision: "1968",
        note: "exact curve at the same R; 89.9 per cent of the binding, and the residue is now the sigma \
               basis, not a missing channel",
    },
    Row {
        id: "h2-binding-energy",
        quantity: "H2 D_e, kJ/mol",
        measure: binding_kj,
        published: D_E_EXACT_KJ,
        sigma: 0.1,
        gate: Gate::Relative(1.3e-1),
        dataset: "kolos-wolniewicz-1968",
        revision: "1968",
        note: "D_e and not D_0: no zero-point energy claimed; the pi channel was 24.8 of the 71 kJ/mol and \
               the rest is basis",
    },
    Row {
        id: "h2-r-e",
        quantity: "H2 equilibrium separation, bohr",
        measure: equilibrium_bohr,
        published: R_E_PUBLISHED,
        sigma: 1e-4,
        gate: Gate::Relative(3e-2),
        dataset: "kolos-wolniewicz-1968",
        revision: "1968",
        note: "vertex of the parabola through three two-function energies; 1.6 per cent short is what one \
               polarisation function does",
    },
];

/// Write the two-centre table.
pub fn write_report<W: core::fmt::Write>(w: &mut W) -> core::fmt::Result {
    let head = "B3.5-B3.10 - two centres (published values pinned per row)";
    write_table(w, head, &ROWS)
}
