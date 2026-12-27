//! WP2: the solved ionisation curve against the *tracked* reference, all 118 elements.
//!
//! The NIST-seam harness (`nist_ie_comparison.rs`) grades the same solver against the local-only export;
//! this gate grades it against `docs/M2-REFERENCES.json` — the MIT mendeleev redistribution (D15) that
//! CI can actually see. The accuracy bands are the pre-registered ones from
//! `docs/M2-ATOMIC-SOURCE-AUDIT.md`, asserted verbatim and never loosened to pass:
//!
//! * **P1** every computed first IE (Z = 1..=118) is finite and positive;
//! * **P2** at least 75 of the 108 tracked values within 1.0 eV (production LB94, non-relativistic);
//! * **P3** at least 35 within 0.30 eV;
//! * **P4** mean absolute error at most 1.00 eV.
//!
//! Curve B grades the relativistic band on its own pre-registered terms (stated in its test): Dirac
//! from Z = 55 up, where Zα ≳ 0.4 makes relativity first-order for the valence shell — the Au/Rn/U
//! direction errors of the non-relativistic curve are its measured motivation, probed 2026-12-26.
//!
//! Also graded here, from the same solves: the ground configurations against the tracked table
//! (exact match outside the functional's documented disagreement set, `FUNCTIONAL_DISAGREES`
//! below), the lanthanide contraction as a density moment across La..Hf, and the eleven
//! electron-affinity sentinels through the production `ladder()` rung: the eight unbound asserted
//! `Missing(Unbound)`, the three bound (H, F, Cl) asserted solved within the 1.0 eV sentinel band
//! of their tracked affinities (see `BOUND_ANION_SENTINELS` — the LB94 tail binds them; under pure
//! LSDA the rung typed-refused all three and this gate asserted that instead).
//!
//! Runtime is minutes-to-tens-of-minutes in release (118 occupation searches per curve). Ignored by
//! design, like the NIST harness: this is the deterministic release sweep, not a push gate.
//!
//! ```sh
//! cargo test --release -p helicity-laws --test ladder_curve -- --ignored --nocapture
//! ```

use helicity_dmath::fmax;
use helicity_laws::atom::kohn_sham::{self, Method, Relativity, Solution};
use helicity_laws::atom::ladder::{ground_pair, ladder, Rung};
use helicity_laws::xc::Functional;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// CODATA 2018 hartree in electronvolts (the NIST harness's constant; deltas are eV-scale).
const HARTREE_EV: f64 = 27.211386245988;

/// Pre-registered bands (docs/M2-ATOMIC-SOURCE-AUDIT.md), asserted verbatim.
const BAND_P2_WITHIN_1_EV: usize = 75;
const BAND_P3_WITHIN_03_EV: usize = 35;
const BAND_P4_MAE_EV: f64 = 1.00;

/// Bound-anion sentinel band: |EA − tracked| ≤ this (the house P2 width; measured ≤ 0.58 eV, 2026-12-26).
const BAND_EA_SENTINEL_EV: f64 = 1.0;

/// Where the production functional's own minimum is not the spectroscopic configuration (the functional
/// disagrees, not the search). Membership measured under LB94 by the release sweep of 2026-12-26 (the
/// printed mismatch set) and kept honest by the energy assert in the loop below: for every Z ≤ 92 the
/// search's energy must sit at or below the tracked configuration solved in the same field, or the gate
/// fails regardless of this list. Predecessor under pure LSDA: the same 24, with Tc/Re joined on
/// 2026-12-26 when the neighbour-probe search found LSDA's true minima there (4d6 5s1 below 4d5 5s2 by
/// 23 mHa, 5d6 6s1 below 5d5 6s2 by 21 mHa — the functional's preference, measured); the LSDA set proper
/// (22) is documented in `atom_reference.rs`.
const FUNCTIONAL_DISAGREES: [u32; 24] = [
    22, 23, 27, 28, 40, 43, 45, 57, 58, 61, 62, 64, 69, 72, 73, 74, 75, 76, 77, 78, 89, 90, 91, 92,
];

