#!/usr/bin/env node
/**
 * Build the published 118-element atomic fidelity matrix from gate-sweep logs.
 *
 * `docs/M2-ATOMIC-FIDELITY-MATRIX.json` is the atomic half of M2-PLAN WP4: per-element
 * ionisation residuals for every method band the ladder grades (production LB94
 * non-relativistic, Z=1..118; Dirac/LB94, Z=55..118; and Dirac/LSDA kept as the
 * comparison record), with aggregates, pre-registered band assertions, the
 * explicitly-ungraded tail (Z=109..118 have no measured neutral first IE anywhere),
 * and the typed-refusal inventory. This tool parses the sweep logs (local-only
 * artifacts of a release run), cross-checks every tracked value against
 * `docs/M2-REFERENCES.json`, recomputes every aggregate from the parsed rows, and
 * refuses to write anything if a printed gate summary disagrees. The committed
 * JSON is the record; `tools/check-atomic-fidelity.mjs` validates it in CI.
 *
 * Usage: node tools/build-atomic-fidelity.mjs <promoted-log> <lsda-log> [--date=YYYY-MM-DD]
 */

import { execSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const MANIFEST_PATH = `${ROOT}/docs/M2-REFERENCES.json`;
const OUT_JSON = `${ROOT}/docs/M2-ATOMIC-FIDELITY-MATRIX.json`;
const OUT_MD = `${ROOT}/docs/M2-ATOMIC-FIDELITY-MATRIX.md`;
const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

function r4(x) {
  return Math.round(x * 1e4) / 1e4;
}
function sig6(x) {
  return Number(x.toPrecision(6));
}
function sha256(text) {
  return createHash("sha256").update(text).digest("hex");
}

const RE = {
  prodTracked: /^Z=\s*(\d+) IE\s+([\d.]+) eV\s+tracked\s+([\d.]+)\s+delta\s+([+-][\d.]+)/,
  untracked: /^Z=\s*(\d+) (?:Dirac )?IE\s+([\d.]+) eV\s+tracked —/,
  diracTracked: /^Z=\s*(\d+) Dirac IE\s+([\d.]+) eV\s+tracked\s+([\d.]+)\s+delta\s+([+-][\d.]+)/,
  diracUnsolved: /^Z=\s*(\d+) Dirac UNSOLVED:/,
  diracArtifact: /^Z=\s*(\d+) Dirac BASIN ARTIFACT IE\s+([\d.]+) eV/,
};

function parseLog(text) {
  const production = new Map();
  const dirac = new Map();
  const printed = {};
  for (const line of text.split("\n")) {
    let m;
    if ((m = line.match(RE.diracTracked))) {
      dirac.set(+m[1], { ie: +m[2], tracked: +m[3], status: "graded" });
    } else if ((m = line.match(RE.diracArtifact))) {
      dirac.set(+m[1], { ie: +m[2], tracked: null, status: "artifact" });
    } else if ((m = line.match(RE.diracUnsolved))) {
      dirac.set(+m[1], { ie: null, tracked: null, status: "unsolved" });
    } else if ((m = line.match(RE.prodTracked))) {
      production.set(+m[1], { ie: +m[2], tracked: +m[3], status: "graded" });
    } else if ((m = line.match(RE.untracked))) {
      const target = line.includes(" Dirac ") ? dirac : production;
      target.set(+m[1], { ie: +m[2], tracked: null, status: "computed-ungraded" });
    }
    if ((m = line.match(/within 1\.0 eV: (\d+)\/108/))) printed.within_1ev = +m[1];
    if ((m = line.match(/within 0\.30 eV: (\d+)\/108/))) printed.within_03ev = +m[1];
    if ((m = line.match(/^MAE: ([\d.]+) eV/))) printed.mae_ev = +m[1];
    if ((m = line.match(/unsolved Dirac rungs \((\d+)\)/))) printed.unsolved = +m[1];
    if ((m = line.match(/basin artifacts \((\d+)\)/))) printed.artifacts = +m[1];
    if ((m = line.match(/Dirac band within 1\.0 eV: (\d+)\/(\d+) genuine/)))
      printed.dirac_within_1ev = +m[1];
    if ((m = line.match(/Dirac band MAE \(genuine tracked\): ([\d.]+) eV/)))
      printed.dirac_mae_ev = +m[1];
    if ((m = line.match(/finished in ([\d.]+)s/))) printed.runtime_s ??= +m[1];
  }
  return { production, dirac, printed };
}

function buildRows(parsed, trackedByZ, zMin, zMax, bandLabel) {
  const rows = [];
  for (let z = zMin; z <= zMax; z++) {
    const cell = parsed.get(z);
    if (!cell) throw new Error(`${bandLabel}: sweep log has no line for Z=${z}`);
    const ref = trackedByZ.get(z) ?? null;
    if (cell.status === "graded") {
      if (!ref) throw new Error(`${bandLabel}: Z=${z} graded in log but absent from manifest`);
      if (Math.abs(cell.tracked - ref.value) > 5.1e-5)
        throw new Error(
          `${bandLabel}: Z=${z} log tracked ${cell.tracked} disagrees with manifest ${ref.value}`,
        );
      const delta = r4(cell.ie - ref.value);
      rows.push({
        z,
        computed_ie_ev: cell.ie,
        tracked_ie_ev: ref.value,
        delta_ev: delta,
        abs_delta_ev: r4(Math.abs(delta)),
        tracked_uncertainty_ev: ref.uncertainty,
        ...(ref.uncertainty === null ? { uncertainty_status: "not_published" } : {}),
        normalized_residual:
          ref.uncertainty === null ? null : sig6(Math.abs(delta) / ref.uncertainty),
        status: "graded",
      });
    } else {
      if (ref) throw new Error(`${bandLabel}: Z=${z} ungraded in log but manifest tracks it`);
      rows.push({
        z,
        computed_ie_ev: cell.ie,
        tracked_ie_ev: null,
        delta_ev: null,
        abs_delta_ev: null,
        tracked_uncertainty_ev: null,
        uncertainty_status: "not_published",
        normalized_residual: null,
        status: cell.status,
      });
    }
  }
  return rows;
}

function aggregates(rows) {
  const graded = rows.filter((r) => r.status === "graded");
  const deltas = graded.map((r) => r.delta_ev);
  const abs = deltas.map(Math.abs).sort((a, b) => a - b);
  const mae = deltas.reduce((s, d) => s + Math.abs(d), 0) / deltas.length;
  const rms = Math.sqrt(deltas.reduce((s, d) => s + d * d, 0) / deltas.length);
  const maxRow = graded.reduce((a, r) => (r.abs_delta_ev > a.abs_delta_ev ? r : a), graded[0]);
  const median = abs.length % 2 ? abs[(abs.length - 1) / 2] : (abs[abs.length / 2 - 1] + abs[abs.length / 2]) / 2;
  return {
    rows: rows.length,
    graded: graded.length,
    ungraded: rows.length - graded.length,
    within_1ev: graded.filter((r) => r.abs_delta_ev <= 1.0).length,
    within_03ev: graded.filter((r) => r.abs_delta_ev <= 0.3).length,
    mae_ev: r4(mae),
    rms_ev: r4(rms),
    max_abs_ev: maxRow.abs_delta_ev,
    max_abs_z: maxRow.z,
    mean_signed_ev: r4(deltas.reduce((s, d) => s + d, 0) / deltas.length),
    median_abs_ev: r4(median),
  };
}

function assertClose(label, derived, printed, tol) {
  if (Math.abs(derived - printed) > tol)
    throw new Error(`${label}: derived ${derived} disagrees with gate-printed ${printed}`);
}

function main() {
  const args = process.argv.slice(2);
  const dateArg = args.find((a) => a.startsWith("--date="))?.slice("--date=".length);
  const logs = args.filter((a) => !a.startsWith("--"));
  if (logs.length !== 2) {
    console.error("usage: node tools/build-atomic-fidelity.mjs <promoted-log> <lsda-log> [--date=YYYY-MM-DD]");
    process.exit(2);
  }
  const date = dateArg ?? new Date().toISOString().slice(0, 10);
  if (!DATE_RE.test(date)) throw new Error(`--date must be YYYY-MM-DD, got ${date}`);

  const [promotedText, lsdaText] = logs.map((p) => readFileSync(p, "utf8"));
  const manifest = JSON.parse(readFileSync(MANIFEST_PATH, "utf8"));
  const trackedByZ = new Map(
    manifest.atomic.first_ionization_energy.records.map((r) => [
      r.z,
      { value: r.value, uncertainty: r.uncertainty },
    ]),
  );
  let commit = "unknown";
  try {
    commit = execSync("git rev-parse HEAD", { cwd: ROOT, encoding: "utf8" }).trim();
  } catch {
    /* provenance records "unknown" rather than guessing */
  }

  const promoted = parseLog(promotedText);
  const lsda = parseLog(lsdaText);

  const prodRows = buildRows(promoted.production, trackedByZ, 1, 118, "production");
  const diracRows = buildRows(promoted.dirac, trackedByZ, 55, 118, "dirac-lb94");
  const lsdaRows = buildRows(lsda.dirac, trackedByZ, 55, 118, "dirac-lsda");

  const prodAgg = aggregates(prodRows);
  const diracAgg = aggregates(diracRows);
  const lsdaAgg = aggregates(lsdaRows);

  // The derived aggregates must reproduce the gate's own printed summaries.
  assertClose("production within 1.0 eV", prodAgg.within_1ev, promoted.printed.within_1ev, 0);
  assertClose("production within 0.30 eV", prodAgg.within_03ev, promoted.printed.within_03ev, 0);
  assertClose("production MAE", prodAgg.mae_ev, promoted.printed.mae_ev, 2e-4);
  assertClose("dirac-lb94 within 1.0 eV", diracAgg.within_1ev, promoted.printed.dirac_within_1ev, 0);
  assertClose("dirac-lb94 MAE", diracAgg.mae_ev, promoted.printed.dirac_mae_ev, 2e-4);
  assertClose("dirac-lsda within 1.0 eV", lsdaAgg.within_1ev, lsda.printed.dirac_within_1ev, 0);
  assertClose("dirac-lsda MAE", lsdaAgg.mae_ev, lsda.printed.dirac_mae_ev, 2e-4);
  const unsolved = diracRows.filter((r) => r.status === "unsolved").length;
  const artifacts = diracRows.filter((r) => r.status === "artifact").length;
  assertClose("dirac-lb94 unsolved", unsolved, promoted.printed.unsolved, 0);
  assertClose("dirac-lb94 artifacts", artifacts, promoted.printed.artifacts, 0);

  const prodPass =
    prodAgg.within_1ev >= 75 && prodAgg.within_03ev >= 35 && prodAgg.mae_ev <= 1.0;
  const diracPass = diracAgg.within_1ev >= 40 && unsolved <= 6 && artifacts <= 6;
  const lsdaPass = lsdaAgg.within_1ev >= 40;
  if (!prodPass || !diracPass || !lsdaPass)
    throw new Error("a pre-registered band fails on the derived aggregates; refusing to publish");

  const unsupported = [];
  for (let z = 109; z <= 118; z++) {
    unsupported.push({
      z,
      reason:
        "no measured neutral first ionisation energy exists (NIST ASD carries no neutral " +
        "rows for Z=109-118 and the tracked redistribution carries none); the computed " +
        "value is published ungraded and compared against nothing invented",
    });
  }

  const matrix = {
    schema: "m2-atomic-fidelity/1",
    date,
    purpose:
      "The 118-element atomic fidelity matrix: per-element first-ionisation residuals for every " +
      "method band the ladder grades, against the tracked evaluated references in " +
      "docs/M2-REFERENCES.json. The molecular half is docs/M2-FIDELITY-MATRIX.json; together they " +
      "are M2-PLAN WP4. A row is never a claim stronger than its band's printed aggregate.",
    provenance: {
      sweep:
        "cargo test --release -p helicity-laws --test ladder_curve -- --ignored --nocapture",
      sweep_git_commit: commit,
      promoted_log_sha256: sha256(promotedText),
      lsda_log_sha256: sha256(lsdaText),
      gate_runtime_s: promoted.printed.runtime_s ?? null,
      precision:
        "computed IEs as printed by the gate sweep (4 dp, eV); tracked values and uncertainties " +
        "from docs/M2-REFERENCES.json at full precision; deltas derived from those two columns, " +
        "rounded to 4 dp; normalized residual = |delta| / tracked uncertainty (6 significant " +
        "figures), null where the source publishes no uncertainty",
    },
    bands: {
      production_lb94_nonrelativistic: {
        method:
          "Functional::Lb94, Schrodinger kinematics, spin-polarised (Curve A production); " +
          "LSDA energies at the LB94-settled density",
        z_range: [1, 118],
        aggregates: prodAgg,
        gate_printed: {
          within_1ev: promoted.printed.within_1ev,
          within_03ev: promoted.printed.within_03ev,
          mae_ev: promoted.printed.mae_ev,
        },
        asserted_bands: { within_1ev_min: 75, within_03ev_min: 35, mae_ev_max: 1.0 },
        asserted_bands_pass: prodPass,
      },
      dirac_lb94: {
        method:
          "Functional::Lb94, Dirac kinematics, spin-polarised (Curve B, production functional " +
          "since the 2026-12-27 promotion)",
        z_range: [55, 118],
        aggregates: diracAgg,
        gate_printed: {
          within_1ev: promoted.printed.dirac_within_1ev,
          mae_ev: promoted.printed.dirac_mae_ev,
          unsolved: promoted.printed.unsolved,
          artifacts: promoted.printed.artifacts,
        },
        asserted_bands: { within_1ev_min: 40, max_unsolved: 6, max_artifacts: 6 },
        asserted_bands_pass: diracPass,
      },
      dirac_lsda_comparison: {
        method:
          "Functional::Lsda, Dirac kinematics, spin-polarised — comparison record at the same " +
          "Gram-Schmidt threshold (1e-5), not a gate: the band Curve B ran before promotion",
        z_range: [55, 118],
        aggregates: lsdaAgg,
        gate_printed: {
          within_1ev: lsda.printed.dirac_within_1ev,
          mae_ev: lsda.printed.dirac_mae_ev,
          unsolved: lsda.printed.unsolved,
          artifacts: lsda.printed.artifacts,
        },
        asserted_bands: { within_1ev_min: 40, max_unsolved: 6, max_artifacts: 6 },
        asserted_bands_pass: lsdaPass,
      },
    },
    rows: {
      production_lb94_nonrelativistic: prodRows,
      dirac_lb94: diracRows,
      dirac_lsda_comparison: lsdaRows,
    },
    unsupported,
    refusals: [
      {
        case: "Electron affinity of the eight unbound sentinels (He, Be, Ne, Mg, Ar, Kr, Xe, Rn)",
        result: "typed Missing(Unbound); no affinity number is produced",
        evidence:
          "crates/helicity-laws/tests/ladder_curve.rs UNBOUND_ANIONS gate in " +
          "the_production_curve_satisfies_the_preregistered_bands",
      },
      {
        case: "Bound anion sentinels H, F, Cl (positive control)",
        result: "solved under production LB94 within the 1.0 eV sentinel band",
        evidence:
          "crates/helicity-laws/tests/ladder_curve.rs BOUND_ANION_SENTINELS gate in " +
          "the_production_curve_satisfies_the_preregistered_bands",
      },
      {
        case: "Nuclear charge outside 1..=120, or an impossible shell",
        result: "AtomError::Unsupported, before any iteration runs",
        evidence: "crates/helicity-laws/src/atom/kohn_sham.rs solve() guards",
      },
      {
        case: "A Dirac rung that does not converge, or a basin-inconsistent pair",
        result:
          "AtomError propagated or classified artifact; the gate prints UNSOLVED / " +
          "BASIN ARTIFACT and counts a band miss — a value is never substituted",
        evidence:
          "crates/helicity-laws/tests/ladder_curve.rs the_dirac_band_repairs_the_heavy_tail",
      },
      {
        case: "First ionisation energy of Z=109..118 against measurement",
        result:
          "computed and published ungraded; no reference exists to grade against and " +
          "none is invented (see unsupported)",
        evidence:
          "docs/M2-REFERENCES.json atomic.first_ionization_energy.local_source_audit." +
          "unavailable_neutral_z",
      },
    ],
  };

  writeFileSync(OUT_JSON, `${JSON.stringify(matrix, null, 1)}\n`);
  writeFileSync(OUT_MD, renderMd(matrix));
  console.log(`wrote ${OUT_JSON}`);
  console.log(`wrote ${OUT_MD}`);
  for (const [name, band] of Object.entries(matrix.bands)) {
    const a = band.aggregates;
    console.log(
      `${name}: graded ${a.graded}/${a.rows}, within1 ${a.within_1ev}, within0.3 ${a.within_03ev}, MAE ${a.mae_ev} eV, RMS ${a.rms_ev} eV, max ${a.max_abs_ev} eV (Z=${a.max_abs_z})`,
    );
  }
}

function fmt(v) {
  return v === null ? "—" : String(v);
}
function table(rows) {
  const lines = [
    "| Z | computed (eV) | tracked (eV) | delta (eV) | |delta| (eV) | delta/sigma | status |",
    "| --- | --- | --- | --- | --- | --- | --- |",
  ];
  for (const r of rows) {
    lines.push(
      `| ${r.z} | ${fmt(r.computed_ie_ev)} | ${fmt(r.tracked_ie_ev)} | ${fmt(r.delta_ev)} | ${fmt(r.abs_delta_ev)} | ${fmt(r.normalized_residual)} | ${r.status} |`,
    );
  }
  return lines.join("\n");
}

function renderMd(m) {
  const b = m.bands;
  const aggLine = (name, band) => {
    const a = band.aggregates;
    return (
      `| ${name} | ${a.graded}/${a.rows} | ${a.within_1ev} | ${a.within_03ev} | ` +
      `${a.mae_ev} | ${a.rms_ev} | ${a.max_abs_ev} (Z=${a.max_abs_z}) | ${a.mean_signed_ev} | ` +
      `${a.median_abs_ev} | ${band.asserted_bands_pass ? "pass" : "FAIL"} |`
    );
  };
  return [
    "# M2 atomic fidelity matrix — the 118-element ionisation ledger",
    "",
    "**Data of record: [`M2-ATOMIC-FIDELITY-MATRIX.json`](M2-ATOMIC-FIDELITY-MATRIX.json)**,",
    "generated by `tools/build-atomic-fidelity.mjs` from the gate release sweep and validated in CI by",
    "`tools/check-atomic-fidelity.mjs`. This page is the human rendering of the same ledger; where the",
    "two disagree, the tool is right and this page is wrong. The molecular half of WP4 is",
    "[`M2-FIDELITY-MATRIX.md`](M2-FIDELITY-MATRIX.md) (D17: the molecule ledger of record); together",
    "they are the published fidelity matrix M2-PLAN §4 requires.",
    "",
    `Generated ${m.date} from sweep commit \`${m.provenance.sweep_git_commit}\``,
    `(\`${m.provenance.sweep}\`, gate runtime ${m.provenance.gate_runtime_s} s).`,
    `Promoted-log SHA-256 \`${m.provenance.promoted_log_sha256}\``,
    `LSDA-log SHA-256 \`${m.provenance.lsda_log_sha256}\``,
    "",
    "Computed IEs are as printed by the gate sweep (4 dp, eV); tracked values and uncertainties are",
    "from `docs/M2-REFERENCES.json` at full precision; deltas are derived from those two columns.",
    "The normalised residual is |delta| / tracked uncertainty — overwhelmingly >>1 wherever the",
    "reference uncertainty is small, which is the honest statement that the residuals are method",
    "error, not measurement noise.",
    "",
    "## Band aggregates",
    "",
    "| band | graded | within 1.0 eV | within 0.30 eV | MAE (eV) | RMS (eV) | max |delta| (eV) | mean signed (eV) | median |delta| (eV) | band |",
    "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
    aggLine("production LB94 (Curve A)", b.production_lb94_nonrelativistic),
    aggLine("Dirac/LB94 (Curve B)", b.dirac_lb94),
    aggLine("Dirac/LSDA (comparison)", b.dirac_lsda_comparison),
    "",
    "Pre-registered bands (asserted in the gate test, never loosened): Curve A within 1.0 eV ≥75 of",
    "108, within 0.30 eV ≥35, MAE ≤1.00 eV; Curve B within 1.0 eV ≥40 of 54 with unsolved rungs and",
    "basin artifacts counted as misses (≤6 of each tolerated before the band itself fails).",
    "Dirac/LSDA is the comparison record Curve B carried before the 2026-12-27 promotion.",
    "",
    "## Production LB94, non-relativistic (Curve A), Z=1..118",
    "",
    table(m.rows.production_lb94_nonrelativistic),
    "",
    "## Dirac/LB94 (Curve B), Z=55..118",
    "",
    table(m.rows.dirac_lb94),
    "",
    "## Dirac/LSDA comparison record, Z=55..118",
    "",
    table(m.rows.dirac_lsda_comparison),
    "",
    "## Explicitly ungraded tail",
    "",
    `Z=${m.unsupported[0].z}..${m.unsupported[m.unsupported.length - 1].z} `
      + `(${m.unsupported.length} elements): ${m.unsupported[0].reason}.`,
    "",
    `Elements: ${m.unsupported.map((u) => `Z=${u.z}`).join(", ")} — computed values stand in the`,
    "tables above, flagged `computed-ungraded`.",
    "",
    "## Typed refusals (gated, never plausible numbers)",
    "",
    ...m.refusals.map((r) => `- **${r.case}.** ${r.result}. Evidence: \`${r.evidence}\``),
    "",
  ].join("\n");
}

main();
