//! Which shells hold how many electrons, decided by total energy rather than by a filling rule.
//!
//! The Madelung sequence in [`crate::generated_table`] is the starting point, not the answer. From it this
//! module takes every one- and two-electron promotion that the converged band energies suggest — an occupied
//! state sitting above an empty one — solves each candidate, and keeps a move only when it lowers the total
//! energy by more than the numerical noise. Iterate until nothing improves and the Cr/Cu promotions, the
//! palladium and platinum exceptions, and the cerium and actinide anomalies are consequences of solved
//! energies instead of corrections applied to a table.
//!
//! The search runs spin-polarised: the pairing penalty that keeps manganese at 3d5 4s2 rather than 3d6 4s1
//! exists only in the exchange splitting, and an unpolarised field over-stabilises every open d shell.
//!
//! The band-energy inversion is a screen for ordering trials, not a proof of local optimality — probed
//! 2026-12-26 on iron: Fe+ from its Madelung base (3d5 4s2, since 4s fills before 3d) shows no 4s→3d
//! inversion because ε(3d↓) read in the 3d5 field ignores the shell's relaxation once the electron moves,
//! yet the self-consistent 3d6 4s1 total sits 0.148 Ha lower. So when the inversion moves stop improving,
//! the search probes one-electron moves between subshells adjacent in the Madelung sequence and lets the
//! self-consistent totals judge those too. Every accepted configuration, from either phase, is a strict
//! total-energy descent; the phases differ only in which trials get bought.

use super::grid::Grid;
use super::kohn_sham::{self, AtomError, Field, Method, Shell, Solution};
use crate::generated_table::AUFBAU;
use alloc::vec::Vec;
use helicity_dmath::{fabs, fmax, fmin};

/// The largest band-energy inversions tried in one round; equal-sized moves tie in Madelung order.
const CANDIDATES: usize = 8;
/// Promotion rounds before the configuration is accepted as a local minimum.
const ROUNDS: usize = 8;

/// The Madelung filling of `electrons`, each subshell holding up to its capacity.
fn aufbau(electrons: f64) -> Result<Vec<Shell>, AtomError> {
    let mut left = electrons;
    let mut shells = Vec::new();
    for subshell in AUFBAU {
        if left <= 1e-9 {
            break;
        }
        let take = fmin(left, subshell.capacity as f64);
        shells.push(Shell {
            n: subshell.n as u32,
            l: subshell.l as u32,
            electrons: take,
        });
        left -= take;
    }
    if left > 1e-9 {
        return Err(AtomError::Unsupported(
            "the Madelung sequence holds 118 electrons",
        ));
    }
    Ok(shells)
}

/// The configuration of `electrons` in `z` with the lowest total energy reachable from the Madelung filling
/// by the promotions above, and that configuration's self-consistent solution.
///
/// An anion that the field does not bind comes back as [`AtomError::Unbound`] — the electron has nowhere to
/// go, which is the physically correct answer for a negative ion with no bound state.
pub fn ground(
    z: u32,
    electrons: f64,
    method: Method,
    grid: &Grid,
    start: Option<&Field>,
) -> Result<Solution, AtomError> {
    let shells = aufbau(electrons)?;
    let best = match kohn_sham::solve(z, &shells, method, grid, start) {
        Ok(solution) => solution,
        Err(error) => {
            // Madelung fills 5f before 6d, and for the early actinides the field binds no such 5f:
            // the base configuration dies before the promotion search that would move the electrons
            // ever runs. When the failing shell is the outermost occupied f shell, the demoted
            // filling is the real ground configuration class (Ac 6d1, Th 6d2), so retry the base
            // from it and let the search refine. Everything else keeps the original error: an
            // anion whose valence would not bind is the physically correct [`AtomError::Unbound`],
            // not a configuration to be shuffled out of existence.
            match demoted_outer_f(&shells, &error) {
                Some(demoted) => kohn_sham::solve(z, &demoted, method, grid, start)?,
                None => return Err(error),
            }
        }
    };
    Ok(search_from(z, method, grid, shells, best, true))
}