/// Bound electron-affinity sentinels: H⁻, F⁻, Cl⁻ (tracked +0.754, +3.401, +3.613 eV). Under pure LSDA
/// the anion leg lost all three — the exponentially decaying xc potential leaves the extra electron no
/// bound HOMO eigenstate. Probed 2026-12-26 by a fractional-charge (Janak) ramp on F 2p: `eps_HOMO`
/// rises smoothly (−0.384 Ha at q=5.0, −0.042 at q=5.75) and crosses zero at q ≈ 5.85 while `E(q)` is
/// still decreasing (`dE/dq = eps_HOMO`), so the self-consistent LSDA anion's extra electron is unbound
/// as an eigenstate even though seeding, continuation, and ΔSCF-in-a-box all want it bound; PBE fails
/// identically and a 300-bohr box changes nothing — the defect was the missing −1/r exchange tail, not
/// the iteration, the seed, or the mesh. The production functional's van Leeuwen–Baerends correction
/// (`xc::lb94_correction`) restores the tail and all three now bind: measured 2026-12-26, Δ vs tracked
/// +0.07 (H), +0.58 (F), +0.25 (Cl) eV, inside the 1.0 eV sentinel band asserted below. This constant
/// retired its predecessor `FUNCTIONAL_LIMIT_ANIONS`, which asserted the typed refusal so the fix would
/// break this gate loudly; it did.
const BOUND_ANION_SENTINELS: [u32; 3] = [1, 9, 17];

/// The unbound sentinels: no bound anion exists, and the rung must say so.
const UNBOUND_ANIONS: [u32; 8] = [2, 4, 10, 12, 18, 36, 54, 86];

/// The production non-relativistic method: LSDA energies evaluated at the density the LB94
/// −1/r-tailed potential settles (the bound anion sentinels are why). Curve B's Dirac column
/// runs the same production functional under Dirac kinematics (promoted 2026-12-27, below).
fn production() -> Method {
    Method {
        functional: Functional::Lb94,
        relativity: Relativity::None,
        spin_polarised: true,
    }
}

fn dirac() -> Method {
    Method {
        functional: Functional::Lb94,
        relativity: Relativity::Dirac {
            light_speed: 137.035_989_5,
        },
        spin_polarised: true,
    }
}

/// The tracked manifest, read relative to this crate (robust to the runner's working directory).
fn tracked_text() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/M2-REFERENCES.json");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// One `(z, value)` section of the manifest, scanned out of its JSON object list. The file is
/// generated by `tools/extract-mendeleev-atomic.mjs` with one record per object; the scanner pairs
/// each `"z":` with the next `"value":` before the following `"z":` — enough for this fixed shape,
/// and loud (a missing partner panics) if the shape ever changes.
fn scan_values(text: &str, section: &str, end_section: &str) -> BTreeMap<u32, f64> {
    let start = text
        .find(section)
        .unwrap_or_else(|| panic!("section {section} not in the manifest"));
    let end = text[start..]
        .find(end_section)
        .map(|at| start + at)
        .unwrap_or(text.len());
    let mut out = BTreeMap::new();
    let mut rest = &text[start..end];
    while let Some(z_at) = rest.find("\"z\":") {
        let digits = rest[z_at + 4..].trim_start();
        let ndigits = digits
            .find(|c: char| !c.is_ascii_digit())
            .expect("z digits");
        let z: u32 = digits[..ndigits].parse().expect("record z");
        // The record's own fields follow its z; the next record's z ends the search window.
        let after = &digits[ndigits..];
        let value_at = after
            .find("\"value\":")
            .unwrap_or_else(|| panic!("record z={z} in {section} has no value"));
        let window = match after.find("\"z\":") {
            Some(next_z) => &after[..next_z],
            None => after,
        };
        assert!(
            value_at < window.len(),
            "record z={z} in {section}: value appears after the next record"
        );
        // `"value": null` (the unbound EA sentinels) records no number — skipped, not parsed.
        let raw = after[value_at + 8..].trim_start();
        if !raw.starts_with("null") {
            let value: f64 = raw
                .split(|c: char| {
                    !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' || c == '+')
                })
                .next()
                .unwrap()
                .parse()
                .unwrap_or_else(|_| panic!("record z={z} in {section}: unparseable value"));
            out.insert(z, value);
        }
        rest = after;
    }
    out
}

