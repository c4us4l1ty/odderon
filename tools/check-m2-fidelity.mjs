#!/usr/bin/env node
/**
 * Validate the M2 ten-molecule fidelity matrix — the molecular half of WP4.
 *
 * `docs/M2-FIDELITY-MATRIX.json` records, per molecule and per instrument (three each, thirty rows):
 * this tree against PySCF 2.15.1 (the numerical leg, residue recomputed here from the recorded values
 * where they are numeric) and against measurement where a source is transcribed in-tree (the scientific
 * leg). Rows that cannot carry a measured number today are `unsupported` with a reason — never a
 * plausible-looking figure. The 118-element atomic reference is NOT this file's business; its tracked
 * manifest is populated from the MIT-licensed mendeleev-data redistribution (docs/DECISIONS.md D15), and
 * this checker refuses to read a `complete` claim into the molecular half either.
 *
 * Usage: node tools/check-m2-fidelity.mjs [--selftest]
 */

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const MATRIX_PATH = `${ROOT}/docs/M2-FIDELITY-MATRIX.json`;
const MOLECULES = ["h2", "h2o", "co2", "co", "n2", "o2", "nh3", "ch4", "nacl", "benzene"];
const INSTRUMENTS = ["reaction_energy", "vibrational_spectrum", "optical_absorption"];
const DATE = /^\d{4}-\d{2}-\d{2}$/;

