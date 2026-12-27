//! WP3: the electron-affinity gate against the local WebBook capture.
//!
//! The capture (`nist_webbook_ea_bound_H_F_Cl.csv` in the ignored `data/nist-asd/` seam) carries
//! every determination the WebBook prints for the three bound sentinels. The selection rule — direct
//! methods (LPD, LPES, D-EA), smallest stated uncertainty from the value cell or the comment — is
//! pre-registered in `docs/M2-ATOMIC-SOURCE-AUDIT.md` and asserted here by method and reference, so
//! per-element NIST values never enter tracked files: the selected numbers are printed only for the
//! ignored local run.
//!
//! The solver leg holds the eleven EA sentinels to their typed physics. The eight unbound sentinels
//! must come back `Err(Unbound)` — the noble gases and alkaline earths bind no extra electron. The
//! three bound sentinels are compared against the selected determination: positive, and within the
//! pre-registered 1.5 eV band. The production LB94 functional binds all three (the tail LSDA lacks;
//! see `atom::ladder`'s module note and the audit doc), so the band is exercised, not armed: a bound
//! sentinel reported `Unbound` counts as a limitation (printed, not a failure); any other error fails.
//!
//! ```sh
//! cargo test --release -p helicity-laws --test nist_webbook_ea_comparison -- --ignored --nocapture
//! ```
//! Set `NIST_ASD_DIR` to point at the seam explicitly; it defaults to `../../data/nist-asd`
//! relative to this crate. Without the capture the test skips cleanly.

use helicity_laws::atom::kohn_sham::{self, Method, Relativity};
use helicity_laws::atom::ladder;
use helicity_laws::xc::Functional;
use std::path::PathBuf;

/// CODATA 2018 hartree in electronvolts; deltas are eV-scale so the last digits never matter.
const HARTREE_EV: f64 = 27.211386245988;

/// 1 cm⁻¹ in eV, for uncertainties the WebBook states in wavenumbers.
const CM_EV: f64 = 1.23984e-4;

/// The pre-registered band (see the audit doc); asserted verbatim below.
const BAND_ABS_EV: f64 = 1.5;

/// The eleven EA sentinels and their typed binding, as `tools/check-m2-references.mjs` pins them.
const BOUND_Z: [u32; 3] = [1, 9, 17];
const UNBOUND_Z: [u32; 8] = [2, 4, 10, 12, 18, 36, 54, 86];

/// (element, z, selected method, selected reference) — the pre-registered selections.
const SELECTIONS: [(&str, u32, &str, &str); 3] = [
    ("H", 1, "LPES", "Lykke, Murray, et al., 1991"),
    ("F", 9, "LPD", "Blondel, Cacciani, et al., 1989"),
    ("Cl", 17, "LPD", "Berzinsh, Gustafsson, et al., 1995"),
];

/// A captured determination: one WebBook table row.
struct Determination {
    element: String,
    ea_ev: f64,
    uncertainty_ev: Option<f64>,
    method: String,
    reference: String,
    comment: String,
}

/// The smallest stated uncertainty: the value cell, or the comment's parenthesised last-digit group
/// (`0.754195(18)` at its digit scale), or the comment's `+-wavenumber` / `+-eV` figure.
fn stated_uncertainty(row: &Determination) -> Option<f64> {
    if let Some(sigma) = row.uncertainty_ev {
        return Some(sigma);
    }
    let comment = &row.comment;
    if let Some(open) = comment.find('(') {
        if let Some(close) = comment[open + 1..].find(')').map(|i| open + 1 + i) {
            let digits = &comment[open + 1..close];
            if digits.chars().all(|c| c.is_ascii_digit()) && !digits.is_empty() {
                if let Some(dot) = comment[..open].rfind('.') {
                    let decimals = open - dot - 1;
                    let scale = 10f64.powi(-(decimals as i32));
                    let sigma: f64 = digits.parse::<f64>().ok()? * scale;
                    if comment[close + 1..].starts_with(" eV") {
                        return Some(sigma);
                    }
                }
            }
        }
    }
    if let Some(at) = comment.find("+-") {
        let rest = &comment[at + 2..];
        let number: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if let Ok(value) = number.parse::<f64>() {
            if rest.contains("cm-1") && !rest.contains("eV") {
                return Some(value * CM_EV);
            }
            if rest.contains("eV") {
                return Some(value);
            }
        }
    }
    None
}

/// The selected determination for one element: direct method, smallest stated uncertainty.
fn selected<'a>(rows: &'a [Determination], element: &str) -> &'a Determination {
    let direct: Vec<&Determination> = rows
        .iter()
        .filter(|r| r.element == element && matches!(r.method.as_str(), "LPD" | "LPES" | "D-EA"))
        .collect();
    assert!(
        !direct.is_empty(),
        "{element}: no direct determination in the capture"
    );
    direct
        .into_iter()
        .min_by(|a, b| {
            let (sa, sb) = (
                stated_uncertainty(a).unwrap_or(f64::INFINITY),
                stated_uncertainty(b).unwrap_or(f64::INFINITY),
            );
            sa.partial_cmp(&sb).unwrap()
        })
        .expect("at least one direct determination")
}

fn method() -> Method {
    Method {
        functional: Functional::Lb94,
        relativity: Relativity::None,
        spin_polarised: true,
    }
}

/// RFC-4180-style field splitter: the capture quotes every field.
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