/// The tracked ground configurations as `(z, text)`, scanned the same way.
fn scan_configurations(text: &str) -> BTreeMap<u32, String> {
    let start = text
        .find("\"ground_configuration\"")
        .unwrap_or_else(|| panic!("ground_configuration section missing"));
    let end = text[start..]
        .find("\"molecules\"")
        .map(|at| start + at)
        .unwrap_or(text.len());
    let mut out = BTreeMap::new();
    let mut rest = &text[start..end];
    while let Some(z_at) = rest.find("\"z\":") {
        let digits = rest[z_at + 4..].trim_start();
        let ndigits = digits
            .find(|c: char| !c.is_ascii_digit())
            .expect("z digits");
        let z: u32 = digits[..ndigits].parse().expect("record z");
        let after = &digits[ndigits..];
        let cfg_at = after
            .find("\"configuration\":")
            .unwrap_or_else(|| panic!("record z={z} has no configuration"));
        // The value's opening quote follows the colon (the key's own quotes are behind us).
        let value_at = cfg_at + "\"configuration\":".len();
        let quote = value_at + after[value_at..].find('"').expect("opening quote") + 1;
        let end = after[quote..].find('"').expect("closing quote") + quote;
        out.insert(z, after[quote..end].to_string());
        rest = &after[end..];
    }
    out
}

/// Noble-gas core shells, cumulative: the bracket a tracked configuration may open with.
fn core_shells(name: &str) -> Vec<(u32, u32, f64)> {
    type Noble = (&'static str, &'static [(u32, u32, f64)]);
    let noble: [Noble; 6] = [
        ("He", &[(1, 0, 2.0)]),
        ("Ne", &[(2, 0, 2.0), (2, 1, 6.0)]),
        ("Ar", &[(3, 0, 2.0), (3, 1, 6.0)]),
        ("Kr", &[(3, 2, 10.0), (4, 0, 2.0), (4, 1, 6.0)]),
        ("Xe", &[(4, 2, 10.0), (5, 0, 2.0), (5, 1, 6.0)]),
        (
            "Rn",
            &[(4, 3, 14.0), (5, 2, 10.0), (6, 0, 2.0), (6, 1, 6.0)],
        ),
    ];
    let mut shells: Vec<(u32, u32, f64)> = Vec::new();
    for (candidate, addition) in noble {
        shells.extend(addition.iter().copied());
        if candidate == name {
            shells.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
            return shells;
        }
    }
    panic!("unknown core bracket [{name}] in a tracked configuration");
}

/// One tracked configuration string (`[Ar] 3d5 4s`) as sorted `(n, l, electrons)` triples.
fn parse_configuration(text: &str) -> Vec<(u32, u32, f64)> {
    let mut shells: Vec<(u32, u32, f64)> = Vec::new();
    let mut rest = text.trim();
    if let Some(close) = rest.find(']') {
        let name = &rest[1..close];
        shells = core_shells(name);
        rest = rest[close + 1..].trim();
    }
    for token in rest.split_whitespace() {
        let mut chars = token.chars();
        let n: u32 = chars
            .next()
            .expect("subshell token")
            .to_digit(10)
            .expect("n digit");
        let l = match chars.next().expect("l letter") {
            's' => 0,
            'p' => 1,
            'd' => 2,
            'f' => 3,
            other => panic!("unknown subshell letter {other} in {text}"),
        };
        let tail: String = chars.collect();
        let electrons: f64 = if tail.is_empty() {
            1.0
        } else {
            tail.parse().expect("subshell occupancy")
        };
        shells.push((n, l, electrons));
    }
    shells.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    shells
}

