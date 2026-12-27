//! WP2 residuals: the solved first ionisation energies against the local NIST ASD export.
//!
//! The acceptance bands are pre-registered in `docs/M2-ATOMIC-SOURCE-AUDIT.md`
//! ("Pre-registered ladder-vs-NIST comparison") and are not tuned after seeing results.
//! Per-element NIST values never enter tracked files: this test prints them only for the
//! ignored local run, and the export itself lives in the ignored `data/nist-asd/` seam.
//!
//! ```sh
//! cargo test --release -p helicity-laws --test nist_ie_comparison -- --ignored --nocapture
//! ```
//! Set `NIST_ASD_DIR` to point at the seam explicitly; it defaults to `../../data/nist-asd`
//! relative to this crate. Without the export the test skips cleanly.

use helicity_laws::atom::kohn_sham::{self, Method, Relativity};
use helicity_laws::atom::ladder;
use helicity_laws::xc::Functional;
use std::path::PathBuf;

/// CODATA 2018 hartree in electronvolts; deltas are eV-scale so the last digits never matter.
const HARTREE_EV: f64 = 27.211386245988;

/// Pre-registered bands (see the audit doc); asserted verbatim below.
const BAND_P2_WITHIN_1_EV: usize = 75;
const BAND_P3_WITHIN_03_EV: usize = 35;
const BAND_P4_MAE_EV: f64 = 1.00;

fn method(re: Relativity, functional: Functional) -> Method {
    Method {
        functional,
        relativity: re,
        spin_polarised: true,
    }
}

/// Minimal RFC-4180-style field splitter: NIST's export quotes every field and escapes
/// embedded quotes by doubling them.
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

/// The local neutral rows as `(z, spectrum, ie_ev)`, sorted by Z.
fn nist_neutrals() -> Option<Vec<(u32, String, f64)>> {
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
        assert_eq!(
            cells.len(),
            14,
            "row should carry 13 fields plus the trailing empty cell: {line}"
        );
        if cells[2] != "0" {
            continue;
        }
        let z: u32 = cells[0].parse().expect("neutral Z");
        let ie: f64 = cells[9].parse().expect("neutral IE in eV");
        rows.push((z, cells[1].clone(), ie));
    }
    rows.sort_by_key(|(z, _, _)| *z);
    assert_eq!(
        rows.len(),
        108,
        "the export must carry exactly the 108 neutrals Z=1..108"
    );
    Some(rows)
}

struct Stats {
    within_1ev: usize,
    within_03ev: usize,
    mae: f64,
    median: f64,
    max_abs: f64,
    max_z: u32,
    negative: usize,
    positive: usize,
    nonfinite_or_nonpositive: usize,
    solve_failures: usize,
    solved: usize,
}

fn stats(deltas: &[(u32, f64)], solve_failures: usize) -> Stats {
    let mut abs: Vec<f64> = deltas.iter().map(|(_, d)| d.abs()).collect();
    abs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let solved = deltas.len();
    let n = solved.max(1) as f64;
    Stats {
        within_1ev: abs.iter().filter(|a| **a <= 1.0).count(),
        within_03ev: abs.iter().filter(|a| **a <= 0.30).count(),
        mae: abs.iter().sum::<f64>() / n,
        median: if abs.is_empty() {
            f64::NAN
        } else {
            abs[(abs.len() / 2).min(abs.len() - 1)]
        },
        max_abs: abs.last().copied().unwrap_or(f64::NAN),
        max_z: deltas
            .iter()
            .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
            .map(|(z, _)| *z)
            .unwrap_or(0),
        negative: deltas.iter().filter(|(_, d)| *d < 0.0).count(),
        positive: deltas.iter().filter(|(_, d)| *d > 0.0).count(),
        nonfinite_or_nonpositive: 0,
        solve_failures,
        solved,
    }
}

