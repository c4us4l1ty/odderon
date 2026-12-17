#!/usr/bin/env node
/**
 * Verify that every fixture's bytes are the bytes its sidecar says they are.
 *
 * ## Why this exists
 *
 * `docs/DATA-LICENSING.md` §3.2 says a test vector carries provenance: the source URL, the lines it came from,
 * the retrieval date, and **the SHA256 the section had in the source file**. Twice now that claim has been made
 * in a document and in a README beside the file — and a document is not a gate. This recomputes the digest on
 * every push, so the sentence "the transcription matches byte for byte" is checked rather than asserted.
 *
 * The sidecar is `sha256sum` format, one line, `<hash>  <filename>`, so `sha256sum -c` works on it too and the
 * convention needs no explanation to anyone who has verified a downloaded file before.
 *
 * ## One rule, two homes
 *
 * The rule applies to `crates/*\/tests\/fixtures/` today and to `data/` the moment it exists: a file with no
 * sidecar is unprovenanced, a sidecar with no file is stale, and a mismatch is a file that is not what it claims
 * to be. `data/` is checked by the same code rather than by a second implementation that could disagree.
 *
 * Usage: node tools/check-fixtures.mjs [--selftest]
 */

import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const README = "README.md";
const MANIFEST = "MANIFEST.json";
const SIDECAR = ".sha256";

/** Every directory the rule applies to. */
function fixture_dirs(root) {
  const dirs = [];
  const data = join(root, "data");
  if (existsSync(data)) dirs.push(data);
  const crates = join(root, "crates");
  if (!existsSync(crates)) return dirs;
  for (const entry of readdirSync(crates, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    if (!entry.isDirectory()) continue;
    const dir = join(crates, entry.name, "tests", "fixtures");
    if (existsSync(dir)) dirs.push(dir);
  }
  return dirs;
}

/** The SHA256 of a file's bytes, lowercase hex. */
function hash_of(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

/** The findings for one directory, as sentences a person can act on. */
function check_dir(dir) {
  const failures = [];
  let verified = 0;
  const names = readdirSync(dir)
    .filter((name) => !name.startsWith("."))
    .sort();
  const sidecars = new Set(names.filter((name) => name.endsWith(SIDECAR)));
  for (const name of names) {
    // `MANIFEST.json` is skipped by name: it is the file that gives everything beside it its provenance, so
    // asking it for a sidecar of its own would be asking the citation to cite itself.
    if (name === README || name === MANIFEST || name.endsWith(SIDECAR)) continue;
    // A directory is structure, not a fixture. `data/` holds subdirectories of local,
    // non-redistributable inputs whose READMEs document their bytes; asking a directory for a
    // `.sha256` would fail this gate for the wrong reason.
    if (!statSync(join(dir, name)).isFile()) continue;
    const sidecar = `${name}${SIDECAR}`;
    const where = relative(ROOT, join(dir, name));
    if (!sidecars.has(sidecar)) {
      failures.push(`${where}: no ${sidecar} — an unprovenanced fixture is a hand-written file with a story attached`);
      continue;
    }
    sidecars.delete(sidecar);
    const fields = readFileSync(join(dir, sidecar), "utf8").trim().split(/\s+/);
    const recorded = fields[0] ?? "";
    if (!/^[0-9a-f]{64}$/.test(recorded)) {
      failures.push(`${where}: ${sidecar} does not start with a lowercase SHA256`);
      continue;
    }
    // `sha256sum` writes the filename second; a sidecar renamed without its file would verify the wrong bytes.
    if (fields[1] !== name) {
      failures.push(`${where}: ${sidecar} names ${fields[1] ?? "(nothing)"}, but sits beside ${name}`);
      continue;
    }
    const actual = hash_of(join(dir, name));
    if (actual !== recorded) {
      failures.push(`${where}: ${actual} is not the recorded ${recorded}`);
      continue;
    }
    verified += 1;
    console.log(`ok    ${where}`);
  }
  for (const stale of sidecars) failures.push(`${relative(ROOT, join(dir, stale))}: no file beside it`);
  return { failures, verified };
}

// ---------------------------------------------------------------------------------------------
// Self-test: prove the check can fail, on a directory built for the purpose.
// ---------------------------------------------------------------------------------------------

if (process.argv.includes("--selftest")) {
  const dir = mkdtempSync(join(tmpdir(), "fixtures-"));
  const write = (name, body) => writeFileSync(join(dir, name), body);
  const expect = (label, run, want) => {
    const { failures } = run();
    const got = failures.length > 0;
    const verdict = got === want ? "ok  " : "FAIL";
    console.log(`${verdict}  ${label}: ${got ? "refused" : "accepted"}${failures.length ? ` — ${failures[0]}` : ""}`);
    return got === want;
  };

  write("real.dat", "the bytes\n");
  const digest = hash_of(join(dir, "real.dat"));
  write(`real.dat${SIDECAR}`, `${digest}  real.dat\n`);
  write(README, "provenance\n");
  mkdirSync(join(dir, "data")); // a directory is structure, not a fixture needing a sidecar

  let all = true;
  all = expect("a correct sidecar", () => check_dir(dir), false) && all;
  all = expect("a subdirectory", () => check_dir(dir), false) && all;
  write("real.dat", "the bytez\n");
  all = expect("a changed byte", () => check_dir(dir), true) && all;
  write("real.dat", "the bytes\n");
  all = expect("the byte put back", () => check_dir(dir), false) && all;
  write("stray.dat", "nobody's file\n");
  all = expect("a fixture with no sidecar", () => check_dir(dir), true) && all;
  write(`stray.dat${SIDECAR}`, `${digest}  gone.dat\n`);
  all = expect("a sidecar naming another file", () => check_dir(dir), true) && all;

  // Stale: a sidecar whose file was deleted.
  const lonely = mkdtempSync(join(tmpdir(), "fixtures-"));
  writeFileSync(join(lonely, `gone.dat${SIDECAR}`), `${digest}  gone.dat\n`);
  all = expect("a sidecar with no file", () => check_dir(lonely), true) && all;

  console.log(all ? "\nself-test: every case behaves" : "\nself-test: the check does not fail when it should");
  process.exit(all ? 0 : 1);
}

// ---------------------------------------------------------------------------------------------

const dirs = fixture_dirs(ROOT);
let failures = 0;
let verified = 0;
for (const dir of dirs) {
  const result = check_dir(dir);
  failures += result.failures.length;
  verified += result.verified;
  for (const failure of result.failures) console.log(`FAIL  ${failure}`);
}

console.log(
  failures === 0
    ? `\nfixtures: ${verified} file(s) verified against their sidecars in ${dirs.length} director${dirs.length === 1 ? "y" : "ies"}`
    : `\nfixtures: ${failures} finding(s) — a fixture that is not what it claims is a citation with no file behind it`,
);
process.exit(failures === 0 ? 0 : 1);
