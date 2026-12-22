#!/usr/bin/env node
// data/MANIFEST.json — the orphan check of DATA-LICENSING.md §3.2, item 1.
//
// One row per dataset; no data file under data/ may exist without a row. The direction checked is
// file -> row: every file present under data/ (except the READMEs that carry the provenance and
// MANIFEST.json itself) must be claimed by exactly one dataset row, and when that row pins a
// digest the bytes on disk must match it — a changed byte is a refusal, not a warning. Rows may
// name files absent from a clone (CI carries only the tracked READMEs), so row -> file is never
// enforced. Every row records source, retrieval date, licence verdict, and attribution; a
// class_record, when present, must exist in src/classes.json so the two gates cannot drift apart.
//
//   node tools/check-data-manifest.mjs            check this workspace
//   node tools/check-data-manifest.mjs --selftest prove the check can fail

import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

const COMMERCIAL = new Set(["yes", "no", "needs-authorisation"]);
const DATE = /^\d{4}-\d{2}-\d{2}$/;
const SHA256 = /^[0-9a-f]{64}$/;
const HTTPS = /^https:\/\//;
const REL_PATH = /^[A-Za-z0-9._/-]+$/;

function walk(dir, base, out) {
  for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    const rel = base ? `${base}/${entry.name}` : entry.name;
    if (entry.isDirectory()) walk(join(dir, entry.name), rel, out);
    else out.push(rel);
  }
  return out;
}

function checkDataManifest(root) {
  const errors = [];
  const dataDir = join(root, "data");
  const manifestPath = join(dataDir, "MANIFEST.json");

  if (!existsSync(manifestPath)) {
    errors.push("data/MANIFEST.json is missing: DATA-LICENSING.md §3.1 requires one row per dataset");
    return { errors, datasets: 0, presentClaimed: 0, absentListed: 0 };
  }

  let manifest;
  try {
    manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  } catch (error) {
    errors.push(`data/MANIFEST.json does not parse: ${error.message}`);
    return { errors, datasets: 0, presentClaimed: 0, absentListed: 0 };
  }
  const datasets = Array.isArray(manifest?.datasets) ? manifest.datasets : null;
  if (!datasets) {
    errors.push('data/MANIFEST.json must be an object with a "datasets" array');
    return { errors, datasets: 0, presentClaimed: 0, absentListed: 0 };
  }

  let classIds = null;
  const classesPath = join(root, "src", "classes.json");
  if (existsSync(classesPath)) {
    try {
      const classes = JSON.parse(readFileSync(classesPath, "utf8"));
      classIds = new Set((classes.records ?? []).map((record) => record.id));
    } catch {
      classIds = null; // the classes gate owns that file's syntax; absence of ids just skips the cross-check
    }
  }

  const seenIds = new Set();
  const claimedBy = new Map();
  let presentClaimed = 0;
  let absentListed = 0;

  datasets.forEach((row, index) => {
    const label = typeof row?.id === "string" && row.id ? `dataset ${row.id}` : `dataset #${index}`;
    if (typeof row?.id !== "string" || !row.id) errors.push(`${label}: missing id`);
    else if (seenIds.has(row.id)) errors.push(`${label}: duplicate id`);
    else seenIds.add(row.id);

    for (const field of ["title", "publisher", "distributor", "attribution", "notes"]) {
      if (typeof row?.[field] !== "string" || !row[field].trim()) errors.push(`${label}: missing ${field}`);
    }
    if (typeof row?.retrieved !== "string" || !DATE.test(row.retrieved))
      errors.push(`${label}: retrieved must be a YYYY-MM-DD retrieval date`);
    if (typeof row?.source_url !== "string" || !HTTPS.test(row.source_url))
      errors.push(`${label}: source_url must be an https URL`);
    if (typeof row?.licence_id !== "string" || !row.licence_id.trim())
      errors.push(`${label}: missing licence_id ("none-stated" or the licence's own id)`);
    if (row?.licence_url != null && (typeof row.licence_url !== "string" || !HTTPS.test(row.licence_url)))
      errors.push(`${label}: licence_url must be null or an https URL`);
    if (!COMMERCIAL.has(row?.commercial_ok)) errors.push(`${label}: commercial_ok must be yes | no | needs-authorisation`);
    if (typeof row?.redistributable !== "boolean") errors.push(`${label}: redistributable must be a boolean`);
    if (row?.class_record != null) {
      if (typeof row.class_record !== "string" || !row.class_record.trim())
        errors.push(`${label}: class_record must be null or a record id`);
      else if (classIds && !classIds.has(row.class_record))
        errors.push(`${label}: class_record ${JSON.stringify(row.class_record)} is not a record in src/classes.json`);
    }

    if (!Array.isArray(row?.files) || row.files.length === 0) {
      errors.push(`${label}: files must list at least one path`);
      return;
    }
    row.files.forEach((file, fileIndex) => {
      const where = `${label} file #${fileIndex}`;
      if (typeof file?.path !== "string" || !REL_PATH.test(file.path) || file.path.split("/").includes("..")) {
        errors.push(`${where}: path must be a relative data/ path without ".."`);
        return;
      }
      if (claimedBy.has(file.path)) {
        errors.push(`${where}: ${file.path} is already claimed by ${claimedBy.get(file.path)}`);
        return;
      }
      claimedBy.set(file.path, label);
      const derived = file.derived === true;
      if (!derived) {
        if (typeof file.source_url !== "string" || !HTTPS.test(file.source_url))
          errors.push(`${where}: source_url must be an https URL (or mark the file derived)`);
        if (typeof file.sha256 !== "string" || !SHA256.test(file.sha256))
          errors.push(`${where}: sha256 must be a lowercase 64-char digest (or mark the file derived)`);
        if (!Number.isInteger(file.bytes) || file.bytes <= 0)
          errors.push(`${where}: bytes must be a positive integer (or mark the file derived)`);
      }

      const abs = join(dataDir, file.path);
      if (existsSync(abs)) {
        presentClaimed += 1;
        if (!derived && typeof file.sha256 === "string" && SHA256.test(file.sha256)) {
          const actual = createHash("sha256").update(readFileSync(abs)).digest("hex");
          if (actual !== file.sha256)
            errors.push(`${where}: ${file.path} digest is ${actual}, manifest pins ${file.sha256} — stale or wrong bytes`);
        }
        if (!derived && Number.isInteger(file.bytes)) {
          const actualBytes = readFileSync(abs).length;
          if (actualBytes !== file.bytes)
            errors.push(`${where}: ${file.path} is ${actualBytes} bytes, manifest pins ${file.bytes}`);
        }
      } else {
        absentListed += 1;
      }
    });
  });

  // The orphan direction: a file present under data/ with no row is the failure this check exists for.
  if (existsSync(dataDir)) {
    for (const rel of walk(dataDir, "", [])) {
      if (rel === "MANIFEST.json") continue;
      if (rel.split("/").at(-1) === "README.md") continue; // the tracked provenance carrier, by design
      if (!claimedBy.has(rel)) errors.push(`orphan: data/${rel} exists but no manifest row claims it`);
    }
  }

  return { errors, datasets: datasets.length, presentClaimed, absentListed };
}

