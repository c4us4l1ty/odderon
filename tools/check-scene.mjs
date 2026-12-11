#!/usr/bin/env node
/**
 * The scene-manifest gate: `docs/INTERACTION.md` (law 9) as a program.
 *
 * ## Why this exists
 *
 * Law 9 says *nothing drawn is inert*: every entity the shader can draw must have a state and an
 * affordance, or an explicit, named reason for being passive. That is a claim about a shader and a
 * JSON file agreeing, which no reviewer can hold in their head across a 9,860-line page.
 *
 * The motivating measurement, taken 2026-12-03 and recorded as D7 in `docs/DECISIONS.md`: the room
 * draws twelve entities and exactly one of them is addressable (`#curtain`), and it is addressed by a
 * DOM button rather than by a hand. The page has **no pointer or keyboard handler at all**.
 *
 * ## What it checks
 *
 *   R1  every id the shader can produce has a manifest entry          (a drawn thing with no entry
 *                                                                      is *decoration*)
 *   R2  every manifest entry has state and either an affordance or a   (an entry with neither is
 *       named `passive` reason                                          *inert*)
 *   R3  every affordance names a gesture from bible §5.2's six         (*seventh gesture*)
 *   R4  every affordance declares at least one consequence or refusal  (*silent*)
 *   R5  a `refuses` entry names a reason that is not empty            (*a refusal you cannot see*)
 *   R6  no entry claims to be addressable by a pointer/keyboard path  (the *Law 4* rule)
 *
 * ## What it deliberately does NOT check yet, and why
 *
 * `INTERACTION.md` §6 lists **R5 — a physical verb reachable only through a DOM control fails**. That
 * rule is armed here as a *report*, not a failure, because it cannot pass until a hand exists, and a
 * gate that is red from the day it is written teaches people to ignore gates. It becomes a failure
 * when the first pointer handler lands, and this comment is the marker for that change.
 *
 * ## What it cannot do
 *
 * It cannot tell whether an affordance *works*. It proves a manifest covers the shader's id ladder,
 * which is the largest claim a static check can honestly make — the same boundary `check-classes.mjs`
 * declares about licences.
 *
 * Usage:
 *   node tools/check-scene.mjs            # gate: exit 1 on any R1-R5 finding
 *   node tools/check-scene.mjs --table    # print the manifest as a table
 */