/// The promotion search from an incumbent solution at `shells`: the rounds [`ground`] runs after its
/// base solve, factored out so a caller that already holds a basin-consistent incumbent — the
/// ionisation ladder's continuation cation ([`super::ladder::ground_pair`]) — can refine it without
/// re-solving from the Madelung base. With `neighbours` the search keeps its second phase, probing
/// moves between subshells adjacent in the Madelung sequence; without it, only band-inversion moves
/// are tried. The ladder's cation takes the screened-only form on purpose: the neighbour phase's
/// unconditional probes are what walked a mid-lanthanide cation into a core-hole stationary point
/// (probed 2026-12-26: Ho+ 4f13 5p5, 16.8 hartree below the sane cation), and a continuation
/// endpoint is already the configuration the field relaxation chose, so only an energy inversion
/// argues it should move.
pub fn search_from(
    z: u32,
    method: Method,
    grid: &Grid,
    shells: Vec<Shell>,
    incumbent: Solution,
    neighbours: bool,
) -> Solution {
    let mut shells = shells;
    let mut best = incumbent;
    for _ in 0..ROUNDS {
        let Some(promoted) = better_configuration(z, method, grid, &shells, &best, neighbours)
        else {
            break;
        };
        shells = promoted.0;
        best = promoted.1;
    }
    best
}

/// The Madelung filling with the outermost f shell's electrons moved into the next subshell, if the
/// failed shell is that shell and the next subshell has room for them. `None` keeps the caller's
/// error: core failures, failing shells outside the documented 5f/6d anomaly class, and demotions
/// that would overfill the target (4f12 into a 5d that holds ten) are not demotion candidates.
fn demoted_outer_f(shells: &[Shell], error: &AtomError) -> Option<Vec<Shell>> {
    let AtomError::Unbound { n, l: 3 } = *error else {
        return None;
    };
    let last = shells.last()?;
    if last.n != n || last.l != 3 || last.electrons <= 0.0 {
        return None;
    }
    let position = AUFBAU
        .iter()
        .position(|s| s.n as u32 == n && s.l as u32 == 3)?;
    let target = AUFBAU.get(position + 1)?;
    let room = target.capacity as f64
        - shells
            .iter()
            .filter(|s| s.n == target.n as u32 && s.l == target.l as u32)
            .map(|s| s.electrons)
            .sum::<f64>();
    if room + 1e-9 < last.electrons {
        return None;
    }
    let mut next: Vec<Shell> = shells[..shells.len() - 1].to_vec();
    match next
        .iter_mut()
        .find(|shell| shell.n == target.n as u32 && shell.l == target.l as u32)
    {
        Some(shell) => shell.electrons += last.electrons,
        None => next.push(Shell {
            n: target.n as u32,
            l: target.l as u32,
            electrons: last.electrons,
        }),
    }
    Some(next)
}