function report(root, label) {
  const { errors, datasets, presentClaimed, absentListed } = checkDataManifest(root);
  if (errors.length === 0) {
    console.log(`${label}: ${datasets} dataset rows, ${presentClaimed} present files claimed and digest-checked, ${absentListed} listed-but-absent (CI clone)`);
    return true;
  }
  for (const error of errors) console.error(`${label}: ${error}`);
  return false;
}

function selftest() {
  const cases = [];
  const base = () => {
    const root = mkdtempSync(join(tmpdir(), "data-manifest-"));
    mkdirSync(join(root, "data", "sub"), { recursive: true });
    mkdirSync(join(root, "src"), { recursive: true });
    writeFileSync(join(root, "src", "classes.json"), JSON.stringify({ records: [{ id: "demo-set" }] }));
    const bytes = "hello manifest\n";
    writeFileSync(join(root, "data", "sub", "table.csv"), bytes);
    writeFileSync(join(root, "data", "README.md"), "provenance\n");
    const sha = createHash("sha256").update(bytes).digest("hex");
    const manifest = (overrides = {}) => ({
      datasets: [
        {
          id: "demo",
          class_record: "demo-set",
          title: "Demo table",
          publisher: "Nobody",
          distributor: "Nowhere",
          retrieved: "2026-12-22",
          source_url: "https://example.org/table",
          licence_id: "none-stated",
          licence_url: null,
          commercial_ok: "needs-authorisation",
          redistributable: false,
          attribution: "Nobody (2026)",
          notes: "synthetic self-test only",
          files: [{ path: "sub/table.csv", source_url: "https://example.org/table.csv", sha256: sha, bytes: bytes.length }],
          ...overrides,
        },
      ],
    });
    const write = (m) => writeFileSync(join(root, "data", "MANIFEST.json"), JSON.stringify(m));
    return { root, write, manifest, bytes };
  };
  const run = (name, build, expectOk) => {
    const { root, setup } = build();
    try {
      setup();
      const ok = report(root, name);
      cases.push([name, ok === expectOk]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  };

  run("a complete manifest over present bytes: accepted", () => {
    const b = base();
    return { root: b.root, setup: () => b.write(b.manifest()) };
  }, true);

  run("an orphan file with no row: refused", () => {
    const b = base();
    return {
      root: b.root,
      setup: () => {
        b.write(b.manifest());
        writeFileSync(join(b.root, "data", "stray.bin"), "x");
      },
    };
  }, false);

  run("a row with no source_url: refused", () => {
    const b = base();
    return {
      root: b.root,
      setup: () => {
        const m = b.manifest();
        delete m.datasets[0].source_url;
        b.write(m);
      },
    };
  }, false);

  run("a changed byte against a pinned digest: refused", () => {
    const b = base();
    return {
      root: b.root,
      setup: () => {
        b.write(b.manifest());
        writeFileSync(join(b.root, "data", "sub", "table.csv"), "tampered\n");
      },
    };
  }, false);

  run("a duplicate dataset id: refused", () => {
    const b = base();
    return {
      root: b.root,
      setup: () => {
        const m = b.manifest();
        m.datasets.push({ ...m.datasets[0], files: [{ ...m.datasets[0].files[0], path: "sub/other.csv" }] });
        b.write(m);
      },
    };
  }, false);

  run("a class_record that src/classes.json does not carry: refused", () => {
    const b = base();
    return { root: b.root, setup: () => b.write(b.manifest({ class_record: "ghost-record" })) };
  }, false);

  const allOk = cases.every(([, ok]) => ok);
  for (const [name, ok] of cases) console.log(`${ok ? "ok" : "FAIL"}    ${name}`);
  if (!allOk) {
    console.error("data manifest self-test failed");
    return false;
  }
  console.log("\nself-test: every case behaves");
  return true;
}

if (process.argv.includes("--selftest")) process.exit(selftest() ? 0 : 1);
const root = resolve(process.argv[2] ?? ".");
process.exit(report(root, "data manifest") ? 0 : 1);
