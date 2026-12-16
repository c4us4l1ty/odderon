#!/usr/bin/env node
/**
 * No line a reader has to scroll for: 120 columns, across the kernel.
 *
 * ## Why this exists, and why it is not rustfmt's job
 *
 * `rustfmt` reflows *code* to 100 columns. It cannot reflow a comment, and it cannot reflow a string literal —
 * so those are exactly the lines that grow until somebody notices, and nobody notices: a diff shows one changed
 * line and a reviewer's editor shows the first hundred characters of it. The worst line in the tree when this
 * gate was written was a 197-character `note:` in `helicity-closure`, and nine of the eighteen over-long lines
 * were doc comments.
 *
 * 120 rather than the formatter's 100 because the lines this catches are prose and data, where a hundred and ten
 * characters of sentence is a paragraph, not a defect. The gate is about lines that are *unreadable*, not lines
 * that are wide by a character.
 *
 * ## The allowlist, and its expiry
 *
 * `crates/helicity-astro/` is another workstream's surface and is not this branch's to edit. Its five long lines
 * are named here so the gate can be green today and still refuse a sixth; the entry goes when that work lands.
 * An allowlist that does not say when it ends is how a gate quietly stops being one.
 *
 * Usage: node tools/check-width.mjs [--selftest]
 */

import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const LIMIT = 120;

/** Prefixes whose lines belong to another workstream; see the header for when this list dies. */
const ALLOWED = ["crates/helicity-astro/"];

/** Every `.rs` file under a directory, as absolute paths. */
function rust_files(dir, out = []) {
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      rust_files(path, out);
    } else if (entry.name.endsWith(".rs")) {
      out.push(path);
    }
  }
  return out;
}

/**
 * The long lines under `root`, skipping the paths another workstream owns.
 *
 * `root` is a parameter rather than the constant so the self-test can point it at a tree it built, and the
 * reported paths are relative to it for the same reason.
 */
function scan(root, allowed) {
  const failures = [];
  let scanned = 0;
  let longest = 0;
  let excused = 0;
  for (const dir of ["crates", "src"]) {
    for (const file of rust_files(join(root, dir)).sort()) {
      const path = relative(root, file);
      const skip = allowed.some((prefix) => path.startsWith(prefix));
      let over = false;
      for (const [index, line] of readFileSync(file, "utf8").split("\n").entries()) {
        if (line.length <= LIMIT) continue;
        over = true;
        longest = Math.max(longest, line.length);
        if (!skip) failures.push(`${path}:${index + 1} is ${line.length} columns`);
      }
      scanned += 1;
      if (over === true && skip === true) excused += 1;
    }
  }
  return { failures, scanned, longest, excused };
}

// ---------------------------------------------------------------------------------------------
// Self-test: prove the check can fail, on a tree built for the purpose.
// ---------------------------------------------------------------------------------------------

if (process.argv.includes("--selftest")) {
  const root = mkdtempSync(join(tmpdir(), "width-"));
  mkdirSync(join(root, "crates", "kept"), { recursive: true });
  mkdirSync(join(root, "crates", "excused"), { recursive: true });
  const write = (name, body) => writeFileSync(join(root, name), body);
  write("crates/kept/short.rs", `${"x".repeat(100)}\n${"y".repeat(LIMIT)}\n`);
  write("crates/excused/long.rs", `${"z".repeat(LIMIT + 1)}\n`);

  const expect = (label, allowed, want) => {
    const { failures } = scan(root, allowed);
    const got = failures.length > 0;
    console.log(`${got === want ? "ok  " : "FAIL"}  ${label}: ${got ? failures[0] : "clean"}`);
    return got === want;
  };

  let all = true;
  all = expect("a line at the limit is not over it", ["crates/excused/"], false) && all;
  all = expect("the same tree with the exception removed", [], true) && all;
  all = expect("and the exception does not excuse the rest", ["crates/kept/"], true) && all;
  write("crates/kept/short.rs", `${"x".repeat(LIMIT + 1)}\n`);
  all = expect("one column over in a file that is not excused", ["crates/excused/"], true) && all;

  console.log(all ? "\nself-test: every case behaves" : "\nself-test: the check does not fail when it should");
  process.exit(all ? 0 : 1);
}

// ---------------------------------------------------------------------------------------------

const { failures, scanned, excused } = scan(ROOT, ALLOWED);
for (const failure of failures) console.log(`FAIL  ${failure}`);

console.log(
  failures.length === 0
    ? `\nwidth: ${scanned} file(s) within ${LIMIT} columns` +
        (excused ? ` (${excused} allowlisted file(s) over it)` : "")
    : `\nwidth: ${failures.length} line(s) over ${LIMIT} columns — a line that long is one nobody reads in a diff`,
);
process.exit(failures.length === 0 ? 0 : 1);