fn run_method(
    label: &str,
    functional: Functional,
    re: Relativity,
    nist: &[(u32, String, f64)],
) -> (Stats, Vec<(u32, f64)>) {
    let method = method(re, functional);
    let mut deltas = Vec::new();
    let mut nonfinite_or_nonpositive = 0usize;
    let mut solve_failures = 0usize;
    for (z, spectrum, ie_nist) in nist {
        let grid = kohn_sham::mesh(*z);
        let computed_ev = match ladder::first_ionisation(*z, method, &grid) {
            Ok(ha) => ha * HARTREE_EV,
            Err(error) => {
                // A failed rung is a reported fact, not a crash: P1 counts it as not-positive,
                // and the report-only RLDA leg lists it.
                println!("{label} Z={z:3} {spectrum:7} solver failed: {error:?}");
                solve_failures += 1;
                nonfinite_or_nonpositive += 1;
                continue;
            }
        };
        if !computed_ev.is_finite() || computed_ev <= 0.0 {
            nonfinite_or_nonpositive += 1;
        }
        println!(
            "{label} Z={z:3} {spectrum:7} computed={computed_ev:12.6} nist={ie_nist:12.6} delta={:10.6}",
            computed_ev - ie_nist
        );
        deltas.push((*z, computed_ev - ie_nist));
    }
    let mut s = stats(&deltas, solve_failures);
    s.nonfinite_or_nonpositive = nonfinite_or_nonpositive;
    (s, deltas)
}

fn report(label: &str, s: &Stats) {
    println!(
        "{label}: solved {}/108 ({} solver failures) | within 1.0 eV = {}/108 | within 0.30 eV = {}/108",
        s.solved, s.solve_failures, s.within_1ev, s.within_03ev
    );
    println!(
        "    MAE = {:.4} eV | median |d| = {:.4} eV | max |d| = {:.4} eV at Z={}",
        s.mae, s.median, s.max_abs, s.max_z
    );
    println!(
        "    sign: {} negative, {} positive | non-finite/non-positive = {}",
        s.negative, s.positive, s.nonfinite_or_nonpositive
    );
}

/// The pre-registered comparison: primary production (LB94) bands are asserted; RLDA reported only.
#[test]
#[ignore = "needs the local NIST export; runs 216 solves in release"]
fn the_solved_ionisation_energies_track_the_nist_export() {
    let Some(nist) = nist_neutrals() else {
        return;
    };

    let (prod, _) = run_method("LB94", Functional::Lb94, Relativity::None, &nist);
    report("LB94", &prod);

    let (rlda, _) = run_method(
        "RLDA",
        Functional::Lsda,
        Relativity::Dirac {
            light_speed: 137.035_989_5,
        },
        &nist,
    );
    report("RLDA", &rlda);

    // P1: every computed value finite and positive.
    assert_eq!(
        prod.nonfinite_or_nonpositive, 0,
        "P1 violated: {} computed IEs non-finite or non-positive",
        prod.nonfinite_or_nonpositive
    );

    // P2 / P3 / P4: the pre-registered accuracy bands.
    assert!(
        prod.within_1ev >= BAND_P2_WITHIN_1_EV,
        "P2 violated: only {} of 108 within 1.0 eV (band: >= {BAND_P2_WITHIN_1_EV})",
        prod.within_1ev
    );
    assert!(
        prod.within_03ev >= BAND_P3_WITHIN_03_EV,
        "P3 violated: only {} of 108 within 0.30 eV (band: >= {BAND_P3_WITHIN_03_EV})",
        prod.within_03ev
    );
    assert!(
        prod.mae <= BAND_P4_MAE_EV,
        "P4 violated: MAE {:.4} eV (band: <= {BAND_P4_MAE_EV})",
        prod.mae
    );
    println!(
        "pre-registered bands held: P1 ok, P2 {}/{} ok, P3 {}/{} ok, P4 {:.4}<= {} ok",
        prod.within_1ev,
        BAND_P2_WITHIN_1_EV,
        prod.within_03ev,
        BAND_P3_WITHIN_03_EV,
        prod.mae,
        BAND_P4_MAE_EV
    );
}
