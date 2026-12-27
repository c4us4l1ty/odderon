#!/usr/bin/env node
/**
 * Validate the published 118-element atomic fidelity matrix — the atomic half of WP4.
 *
 * `docs/M2-ATOMIC-FIDELITY-MATRIX.json` records, per method band, the gate sweep's computed
 * first ionisation energies against the tracked evaluated references in
 * `docs/M2-REFERENCES.json`: per-element residuals, uncertainty-normalised residuals where the
 * source publishes an uncertainty, aggregates with the pre-registered band assertions, the
 * explicitly-ungraded tail (Z=109..118: no measured neutral value exists anywhere), and the
 * typed-refusal inventory. This checker recomputes every aggregate and every derived column
 * from the recorded rows, cross-checks tracked values and uncertainties against the manifest,
 * and refuses any band whose assertion does not hold on the recorded numbers. It does not
 * re-run the solver: the sweep is a release-gate artifact (311 s), the matrix is its record,
 * and the gate test itself re-asserts the same bands on every ignored run. The molecular
 * half of WP4 is `docs/M2-FIDELITY-MATRIX.json` (the molecule ledger of record, D17).
 *
 * Usage: node tools/check-atomic-fidelity.mjs [--selftest]
 */

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const MATRIX_PATH = `${ROOT}/docs/M2-ATOMIC-FIDELITY-MATRIX.json`;
const MANIFEST_PATH = `${ROOT}/docs/M2-REFERENCES.json`;
const SHA256 = /^[0-9a-f]{64}$/;
const DATE = /^\d{4}-\d{2}-\d{2}$/;

const BANDS = {
  production_lb94_nonrelativistic: {
    zMin: 1,
    zMax: 118,
    asserted: { within_1ev_min: 75, within_03ev_min: 35, mae_ev_max: 1.0 },
  },
  dirac_lb94: {
    zMin: 55,
    zMax: 118,
    asserted: { within_1ev_min: 40, max_unsolved: 6, max_artifacts: 6 },
  },
  dirac_lsda_comparison: {
    zMin: 55,
    zMax: 118,
    asserted: { within_1ev_min: 40, max_unsolved: 6, max_artifacts: 6 },
  },
};

