//! WP4: the occupation search against NIST's own ground shells from the local export.
//!
//! The existing configuration gate (`atom_reference.rs`) holds `ground()` to dftatom's spectroscopic
//! table for Z = 1..92. This test asks the same question of the primary source: parse NIST's
//! `Ground Shells (a)` column from the local-only export (the bracket legends come from that
//! export's own Notes block), solve that configuration in the same field, and require
//!
//! - **hard:** every neutral row parses, its electrons sum to Z, and the search's energy never sits
//!   above the NIST configuration solved in the same field — the identical `1e-9 * max(1, |E|)` slack
//!   `atom_reference::check_ground` uses, so no new tolerance is invented here;
//! - **reported:** how often the search's minimum is exactly NIST's configuration, and which Z
//!   disagree (the production functional's documented disagreement set — `FUNCTIONAL_DISAGREES` in
//!   `ladder_curve.rs` — is the expectation for Z <= 92; Z = 93..108 are fresh ground).
//!
//! Per-element NIST shells never enter tracked files: run with `--nocapture` and keep the output in
//! the ignored `data/nist-asd/` seam. Without the export the test skips cleanly.

use helicity_laws::atom::ground;
use helicity_laws::atom::kohn_sham::{self, Method, Relativity, Shell, Solution};
use helicity_laws::xc::Functional;
use std::path::PathBuf;

fn open_method() -> Method {
    Method {
        functional: Functional::Lb94,
        relativity: Relativity::None,
        spin_polarised: true,
    }
}

/// The local export's neutral `(z, spectrum, ground_shells)` rows, sorted by Z.
fn nist_shells_rows() -> Option<Vec<(u32, String, String)>> {
    let dir = std::env::var("NIST_ASD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("../../data/nist-asd"));
    let path = dir.join("nist_asd_ionization_energies_Z1-110_full_unedited.csv");
    if !path.is_file() {
        eprintln!(
            "skipped: {} not present (local-only NIST export; set NIST_ASD_DIR)",
            path.display()
        );
        return None;
    }
    let text = std::fs::read_to_string(&path).expect("read the local NIST export");
    let mut rows = Vec::new();
    for line in text.lines().skip(1) {
        if line.is_empty() {
            continue;
        }
        let cells = fields(line);
        if cells[0].parse::<u32>().is_err() {
            break; // the NIST notes footer follows the data rows
        }
        if cells[2] != "0" {
            continue;
        }
        rows.push((
            cells[0].parse().expect("neutral Z"),
            cells[1].clone(),
            cells[5].clone(),
        ));
    }
    rows.sort_by_key(|(z, _, _)| *z);
    assert_eq!(
        rows.len(),
        108,
        "the export must carry exactly the 108 neutrals Z=1..108"
    );
    Some(rows)
}

/// RFC-4180-style field splitter (NIST quotes every field, doubles embedded quotes).
fn fields(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' {
            quoted = true;
        } else if ch == ',' {
            cells.push(std::mem::take(&mut field));
        } else {
            field.push(ch);
        }
    }
    cells.push(field);
    cells
}

/// The bracket legends exactly as NIST's export Notes block prints them.
fn expand_bracket(token: &str) -> &'static str {
    match token {
        "[Ne]" => "1s2.2s2.2p6",
        "[Ar]" => "1s2.2s2.2p6.3s2.3p6",
        "[Kr]" => "1s2.2s2.2p6.3s2.3p6.3d10.4s2.4p6",
        "[Cd]" => "1s2.2s2.2p6.3s2.3p6.3d10.4s2.4p6.4d10.5s2",
        "[Xe]" => "1s2.2s2.2p6.3s2.3p6.3d10.4s2.4p6.4d10.5s2.5p6",
        "[Hg]" => "1s2.2s2.2p6.3s2.3p6.3d10.4s2.4p6.4d10.5s2.5p6.4f14.5d10.6s2",
        "[Rn]" => "1s2.2s2.2p6.3s2.3p6.3d10.4s2.4p6.4d10.5s2.5p6.4f14.5d10.6s2.6p6",
        other => panic!("unknown bracket legend in the NIST shells column: {other}"),
    }
}

/// One `Nl<electrons>` token (electrons default to 1) into `(n, l, electrons)`.
fn parse_token(token: &str) -> (u32, u32, f64) {
    let mut chars = token.chars().peekable();
    let mut n_text = String::new();
    while let Some(ch) = chars.peek() {
        if ch.is_ascii_digit() {
            n_text.push(*ch);
            chars.next();
        } else {
            break;
        }
    }
    assert!(
        !n_text.is_empty(),
        "subshell token without a principal number: {token}"
    );
    let l_char = chars.next().expect("subshell letter");
    let l = match l_char {
        's' => 0,
        'p' => 1,
        'd' => 2,
        'f' => 3,
        'g' => 4,
        'h' => 5,
        other => panic!("unknown angular-momentum letter {other} in {token}"),
    };
    let rest: String = chars.collect();
    let electrons = if rest.is_empty() {
        1.0
    } else {
        rest.parse().expect("electron count")
    };
    (n_text.parse().expect("n"), l, electrons)
}