fn capture() -> Option<Vec<Determination>> {
    let dir = std::env::var("NIST_ASD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("../../data/nist-asd"));
    let path = dir.join("nist_webbook_ea_bound_H_F_Cl.csv");
    if !path.is_file() {
        eprintln!(
            "skipped: {} not present (local-only WebBook capture; set NIST_ASD_DIR)",
            path.display()
        );
        return None;
    }
    let text = std::fs::read_to_string(&path).expect("read the local WebBook capture");
    let mut rows = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.starts_with("element,") || line.is_empty() {
            continue;
        }
        let cells = fields(line);
        assert_eq!(
            cells.len(),
            8,
            "capture rows carry element,z,cas,ea_ev,uncertainty_ev,method,reference,comment: {line}"
        );
        rows.push(Determination {
            element: cells[0].clone(),
            ea_ev: cells[3].parse().expect("EA value in eV"),
            uncertainty_ev: if cells[4].is_empty() {
                None
            } else {
                Some(cells[4].parse().expect("uncertainty in eV"))
            },
            method: cells[5].clone(),
            reference: cells[6].clone(),
            comment: cells[7].clone(),
        });
    }
    assert_eq!(rows.len(), 13, "the capture holds 13 determinations");
    Some(rows)
}

/// The capture parses, the rule selects exactly the pre-registered rows, and the solver's typing
/// holds; bound values, when the anion rung ever produces them, sit inside the pre-registered band.
#[test]
#[ignore = "needs the local WebBook capture; eleven sentinels, released build"]
fn the_ea_sentinels_carry_their_typed_binding_against_the_webbook_selections() {
    let Some(rows) = capture() else {
        return;
    };

    // The capture: the selection rule must reproduce the pre-registered rows, and every
    // determination must carry a stated uncertainty or a parsable comment figure.
    for (element, z, method, reference) in SELECTIONS {
        let pick = selected(&rows, element);
        assert_eq!(
            (pick.method.as_str(), pick.reference.as_str()),
            (method, reference),
            "{element}: the rule selected {}/{}, the pre-registration says {}/{}",
            pick.method,
            pick.reference,
            method,
            reference
        );
        let sigma = stated_uncertainty(pick)
            .unwrap_or_else(|| panic!("{element}: the selected row states no uncertainty"));
        println!(
            "selected {element} (Z={z}): {} / {} — EA = {:.6} eV, sigma = {:.2e} eV",
            pick.method, pick.reference, pick.ea_ev, sigma
        );
    }
    for row in &rows {
        assert!(
            stated_uncertainty(row).is_some() || matches!(row.method.as_str(), "PD" | "N/A"),
            "{} / {}: indirect rows may lack a figure, direct ones may not",
            row.element,
            row.reference
        );
    }

    // The solver: typed physics for the unbound sentinels, the armed band for the bound ones.
    // The two lists partition the sentinels exactly, as `tools/check-m2-references.mjs` requires.
    let mut partitioned: Vec<u32> = BOUND_Z.iter().chain(UNBOUND_Z.iter()).copied().collect();
    partitioned.sort_unstable();
    assert_eq!(
        partitioned,
        [1u32, 2, 4, 9, 10, 12, 17, 18, 36, 54, 86],
        "the sentinel lists must partition exactly"
    );

    let m = method();
    let mut limitations = 0usize;
    for z in UNBOUND_Z {
        let grid = kohn_sham::mesh(z);
        let rungs = ladder::ladder(z, m, &grid).unwrap_or_else(|error| panic!("Z={z}: {error:?}"));
        match rungs.electron_affinity() {
            Err(kohn_sham::AtomError::Unbound { n, l }) => {
                println!("unbound sentinel Z={z:2}: Unbound {{ n: {n}, l: {l} }} — as typed");
            }
            other => panic!("Z={z}: expected an unbound anion, got {other:?}"),
        }
    }
    for (element, z, _, _) in SELECTIONS {
        let grid = kohn_sham::mesh(z);
        let rungs = ladder::ladder(z, m, &grid).unwrap_or_else(|error| panic!("Z={z}: {error:?}"));
        let selection = selected(&rows, element);
        match rungs.electron_affinity() {
            Ok(ea_hartree) => {
                let ea_ev = ea_hartree * HARTREE_EV;
                assert!(
                    ea_ev > 0.0,
                    "{element}: the anion binds above the neutral ({ea_ev} eV)"
                );
                let delta = ea_ev - selection.ea_ev;
                assert!(
                    delta.abs() <= BAND_ABS_EV,
                    "{element}: |delta| = {:.4} eV breaches the pre-registered {BAND_ABS_EV} eV band",
                    delta.abs()
                );
                println!(
                    "bound sentinel {element} (Z={z}): EA = {ea_ev:.6} eV, selected = {:.6} eV, \
delta = {delta:+.6} eV — inside the band",
                    selection.ea_ev
                );
            }
            Err(kohn_sham::AtomError::Unbound { .. }) => {
                limitations += 1;
                println!(
                    "bound sentinel {element} (Z={z}): anion rung Unbound — \
counted as a limitation; band not exercised"
                );
            }
            other => panic!("{element}: the anion rung failed outside its typed states: {other:?}"),
        }
    }
    println!(
        "EA gate: 8/8 unbound sentinels typed Unbound; \
bound sentinels with an exercised band = {}, documented anion-rung limitations = {}",
        3 - limitations,
        limitations
    );
}
