#!/usr/bin/env node
// The battery's row count is one fact that five documents repeat, and it has been wrong every time the
// code moved: 47 in ROADMAP while the tree held 53, 53 in six places while five of the tables grew, and a
// merge in flight that will make 54 into 55. Every one of those was a number a reader had no way to check.
//
// So: count the rows from the source, compare every claim against the count, and fail when they disagree.
// The claim list is explicit rather than a search for digits, because prose is full of numbers that are
// not this one, and a checker that guesses produces false failures, which is how checkers get disabled.
//
//   node tools/check-row-count.mjs          # check; exit 1 if any claim is wrong
//   node tools/check-row-count.mjs --print  # just print the counts and exit 0
//
// Why parse the source instead of running the battery: this is a CI step in a job that does not build
// Rust. It reads `id: "..."` inside each `ROWS` array, which the compiler already guarantees is populated
// and which the closure tests already execute; the thing being checked here is the *documents*, and the
// cheapest faithful count of them is the source they describe.

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/// The six report tables, in the order `examples/battery-report.rs` prints them.
const TABLES = [
  ['battery', 'crates/helicity-closure/src/battery.rs'],
  ['gravity', 'crates/helicity-closure/src/gravity.rs'],
  ['spectra', 'crates/helicity-closure/src/spectra.rs'],
  ['entanglement', 'crates/helicity-closure/src/entanglement.rs'],
  ['matter', 'crates/helicity-closure/src/matter.rs'],
  ['hydrogen_molecule', 'crates/helicity-closure/src/hydrogen_molecule.rs'],
];

/// How a document names a table. Only used for the breakdown check.
const NAMES = {
  metrology: 'battery',
  gravity: 'gravity',
  spectra: 'spectra',
  entanglement: 'entanglement',
  matter: 'matter',
  'hydrogen molecule': 'hydrogen_molecule',
};

function countRows(file) {
  const text = readFileSync(join(ROOT, file), 'utf8');
  const start = text.indexOf('ROWS');
  if (start < 0) throw new Error(`${file}: no ROWS array`);
  const end = text.indexOf('\n];', start);
  if (end < 0) throw new Error(`${file}: ROWS array is not terminated by a line starting with "];"`);
  const body = text.slice(start, end);
  const ids = body.match(/^\s*id:\s*"/gm) ?? [];
  return ids.length;
}

const counts = {};
for (const [name, file] of TABLES) counts[name] = countRows(file);
const total = Object.values(counts).reduce((a, b) => a + b, 0);

if (process.argv.includes('--print')) {
  for (const [name] of TABLES) console.log(`  ${name.padEnd(18)} ${counts[name]}`);
  console.log(`  ${'total'.padEnd(18)} ${total}`);
  process.exit(0);
}

/// Every place a document states the total, with the sentence that states it.
const CLAIMS = [
  { file: 'README.md', re: /the closure table has \*\*(\d+) rows\*\*/ },
  { file: 'docs/BLOCKS.md', re: /the (\d+)-row battery/ },
  { file: 'docs/BLOCKS.md', re: /\*\*(\d+) rows, one summary\.\*\*/ },
  { file: 'docs/DECISIONS.md', re: /closure battery \((\d+) rows\)/ },
  { file: 'docs/README.md', re: /\(the (\d+)-row battery\)/ },
  { file: 'docs/ROADMAP.md', re: /\| Battery rows \| \*\*(\d+)\*\*/ },
];

/// Compare a set of claims against the count. Pure, so `--selftest` can hand it claims that are wrong
/// without touching a document — a checker that cannot fail says `ok` too, and the only honest way to prove
/// this one can is to make it fail on purpose.
function compare(claims, expected) {
  const out = [];
  for (const { file, text, re } of claims) {
    const m = text.match(re);
    if (!m) {
      out.push(`${file}: the claim "${re.source}" is gone — if the sentence was rewritten, update this list`);
      continue;
    }
    if (Number(m[1]) !== expected) out.push(`${file}: says ${m[1]}; the code has ${expected}`);
  }
  return out;
}

const findings = compare(
  CLAIMS.map(({ file, re }) => ({ file, re, text: readFileSync(join(ROOT, file), 'utf8') })),
  total,
);

/// ROADMAP states the per-table breakdown too, which is where a stale "14 matter" survived a whole refactor.
const roadmap = readFileSync(join(ROOT, 'docs/ROADMAP.md'), 'utf8');
const row = roadmap.match(/^\| Battery rows \|.*$/m);
if (row) {
  for (const [, n, label] of row[0].matchAll(/(\d+) ([a-z ]+?) \(/g)) {
    const table = NAMES[label.trim()];
    if (!table) continue;
    if (counts[table] !== Number(n)) {
      findings.push(`docs/ROADMAP.md: says ${n} ${label.trim()}; ${table} has ${counts[table]}`);
    }
  }
}

if (process.argv.includes('--selftest')) {
  const wrong = compare([{ file: 'selftest', text: 'it says 53', re: /says (\d+)/ }], total);
  const right = compare([{ file: 'selftest', text: `it says ${total}`, re: /says (\d+)/ }], total);
  const silent = compare([{ file: 'selftest', text: 'nothing here', re: /says (\d+)/ }], total);
  if (wrong.length !== 1 || right.length !== 0 || silent.length !== 1) {
    console.error('self-test: the checker does not distinguish a wrong claim, a right one, and a missing one');
    process.exit(1);
  }
  console.log(`self-test: ${total} rows, a wrong claim fails, a right one passes, a missing one is reported`);
  process.exit(0);
}

const breakdown = TABLES.map(([n]) => `${n} ${counts[n]}`).join(', ');
if (findings.length === 0) {
  console.log(`row count: ${total} rows (${breakdown})`);
  for (const { file } of CLAIMS) console.log(`  ok  ${file}`);
  console.log(`  ok  docs/ROADMAP.md breakdown`);
  process.exit(0);
}

console.error(`row count: the code has ${total} rows (${breakdown})`);
for (const f of findings) console.error(`  ${f}`);
console.error('');
console.error('A battery row is a published measurement; its count is not a style choice. Update every');
console.error('sentence listed above in the same commit that adds or removes a row.');
process.exit(1);