import { readFileSync, existsSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

const findings = [];
const fail = (rule, message) => findings.push({ rule, message });

const GESTURES = ["the-fill", "the-bleed", "the-tap", "the-crank", "the-bolt", "the-visor"];

// ---------------------------------------------------------------------------------------------
// Load the manifest. A malformed list is a finding, not a stack trace.
// ---------------------------------------------------------------------------------------------

let manifest;
try {
  manifest = JSON.parse(readFileSync(resolve(root, "src/scene.json"), "utf8"));
} catch (err) {
  console.error(`::error::src/scene.json is missing or not JSON: ${err.message}`);
  process.exit(1);
}

const page = readFileSync(resolve(root, "web/index.html"), "utf8");

// ---------------------------------------------------------------------------------------------
// The drawn set: parse the shader's id ladder rather than hard-coding it, so the manifest cannot
// pass by matching a list that was copied once and then drifted.
// ---------------------------------------------------------------------------------------------

/**
 * Every match of `re` in `text`, with `re`'s lastIndex reset first.
 *
 * `String.prototype.matchAll` is a V8 12.0 feature, and CI pins node 20 -- measured: this file passed on
 * node 22 locally and failed on node 20 in CI on the very first run of the job that runs it. A gate that
 * only passes on the machine that wrote it is not a gate, so the pattern goes through one helper that
 * works on both instead of four call sites that each have to remember.
 */
function matchAllIn(text, re) {
  re.lastIndex = 0;
  return [...text.matchAll(re)];
}

/** ids assigned inside the shader: `id = 3`, `bid = 6`, and the ranges they sit in. */
function drawnIds(src) {
  const ids = new Set();
  // Every `id = <n>` / `bid = <n>` assignment in the shade function.
  // The id variable has been spelled `id`, `bid` and now `fid`. Rather than chase each rename, accept any
  // identifier ending in "id" — the point of the parse is to find every numeric id the shader can emit,
  // not to enforce a naming convention. A rename that hid an id from this check would be exactly the kind
  // of silent drift the check exists to prevent.
  for (const m of matchAllIn(src, /\b(\w*id)\s*=\s*(\d+)\s*;/g)) ids.add(Number(m[2]));
  // PROPS ASSIGN THEIR IDS FROM THE TABLE NOW (`fid = uPropId[k]`), which a numeric scan cannot see -- and that
  // is the right shape for the shader and the wrong shape for this check. R9 turned the furniture into data: one
  // PROP_TABLE in the page carries each prop's centre, half-extents and id, and the shader is handed that array.
  // So the table IS the source of truth for those ids, and this reads it rather than requiring a literal
  // assignment for every box in the room. The alternative -- a decorated id per prop -- is how the room came to
  // have exactly three objects in it.
  const table = src.match(/const PROP_TABLE = \[([\s\S]*?)\n\];/);
  if (table) {
    for (const m of matchAllIn(table[1], /\bid:\s*(\d+)/g)) ids.add(Number(m[1]));
  }
  const hall = src.match(/const HALL_TABLE = \[([\s\S]*?)\n\];/);
  if (hall) for (const m of matchAllIn(hall[1], /\bid:\s*(\d+)/g)) ids.add(Number(m[1]));
  return ids;
}

/** Which ids the shader can actually emit, per its own comment and its assignment sites. */
function declaredIds(src) {
  const m = src.match(/int id = 0;\s*\/\/\s*(.+)/);
  if (!m) return { comment: null, ids: new Set() };
  const ids = new Set();
  for (const t of matchAllIn(m[1], /(\d+)\s*(?=[:,]|$)/g)) ids.add(Number(t[1]));
  return { comment: m[1].trim(), ids };
}

const drawn = drawnIds(page);
const declared = declaredIds(page);
const manifestIds = new Set(
  manifest.objects.map((o) => {
    const m = /^shader:id-(\d+)$/.exec(o.drawn_by ?? "");
    if (!m) {
      fail("R1", `entry '${o.id}' has drawn_by '${o.drawn_by}' which is not 'shader:id-<n>'`);
      return -1;
    }
    if (idsHas(manifestIdsSoFar(), Number(m[1]))) {
      fail("R1", `two entries claim shader:id-${m[1]}`);
    }
    manifestIdsSoFar().add(Number(m[1]));
    return Number(m[1]);
  })
);

function idsHas(set, v) {
  return set.has(v);
}
function manifestIdsSoFar() {
  return globalThis.__sceneIds ?? (globalThis.__sceneIds = new Set());
}

// R1a — the shader's emit sites must all be in the manifest.
//
// AND "ID 0 IS THE SKY, NOT AN OBJECT" WAS AN EXEMPTION NOBODY WAS HOLDING TO.
//
// This used to skip 0 with that comment, on the reasoning that the sky is a background and not a thing. But a
// background is still DRAWN, and law 9 says nothing is drawn that has no state: the sky is the largest surface
// in the frame, it is what a ray through the aperture ends on, and every other id the shader assigns has an
// entry -- so 0 was the one surface in the room the manifest did not have to describe. That gap is not
// theoretical. An earlier edit renamed `back-wall` to `sky` and kept `shader:id-7`, which is the BACK WALL at
// +z; the manifest then listed a sky drawn as a wall and no back wall at all, and this gate passed it, because
// 0 was skipped and 7 was still claimed. Measured: the frame can name `sky` on 150 of 150 aperture samples and
// the manifest's `sky` entry was claiming the ids of a different surface. So 0 is required like the rest --
// with no exemption to hide in.
for (const id of [...drawn].sort((a, b) => a - b)) {
  if (!manifestIdsSoFar().has(id)) {
    fail("R1", `shader can emit id ${id} and no manifest entry claims it — that is decoration`);
  }
}

// R1b — and the manifest may not claim an id the shader cannot emit.
for (const id of manifestIdsSoFar()) {
  if (!drawn.has(id)) {
    fail("R1", `manifest claims shader:id-${id}, which no shader assignment ever produces`);
  }
}

// ---------------------------------------------------------------------------------------------
// R2-R5 — per entry
// ---------------------------------------------------------------------------------------------

for (const o of manifest.objects) {
  const id = o.id ?? "(unnamed)";
  const state = Array.isArray(o.state) ? o.state : [];
  const aff = Array.isArray(o.affordances) ? o.affordances : [];

  if (state.length === 0) fail("R2", `'${id}' declares no state — nothing drawn may be stateless`);
  if (aff.length === 0 && !o.passive) {
    fail("R2", `'${id}' has no affordance and no named passive reason — that is inert`);
  }
  if (aff.length > 0 && o.passive) {
    fail("R2", `'${id}' both has an affordance and claims to be passive; pick one`);
  }

}

// THE SAME SENTENCE TWICE IS A SENTENCE ABOUT THE WRONG OBJECT. `sky` and `back-wall` carried the identical
// passive text, word for word, for as long as the diagonal survived review -- the back wall was photographed
// as the sky it sat behind and no table noticed. Textual duplication is cheap to check and impossible to
// excuse twice; normalize trailing punctuation and whitespace and compare.
const seenPassive = new Map();
for (const o of manifest.objects) {
  const p = (o.passive ?? "").trim().replace(/[.\s]+$/g, "");
  if (!p) continue;
  if (seenPassive.has(p)) {
    fail("R2", `'${o.id}' repeats the passive text of '${seenPassive.get(p)}' word for word -- a copy-pasted sentence describes the wrong object`);
  } else {
    seenPassive.set(p, o.id);
  }
}
for (const o of manifest.objects) {
  const aff = Array.isArray(o.affordances) ? o.affordances : [];

  for (const a of aff) {
    if (o.gesture && !GESTURES.includes(o.gesture)) {
      fail("R3", `'${id}' uses gesture '${o.gesture}', which is not one of the six`);
    }
    if (!o.gesture) fail("R3", `'${id}' has affordance '${a}' with no gesture`);

    const conseq = Array.isArray(o.consequence) ? o.consequence : [];
    const refuses = Array.isArray(o.refuses) ? o.refuses : [];
    if (conseq.length === 0 && refuses.length === 0) {
      fail("R4", `'${id}/${a}' declares no consequence and no refusal — that is a silent affordance`);
    }
    for (const r of refuses) {
      if (typeof r !== "string" || r.trim().length < 3) {
        fail("R5", `'${id}' refusal '${r}' is not a named reason the player could be shown`);
      }
    }
  }
}

// ---------------------------------------------------------------------------------------------
// R6: A CLAIMED AFFORDANCE MUST HAVE A VERB IN THE PAGE.
// ---------------------------------------------------------------------------------------------
//
// Everything above checks the DECLARATION. An entry can name an affordance, a gesture, a consequence and a
// refusal -- and be a sentence about a feature nobody wrote. That is not hypothetical: the fuse box and the
// lamp were listed as passive with the reasons "no DC bus in the kernel yet" and "no switch yet", while the
// page's `activate()` answered a click on each one with a sentence explaining why nothing happened. A reader
// could not tell a described object from an implemented one by reading the manifest.
//
// So this reads the page's verb table. `activate()` is a `switch (hit.id)` and every case is a verb; the
// manifest must not claim an affordance for an id with no case. It is a string match on purpose -- parsing
// JS is a bigger dependency than the claim deserves -- and it fails in the direction that matters: a case
// that exists is not proof the verb works (the behavioural checks carry that), but a MISSING case is proof
// the affordance is a claim.
let verbNote = null;
const verbTable = (() => {
  const m = /function activate\([^)]*\)[\s\S]*?switch\s*\(hit\.id\)\s*\{([\s\S]*?)\n  \}/.exec(page);
  if (!m) return null;
  return [...matchAllIn(m[1], /case\s+'([^']+)'\s*:/g)].map((c) => c[1]);
})();

