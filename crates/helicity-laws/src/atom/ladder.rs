//! The ionisation ladder: neutral, cation, and anion, each solved as its own ground state.
//!
//! The first ionisation energy and the electron affinity are differences between three self-consistent
//! atoms on one mesh with one method, so the mesh error largely cancels in the difference. The anion is
//! the interesting rung: when the field binds no such atom the rung carries the typed reason instead of a
//! plausible finite number, which is the physically correct answer for a noble gas.
//!
//! The production functional's potential carries the van Leeuwen–Baerends −1/r tail
//! (`xc::Functional::Lb94`), so the anion leg binds where reality binds: H⁻/F⁻/Cl⁻ solve (measured
//! 2026-12-26 against the tracked affinities: Δ +0.07/+0.58/+0.25 eV), and the noble gases and
//! alkaline earths refuse as [`AtomError::Unbound`]. One ghost remains possible in principle: the
//! −1/r tail over an asymptotically neutral atom binds a mesh-scale state (Kr/Xe/Rn settle with the
//! extra electron at ε ≈ −0.002…−0.005 Ha, total above the neutral), so [`ladder`] reports any anion
//! solution not below its neutral as the typed refusal at that shell — binding means below the
//! neutral. (Under pure LSDA this leg lost H⁻/F⁻/Cl⁻ outright — the missing tail, diagnosed by a
//! fractional-charge ramp; see `xc::Functional::Lb94`.) Borderline affinities near zero remain
//! solver-sensitive; the sign of a truly marginal case is not yet a result.

