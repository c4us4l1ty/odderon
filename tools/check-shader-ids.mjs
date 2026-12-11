#!/usr/bin/env node
/**
 * Every surface the shader can assign gets a shading branch.
 *
 * ## The failure this exists for, measured 2026-12-03/04
 *
 * `web/index.html`'s fragment shader assigns numeric surface ids in one place and consumes them in a
 * long if/else ladder in another. Nothing tied the two together, and the ladder silently fell open:
 *
 *   - id 7, the back wall, was assigned by the wall tests and then painted by NOTHING in the albedo
 *     ladder. It landed in the ladder's final `else`, which is the ORBITING BODY -- so the room's back
 *     wall rendered as a huge silvery body lit by the direct outside sun, with a grazing-light seam
 *     across the middle of it, while the picker (which has always had the wall) reported "walls" at
 *     every pixel of it.
 *   - id 26, the crate, was shaded only through the props ladder's catch-all `else`, and id 6, the
 *     orbiting body, only through the top-level catch-all `else` -- two surfaces whose shading was
 *     implicit rather than named, in the exact shape that let id 7 go unpainted unnoticed.
 *
 * A shader id with no branch is not a compile error and not a warning: it is a surface painted as the
 * wrong thing, visible only to a player who turns around. This gate ties the two lists together
 * statically, in the one file both lists live in, with no browser and no GPU.
 *
 * What it checks:
 *   1. every literal id assigned in the FRAGMENT shader (`id = N`, `bid = N`, `sid = N`, `fid = N`,
 *      N != 0) is tested by an `id == N` branch somewhere in the same shader;
 *   2. every prop id declared in PROP_TABLE (which reach the shader through uPropId, so they never
 *      appear as literals) has an `id == N` branch too.
 *
 * `id == N` matching anywhere counts, including compound conditions (`id == 2 || id == 7`).
 *
 * Usage: node tools/check-shader-ids.mjs
 */
import { readFile } from "node:fs/promises";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const PAGE = join(HERE, "..", "web", "index.html");

const html = await readFile(PAGE, "utf8");

const fragMatch = /const FRAG = `([\s\S]*?)`;/.exec(html);
if (!fragMatch) {
  console.log("  FAIL const FRAG = `...` not found in web/index.html");
  process.exit(1);
}
const frag = fragMatch[1];

// A BRANCH IS A SHADING BRANCH. The ray section also contains `id == N` tests (the span sweep, the
// throughWindow discard), and an id that only appears there is still painted by nothing -- so the
// branch check looks only at the albedo ladder, which runs from the hit-point assignment to the
// lighting section. The sweep being in the ray section is exactly how id 7 slipped past eyeball review.
const albedoStart = frag.indexOf("vec3 p = ro + rd * t;");
const albedoEnd = frag.indexOf("// ---- lighting ----");
if (albedoStart < 0 || albedoEnd < 0 || albedoEnd <= albedoStart) {
  console.log("  FAIL could not delimit the albedo ladder (the 'vec3 p = ro + rd * t;' marker or the");
  console.log("       '// ---- lighting ----' marker moved -- update this check with the shader)");
  process.exit(1);
}
const ALBEDO = frag.slice(albedoStart, albedoEnd);

const failures = [];

// 1. every literal nonzero id assigned in the fragment shader is tested by an `id == N` branch
const assigned = new Set();
for (const m of frag.matchAll(/\b(?:id|bid|sid|fid) = (\d+)\b/g)) {
  const n = Number(m[1]);
  if (n !== 0) assigned.add(n);
}
for (const n of [...assigned].sort((a, b) => a - b)) {
  const branch = new RegExp(`id == ${n}(?![0-9])`);
  if (!branch.test(ALBEDO)) {
    failures.push(
      `the shader assigns id ${n} but has no 'id == ${n}' branch -- it falls through to a catch-all ` +
      `and is painted as something it is not (this is how the back wall was the orbiting body)`
    );
  }
}

// 2. every prop id the page uploads (uPropId) has an `id == N` branch
const tableMatch = /const PROP_TABLE = \[([\s\S]*?)\];/.exec(html);
if (!tableMatch) {
  console.log("  FAIL const PROP_TABLE = [...] not found in web/index.html");
  process.exit(1);
}
const hallMatch = /const HALL_TABLE = \[([\s\S]*?)\];/.exec(html);
if (!hallMatch) { console.log("  FAIL HALL_TABLE not found"); process.exit(1); }
for (const m of (tableMatch[1] + hallMatch[1]).matchAll(/\bid: (\d+)\b/g)) {
  const n = Number(m[1]);
  const branch = new RegExp(`id == ${n}(?![0-9])`);
  if (!branch.test(ALBEDO)) {
    failures.push(
      `PROP_TABLE declares prop id ${n} but the shader has no 'id == ${n}' branch -- the prop reaches ` +
      `uPropId, so it is never a literal in the shader and only this check can see the gap`
    );
  }
}

if (failures.length) {
  for (const f of failures) console.log(`  FAIL ${f}`);
  console.log("");
  console.log("  Assign every surface a named branch. A catch-all `else` is a surface painted as the");
  console.log("  wrong thing with a straight face -- name it or delete the assignment.");
  process.exit(1);
}

console.log(`  ok   every assigned surface id has a shading branch (${[...assigned].sort((a, b) => a - b).join(", ")})`);
console.log("  ok   every room and hall prop id is painted by the shader, not by a catch-all else");