/// A solution's configuration: spin channels merged, `(n, l)` sorted.
fn solved_configuration(solution: &Solution) -> Vec<(u32, u32, f64)> {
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
    shells.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    shells
}

fn configurations_match(a: &[(u32, u32, f64)], b: &[(u32, u32, f64)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.0 == y.0 && x.1 == y.1 && (x.2 - y.2).abs() < 1e-6)
}

/// ⟨r⟩ of the total density on the log mesh: ∫r·n·4πr²dr / ∫n·4πr²dr with dr ≈ r·h per point
/// (the 4πh cancels). Core-dominated, which is the point — the contraction is core shells
/// failing to shield.
fn mean_radius(grid: &helicity_laws::atom::grid::Grid, density: &[f64]) -> f64 {
    let mut num = 0.0;
    let mut den = 0.0;
    for (r, n) in grid.r.iter().zip(density.iter()) {
        den += n * r * r * r;
        num += n * r * r * r * r;
    }
    num / den
}

/// The first IE of `z` under `method`, from the basin-consistent pair — the production ladder path
/// ([`ground_pair`]): a cold neutral, then its cation reached adiabatically, so the difference is an
/// ionisation energy within one self-consistent basin even where a cold cation lands in another
/// (the Curve B f-element artifacts; see `atom/ladder.rs`).
fn ionisation(z: u32, method: Method) -> Result<(f64, Solution), String> {
    let grid = kohn_sham::mesh(z);
    let (neutral, cation) = ground_pair(z, method, &grid).map_err(|e| format!("pair {e:?}"))?;
    Ok(((cation.energy - neutral.energy) * HARTREE_EV, neutral))
}

/// Period of `z` (1-based rows of the table), for the per-period residual printout.
fn period(z: u32) -> u32 {
    match z {
        1 => 1,
        2..=4 => 2,
        5..=10 => 3,
        11..=18 => 4,
        19..=36 => 5,
        37..=54 => 6,
        55..=86 => 7,
        _ => 8,
    }
}