/// The best strict improvement over `shells` among the promotions its own band energies suggest, if any.
fn better_configuration(
    z: u32,
    method: Method,
    grid: &Grid,
    shells: &[Shell],
    best: &Solution,
    neighbours: bool,
) -> Option<(Vec<Shell>, Solution)> {
    let mut fills = [0.0f64; AUFBAU.len()];
    let mut channels = [(f64::NAN, f64::NAN); AUFBAU.len()];
    for shell in shells {
        let position = AUFBAU
            .iter()
            .position(|s| s.n as u32 == shell.n && s.l as u32 == shell.l)?;
        fills[position] = shell.electrons;
        for level in best
            .levels
            .iter()
            .filter(|level| level.n == shell.n && level.l == shell.l)
        {
            match level.quantum {
                1 => channels[position].0 = level.energy,
                -1 => channels[position].1 = level.energy,
                _ => channels[position] = (level.energy, level.energy),
            }
        }
    }
    // The empty shells' band energies come from the same converged potential, so every pair below is
    // compared on one footing. A channel the field binds nowhere is +inf: never a target, never a source.
    for (position, subshell) in AUFBAU.iter().enumerate() {
        if !channels[position].0.is_nan() {
            continue;
        }
        let probe = Shell {
            n: subshell.n as u32,
            l: subshell.l as u32,
            electrons: 0.0,
        };
        let (up, down) = kohn_sham::band_energy(grid, z, method, &best.field, &probe);
        channels[position] = (up.unwrap_or(f64::INFINITY), down.unwrap_or(f64::INFINITY));
    }

    // The electron that leaves a shell is the topmost one it holds; the electron that enters a shell takes
    // the channel with room, which majority-first filling puts at `up` below half and `down` above it. An
    // inversion is that entering energy sitting below the leaving one.
    let half = |position: usize| AUFBAU[position].capacity as f64 / 2.0;
    let leaving = |position: usize, energy: (f64, f64)| {
        if fills[position] > half(position) {
            energy.1
        } else {
            energy.0
        }
    };
    let entering = |position: usize, energy: (f64, f64)| {
        if fills[position] < half(position) {
            energy.0
        } else {
            energy.1
        }
    };

    // Both electron counts of the same pair are offered: palladium needs the pair promoted twice in one
    // step, because the single promotion can be worse than the configuration it came from.
    let mut moves: Vec<(f64, usize, usize, f64)> = Vec::new();
    for source in 0..AUFBAU.len() {
        if fills[source] <= 0.0 {
            continue;
        }
        let from = leaving(source, channels[source]);
        for target in 0..AUFBAU.len() {
            if target == source {
                continue;
            }
            let room = AUFBAU[target].capacity as f64 - fills[target];
            let inversion = from - entering(target, channels[target]);
            if room < 1.0 || inversion.is_nan() || inversion <= 0.0 {
                continue;
            }
            moves.push((inversion, source, target, 1.0));
            if fills[source] >= 2.0 && room >= 2.0 {
                moves.push((inversion, source, target, 2.0));
            }
        }
    }
    moves.sort_by(|a, b| b.0.total_cmp(&a.0));
    moves.truncate(CANDIDATES);

    // A move counts only when the self-consistent total it produces is lower than the incumbent's by more
    // than the SCF noise of that total. Strict descent on a finite configuration set: this terminates.
    let margin = 1e-9 * fmax(1.0, fabs(best.energy));
    let mut improved: Option<(Vec<Shell>, Solution)> = None;
    let mut seen: Vec<[u64; AUFBAU.len()]> = Vec::new();
    let mut trials: Vec<(f64, usize, usize, f64)> = moves;
    // Phase two below appends its moves to this same loop by refilling `trials` once, when the
    // screened moves have all been judged without improvement (see the module doc).
    let mut index = 0;
    let mut probed_neighbours = false;
    // The refill check belongs at the head of the loop, not its tail: a screened list can be empty
    // (no band inversion anywhere — Fe+'s base is exactly this), and the `continue`s below would
    // skip a tail check on the last trial. Head-of-loop probing runs in all three cases.
    while index < trials.len() || (neighbours && !probed_neighbours && improved.is_none()) {
        if neighbours && index >= trials.len() && improved.is_none() && !probed_neighbours {
            probed_neighbours = true;
            let mut neighbours: Vec<(f64, usize, usize, f64)> = Vec::new();
            for source in 0..AUFBAU.len() {
                if fills[source] <= 0.0 {
                    continue;
                }
                for target in 0..AUFBAU.len() {
                    // Positions differ by one or two in the sequence (unsigned distance, wrapping
                    // neither way: subshells 0 and the last are not neighbours).
                    let distance = if source > target {
                        source - target
                    } else {
                        target - source
                    };
                    if distance == 0 || distance > 2 {
                        continue;
                    }
                    let room = AUFBAU[target].capacity as f64 - fills[target];
                    if room < 1.0 {
                        continue;
                    }
                    let inversion =
                        leaving(source, channels[source]) - entering(target, channels[target]);
                    let rank = if inversion.is_nan() {
                        f64::NEG_INFINITY
                    } else {
                        inversion
                    };
                    neighbours.push((rank, source, target, 1.0));
                }
            }
            neighbours.sort_by(|a, b| b.0.total_cmp(&a.0));
            neighbours.truncate(CANDIDATES);
            trials.extend(neighbours);
            continue;
        }
        let (_, source, target, amount) = trials[index];
        index += 1;
        let mut next = fills;
        next[source] -= amount;
        next[target] += amount;
        let signature = next.map(|f| f.to_bits());
        if seen.contains(&signature) {
            continue;
        }
        seen.push(signature);
        let candidate: Vec<Shell> = AUFBAU
            .iter()
            .enumerate()
            .filter(|(position, _)| next[*position] > 0.0)
            .map(|(position, subshell)| Shell {
                n: subshell.n as u32,
                l: subshell.l as u32,
                electrons: next[position],
            })
            .collect();
        let Ok(solution) = kohn_sham::solve(z, &candidate, method, grid, Some(&best.field)) else {
            continue;
        };
        if solution.energy >= best.energy - margin {
            continue;
        }
        let still_best = match &improved {
            None => true,
            Some((_, current)) => solution.energy < current.energy,
        };
        if still_best {
            improved = Some((candidate, solution));
        }
    }
    improved
}

#[cfg(test)]
mod tests;
