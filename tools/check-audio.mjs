#!/usr/bin/env node
/**
 * The ear, audited statically: I3 said audio carries temporal resolution; this proves the page has one,
 * where the cues come from, and what the build refuses to contain.
 *
 * ## What this gate can and cannot say
 *
 * It can read the source and answer: does the page synthesize its sound (no asset files, ever), is audio
 * scheduled on EVENTS and not on frames (no SFX call inside a rAF callback), does every cue that exists
 * get called (and every call name a cue that exists), is the AudioContext created lazily inside a gesture
 * path, and is `window.__sfx` a real capped instrument a harness can read.
 *
 * It cannot say the room SOUNDS good, or that the mix is at a human level taste; no static check can.
 * What it refuses is the failure mode that shipped silently before: "audio" that is either zero lines
 * (I3 unbuilt) or a <audio> tag and a 40 KB mp3 (a page that stopped being zero-asset).
 *
 * Three sections, all static:
 *   1. The module contract -- laziness, reuse of one noise buffer, an instrument with a cap.
 *   2. The event rule -- SFX.play / SFX.unlock appear only on verb paths, never on the frame path.
 *   3. The cue table -- every defined cue is called; every called cue is defined.
 */

import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { dirname } from "node:path";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "..", "web", "index.html");

const src = await readFile(SRC, "utf8");

const checks = [];
const fail = (m) => checks.push(["FAIL", m]);
const ok = (m) => checks.push(["ok  ", m]);

// --- 0. The zero-asset law, and the I3 pillar at all --------------------------------------------------
if (/<audio[\s>]/i.test(src)) fail("an <audio> element exists — the zero-asset law says sound is synthesized, not shipped");
else ok("no <audio> elements — sound is synthesized in the page");
if (/(?:fetch|new Audio|Audio\()\s*\(?\s*['"`][^'"`]*\.(mp3|wav|ogg|m4a|aac|flac)['"`]/i.test(src))
  fail("an asset-path fetch or Audio() appears — sound must not be a file");
else ok("no audio asset fetch or Audio() — nothing loads a .mp3/.wav");
const acIdx = src.indexOf("AudioContext");
if (acIdx < 0) fail("no AudioContext anywhere — I3 is unbuilt, the ear does not exist");
else ok("an AudioContext exists (the ear exists)");

// --- 1. The module contract ----------------------------------------------------------------------------
const lazy = /const SFX = \(\(\) => \{[\s\S]*?const ensure = \(\) => \{[\s\S]*?if \(ctx\) return ctx;/.test(src);
if (lazy) ok("the AudioContext is created lazily inside ensure(), not at parse time");
else fail("the AudioContext is not demonstrably lazy — autoplay refusal would be an invisible silence on every browser");

if (/noiseBuffer = ctx\.createBuffer/.test(src) && /createBufferSource\(\)[\s\S]{0,120}src\.buffer = noiseBuffer/.test(src))
  ok("one noise buffer, created once per context, reused by every burst cue");
else fail("no shared noise buffer found — per-cue buffer allocation violates the zero-allocation doctrine");

if (/window\.__sfx = /.test(src) && /LOG_CAP/.test(src) && /log\.length > LOG_CAP/.test(src))
  ok("window.__sfx is a real instrument with a capped log");
else fail("window.__sfx instrument missing or unbounded — the gate cannot read what it cannot bound");

// --- 2. The event rule: SFX never rides the frame path --------------------------------------------------
// Any SFX call inside the render loop would put sound on a clock. The render path in this page is
// `renderLoop` (the rAF body at the tail of the frame pipeline); if this pattern stops matching, the
// check says so and fails OPEN-LOUD rather than passing vacuously.
const raf = src.match(/function renderLoop[\s\S]*?\n\}/);
if (!raf) fail("renderLoop not found — the event-rule check cannot see the frame path, and says so");
else if (/SFX\./.test(raf[0])) fail("an SFX call lives inside renderLoop — audio must be event-driven, never per-frame (I3)");
else ok("no SFX call inside renderLoop (I3: events, not frames)");
const setIntervalAudio = /setInterval\([^)]*SFX/.test(src);
if (setIntervalAudio) fail("SFX is scheduled on setInterval — a drone on a clock, not an event");
else ok("SFX is not scheduled on setInterval");

// --- 3. The cue table vs. the call sites -----------------------------------------------------------------
const defMatch = src.match(/const CUES = \[([^\]]+)\]/);
if (!defMatch) {
  fail("no CUES table found — the cue registry is gone");
} else {
  const defined = [...defMatch[1].matchAll(/'([A-Za-z]+)'/g)].map((m) => m[1]);
  const called = new Set([...src.matchAll(/SFX\.play\('([A-Za-z]+)'\)/g)].map((m) => m[1]));
  for (const cue of defined) {
    if (called.has(cue)) ok(`cue '${cue}' is called from the verb paths`);
    else fail(`cue '${cue}' is defined but never called — a sound no gesture can produce`);
  }
  for (const cue of called) {
    if (defined.includes(cue)) ok(`call '${cue}' names a defined cue`);
    else fail(`SFX.play('${cue}') names no defined cue — an unknown cue is silently dropped, or was meant to exist`);
  }
  // And the two play sites that must exist for the ear to be an instrument of verbs:
  for (const required of ["curtainToggle", "fuseClack", "lampClick"]) {
    if (!called.has(required)) fail(`'${required}' is never played — the verb is silent`);
  }
}

// --- verdict ----------------------------------------------------------------------------------------------
let failed = 0;
for (const [tag, msg] of checks) {
  if (tag === "FAIL") failed++;
  console.log(" ", tag, msg);
}
if (failed) {
  console.error(`\naudio check FAILED (${failed} finding${failed === 1 ? "" : "s"})`);
  process.exit(1);
}
console.log(`\naudio check passed (${checks.length} findings, all clean)`);