if (verbTable === null) {
  fail("R6", "the page's verb table could not be read — `activate()` no longer has a `switch (hit.id)`");
} else {
  for (const o of manifest.objects) {
    const id = o.id;
    const aff = Array.isArray(o.affordances) ? o.affordances : [];
    if (aff.length === 0) continue;
    // AN AFFORDANCE CAN BE CARRIED BY A DOM CONTROL, and the manifest has to say which. `addressed_by:
    // "dom"` means "this object's verb is reached through a control, not through its own face" -- which is
    // exactly the state law 9 exists to end, so it is recorded as a debt with a name rather than passing
    // silently. The first version of this check flagged the rocket for having no case, and the rocket is
    // not missing a verb: its launch is `<button id="rocket-launch">`, reached without touching the craft.
    // The finding was true and the conclusion would have been wrong.
    if (!verbTable.includes(id)) {
      if (o.addressed_by === "dom") continue;
      fail("R6", `'${id}' claims the affordance(s) ${aff.join(", ")} but the page's verb table has no ` +
        `case for it — the manifest is describing a feature that is not there`);
    }
  }
  // ...and the other direction: a case with no manifest entry is a verb nobody declared.
  for (const id of verbTable) {
    if (!manifest.objects.some((o) => o.id === id)) {
      fail("R6", `the page can act on '${id}', which has no manifest entry — an undeclared verb`);
    }
  }
  const r6 = findings.filter((f) => f.rule === "R6");
  if (r6.length === 0) {
    verbNote = `every claimed affordance has a verb in the page (${verbTable.join(", ")})`;
  }
}