function is_record(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
function nonempty(value) {
  return typeof value === "string" && value.trim().length > 0;
}
function is_finite_scalar(value) {
  return typeof value === "number" && Number.isFinite(value);
}
function r4(x) {
  return Math.round(x * 1e4) / 1e4;
}
function sig6(x) {
  return Number(x.toPrecision(6));
}
function close(a, b, tol) {
  return Math.abs(a - b) <= tol;
}

function recomputeAggregates(rows) {
  const graded = rows.filter((r) => r.status === "graded");
  const deltas = graded.map((r) => r.delta_ev);
  const abs = deltas.map(Math.abs).sort((a, b) => a - b);
  const mae = deltas.reduce((s, d) => s + Math.abs(d), 0) / deltas.length;
  const rms = Math.sqrt(deltas.reduce((s, d) => s + d * d, 0) / deltas.length);
  const maxRow = graded.reduce((a, r) => (r.abs_delta_ev > a.abs_delta_ev ? r : a), graded[0]);
  const median =
    abs.length % 2 ? abs[(abs.length - 1) / 2] : (abs[abs.length / 2 - 1] + abs[abs.length / 2]) / 2;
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

function validate(matrix, manifest) {
  const errors = [];
  if (!is_record(matrix) || matrix.schema !== "m2-atomic-fidelity/1") {
    return { errors: ["matrix must be an object with schema m2-atomic-fidelity/1"], coverage: null };
  }
  if (!DATE.test(matrix.date ?? "")) errors.push("date must be YYYY-MM-DD");
  if (!nonempty(matrix.purpose)) errors.push("purpose is required");

  const prov = is_record(matrix.provenance) ? matrix.provenance : {};
  for (const key of ["sweep", "sweep_git_commit", "precision"]) {
    if (!nonempty(prov[key])) errors.push(`provenance.${key} is required`);
  }
  for (const key of ["promoted_log_sha256", "lsda_log_sha256"]) {
    if (!SHA256.test(prov[key] ?? "")) errors.push(`provenance.${key} must be a lowercase SHA-256`);
  }
  if (!is_finite_scalar(prov.gate_runtime_s) || prov.gate_runtime_s <= 0)
    errors.push("provenance.gate_runtime_s must be a positive number");

  const ieRecords = manifest?.atomic?.first_ionization_energy?.records;
  if (!Array.isArray(ieRecords) || ieRecords.length !== 108) {
    errors.push("manifest must carry exactly 108 tracked first-ionisation records");
    return { errors, coverage: null };
  }
  const trackedByZ = new Map(ieRecords.map((r) => [r.z, r]));

  const coverage = {};
  const bandObjs = is_record(matrix.bands) ? matrix.bands : {};
  const rowSets = is_record(matrix.rows) ? matrix.rows : {};
  for (const [key, spec] of Object.entries(BANDS)) {
    const label = `band ${key}`;
    const band = bandObjs[key];
    const rows = rowSets[key];
    if (!is_record(band)) {
      errors.push(`${label}: missing from bands`);
      continue;
    }
    if (!Array.isArray(band.z_range) || band.z_range[0] !== spec.zMin || band.z_range[1] !== spec.zMax)
      errors.push(`${label}: z_range must be [${spec.zMin}, ${spec.zMax}]`);
    if (!is_record(band.asserted_bands)) errors.push(`${label}: asserted_bands is required`);
    else
      for (const [bk, bv] of Object.entries(spec.asserted))
        if (band.asserted_bands[bk] !== bv)
          errors.push(`${label}: asserted_bands.${bk} must stay ${bv} (pre-registered, never loosened)`);
    if (!Array.isArray(rows)) {
      errors.push(`${label}: rows must be an array`);
      continue;
    }
    if (rows.length !== spec.zMax - spec.zMin + 1 || rows.some((r, i) => r?.z !== spec.zMin + i)) {
      errors.push(`${label}: rows must cover Z=${spec.zMin}..${spec.zMax} exactly once, in order`);
      continue;
    }
    for (const row of rows) {
      const rl = `${label} Z=${row.z}`;
      const ref = trackedByZ.get(row.z) ?? null;
      if (row.status === "graded") {
        if (!ref) errors.push(`${rl}: graded but the manifest tracks no value`);
        else {
          if (!close(row.tracked_ie_ev, ref.value, 1e-12))
            errors.push(`${rl}: tracked_ie_ev ${row.tracked_ie_ev} != manifest ${ref.value}`);
          if (row.tracked_uncertainty_ev !== ref.uncertainty)
            errors.push(`${rl}: tracked_uncertainty_ev != manifest uncertainty`);
        }
        if (!is_finite_scalar(row.computed_ie_ev) || row.computed_ie_ev <= 0)
          errors.push(`${rl}: computed_ie_ev must be positive`);
        else if (ref) {
          const delta = r4(row.computed_ie_ev - ref.value);
          if (!close(row.delta_ev, delta, 1e-9))
            errors.push(`${rl}: delta_ev ${row.delta_ev} != derived ${delta}`);
          if (!close(row.abs_delta_ev, r4(Math.abs(delta)), 1e-9))
            errors.push(`${rl}: abs_delta_ev mismatch`);
          const expectNorm =
            ref.uncertainty === null ? null : sig6(Math.abs(delta) / ref.uncertainty);
          if (expectNorm === null) {
            if (row.normalized_residual !== null)
              errors.push(`${rl}: normalized_residual must be null without a published uncertainty`);
          } else if (!is_finite_scalar(row.normalized_residual) || !close(row.normalized_residual, expectNorm, Math.max(1e-9, Math.abs(expectNorm) * 1e-12))) {
            errors.push(`${rl}: normalized_residual mismatch`);
          }
        }
      } else if (row.status === "computed-ungraded") {
        if (ref) errors.push(`${rl}: ungraded but the manifest tracks a value`);
        if (row.tracked_ie_ev !== null || row.delta_ev !== null || row.abs_delta_ev !== null || row.normalized_residual !== null)
          errors.push(`${rl}: ungraded rows carry no tracked value, delta or normalized residual`);
      } else if (row.status === "unsolved") {
        if (row.computed_ie_ev !== null) errors.push(`${rl}: unsolved rows carry no computed IE`);
      } else if (row.status === "artifact") {
        if (!is_finite_scalar(row.computed_ie_ev)) errors.push(`${rl}: artifact rows carry the computed IE`);
      } else {
        errors.push(`${rl}: unknown status ${row.status}`);
      }
      if (row.tracked_uncertainty_ev === null && row.uncertainty_status !== "not_published")
        errors.push(`${rl}: uncertainty_status must be "not_published" when uncertainty is null`);
      if (row.tracked_uncertainty_ev !== null && row.uncertainty_status != null)
        errors.push(`${rl}: uncertainty_status must be absent when uncertainty is published`);
    }

    const agg = recomputeAggregates(rows);
    const stored = is_record(band.aggregates) ? band.aggregates : {};
    for (const field of ["rows", "graded", "ungraded", "within_1ev", "within_03ev", "max_abs_z"]) {
      if (stored[field] !== agg[field]) errors.push(`${label}: aggregates.${field} ${stored[field]} != recomputed ${agg[field]}`);
    }
    for (const field of ["mae_ev", "rms_ev", "max_abs_ev", "mean_signed_ev", "median_abs_ev"]) {
      if (!is_finite_scalar(stored[field]) || !close(stored[field], agg[field], 1e-9))
        errors.push(`${label}: aggregates.${field} ${stored[field]} != recomputed ${agg[field]}`);
    }
    const printed = is_record(band.gate_printed) ? band.gate_printed : {};
    if (printed.within_1ev !== agg.within_1ev)
      errors.push(`${label}: gate_printed.within_1ev disagrees with the rows`);
    if (!is_finite_scalar(printed.mae_ev) || Math.abs(printed.mae_ev - agg.mae_ev) > 2e-4)
      errors.push(`${label}: gate_printed.mae_ev disagrees with the rows`);
    if (key === "production_lb94_nonrelativistic") {
      if (printed.within_03ev !== agg.within_03ev)
        errors.push(`${label}: gate_printed.within_03ev disagrees with the rows`);
    } else {
      const unsolved = rows.filter((r) => r.status === "unsolved").length;
      const artifacts = rows.filter((r) => r.status === "artifact").length;
      if (printed.unsolved !== unsolved) errors.push(`${label}: gate_printed.unsolved disagrees with the rows`);
      if (printed.artifacts !== artifacts) errors.push(`${label}: gate_printed.artifacts disagrees with the rows`);
    }
    const a = spec.asserted;
    const pass =
      key === "production_lb94_nonrelativistic"
        ? agg.within_1ev >= a.within_1ev_min && agg.within_03ev >= a.within_03ev_min && agg.mae_ev <= a.mae_ev_max
        : agg.within_1ev >= a.within_1ev_min &&
          rows.filter((r) => r.status === "unsolved").length <= a.max_unsolved &&
          rows.filter((r) => r.status === "artifact").length <= a.max_artifacts;
    if (band.asserted_bands_pass !== pass)
      errors.push(`${label}: asserted_bands_pass ${band.asserted_bands_pass} != recomputed ${pass}`);
    if (!pass) errors.push(`${label}: pre-registered band VIOLATED on the recorded numbers`);
    coverage[key] = `${agg.graded}/${agg.rows} graded, within1 ${agg.within_1ev}, MAE ${agg.mae_ev} eV`;
  }

  const unsupported = Array.isArray(matrix.unsupported) ? matrix.unsupported : null;
  if (!unsupported) errors.push("unsupported must be an array");
  else {
    const zs = unsupported.map((u) => u?.z);
    const expect = [109, 110, 111, 112, 113, 114, 115, 116, 117, 118];
    if (zs.length !== expect.length || zs.some((z, i) => z !== expect[i]))
      errors.push(`unsupported must list exactly Z=${expect[0]}..${expect[expect.length - 1]}`);
    for (const u of unsupported)
      if (!nonempty(u?.reason)) errors.push(`unsupported Z=${u?.z}: reason is required`);
  }

  const refusals = Array.isArray(matrix.refusals) ? matrix.refusals : null;
  if (!refusals || refusals.length === 0) errors.push("refusals must be a non-empty array");
  else
    for (const [i, r] of refusals.entries())
      for (const field of ["case", "result", "evidence"])
        if (!nonempty(r?.[field])) errors.push(`refusals[${i}].${field} is required`);

  return { errors, coverage };
}

function selftest() {
  const matrix = JSON.parse(readFileSync(MATRIX_PATH, "utf8"));
  const manifest = JSON.parse(readFileSync(MANIFEST_PATH, "utf8"));
  const clone = () => JSON.parse(JSON.stringify({ matrix, manifest }));
  const cases = [
    ["current matrix is valid", () => clone(), false],
    [
      "a tampered delta is refused",
      () => {
        const c = clone();
        c.matrix.rows.dirac_lb94.find((r) => r.z === 66).delta_ev += 0.5;
        return c;
      },
      true,
    ],
    [
      "a dropped row is refused",
      () => {
        const c = clone();
        c.matrix.rows.production_lb94_nonrelativistic.pop();
        return c;
      },
      true,
    ],
    [
      "a corrupted aggregate is refused",
      () => {
        const c = clone();
        c.matrix.bands.dirac_lb94.aggregates.mae_ev += 0.1;
        return c;
      },
      true,
    ],
    [
      "a missing unsupported entry is refused",
      () => {
        const c = clone();
        c.matrix.unsupported.shift();
        return c;
      },
      true,
    ],
    [
      "a tracked value drifted from the manifest is refused",
      () => {
        const c = clone();
        c.matrix.rows.production_lb94_nonrelativistic[0].tracked_ie_ev += 0.01;
        return c;
      },
      true,
    ],
    [
      "a loosened pre-registered band is refused",
      () => {
        const c = clone();
        c.matrix.bands.production_lb94_nonrelativistic.asserted_bands.within_1ev_min = 999;
        return c;
      },
      true,
    ],
  ];
  let ok = true;
  for (const [label, mutate, expectError] of cases) {
    const { matrix: m, manifest: mf } = mutate();
    const result = validate(m, mf);
    const passed = expectError ? result.errors.length > 0 : result.errors.length === 0;
    if (!passed) ok = false;
    console.log(`${passed ? "ok  " : "FAIL"}  ${label}${result.errors.length ? ` — ${result.errors[0]}` : ""}`);
  }
  return ok;
}

if (process.argv.includes("--selftest")) process.exit(selftest() ? 0 : 1);

const matrix = JSON.parse(readFileSync(MATRIX_PATH, "utf8"));
const manifest = JSON.parse(readFileSync(MANIFEST_PATH, "utf8"));
const result = validate(matrix, manifest);
if (result.errors.length) {
  for (const e of result.errors) console.error(`error: ${e}`);
  process.exit(1);
}
console.log("M2 atomic fidelity matrix: structural, numerical and provenance rules valid");
for (const [key, value] of Object.entries(result.coverage)) console.log(`  ${key}: ${value}`);
console.log("  atomic half of WP4 — the molecular half is docs/M2-FIDELITY-MATRIX.json (D17)");
