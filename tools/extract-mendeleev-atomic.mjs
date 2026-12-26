#!/usr/bin/env node
/**
 * Regenerate the mendeleev-data atomic records inside docs/M2-REFERENCES.json.
 *
 * Why this exists: the NIST ASD / WebBook exports are all-rights-reserved and stay in the ignored,
 * local-only data/nist-asd seam. mendeleev-data (https://github.com/lmmentel/mendeleev-data) is an
 * independent redistribution of the same *facts* under the MIT license, so its rows may be copied into
 * tracked files with attribution. This script verifies the pinned upstream bytes, then rewrites exactly
 * the mendeleev-backed sections of the manifest (source registration + the three atomic datasets),
 * leaving the NIST local-audit block and the molecule inventory untouched.
 *
 * Honesty notes carried through every record:
 *  - these are the mendeleev author's MIT-licensed evaluated values, NOT independent measurements; they
 *    trace to NIST ASD-family sources (ionisation energies) and to Haynes 2014 (CRC) / Andersen 2004
 *    (electron affinities), exactly as that repository documents — copied here under MIT, not because
 *    they are new physics;
 *  - Z=109..118 have no measured neutral first ionisation energy anywhere (NIST has none either); they
 *    are absent, never interpolated;
 *  - Rn (Z=86) and the bound-EA sentinels publish no uncertainty in the source; the record says so via
 *    `uncertainty_status: "not_published"` with `uncertainty: null` — never a made-up number;
 *  - the four unbound sentinels with no published value (Ne, Mg, Kr, Rn) carry no value at all; the
 *    unbound classification is the manifest's pre-registered sentinel table, not a source claim.
 *
 * Usage:
 *   node tools/extract-mendeleev-atomic.mjs <path-to-upstream-mendeleev-data-dir>
 *
 * The upstream directory must contain data/csv/ionizationenergies.csv and data/csv/elements.csv at the
 * pinned commit. The refreshed manifest is written in place; counts are printed and also enforced by
 * tools/check-m2-references.mjs.
 */

import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const MANIFEST_PATH = `${ROOT}/docs/M2-REFERENCES.json`;
const UPSTREAM_COMMIT = "665935bc115d1aaed8a8264ce4cb54c9be8b75f7";
const UPSTREAM_VERSION = "mendeleev-data v1.2.0 (mendeleev v1.2.0)";
const RETRIEVED_AT = "2026-12-22";
const IE_SHA256 = "93e7af787fcf953aded6f8dd69891872c59bca394ef2dd4d8dc7a9d99a7c623d";
const EA_SHA256 = "62f1baf8c9a4d9fbc85cff9e3eb950ac5d3af14f08d935bd55dce61a1c93c796";
const SOURCE_ID = "mendeleev-data-atomic";
const P2_TOLERANCE_BASIS =
  "WP2 pre-registered P2 comparison band (docs/M2-ATOMIC-SOURCE-AUDIT.md): |computed - reference| <= 1.0 eV. The reference's own tabulated 1-sigma uncertainty is recorded separately in this record; the P2 band is the budget, and it is never loosened to pass.";
const EA_TOLERANCE_BASIS =
  "bound/unbound classification budget only (0.1 eV, far inside any chemical scale); used to separate the pre-registered sentinel sets, never to grade anion chemistry. The source publishes no uncertainties for these values (uncertainty_status: not_published).";

function sha256(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

function parseCsv(text) {
  const rows = [];
  let field = "", row = [], inQuotes = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (inQuotes) {
      if (ch === '"') {
        if (text[i + 1] === '"') { field += '"'; i += 1; } else inQuotes = false;
      } else field += ch;
    } else if (ch === '"') {
      inQuotes = true;
    } else if (ch === ",") {
      row.push(field); field = "";
    } else if (ch === "\n") {
      row.push(field); rows.push(row); row = []; field = "";
    } else if (ch === "\r") {
      // skip
    } else field += ch;
  }
  if (field.length > 0 || row.length > 0) { row.push(field); rows.push(row); }
  const header = rows[0];
  return rows.slice(1).filter((r) => r.length === header.length).map((r) => {
    const record = {};
    for (const [index, key] of header.entries()) record[key] = r[index];
    return record;
  });
}

