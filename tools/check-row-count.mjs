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
//
// The class gate's own arithmetic is the same disease and is checked the same way: ROADMAP.md quoted
// "11 OPEN, 3 GATED, 2 present over 118 kernel files" while the list held 7 GATED records and the tree held
// 194 files, and no reader could tell. A count is a claim; a claim in a document is checked or it rots.

import { readFileSync, readdirSync, statSync } from 'node:fs';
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

/// The class gate's arithmetic, quoted in ROADMAP.md — the other number a reader has no way to check.
///
/// Each claim states a different number of values (the table row has the kernel-file count, the prose
/// quotation does not), so each claim carries the values it is about rather than the checker guessing an
/// arity from a regex.
// The kernel's `.rs` files: `crates/*/src/**`, with `tests/`, `benches/` and `examples/` excluded.
//
// The number this returns is the one `docs/ROADMAP.md` and `docs/CLASSES.md` pin, and it is deliberately
// not "every file under `crates/`": a count that changes when somebody adds a test file forces that
// person to edit a sentence in a document they may not own, which is how a checker turns into a merge
// conflict. `check-classes.mjs` prints both numbers and says which is which.
const TEST_DIRS = new Set(['tests', 'benches', 'examples']);

function countRust(dir) {
  let n = 0;
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) {
      if (TEST_DIRS.has(name)) continue;
      n += countRust(p);
    } else if (name.endsWith('.rs')) n += 1;
  }
  return n;
}

const classList = JSON.parse(readFileSync(join(ROOT, 'src/classes.json'), 'utf8'));
const classRecords = classList.records ?? [];
const classCounts = {
  open: classRecords.filter((r) => r.class === 'OPEN').length,
  gated: classRecords.filter((r) => r.class === 'GATED').length,
  present: classRecords.filter((r) => r.state === 'present').length,
  absent: classRecords.filter((r) => r.state === 'absent').length,
  total: classRecords.length,
  kernelFiles: countRust(join(ROOT, 'crates')),
};

const CLASS_CLAIMS = [
  {
    file: 'docs/ROADMAP.md',
    // `\\s+` between the words, because prose is hard-wrapped and a claim that breaks across a line is
    // still the same claim -- a checker that fails on a line wrap teaches people to unwrap the sentence.
    re: /\*\*(\d+)\s+OPEN,\s+(\d+)\s+GATED,\s+(\d+)\s+present\*\*\s+over\s+\*\*(\d+)\s+kernel\s+files\*\*/,
    values: (c) => [
      ['OPEN', c.open],
      ['GATED', c.gated],
      ['present', c.present],
      ['kernel files', c.kernelFiles],
    ],
  },
  {
    file: 'docs/CLASSES.md',
    re: /"(\d+)\s+OPEN,\s+(\d+)\s+GATED,\s+(\d+)\s+present\s+over\s+(\d+)\s+kernel\s+files"/,
    values: (c) => [
      ['OPEN', c.open],
      ['GATED', c.gated],
      ['present', c.present],
      ['kernel files', c.kernelFiles],
    ],
  },
  // The other way the same fact is written: how much of the list is still absent. Three documents say it, each
  // in its own sentence, which is exactly how one of them stayed wrong for a fortnight.
  {
    file: 'docs/README.md',
    re: /lists\s+(\d+)\s+of\s+(\d+)\s+classes\s+as\s+`absent`/,
    values: (c) => [
      ['absent', c.absent],
      ['classes', c.total],
    ],
  },
  {
    file: 'docs/BUILD-PLAN.md',
    re: /(\d+)\s+of\s+(\d+)\s+classes\s+in\s+`CLASSES\.md`\s+are\s+`absent`/,
    values: (c) => [
      ['absent', c.absent],
      ['classes', c.total],
    ],
  },
  {
    file: 'docs/REMAINING.md',
    re: /\*\*(\d+)\s+of\s+(\d+)\s+classes\s+are\s+`absent`\*\*/,
    values: (c) => [
      ['absent', c.absent],
      ['classes', c.total],
    ],
  },
  {
    file: 'docs/ROADMAP.md',
    re: /"(\d+)\s+OPEN\s+\/\s+(\d+)\s+GATED\s+\/\s+(\d+)\s+present"/,
    values: (c) => [
      ['OPEN', c.open],
      ['GATED', c.gated],
      ['present', c.present],
    ],
  },
];