use super::grid::Grid;
use super::ground::{ground, search_from};
use super::kohn_sham::{self, AtomError, Method, Shell, Solution};
use alloc::vec;
use alloc::vec::Vec;
use helicity_dmath::fmin;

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
/// is [`Rung::Missing`] with [`AtomError::Unbound`], not an error and not a number. A solved anion that
/// sits at or above its neutral's total is reported the same way: binding means below the neutral
/// (a −1/r-tailed potential can hold a mesh-scale ghost electron there — see the module note).
///
/// The cation comes from [`ground_pair`]: reached adiabatically from the neutral, in the neutral's
/// self-consistent basin, rather than solved cold. (The cold pair it replaced could land the two
/// rungs in different 4f branches — measured 2026-12-23, audit doc run 4 — and a cold occupation
/// search could descend into a core-hole stationary point; both failure modes are recorded on
/// [`ground_pair`].)
pub fn ladder(z: u32, method: Method, grid: &Grid) -> Result<Ladder, AtomError> {
    let (neutral, cation) = ground_pair(z, method, grid)?;
    // The anion's potential tail is `z - (z + 1) + 1 = 0`, so the Thomas-Fermi start binds no outer
    // electron at all; the neutral's converged field does. Its exchange splitting does not transfer --
    // it encodes the neutral's open shells, and a closed-shell anion would start with one spin channel
    // raised out of the field -- so the screening carries over and the splitting is rebuilt from the seed.
    let mut start = neutral.field.clone();
    start.splitting = vec![0.0; grid.len()];
    let anion = match ground(z, z as f64 + 1.0, method, grid, Some(&start)) {
        Ok(solution) if solution.energy < neutral.energy => Rung::Solved(solution),
        Ok(solution) => {
            // Solved, but not below the neutral — not a bound anion. A −1/r-tailed potential over an
            // asymptotically neutral atom binds a mesh-scale ghost state (Kr/Xe/Rn under LB94 settle
            // with the extra electron at ε ≈ −0.002…−0.005 Ha and the total ~0.5 eV above the
            // neutral; probed 2026-12-26 — the seeded solve refuses it, the occupation search finds
            // it). Binding means below the neutral, so the rung carries the typed refusal at the
            // ghost shell instead of a negative affinity dressed as a number.
            let homo = solution
                .levels
                .iter()
                .filter(|level| level.electrons > 0.0)
                .max_by(|a, b| {
                    a.energy
                        .partial_cmp(&b.energy)
                        .unwrap_or(core::cmp::Ordering::Equal)
                });
            match homo {
                Some(level) => Rung::Missing(AtomError::Unbound {
                    n: level.n,
                    l: level.l,
                }),
                None => Rung::Solved(solution),
            }
        }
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
    let (neutral, cation) = ground_pair(z, method, grid)?;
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

/// The neutral and its cation solved as one pair, in one self-consistent basin.
///
/// The cation is reached adiabatically from the neutral rather than solved cold. An f shell carries
/// two self-consistent branches (probed 2026-12-26 under the Dirac functional: Yb's neutral holds
/// 4f at −0.10 hartree in the shallow branch, its cation at −0.85 in the deep one), and two cold
/// solves land wherever the Thomas–Fermi start drops them; across branches the difference is not an
/// ionisation energy. A cold occupation search can do worse — probed 2026-12-26, Ho+'s search
/// descended stepwise into a 4f13 5p5 core-hole stationary point 16.8 hartree below the sane
/// cation, and the resulting "ionisation energy" was −451 eV. So: the neutral's HOMO electron is
/// removed in fractional steps (a quarter at a time, halving the step whenever a step will not
/// settle), the HOMO channel re-read from the latest field each step — Dy removes 4f first, then 6s
/// once the relaxing field drops 4f below it — every step seeded from the last field. The endpoint
/// is the basin-consistent cation: the ΔSCF state an ionisation energy names. Where the path will
/// not settle, the fallbacks are a direct seeded solve removing the outermost shell's electron (the
/// channel spectroscopy ionises; in a shallow-branch field the HOMO by band energy can be a 4f
/// electron the branch itself raised — Yb's cation only settles from this start), then the
/// HOMO-channel direct solve, then the cold search. The endpoint (or a fallback solve) is refined
/// by band-inversion promotions only; see [`super::ground::search_from`].
///
/// Selection is by convergence, never by energy: a basin-consistent endpoint can sit above a lower
/// foreign-branch stationary point, and rejecting it for the lower one is exactly the cross-branch
/// difference this pair exists to avoid. Convergence under the Dirac functional was the residual
/// defect here (probed 2026-12-26): the Tm/Lr cations and the Ho/Er neutrals cycled at a ~1e-4
/// hartree residual for the full iteration cap, traced to the polarised-Dirac assembly — the
/// Ritz-state selection (now by first-basis weight) and the Gram-Schmidt inclusion threshold for
/// the opposite-spin difference function (now 1e-5; see `second_variation`). Under those fixes
/// every Dirac rung in the Curve B band settles by this path (audit addenda, 2026-12-27: under
/// Dirac/LB94, 53/54 genuine within 1.0 eV, MAE 0.1560 eV, no unsolved rungs, no artifacts).
pub fn ground_pair(z: u32, method: Method, grid: &Grid) -> Result<(Solution, Solution), AtomError> {
    let neutral = ground(z, z as f64, method, grid, None)?;
    let endpoint = continuation_cation(z, method, grid, &neutral)
        .ok()
        .or_else(|| direct_cation(z, method, grid, &neutral, outer_shell(&neutral)))
        .or_else(|| direct_cation(z, method, grid, &neutral, homo_shell(&neutral)));
    let cation = match endpoint {
        Some(end) => refine_cation(z, method, grid, end),
        None => ground(z, z as f64 - 1.0, method, grid, None)?,
    };
    Ok((neutral, cation))
}

/// Remove one HOMO electron from `neutral`'s occupation in fractional steps, re-reading the HOMO
/// channel from the latest solution each step and halving the step whenever a step will not settle.
fn continuation_cation(
    z: u32,
    method: Method,
    grid: &Grid,
    neutral: &Solution,
) -> Result<Solution, AtomError> {
    let mut occ = shells_of(neutral);
    let mut field = neutral.field.clone();
    let mut sol = neutral.clone();
    let mut remaining = 1.0;
    let mut step = 0.25;
    while remaining > 1e-12 {
        let Some((hn, hl)) = homo_shell(&sol) else {
            return Err(AtomError::NotConverged {
                residual: f64::INFINITY,
            });
        };
        let delta = fmin(step, remaining);
        let trial = shifted(&occ, hn, hl, -delta);
        match kohn_sham::solve(z, &trial, method, grid, Some(&field)) {
            Ok(next) => {
                occ = trial;
                field = next.field.clone();
                sol = next;
                remaining -= delta;
            }
            Err(error) => {
                step *= 0.5;
                if step < 1.0 / 64.0 {
                    return Err(error);
                }
            }
        }
    }
    Ok(sol)
}

/// The cation by one seeded solve with the electron taken from `channel` of the neutral's occupation.
fn direct_cation(
    z: u32,
    method: Method,
    grid: &Grid,
    neutral: &Solution,
    channel: Option<(u32, u32)>,
) -> Option<Solution> {
    let (hn, hl) = channel?;
    let occ = shifted(&shells_of(neutral), hn, hl, -1.0);
    kohn_sham::solve(z, &occ, method, grid, Some(&neutral.field)).ok()
}

/// A seeded endpoint made integer and refined by screened promotions (no neighbour probes).
fn refine_cation(z: u32, method: Method, grid: &Grid, endpoint: Solution) -> Solution {
    let occ = shells_of(&endpoint);
    let snapped = snap(&occ, z - 1);
    let incumbent = if snapped == occ {
        endpoint
    } else {
        match kohn_sham::solve(z, &snapped, method, grid, Some(&endpoint.field)) {
            Ok(sol) => sol,
            Err(_) => return endpoint,
        }
    };
    search_from(z, method, grid, shells_of(&incumbent), incumbent, false)
}

/// A solution's occupation as shells: spin channels merged, `(n, l)` sorted.
fn shells_of(solution: &Solution) -> Vec<Shell> {
    let mut shells: Vec<Shell> = Vec::new();
    for level in &solution.levels {
        match shells.iter_mut().find(|s| s.n == level.n && s.l == level.l) {
            Some(shell) => shell.electrons += level.electrons,
            None => shells.push(Shell {
                n: level.n,
                l: level.l,
                electrons: level.electrons,
            }),
        }
    }
    shells.sort_by(|a, b| (a.n, a.l).cmp(&(b.n, b.l)));
    shells
}

/// The least-bound occupied channel of a solution, by band energy.
fn homo_shell(solution: &Solution) -> Option<(u32, u32)> {
    solution
        .levels
        .iter()
        .filter(|level| level.electrons > 1e-9)
        .max_by(|a, b| a.energy.total_cmp(&b.energy))
        .map(|level| (level.n, level.l))
}

/// The outermost occupied shell: highest `n`, then highest `l` — the spectroscopic removal channel.
fn outer_shell(solution: &Solution) -> Option<(u32, u32)> {
    shells_of(solution)
        .iter()
        .filter(|shell| shell.electrons > 1e-9)
        .max_by(|a, b| (a.n, a.l).cmp(&(b.n, b.l)))
        .map(|shell| (shell.n, shell.l))
}

/// `shells` with `delta` electrons added to one subshell (negative removes); emptied shells drop out.
fn shifted(shells: &[Shell], hn: u32, hl: u32, delta: f64) -> Vec<Shell> {
    let mut out: Vec<Shell> = shells.to_vec();
    for shell in out.iter_mut() {
        if shell.n == hn && shell.l == hl {
            shell.electrons += delta;
        }
    }
    out.retain(|shell| shell.electrons > 1e-9);
    out
}

/// Integer occupations nearest `shells`, holding `total` electrons: floor each shell, then give the
/// remaining electrons to the shells with the largest fractional parts.
fn snap(shells: &[Shell], total: u32) -> Vec<Shell> {
    let mut out: Vec<Shell> = shells
        .iter()
        .map(|shell| Shell {
            n: shell.n,
            l: shell.l,
            electrons: (shell.electrons as u32) as f64,
        })
        .collect();
    let placed: i64 = out.iter().map(|shell| shell.electrons as i64).sum();
    let mut left = total as i64 - placed;
    let mut order: Vec<(usize, f64)> = shells
        .iter()
        .enumerate()
        .map(|(i, shell)| (i, shell.electrons - (shell.electrons as u32) as f64))
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (i, _) in order {
        if left <= 0 {
            break;
        }
        out[i].electrons += 1.0;
        left -= 1;
    }
    out.retain(|shell| shell.electrons > 0.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xc::Functional;
    use alloc::vec;
    use helicity_dmath::fabs;

    fn lsda() -> Method {
        Method {
            functional: Functional::Lsda,
            relativity: kohn_sham::Relativity::None,
            spin_polarised: true,
        }
    }

    #[test]
    fn iron_pair_takes_the_4s_electron() {
        // The adiabatic cation of iron is 3d6 4s1: the neutral's 4s electron removed, nothing
        // promoted — the pair difference is the ionisation energy of one atom in one basin.
        let grid = kohn_sham::mesh(26);
        let (neutral, cation) = ground_pair(26, lsda(), &grid).expect("iron pair");
        let occ = shells_of(&cation);
        let has = |n: u32, l: u32, e: f64| {
            occ.iter()
                .any(|s| s.n == n && s.l == l && fabs(s.electrons - e) < 1e-9)
        };
        assert!(has(3, 2, 6.0), "3d6 retained: {occ:?}");
        assert!(has(4, 0, 1.0), "one 4s electron left: {occ:?}");
        let ie = (cation.energy - neutral.energy) * 27.211_386_245_988;
        assert!(ie > 7.5 && ie < 8.5, "iron IE {ie} eV");
    }

    #[test]
    fn snap_holds_the_electron_count() {
        let shells = vec![
            Shell {
                n: 4,
                l: 3,
                electrons: 13.5,
            },
            Shell {
                n: 6,
                l: 0,
                electrons: 1.5,
            },
            Shell {
                n: 5,
                l: 2,
                electrons: 0.0,
            },
        ];
        let snapped = snap(&shells, 15);
        let total: f64 = snapped.iter().map(|s| s.electrons).sum();
        assert_eq!(total, 15.0);
        assert_eq!(snapped.len(), 2);
    }
}
