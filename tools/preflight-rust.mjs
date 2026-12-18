// Pre-flight for hand-written Rust here: the failure modes that have cost the most CI
// round trips are (a) a name bound only inside a #[cfg(test)] module but used outside one,
// and (b) lines rustfmt will re-wrap. Both are checkable without a compiler.
import { readFileSync } from 'node:fs';

const path = process.argv[2];
const src = readFileSync(path, 'utf8');
const lines = src.split('\n');
const chars = src.split('');

// Walk the file tracking `#[cfg(test)]` + `mod ... {` blocks, marking their character ranges.
const testRanges = [];
for (const m of src.matchAll(/#\[cfg\(test\)\]/g)) {
  let i = m.index + m[0].length;
  while (i < src.length && /\s/.test(chars[i])) i++;
  const modMatch = /^mod\s+([A-Za-z_][A-Za-z0-9_]*)/.exec(src.slice(i, i + 200));
  if (!modMatch) { testRanges.push([m.index, src.length]); continue; }
  const braceOpen = src.indexOf('{', i);
  let depth = 0, j = braceOpen;
  for (; j < src.length; j++) {
    if (chars[j] === '{') depth++;
    else if (chars[j] === '}') { depth--; if (depth === 0) break; }
  }
  testRanges.push([m.index, j + 1]);
}
const inTest = (idx) => testRanges.some(([a, b]) => idx >= a && idx < b);
const outside = [], inside = [];
let lineStart = 0;
for (const line of lines) {
  (inTest(lineStart) ? inside : outside).push(line);
  lineStart += line.length + 1;
}
const strip = (s) => s.replace(/\/\/[^\n]*/g, '');
const declared = (s) => {
  const names = new Set();
  const t = strip(s);
  for (const m of t.matchAll(/\b(?:fn|struct|enum|trait|const|static|type)\s+([A-Za-z_][A-Za-z0-9_]*)/g)) names.add(m[1]);
  for (const u of t.matchAll(/\buse\s+([^;]+);/g))
    for (const m of u[1].matchAll(/([A-Za-z_][A-Za-z0-9_]*)/g)) names.add(m[1]);
  for (const m of t.matchAll(/\b(?:let|for)\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)/g)) names.add(m[1]);
  return names;
};
const topText = outside.join('\n');
const outNames = declared(topText), inNames = declared(inside.join('\n'));
const used = new Set();
for (const m of topText.matchAll(/(?:^|[^.\w])([A-Za-z_][A-Za-z0-9_]*)\s*\(/g)) used.add(m[1]);
for (const m of topText.matchAll(/(?:->|:\s*)([A-Z][A-Za-z0-9_]*)/g)) used.add(m[1]);
for (const m of topText.matchAll(/\b([A-Z][A-Za-z0-9_]*)::/g)) used.add(m[1]);
const KEYWORDS = new Set(['if','while','for','match','loop','return','Some','Ok','Err','None','Self','as','move','fn','let','in','mut','ref','self','super','crate','u8','u32','u64','i32','usize','f64','bool','str','assert','assert_eq','debug_assert','panic','write','writeln']);
const problems = new Set();
for (const name of used) {
  if (KEYWORDS.has(name) || outNames.has(name)) continue;
  if (inNames.has(name)) problems.add(name);
}
const report = [];
if (problems.size) report.push('SCOPE: bound only in #[cfg(test)] but used above it: ' + [...problems].join(', '));
const wide = [], longCall = [];
lines.forEach((l, i) => {
  const code = l.trim();
  if (code.startsWith('//') || code.startsWith('#') || code === '') return;
  if (l.length > 100) wide.push(`${i + 1}(${l.length})`);
  // rustfmt takes a one-line assert with a message vertical once it is anywhere near the limit
  if (/^\s*(assert|assert_eq|assert_ne|debug_assert)!/.test(l) && l.length > 88) longCall.push(`${i + 1}(${l.length})`);
});
if (wide.length) report.push(`RUSTFMT: ${wide.length} code line(s) over 100 cols: ` + wide.slice(0, 8).join(' '));
if (longCall.length) report.push(`RUSTFMT: ${longCall.length} single-line assert(s) near the limit, rustfmt will go vertical: ` + longCall.slice(0, 8).join(' '));
console.log(report.length ? report.join('\n') : `ok  ${path}`);
process.exit(report.length ? 1 : 0);
