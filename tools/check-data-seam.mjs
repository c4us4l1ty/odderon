#!/usr/bin/env node
/**
 * Keep non-redistributable data out of git.
 *
 * ## Why this exists
 *
 * `docs/DATA-LICENSING.md` §3.1/§6/§7 classifies the Basis Set Exchange tables and the AME2020
 * evaluation as `redistributable: false`. Their bytes live under `data/` through a seam: the workspace
 * snapshot keeps them, and `.gitignore` is meant to keep them out of a commit. An ignore is not a gate
 * — it stops `git add -A`, not `git add -f` — so this fails once a byte has reached the index there.
 * Only READMEs and `data/MANIFEST.json` may be tracked: they carry the URL, retrieval date, byte count
 * and SHA-256 that let a person restore the bytes rather than invent them. The manifest holds no data
 * values — rows of provenance and digests, checked by `tools/check-data-manifest.mjs`.
 *
 * Usage: node tools/check-data-seam.mjs [--selftest]
 */

import { execFileSync } from "node:child_process";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const README = "README.md";

/** Paths whose ignore status matters even before a forced add happens. */
const MUST_BE_IGNORED = [
  "data/basis/sto-3g.json",
  "data/basis/6-31g.json",
  "data/ame2020/mass.mas20",
  "data/opacity/GS98.OP17",
];

/** The rule: every tracked path under data/ is a README or the manifest of provenance. */
export function check_tracked(paths) {
  const failures = [];
  for (const path of paths) {
    const posix = path.split("\\").join("/");
    if (basename(posix) !== README && posix !== "data/MANIFEST.json") {
      failures.push(
        `${posix}: tracked under data/ but not a ${README} or data/MANIFEST.json — non-redistributable bytes must not enter git`,
      );
    }
  }
  return failures;
}

function tracked_under_data() {
  const out = execFileSync("git", ["ls-files", "-z", "--", "data"], {
    cwd: ROOT,
    encoding: "utf8",
  });
  return out.split("\0").filter(Boolean);
}

function is_ignored(path) {
  try {
    execFileSync("git", ["check-ignore", "-q", "--", path], { cwd: ROOT, stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
}

// ---------------------------------------------------------------------------------------------
// Self-test: prove the check can fail, from paths rather than from a crafted git index.
// ---------------------------------------------------------------------------------------------

if (process.argv.includes("--selftest")) {
  const cases = [
    [["data/README.md", "data/basis/README.md", "data/ame2020/README.md"], false, "only READMEs"],
    [["data/README.md", "data/MANIFEST.json"], false, "READMEs plus the manifest"],
    [[], false, "nothing tracked"],
    [["data/basis/sto-3g.json"], true, "a basis JSON"],
    [["data/ame2020/mass.mas20"], true, "the AME table"],
    [["data/basis/.sha256"], true, "a digest sidecar"],
  ];
  let all = true;
  for (const [paths, want, label] of cases) {
    const failures = check_tracked(paths);
    const got = failures.length > 0;
    all = got === want && all;
    console.log(
      `${got === want ? "ok  " : "FAIL"}  ${label}: ${got ? "refused" : "accepted"}` +
        (failures.length ? ` — ${failures[0]}` : ""),
    );
  }
  console.log(all ? "\nself-test: every case behaves" : "\nself-test: the check does not fail when it should");
  process.exit(all ? 0 : 1);
}

// ---------------------------------------------------------------------------------------------

const failures = check_tracked(tracked_under_data());
for (const path of MUST_BE_IGNORED) {
  if (!is_ignored(path)) failures.push(`${path}: not ignored — a later git add would commit it`);
}
for (const failure of failures) console.log(`FAIL  ${failure}`);
console.log(
  failures.length === 0
    ? "\ndata seam: no non-redistributable bytes reachable from git"
    : `\ndata seam: ${failures.length} finding(s) — a byte in the index is a byte in a release`,
);
process.exit(failures.length === 0 ? 0 : 1);