const upstream = process.argv[2];
if (!upstream) {
  console.error("usage: node tools/extract-mendeleev-atomic.mjs <path-to-upstream-mendeleev-data-dir>");
  process.exit(2);
}

const ieCsv = readFileSync(join(upstream, "data/csv/ionizationenergies.csv"));
const elCsv = readFileSync(join(upstream, "data/csv/elements.csv"));
if (sha256(ieCsv) !== IE_SHA256) {
  console.error(`ionizationenergies.csv SHA-256 mismatch: ${sha256(ieCsv)} != ${IE_SHA256}`);
  process.exit(1);
}
if (sha256(elCsv) !== EA_SHA256) {
  console.error(`elements.csv SHA-256 mismatch: ${sha256(elCsv)} != ${EA_SHA256}`);
  process.exit(1);
}

const ieRows = parseCsv(ieCsv.toString("utf8")).filter((r) => r.ion_charge === "0");
if (ieRows.length !== 108) {
  console.error(`expected 108 neutral first-ionisation rows, got ${ieRows.length}`);
  process.exit(1);
}
const elementRows = new Map(parseCsv(elCsv.toString("utf8")).map((r) => [Number(r.atomic_number), r]));
if (elementRows.size !== 118) {
  console.error(`expected 118 element rows, got ${elementRows.size}`);
  process.exit(1);
}

const referenceUrl = `https://github.com/lmmentel/mendeleev-data/blob/${UPSTREAM_COMMIT}/data/csv/ionizationenergies.csv`;
const elementUrl = `https://github.com/lmmentel/mendeleev-data/blob/${UPSTREAM_COMMIT}/data/csv/elements.csv`;

const ieRecords = ieRows
  .map((r) => ({ z: Number(r.atomic_number), row: r }))
  .sort((a, b) => a.z - b.z)
  .map(({ z, row }) => {
    const rawUnc = (row.uncertainty ?? "").trim();
    const record = {
      z,
      source_id: SOURCE_ID,
      source_record_id: `mendeleev-ie:${z}:${row.species_name}`,
      reference_url: referenceUrl,
      retrieved_at: RETRIEVED_AT,
      conditions: `neutral atom, first ionisation, gas phase (tabulated evaluated value; species ${row.species_name}, ground level ${row.ground_level})`,
      unit: "eV",
      value: Number(row.ionization_energy),
      uncertainty: rawUnc === "" ? null : Number(rawUnc),
      tolerance: 1.0,
      tolerance_basis: P2_TOLERANCE_BASIS,
      is_semi_empirical: row.is_semi_empirical === "1",
      is_theoretical: row.is_theoretical === "1",
    };
    if (record.uncertainty === null) record.uncertainty_status = "not_published";
    return record;
  });

const BOUND = new Set([1, 9, 17]);
const SENTINEL_Z = [1, 2, 4, 9, 10, 12, 17, 18, 36, 54, 86];
const eaRecords = SENTINEL_Z.map((z) => {
  const el = elementRows.get(z);
  const raw = (el.electron_affinity ?? "").trim();
  const bound = BOUND.has(z);
  const record = {
    z,
    source_id: SOURCE_ID,
    source_record_id: `mendeleev-ea:${z}:${el.symbol}`,
    reference_url: elementUrl,
    retrieved_at: RETRIEVED_AT,
    conditions: bound
      ? `bound sentinel; evaluated affinity eV (Haynes 2014, CRC, as redistributed by mendeleev-data)`
      : raw === ""
        ? `unbound sentinel; the source publishes no affinity for Z=${z} — binding classification is the manifest's pre-registered sentinel set (expected_ea_binding), not a measured value`
        : `unbound sentinel; metastable-ion convention, eV (Andersen 2004, as redistributed by mendeleev-data); a negative affinity means the neutral's EA is unbound here`,
    unit: "eV",
    value: raw === "" ? null : Number(raw),
    uncertainty: null,
    uncertainty_status: "not_published",
    tolerance: 0.1,
    tolerance_basis: EA_TOLERANCE_BASIS,
    binding_status: bound ? "bound" : "unbound",
  };
  return record;
});

