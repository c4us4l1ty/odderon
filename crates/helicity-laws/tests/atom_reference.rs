//! Self-consistent LDA and RLDA atoms against dftatom's converged totals.
//!
//! The reference is `certik/dftatom` (MIT): `tests/lda/nonrel_energies.dat` and
//! `tests/rlda/rel_energies.dat`, converged total energies and Kohn–Sham eigenvalues for every Z = 1…92 with the
//! NIST ground-state configurations from `src/states.f90` (transcribed in `fixtures/dftatom-configs.dat`).
//! The default run covers a subset; the full table is `cargo test --release --test atom_reference -- --ignored`.

use helicity_laws::atom::kohn_sham::{self, Method, Relativity, Shell};
use helicity_laws::xc::Functional;

const CONFIGS: &str = include_str!("fixtures/dftatom-configs.dat");
const LDA: &str = include_str!("fixtures/dftatom-nonrel-energies.dat");
const RLDA: &str = include_str!("fixtures/dftatom-rel-energies.dat");
/// dftatom solves its Dirac equation and its exchange correction with this (their constant, not ours).
const DFTATOM_C: f64 = 137.035_989_5;
/// Total energies: `1e-9 + 2e-10·|E|` hartree. The worst observed gap over the whole table is 1.1e-7 at
/// Z = 92 (ratio 0.055 against this slack) and it is dominated by the mesh difference: the reference converges
/// on ~18 000 points, this solver's log mesh holds ~2 600.
const ENERGY_SLACK: f64 = 1e-9;
const ENERGY_RELATIVE: f64 = 2e-10;
/// Eigenvalues: `2e-7 + 1e-8·|ε|` hartree. The worst observed gap is 6.5e-8 (ratio 0.32) on helium's 1s, where
/// the two meshes differ most; core levels run to 2.0e-7 against a slack that is `|ε|`-scaled there.
const LEVEL_SLACK: f64 = 2e-7;
const LEVEL_RELATIVE: f64 = 1e-8;

/// A reference entry: total energy and one eigenvalue per occupied shell.
struct Reference {
    energy: f64,
    levels: Vec<f64>,
}

/// Configurations, one line per Z: `Z (n l f)*`.
fn configs() -> Vec<(u32, Vec<Shell>)> {
    CONFIGS
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut words = line.split_whitespace();
            let z: u32 = words.next().expect("Z").parse().expect("Z");
            let mut shells = Vec::new();
            while let (Some(n), Some(l), Some(f)) = (words.next(), words.next(), words.next()) {
                shells.push(Shell {
                    n: n.parse().expect("n"),
                    l: l.parse().expect("l"),
                    electrons: f.parse().expect("f"),
                });
            }
            (z, shells)
        })
        .collect()
}

/// The energy file: `Z`, `E_tot`, then `count` eigenvalues.
fn reference(text: &str) -> Vec<(u32, Reference)> {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let z: u32 = lines[i].trim().parse().expect("Z");
        let energy: f64 = lines[i + 1].trim().parse().expect("E");
        let fields: Vec<f64> = lines[i + 2]
            .split_whitespace()
            .map(|f| f.parse().expect("level"))
            .collect();
        let count = fields[0] as usize;
        assert_eq!(fields.len() - 1, count, "Z={z} declares {count} levels");
        out.push((
            z,
            Reference {
                energy,
                levels: fields[1..].to_vec(),
            },
        ));
        i += 3;
    }
    out
}

fn method(relativistic: bool) -> Method {
    Method {
        functional: if relativistic {
            Functional::RelativisticLda
        } else {
            Functional::Lsda
        },
        relativity: if relativistic {
            Relativity::Dirac {
                light_speed: DFTATOM_C,
            }
        } else {
            Relativity::None
        },
        spin_polarised: false,
    }
}

/// One atom against its reference rows; panics with the numbers a reader needs to widen or tighten.
fn check(z: u32, relativistic: bool) {
    let configs = configs();
    let shells = &configs
        .iter()
        .find(|(candidate, _)| *candidate == z)
        .unwrap_or_else(|| panic!("no configuration for Z={z}"))
        .1;
    let references = reference(if relativistic { RLDA } else { LDA });
    let expected = &references
        .iter()
        .find(|(candidate, _)| *candidate == z)
        .unwrap_or_else(|| panic!("no reference for Z={z}"))
        .1;
    let grid = kohn_sham::mesh(z);
    let label = if relativistic { "RLDA" } else { "LDA" };
    let solution = kohn_sham::solve(z, shells, method(relativistic), &grid, None)
        .unwrap_or_else(|e| panic!("Z={z} {label}: {e:?}"));
    let energy_slack = ENERGY_SLACK + ENERGY_RELATIVE * expected.energy.abs();
    assert!(
        (solution.energy - expected.energy).abs() <= energy_slack,
        "Z={z} {label}: total {} against {}, slack {energy_slack:.3e}",
        solution.energy,
        expected.energy
    );
    assert_eq!(
        solution.levels.len(),
        expected.levels.len(),
        "Z={z} {label}: level count"
    );
    for (i, (level, wanted)) in solution.levels.iter().zip(&expected.levels).enumerate() {
        let slack = LEVEL_SLACK + LEVEL_RELATIVE * wanted.abs();
        assert!(
            (level.energy - wanted).abs() <= slack,
            "Z={z} {label} level {i}: {} against {wanted}, slack {slack:.3e}",
            level.energy
        );
    }
}

/// The subset that runs on every push: hydrogen, a closed p shell, an open d shell, and the heaviest atom.
#[test]
fn reference_subset_agrees() {
    for z in [1u32, 10, 29, 92] {
        check(z, false);
        check(z, true);
    }
}

/// Every Z = 1…92, both approximations. About half a minute in release.
#[test]
#[ignore = "full table: cargo test --release --test atom_reference -- --ignored"]
fn full_table_agrees() {
    for z in 1..=92 {
        check(z, false);
        check(z, true);
    }
}