/// Compare claims of more than one number. Pure, for the same reason `compare` is.
function compareSets(claims, counts) {
  const out = [];
  for (const { file, text, re, values } of claims) {
    const m = text.match(re);
    if (!m) {
      out.push(`${file}: the claim "${re.source}" is gone — if the sentence was rewritten, update this list`);
      continue;
    }
    const said = m.slice(1).map(Number);
    const want = values(counts);
    if (said.length !== want.length) {
      out.push(`${file}: the claim states ${said.length} numbers, this check reads ${want.length}`);
      continue;
    }
    for (let i = 0; i < want.length; i += 1) {
      if (said[i] !== want[i][1]) {
        out.push(`${file}: says ${said[i]} ${want[i][0]}; the list has ${want[i][1]}`);
      }
    }
  }
  return out;
}

if (process.argv.includes('--selftest')) {
  const wrong = compare([{ file: 'selftest', text: 'it says 53', re: /says (\d+)/ }], total);
  const right = compare([{ file: 'selftest', text: `it says ${total}`, re: /says (\d+)/ }], total);
  const silent = compare([{ file: 'selftest', text: 'nothing here', re: /says (\d+)/ }], total);
  const cls = { open: 11, gated: 7, present: 2, kernelFiles: 194 };
  const clsValues = (c) => [
    ['OPEN', c.open],
    ['GATED', c.gated],
    ['present', c.present],
  ];
  const clsStale = compareSets(
    [{ file: 'selftest', text: 'x 11/3/2', re: /(\d+)\/(\d+)\/(\d+)/, values: clsValues }],
    cls,
  );
  const clsFresh = compareSets(
    [{ file: 'selftest', text: 'x 11/7/2', re: /(\d+)\/(\d+)\/(\d+)/, values: clsValues }],
    cls,
  );
  const clsShort = compareSets(
    [{ file: 'selftest', text: 'x 11/7', re: /(\d+)\/(\d+)/, values: clsValues }],
    cls,
  );
  if (wrong.length !== 1 || right.length !== 0 || silent.length !== 1) {
    console.error('self-test: the checker does not distinguish a wrong claim, a right one, and a missing one');
    process.exit(1);
  }
  if (clsStale.length !== 1 || clsFresh.length !== 0 || clsShort.length !== 1) {
    console.error('self-test: the class-count comparison does not distinguish a stale claim, a fresh one, and one with the wrong number of values');
    process.exit(1);
  }
  console.log(`self-test: ${total} rows, a wrong claim fails, a right one passes, a missing one is reported`);
  console.log('self-test: a stale class-count claim fails, a fresh one passes, a malformed one is reported');
  process.exit(0);
}

const breakdown = TABLES.map(([n]) => `${n} ${counts[n]}`).join(', ');
for (const f of compareSets(
  CLASS_CLAIMS.map(({ file, re, values }) => ({ file, re, values, text: readFileSync(join(ROOT, file), 'utf8') })),
  classCounts,
)) {
  findings.push(f);
}

if (findings.length === 0) {
  console.log(`row count: ${total} rows (${breakdown})`);
  for (const { file } of CLAIMS) console.log(`  ok  ${file}`);
  console.log(`  ok  docs/ROADMAP.md breakdown`);
  const classFiles = [...new Set(CLASS_CLAIMS.map((c) => c.file))].join(', ');
  console.log(
    `  ok  class gate in ${classFiles} (${classCounts.open} OPEN, ${classCounts.gated} GATED, ${classCounts.present} present, ${classCounts.kernelFiles} kernel files)`,
  );
  process.exit(0);
}

console.error(`row count: the code has ${total} rows (${breakdown})`);
for (const f of findings) console.error(`  ${f}`);
console.error('');
console.error('A battery row is a published measurement and a class record is a licence verdict; neither');
console.error('count is a style choice. Update every sentence listed above in the same commit that changes one.');
process.exit(1);