const configRecords = [...elementRows.entries()]
  .sort((a, b) => a[0] - b[0])
  .map(([z, el]) => ({
    z,
    source_id: SOURCE_ID,
    source_record_id: `mendeleev-config:${z}:${el.symbol}`,
    reference_url: elementUrl,
    retrieved_at: RETRIEVED_AT,
    conditions: `ground-state electronic configuration (mendeleev curated table, MIT)`,
    configuration: el.electronic_configuration,
  }));
if (configRecords.length !== 118 || configRecords.some((r) => !r.configuration)) {
  console.error("expected 118 non-empty configuration records");
  process.exit(1);
}

const manifest = JSON.parse(readFileSync(MANIFEST_PATH, "utf8"));
const mendeleevSource = {
  id: SOURCE_ID,
  title: "mendeleev-data — MIT-licensed element tables",
  publisher: "Lukasz Mentel (mendeleev project)",
  url: `https://github.com/lmmentel/mendeleev-data`,
  scope:
    "MIT-licensed redistribution of evaluated atomic data. Ionisation energies trace to NIST ASD-family sources (reference codes carried verbatim; the export ships no resolvable references table), electron affinities to Haynes 2014 (CRC) and Andersen 2004, ground configurations to mendeleev's curated table. These are NOT independent measurements of NIST; they are the same facts under a redistributable license. Neutral first-IE coverage Z=1..108 only; Z=109..118 are unmeasured everywhere and remain absent. Rn (Z=86) IE and all electron-affinity values publish no uncertainty in this source; records say so explicitly.",
  version: `${UPSTREAM_VERSION}; commit ${UPSTREAM_COMMIT}`,
  retrieved_at: RETRIEVED_AT,
  license_status: "permissive",
  license_notice:
    "MIT License — Copyright (c) 2024 Lukasz Mentel. Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the 'Software'), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the condition that the above copyright notice and this permission notice are included in all copies or substantial portions of the Software. It is reproduced verbatim in data/atomic/mendeleev-v1.2.0/README.md; the LICENSE bytes stay in the git-ignored seam (data-seam gate).",
  artifact_sha256: IE_SHA256,
  artifact_path: "data/atomic/mendeleev-v1.2.0/ionizationenergies.csv",
};
const existing = new Set(manifest.sources.map((s) => s.id));
if (existing.has(SOURCE_ID)) {
  manifest.sources = manifest.sources.map((s) => (s.id === SOURCE_ID ? mendeleevSource : s));
} else {
  manifest.sources = [...manifest.sources, mendeleevSource];
}
manifest.atomic.first_ionization_energy.source_id = SOURCE_ID;
manifest.atomic.first_ionization_energy.unit = "eV";
manifest.atomic.first_ionization_energy.records = ieRecords;
manifest.atomic.electron_affinity.source_id = SOURCE_ID;
manifest.atomic.electron_affinity.unit = "eV";
manifest.atomic.electron_affinity.records = eaRecords;
manifest.atomic.ground_configuration.source_id = SOURCE_ID;
manifest.atomic.ground_configuration.records = configRecords;
manifest.manifest_status = "partial";
manifest.last_updated = "2026-12-22";
writeFileSync(MANIFEST_PATH, JSON.stringify(manifest, null, 2) + "\n");
console.log(`wrote ${MANIFEST_PATH}: IE ${ieRecords.length}, EA ${eaRecords.length}, configs ${configRecords.length}; status partial`);