/// Curve A: production LB94, non-relativistic, Z = 1..=118 against the tracked reference and
/// configurations.
#[test]
#[ignore = "release sweep: 118 occupation searches; run with --ignored --nocapture"]
fn the_production_curve_satisfies_the_preregistered_bands() {
    let text = tracked_text();
    let reference = scan_values(
        &text,
        "\"first_ionization_energy\"",
        "\"electron_affinity\"",
    );
    let affinities = scan_values(&text, "\"electron_affinity\"", "\"ground_configuration\"");
    let configurations = scan_configurations(&text);
    assert_eq!(
        reference.len(),
        108,
        "the tracked IE table must hold Z=1..=108"
    );
    // The EA scan holds only numeric values: the three bound sentinels (the eight unbound carry null).
    for z in BOUND_ANION_SENTINELS {
        assert!(
            affinities.contains_key(&z),
            "bound sentinel Z={z} missing from the tracked EA table"
        );
    }
    assert_eq!(
        configurations.len(),
        118,
        "the tracked configurations must hold 118"
    );

    let method = production();
    let mut computed: BTreeMap<u32, f64> = BTreeMap::new();
    let mut radii: BTreeMap<u32, f64> = BTreeMap::new();
    let mut unexpected_config_mismatches: Vec<u32> = Vec::new();
    let mut reported_config_mismatches: Vec<u32> = Vec::new();

    for z in 1..=118u32 {
        let (ie_ev, neutral) = match ionisation(z, method) {
            Ok(pair) => pair,
            Err(e) => panic!("Z={z}: the production rung failed: {e}"),
        };
        computed.insert(z, ie_ev);
        if (57..=72).contains(&z) {
            radii.insert(z, mean_radius(&kohn_sham::mesh(z), &neutral.density));
        }
        let solved = solved_configuration(&neutral);
        let tracked = parse_configuration(&configurations[&z]);
        if z <= 92 {
            // The hard half of check_ground, against the tracked source: whatever the configuration,
            // the search's total never sits above the tracked one solved in the same field.
            let tracked_shells: Vec<kohn_sham::Shell> = tracked
                .iter()
                .map(|(n, l, e)| kohn_sham::Shell {
                    n: *n,
                    l: *l,
                    electrons: *e,
                })
                .collect();
            let grid = kohn_sham::mesh(z);
            let reference_energy = kohn_sham::solve(z, &tracked_shells, method, &grid, None)
                .unwrap_or_else(|e| panic!("Z={z}: tracked configuration does not solve: {e:?}"))
                .energy;
            let slack = 1e-9 * fmax(1.0, reference_energy.abs());
            assert!(
                neutral.energy <= reference_energy + slack,
                "Z={z}: search stopped at {:.6}, tracked configuration reaches {:.6}",
                neutral.energy,
                reference_energy
            );
        }
        if !configurations_match(&solved, &tracked) {
            reported_config_mismatches.push(z);
            if z <= 92 && !FUNCTIONAL_DISAGREES.contains(&z) {
                unexpected_config_mismatches.push(z);
            }
        }
        match reference.get(&z) {
            Some(want) => println!(
                "Z={z:3} IE {ie_ev:9.4} eV  tracked {want:9.4}  delta {:+8.4}",
                ie_ev - want
            ),
            None => println!("Z={z:3} IE {ie_ev:9.4} eV  tracked — (no measured neutral IE)"),
        }
    }

    // P1: every value finite and positive.
    for (z, value) in &computed {
        assert!(
            value.is_finite() && *value > 0.0,
            "P1 violated at Z={z}: {value}"
        );
    }

    // P2/P3/P4 over the tracked 108.
    let mut within_1 = 0usize;
    let mut within_03 = 0usize;
    let mut abs_sum = 0.0;
    let mut period_stats: BTreeMap<u32, (usize, f64, f64)> = BTreeMap::new();
    for (z, want) in &reference {
        let delta = (computed[z] - want).abs();
        if delta <= 1.0 {
            within_1 += 1;
        }
        if delta <= 0.30 {
            within_03 += 1;
        }
        abs_sum += delta;
        let entry = period_stats.entry(period(*z)).or_insert((0, 0.0, 0.0));
        entry.0 += 1;
        entry.1 = entry.1.max(delta);
        entry.2 += delta * delta;
    }
    let mae = abs_sum / reference.len() as f64;
    println!("within 1.0 eV: {within_1}/108 (band >= {BAND_P2_WITHIN_1_EV})");
    println!("within 0.30 eV: {within_03}/108 (band >= {BAND_P3_WITHIN_03_EV})");
    println!("MAE: {mae:.4} eV (band <= {BAND_P4_MAE_EV})");
    for (p, (count, max, sumsq)) in &period_stats {
        println!(
            "period {p}: n={count} max |Δ| {max:.3} eV RMS {:.3} eV",
            (sumsq / *count as f64).sqrt()
        );
    }
    assert!(
        within_1 >= BAND_P2_WITHIN_1_EV,
        "P2 violated: only {within_1} of 108 within 1.0 eV (band: >= {BAND_P2_WITHIN_1_EV})"
    );
    assert!(
        within_03 >= BAND_P3_WITHIN_03_EV,
        "P3 violated: only {within_03} of 108 within 0.30 eV (band: >= {BAND_P3_WITHIN_03_EV})"
    );
    assert!(
        mae <= BAND_P4_MAE_EV,
        "P4 violated: MAE {mae:.4} eV (band: <= {BAND_P4_MAE_EV})"
    );

    // Configurations: exact wherever the functional's own minimum is the spectroscopic one.
    println!("configuration mismatches (all Z): {reported_config_mismatches:?}");
    assert!(
        unexpected_config_mismatches.is_empty(),
        "the search stopped above the spectroscopic configuration at Z = {unexpected_config_mismatches:?}"
    );

    // Lanthanide contraction: the mean radius shrinks La→Lu by ~18% while fourteen electrons locus
    // into the same shell — 4f does not shield 6s from +Z. (The textbook Hf > Lu step-back is a
    // valence-extent statement; on the total-density moment Hf still contracts — 0.627 < 0.641
    // measured in the first run of this gate — so it is printed, not asserted.)
    let series: Vec<String> = (57..=72).map(|z| format!("{z}:{:.3}", radii[&z])).collect();
    println!("⟨r⟩ La..Hf: {}", series.join(" "));
    assert!(
        radii[&71] < radii[&57],
        "no lanthanide contraction: ⟨r⟩(Lu) {} !< ⟨r⟩(La) {}",
        radii[&71],
        radii[&57]
    );

    // EA sentinels through the production ladder rung.
    for z in UNBOUND_ANIONS {
        let grid = kohn_sham::mesh(z);
        let rung = ladder(z, method, &grid).expect("ladder rungs");
        assert!(
            matches!(
                rung.anion,
                Rung::Missing(kohn_sham::AtomError::Unbound { .. })
            ),
            "Z={z}: an unbound sentinel produced a bound anion (finite-basis ghost?)"
        );
    }
    for z in BOUND_ANION_SENTINELS {
        let grid = kohn_sham::mesh(z);
        let rung = ladder(z, method, &grid).expect("ladder rungs");
        let tracked_ea = affinities[&z];
        let ea_ev = rung
            .electron_affinity()
            .unwrap_or_else(|e| panic!("Z={z}: bound sentinel anion missing: {e:?}"))
            * HARTREE_EV;
        assert!(
            ea_ev > 0.0 && (ea_ev - tracked_ea).abs() <= BAND_EA_SENTINEL_EV,
            "Z={z}: EA {ea_ev:.4} eV vs tracked {tracked_ea:.4} eV breaches the {BAND_EA_SENTINEL_EV} eV sentinel band"
        );
        println!(
            "Z={z:3} EA {ea_ev:8.4} eV  tracked {tracked_ea:8.4}  delta {:+.4}",
            ea_ev - tracked_ea
        );
    }
}