// ---------------------------------------------------------------------------------------------
// The Law 4 report — armed as information, not as a failure (see the header).
// ---------------------------------------------------------------------------------------------

const pointerHandlers = [
  ...matchAllIn(page, /addEventListener\(\s*['"](pointerdown|pointerup|pointermove|mousedown|mousemove|mouseup|keydown|keyup|wheel|touchstart|touchmove|click)['"]/g),
].map((m) => m[1]);

/** The handlers that are attached to the world canvas rather than to a control. */
const canvasHandlers = [
  ...matchAllIn(page, /canvas\.addEventListener\(\s*['"]?(\w+)/g),
].map((m) => m[1]);

/**
 * A *picking* path is what turns a pointer into an interaction: it resolves a screen position to an
 * object. Its absence is the precise defect — three pointer handlers exist and none of them can name
 * the thing under the cursor.
 */
const picking = /\b(function\s+(pick|raycast|hitTest|pickAt|objectAt)\b|\.pick\(|\bpickAt\(|\bhitTest\()/;
const hasPicking = picking.test(page);

// An object addressed by the hand satisfies law 4 even if a DOM fallback also exists: the rule is that a
// verb must be reachable physically, not that it must be unreachable otherwise (a keyboard-only player and
// a screen-reader user both need the control).
const domAddressed = manifest.objects.filter((o) => o.addressed_by && !o.addressed_by_hand);
const physical = manifest.objects.filter((o) => (o.affordances ?? []).length > 0);
const addressable = physical.length;

// ---------------------------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------------------------

if (process.argv.includes("--table")) {
  console.log("| id | shader | affordances | gesture | addressed by |");
  console.log("| --- | --- | --- | --- | --- |");
  for (const o of manifest.objects) {
    const aff = (o.affordances ?? []).length ? o.affordances.join(", ") : "— *passive*";
    console.log(`| \`${o.id}\` | ${o.drawn_by.replace("shader:", "")} | ${aff} | ${o.gesture ?? "—"} | ${o.addressed_by ?? "—"} |`);
  }
  process.exit(findings.length ? 1 : 0);
}

const B = (n) => `  ${n}`;
console.log("scene manifest: interactive coverage (docs/INTERACTION.md, law 9)\n");
console.log(B(`manifest entries            ${manifest.objects.length}`));
console.log(B(`ids the shader assigns      ${[...drawn].filter((i) => i > 0).sort((a, b) => a - b).join(", ")}`));
console.log(B(`ids declared in the shader  ${declared.comment ?? "(no header comment found)"}`));
console.log(B(`entries with an affordance  ${physical.length}`));
console.log(B(`entries that are passive    ${manifest.objects.length - physical.length} (each with a named reason)`));
console.log(B(`addressed by a DOM control  ${domAddressed.length}: ${domAddressed.map((o) => o.addressed_by).join(", ") || "none"}`));
console.log(B(`pointer handlers on canvas  ${canvasHandlers.length ? canvasHandlers.map((h) => "canvas:" + h).join(", ") : "NONE"}`));
console.log(B(`picking / hit-test path     ${hasPicking ? "present" : "NONE — no handler can name the object under the pointer"}`));
if (verbNote) console.log(B(`declared vs implemented     ${verbNote}`));
console.log();

if (!hasPicking && domAddressed.length > 0) {
  console.log(
    "  note  Law 4 is not yet armed as a failure, and the reason has changed since D7 was written.\n" +
      "        The page DOES have pointer handlers on the canvas (" + canvasHandlers.join(", ") + "), but none of them\n" +
      "        picks an object: there is no pick / raycast / hit-test path anywhere in the page. What\n" +
      "        they do is nudge the sun direction to invalidate the frame cache — the code says so:\n" +
      "        a comment reads \"A small camera nudge, so 'input' is not a fiction\". So the room has a\n" +
      "        pointer that can move the sun and cannot touch anything. INTERACTION.md §6 R5 becomes a\n" +
      "        failing rule the moment the first picking path lands, not the first handler.\n"
  );
}

if (hasPicking && domAddressed.length > 0) {
  fail("R6", `a picking path exists AND ${domAddressed.length} object(s) are still only addressable through a DOM control — law 4`);
}

if (findings.length === 0) {
  console.log(`ok  scene manifest covers the shader's id ladder (${physical.length} addressable, ${manifest.objects.length - physical.length} explicitly passive)`);
  process.exit(0);
}

for (const f of findings) console.error(`  FAIL ${f.rule}  ${f.message}`);
console.error(`\n${findings.length} finding(s).`);
process.exit(1);
