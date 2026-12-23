//! The ionisation ladder: neutral, cation, and anion, each solved as its own ground state.
//!
//! The first ionisation energy and the electron affinity are differences between three self-consistent
//! atoms on one mesh with one method, so the mesh error largely cancels in the difference. The anion is
//! the interesting rung: when the field binds no such atom the rung carries the typed reason instead of a
//! plausible finite number, which is the physically correct answer for a noble gas.
//!
//! Known limitation, recorded rather than hidden: the field iteration's residual is density-weighted, so
//! it barely sees the outer region where a shallow extra electron lives, and for several anions whose
//! binding is real (chlorine and selenium: spin-polarised LDA binds them by 2.7 and 1.2 eV in pyscf's
//! aug-cc-pVTZ) it drives the outer potential past the point where the state exists and reports
//! [`AtomError::Unbound`] for a solver failure. Noble gases, hydrogen, and the alkaline-earth anions are
//! unbound in both implementations; Br is bound in both. The sign of a borderline affinity from this
//! solver is not yet a result.

use super::grid::Grid;
use super::ground::ground;
use super::kohn_sham::{AtomError, Method, Solution};
use alloc::vec;

/// One non-neutral rung: the solved atom, or the typed reason there is no such atom.
#[derive(Clone, Debug)]
pub enum Rung {
    /// The self-consistent solution at this electron count.
    Solved(Solution),
    /// The field binds no such atom, or the solve did not settle.
    Missing(AtomError),
}

/// The three rungs of element `z` that the ionisation ladder reads from.
#[derive(Clone, Debug)]
pub struct Ladder {
    /// Nuclear charge.
    pub z: u32,
    /// The neutral atom: `z` electrons.
    pub neutral: Solution,
    /// The singly charged cation: `z - 1` electrons (zero for hydrogen).
    pub cation: Solution,
    /// The anion: `z + 1` electrons, or why it does not exist.
    pub anion: Rung,
}

/// Solve the three rungs of element `z`.
///
/// The neutral and the cation are required — an element whose cation does not converge is a solver
/// failure and comes back as [`AtomError`]. The anion is recorded either way: an unbound extra electron
/// is [`Rung::Missing`] with [`AtomError::Unbound`], not an error and not a number.
///
/// Known limitation, probed 2026-12-23 and documented rather than papered over: seeding the cation
/// from the neutral's converged field does not keep the two rungs in one self-consistent 4f basin
/// under RLDA — the f-element cations (Tb, Tm, Yb) walk out of the seeded basin to their own
/// electron-count attractor, and for Tm under plain LSDA the seeded base configuration even loses
/// its 4f before the occupation search can run. A cold cation is the behaviour the measured WP2
/// bands were pre-registered against, so both rungs stay cold and the basin inconsistency between
/// the f-element rungs is carried as a documented residual (see the audit doc).
pub fn ladder(z: u32, method: Method, grid: &Grid) -> Result<Ladder, AtomError> {
    let neutral = ground(z, z as f64, method, grid, None)?;
    let cation = ground(z, z as f64 - 1.0, method, grid, None)?;
    // The anion's potential tail is `z - (z + 1) + 1 = 0`, so the Thomas-Fermi start binds no outer
    // electron at all; the neutral's converged field does. Its exchange splitting does not transfer --
    // it encodes the neutral's open shells, and a closed-shell anion would start with one spin channel
    // raised out of the field -- so the screening carries over and the splitting is rebuilt from the seed.
    let mut start = neutral.field.clone();
    start.splitting = vec![0.0; grid.len()];
    let anion = match ground(z, z as f64 + 1.0, method, grid, Some(&start)) {
        Ok(solution) => Rung::Solved(solution),
        Err(error) => Rung::Missing(error),
    };
    Ok(Ladder {
        z,
        neutral,
        cation,
        anion,
    })
}

/// The first ionisation energy of `z` without solving the anion rung: neutral and cation on `grid`.
pub fn first_ionisation(z: u32, method: Method, grid: &Grid) -> Result<f64, AtomError> {
    let neutral = ground(z, z as f64, method, grid, None)?;
    let cation = ground(z, z as f64 - 1.0, method, grid, None)?;
    Ok(cation.energy - neutral.energy)
}

impl Ladder {
    /// The first ionisation energy, hartree: `E(cation) − E(neutral)`.
    pub fn first_ionisation(&self) -> f64 {
        self.cation.energy - self.neutral.energy
    }

    /// The electron affinity, hartree, signed: positive when the anion binds below the neutral. An
    /// unbound anion is [`AtomError`], never a coerced zero.
    pub fn electron_affinity(&self) -> Result<f64, AtomError> {
        match &self.anion {
            Rung::Solved(anion) => Ok(self.neutral.energy - anion.energy),
            Rung::Missing(error) => Err(*error),
        }
    }
}