/// Curve B: the Dirac band, Z = 55..=118, on its own terms — at least 40 of the 54 tracked values
/// (Z = 55..=108) within 1.0 eV, with unsolved rungs and multi-eV basin artifacts counted as misses,
/// never excluded. Pre-registered 2026-12-26 from a five-atom pilot (Gd, Au, Rn, U, Hs all moving
/// toward measurement under Dirac); the pilot's numbers are recorded in the audit doc, and this band
/// is not loosened after the fact.
///
/// Solver honesty, carried over from the NIST harness's RLDA leg (audit doc, run 4): unsolved
/// rungs and basin artifacts are printed and counted against the band, never excluded; at most
/// six unsolved rungs and six artifacts are tolerated before the band itself is meaningless and
/// the test fails on those counts instead. Measured after the basin-consistent pair landed
/// (2026-12-26): 45/49 genuine within 1.0 eV, MAE 0.3925 eV, artifacts Tm/Lr, unsolved Pm/Sm/Eu.
/// Re-measured after the two polarised-Dirac assembly fixes of 2026-12-27 (Ritz-state selection
/// by first-basis weight; Gram-Schmidt difference-function threshold 1e-6 — audit addenda):
/// 53/54 genuine within 1.0 eV (the one miss is Hs, +1.12 eV), MAE 0.2685 eV, no unsolved
/// rungs, no artifacts. The pre-fix baselines (45/49 with Tm/Lr artifacts, then 51/52 with
/// Ho/Er unsolved) are recorded in the audit doc.
///
/// Promoted to the production functional (Dirac/LB94) 2026-12-27 — the band term is unchanged;
/// the method follows the measured head-to-head in the audit addendum (LB94+Dirac MAE 0.1575 eV
/// vs Dirac/LSDA 0.2692 eV on the 53 elements both then solved; Dy the one stall, since fixed
/// by the Gram-Schmidt threshold raise to 1e-5, PR #409). Re-measured at promotion (release
/// sweep of this gate binary, 311.60 s): 53/54 genuine within 1.0 eV (the one miss is again
/// Hs, +1.0160 eV), MAE 0.1560 eV, no unsolved rungs, no artifacts; Dy solves at IE 6.0140 eV
/// (Δ +0.0749 eV). Dirac/LSDA at the same threshold read MAE 0.2683 eV (53/54; max IE move
/// from the threshold raise 0.0068 eV) — the comparison record stands in the audit doc.
#[test]
#[ignore = "release sweep: 64 Dirac occupation searches; run with --ignored --nocapture"]
fn the_dirac_band_repairs_the_heavy_tail() {
    const BAND_B_WITHIN_1_EV: usize = 40;
    const MAX_UNSOLVED: usize = 6;
    let text = tracked_text();
    let reference = scan_values(
        &text,
        "\"first_ionization_energy\"",
        "\"electron_affinity\"",
    );
    let method = dirac();
    let mut within_1 = 0usize;
    let mut tracked_count = 0usize;
    let mut abs_sum = 0.0;
    let mut unsolved: Vec<String> = Vec::new();
    let mut artifacts: Vec<String> = Vec::new();
    for z in 55..=118u32 {
        let (ie_ev, _) = match ionisation(z, method) {
            Ok(pair) => pair,
            Err(e) => {
                unsolved.push(format!("Z={z}: {e}"));
                println!("Z={z:3} Dirac UNSOLVED: {e}");
                continue;
            }
        };
        // Basin artifacts (audit doc, run 4): a rung pair landed in mismatched 4f basins and the
        // "ionisation energy" is not an energy difference of one atom — non-positive, or eV-scale
        // nonsense against the tracked value. Counted as misses below, never excluded, never
        // asserted away: the band has to absorb them or fail honestly.
        let tracked = reference.get(&z);
        let artifact = !(ie_ev.is_finite() && ie_ev > 0.0)
            || tracked.is_some_and(|want| (ie_ev - want).abs() > 5.0);
        match tracked {
            Some(want) => {
                let delta = ie_ev - want;
                if artifact {
                    artifacts.push(format!("Z={z}: IE {ie_ev:.4} eV, delta {delta:+.4}"));
                    println!("Z={z:3} Dirac BASIN ARTIFACT IE {ie_ev:9.4} eV  tracked {want:9.4}  delta {delta:+8.4}");
                } else {
                    tracked_count += 1;
                    if delta.abs() <= 1.0 {
                        within_1 += 1;
                    }
                    abs_sum += delta.abs();
                    println!(
                        "Z={z:3} Dirac IE {ie_ev:9.4} eV  tracked {want:9.4}  delta {delta:+8.4}"
                    );
                }
            }
            None => {
                if artifact {
                    artifacts.push(format!("Z={z}: IE {ie_ev:.4} eV (no tracked value)"));
                    println!("Z={z:3} Dirac BASIN ARTIFACT IE {ie_ev:9.4} eV  tracked —");
                } else {
                    println!("Z={z:3} Dirac IE {ie_ev:9.4} eV  tracked —");
                }
            }
        }
    }
    println!(
        "unsolved Dirac rungs ({}): {}",
        unsolved.len(),
        unsolved.join("; ")
    );
    println!(
        "basin artifacts ({}): {}",
        artifacts.len(),
        artifacts.join("; ")
    );
    println!("Dirac band within 1.0 eV: {within_1}/{tracked_count} genuine (band >= {BAND_B_WITHIN_1_EV})");
    println!(
        "Dirac band MAE (genuine tracked): {:.4} eV",
        abs_sum / tracked_count as f64
    );
    assert!(
        unsolved.len() <= MAX_UNSOLVED,
        "more than {MAX_UNSOLVED} Dirac rungs unsolved: {}",
        unsolved.join("; ")
    );
    assert!(
        artifacts.len() <= MAX_UNSOLVED,
        "more than {MAX_UNSOLVED} basin artifacts: {}",
        artifacts.join("; ")
    );
    assert!(
        within_1 >= BAND_B_WITHIN_1_EV,
        "Dirac band violated: only {within_1} of {tracked_count} within 1.0 eV (band: >= {BAND_B_WITHIN_1_EV})"
    );
}