/// NIST's ground-shells string (brackets expanded, dots splitting subshells) into sorted shells.
fn parse_shells(nist: &str) -> Vec<Shell> {
    let mut shells: Vec<Shell> = Vec::new();
    let mut push =
        |n: u32, l: u32, electrons: f64| match shells.iter_mut().find(|s| s.n == n && s.l == l) {
            Some(entry) => entry.electrons += electrons,
            None => shells.push(Shell { n, l, electrons }),
        };
    for raw in nist.trim().split('.') {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        if token.starts_with('[') {
            for inner in expand_bracket(token).split('.') {
                let (n, l, e) = parse_token(inner);
                push(n, l, e);
            }
        } else {
            let (n, l, e) = parse_token(token);
            push(n, l, e);
        }
    }
    shells.sort_by_key(|s| (s.n, s.l));
    shells
}

/// `ground`'s configuration as sorted `(n, l, electrons)` triples, counting each shell whole.
fn configuration(solution: &Solution) -> Vec<(u32, u32, f64)> {
    let mut shells: Vec<(u32, u32, f64)> = Vec::new();
    for level in &solution.levels {
        match shells
            .iter_mut()
            .find(|(n, l, _)| *n == level.n && *l == level.l)
        {
            Some(entry) => entry.2 += level.electrons,
            None => shells.push((level.n, level.l, level.electrons)),
        }
    }
    shells.sort_by_key(|(n, l, _)| (*n, *l));
    shells
}

/// The hard comparison: NIST's shells parse, count to Z, solve, and never sit above the search.
/// Exact configuration agreement is measured and printed, not asserted — `FUNCTIONAL_DISAGREES`
/// (ladder_curve.rs) already documents where the production functional's minimum is not the
/// spectroscopic configuration.
#[test]
#[ignore = "needs the local NIST export; runs 216 solves in release"]
fn the_search_never_sits_above_nists_ground_shells() {
    let Some(rows) = nist_shells_rows() else {
        return;
    };

    let mut exact = 0usize;
    let mut disagreements: Vec<u32> = Vec::new();
    let mut energy_failures = Vec::new();
    let mut parse_failures = Vec::new();

    for (z, spectrum, nist_shells) in &rows {
        let shells = match std::panic::catch_unwind(|| parse_shells(nist_shells)) {
            Ok(shells) => shells,
            Err(_) => {
                parse_failures.push(format!("Z={z}: cannot parse {nist_shells}"));
                continue;
            }
        };
        let electron_sum: f64 = shells.iter().map(|s| s.electrons).sum();
        if (electron_sum - *z as f64).abs() > 1e-9 {
            parse_failures.push(format!(
                "Z={z}: shells {nist_shells} sum to {electron_sum}, expected {z}"
            ));
            continue;
        }
        let grid = kohn_sham::mesh(*z);
        let found = match ground::ground(*z, *z as f64, open_method(), &grid, None) {
            Ok(solution) => solution,
            Err(error) => {
                energy_failures.push(format!("Z={z}: search failed: {error:?}"));
                continue;
            }
        };
        let reference = match kohn_sham::solve(*z, &shells, open_method(), &grid, None) {
            Ok(solution) => solution,
            Err(error) => {
                energy_failures.push(format!(
                    "Z={z}: NIST configuration failed to solve: {error:?}"
                ));
                continue;
            }
        };
        let slack = 1e-9 * reference.energy.abs().max(1.0);
        if found.energy > reference.energy + slack {
            energy_failures.push(format!(
                "Z={z}: search stopped at {}, NIST shells reach {}",
                found.energy, reference.energy
            ));
            continue;
        }
        let nist_triples: Vec<(u32, u32, f64)> =
            shells.iter().map(|s| (s.n, s.l, s.electrons)).collect();
        let found_triples = configuration(&found);
        if found_triples == nist_triples {
            exact += 1;
            println!("Z={z:3} {spectrum:7} exact   {nist_shells}");
        } else {
            disagreements.push(*z);
            println!("Z={z:3} {spectrum:7} differs nist={nist_shells} search={found_triples:?}");
        }
    }

    assert!(
        parse_failures.is_empty(),
        "NIST shells must parse and count to Z:\n{}",
        parse_failures.join("\n")
    );
    assert!(
        energy_failures.is_empty(),
        "the search must never sit above the NIST configuration:\n{}",
        energy_failures.join("\n")
    );
    println!(
        "configuration agreement: exact {exact}/108; disagreements at Z = {:?}",
        disagreements
    );
}