function is_record(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
function nonempty(value) {
  return typeof value === "string" && value.trim().length > 0;
}
function is_finite_scalar(value) {
  return typeof value === "number" && Number.isFinite(value);
}
function flatten_numbers(value) {
  if (is_finite_scalar(value)) return [value];
  if (Array.isArray(value) && value.every(is_finite_scalar)) return value;
  return null;
}

function check_instrument(cell, molecule, instrument, errors) {
  const label = `${molecule}.${instrument}`;
  if (!is_record(cell)) {
    errors.push(`${label}: cell must be an object`);
    return;
  }
  if (!nonempty(cell.observable)) errors.push(`${label}: observable is required`);
  if (!nonempty(cell.verdict_note)) errors.push(`${label}: verdict_note is required`);
  if (cell.verdict !== "pass" && cell.verdict !== "unsupported")
    errors.push(`${label}: verdict must be pass or unsupported, got ${JSON.stringify(cell.verdict)}`);
  if (!is_record(cell.this_tree)) errors.push(`${label}: this_tree is required`);
  if (!is_record(cell.pyscf)) errors.push(`${label}: pyscf is required`);
  const bound = cell.tree_agrees_within;
  if (bound !== null && !(is_finite_scalar(bound) && bound > 0))
    errors.push(`${label}: tree_agrees_within must be a positive finite number or null`);

  if (cell.verdict === "pass") {
    if (!is_record(cell.measured)) errors.push(`${label}: a pass row must carry a measured reference`);
    else {
      if (!nonempty(cell.measured.source)) errors.push(`${label}: measured.source is required`);
      if (!nonempty(cell.measured.conditions)) errors.push(`${label}: measured.conditions is required`);
    }
    if (bound === null) errors.push(`${label}: a pass row must state tree_agrees_within`);
  } else if (cell.verdict === "unsupported") {
    if (!nonempty(cell.unsupported))
      errors.push(`${label}: an unsupported row must carry the reason in "unsupported"`);
  }

  // Recompute the numerical leg where both sides are numeric.
  if (is_record(cell.this_tree) && is_record(cell.pyscf) && bound !== null) {
    for (const base of Object.keys(cell.this_tree)) {
      const mine = flatten_numbers(cell.this_tree[base]);
      const theirs = flatten_numbers(cell.pyscf[base]);
      if (mine === null || theirs === null) continue;
      if (mine.length !== theirs.length) {
        errors.push(`${label}.${base}: this_tree and pyscf rows differ in length`);
        continue;
      }
      let worst = 0;
      for (let i = 0; i < mine.length; i++) worst = Math.max(worst, Math.abs(mine[i] - theirs[i]));
      if (worst > bound)
        errors.push(`${label}.${base}: residue ${worst} exceeds the stated bound ${bound}`);
    }
  }
}

function validate(matrix) {
  const errors = [];
  if (!is_record(matrix)) return { errors: ["matrix must be an object"], coverage: {} };
  if (matrix.schema !== "m2-fidelity/1") errors.push("schema must be m2-fidelity/1");
  if (!DATE.test(matrix.date ?? "")) errors.push("date must be YYYY-MM-DD");
  if (!nonempty(matrix.purpose)) errors.push("purpose is required");
  if (!is_record(matrix.conventions)) errors.push("conventions is required");
  else {
    for (const key of ["this_tree_vs_pyscf", "tolerances", "rights", "exit"])
      if (!nonempty(matrix.conventions[key])) errors.push(`conventions.${key} is required`);
  }
  if (!Array.isArray(matrix.molecules)) errors.push("molecules must be an array");
  const molecules = matrix.molecules ?? [];
  const ids = molecules.map((m) => m?.id);
  for (const want of MOLECULES)
    if (!ids.includes(want)) errors.push(`missing molecule row: ${want}`);
  for (const id of ids)
    if (!MOLECULES.includes(id)) errors.push(`unknown molecule row: ${id}`);
  if (molecules.length !== MOLECULES.length)
    errors.push(`expected ${MOLECULES.length} molecule rows, got ${molecules.length}`);

  const measuredCounts = { reaction_energy: 0, vibrational_spectrum: 0, optical_absorption: 0 };
  const verdictCounts = { pass: 0, unsupported: 0 };
  for (const molecule of molecules) {
    if (!is_record(molecule)) {
      errors.push("molecule row must be an object");
      continue;
    }
    for (const instrument of INSTRUMENTS) {
      const cell = molecule[instrument];
      if (cell === undefined) {
        errors.push(`${molecule.id}: missing instrument ${instrument}`);
        continue;
      }
      check_instrument(cell, molecule.id, instrument, errors);
      if (cell?.measured != null) measuredCounts[instrument] += 1;
      if (cell?.verdict === "pass") verdictCounts.pass += 1;
      else if (cell?.verdict === "unsupported") verdictCounts.unsupported += 1;
    }
    const covered = INSTRUMENTS.filter((i) => molecule[i] !== undefined).length;
    if (covered !== INSTRUMENTS.length)
      errors.push(`${molecule.id}: carries ${covered} of ${INSTRUMENTS.length} instruments`);
  }

  if (!is_record(matrix.summary)) errors.push("summary is required");
  else {
    if (!is_record(matrix.summary.measured_counts)) errors.push("summary.measured_counts is required");
    else {
      for (const instrument of INSTRUMENTS) {
        const declared = matrix.summary.measured_counts[instrument];
        if (declared !== measuredCounts[instrument])
          errors.push(
            `summary.measured_counts.${instrument} declares ${declared}, the rows hold ${measuredCounts[instrument]}`,
          );
      }
    }
    if (!nonempty(matrix.summary.not_an_exit))
      errors.push("summary.not_an_exit is required — the molecular half may not masquerade as the M2 exit");
    if (matrix.summary.rows_total !== MOLECULES.length * INSTRUMENTS.length)
      errors.push("summary.rows_total must be 30");
    if (matrix.summary.molecules !== MOLECULES.length)
      errors.push("summary.molecules must be 10");
  }

  const coverage = {
    rows: molecules.length * INSTRUMENTS.length,
    ...Object.fromEntries(
      INSTRUMENTS.map((i) => [`${i}_measured`, `${measuredCounts[i]}/${MOLECULES.length}`]),
    ),
    pass_rows: verdictCounts.pass,
    unsupported_rows: verdictCounts.unsupported,
  };
  return { errors, coverage };
}

function selftest() {
  const matrix = JSON.parse(readFileSync(MATRIX_PATH, "utf8"));
  const cases = [
    ["the checked-in matrix is valid", (m) => m, false],
    [
      "cannot invent a pass row with no measured reference",
      (m) => {
        const out = structuredClone(m);
        out.molecules[0].reaction_energy.measured = null;
        return out;
      },
      true,
    ],
    [
      "cannot smuggle a residue past the stated bound",
      (m) => {
        const out = structuredClone(m);
        const cell = out.molecules.find((x) => x.id === "h2").reaction_energy;
        cell.pyscf["sto-3g"] = cell.this_tree["sto-3g"] + 1e-3;
        return out;
      },
      true,
    ],
    [
      "cannot drop a molecule row",
      (m) => ({ ...m, molecules: m.molecules.slice(1) }),
      true,
    ],
    [
      "cannot drop an instrument",
      (m) => {
        const out = structuredClone(m);
        delete out.molecules[2].vibrational_spectrum;
        return out;
      },
      true,
    ],
    [
      "cannot claim measured coverage the rows do not hold",
      (m) => {
        const out = structuredClone(m);
        out.summary.measured_counts.optical_absorption = 1;
        return out;
      },
      true,
    ],
    [
      "cannot silence the not-an-exit statement",
      (m) => {
        const out = structuredClone(m);
        out.summary.not_an_exit = "";
        return out;
      },
      true,
    ],
    [
      "an unsupported row must carry its reason",
      (m) => {
        const out = structuredClone(m);
        const cell = out.molecules.find((x) => x.id === "o2").optical_absorption;
        cell.verdict = "unsupported";
        cell.unsupported = "";
        return out;
      },
      true,
    ],
  ];
  let passed = true;
  for (const [label, change, wantErrors] of cases) {
    const result = validate(change(matrix));
    const ok = result.errors.length > 0 === wantErrors;
    console.log(`${ok ? "ok  " : "FAIL"}  ${label}${result.errors.length ? ` — ${result.errors[0]}` : ""}`);
    passed &&= ok;
  }
  console.log(
    passed ? "\nM2 fidelity matrix self-test: all cases behaved" : "\nM2 fidelity matrix self-test failed",
  );
  return passed;
}

if (process.argv.includes("--selftest")) process.exit(selftest() ? 0 : 1);

let matrix;
try {
  matrix = JSON.parse(readFileSync(MATRIX_PATH, "utf8"));
} catch (error) {
  console.error(`M2 fidelity matrix: cannot read ${MATRIX_PATH}: ${error.message}`);
  process.exit(1);
}
const result = validate(matrix);
for (const error of result.errors) console.error(`FAIL  ${error}`);
if (result.errors.length) process.exit(1);
console.log("M2 fidelity matrix: structural, numerical and provenance rules valid");
for (const [key, value] of Object.entries(result.coverage)) console.log(`  ${key}: ${value}`);
console.log("  molecular half of WP4 — the molecule ledger of record (D17); atomic half: docs/M2-ATOMIC-FIDELITY-MATRIX.json");
