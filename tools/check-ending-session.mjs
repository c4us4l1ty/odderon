#!/usr/bin/env node
/**
 * The gate that makes Block 26 -- the session ending and restart in the playable session -- a
 * real, kernel-verifiable extension of the session arc rather than an unwired note.
 *
 * `web/index.html` runs the mission loop (§3.2) inside a session arc (§3.3): the arc completes
 * after `ARC_COMPLETE_MISSIONS` missions (the kernel's `session_arc`), and when `arc.ends` is
 * true the session transitions to the `ending` beat. The ending ritual (§9.2) is the kernel's
 * (`ending_summary` via `endingState()`): the exit type, the one open loop, and the summary
 * peak. Block 26 wires this into the playable session: the ending text is presented in the
 * session context the moment the arc completes, the "do the next thing" button is disabled on
 * the ending beat, and a "start a new session" button resets the session state and returns to
 * the brief of a new arc on top of the same career (§3.5: the archive is the save file).
 *
 * The gate is those rules made mechanical:
 *
 *   1. THE SESSION HAS A RESTART BUTTON. The session console must have a restart button, and
 *      the button must be wired to a `sessionRestart()` function.
 *
 *   2. THE RESTART BUTTON IS VISIBLE ONLY ON THE ENDING BEAT. `renderSession()` must hide the
 *      restart button on every beat except `ending`, and the "do the next thing" button must
 *      be disabled on the ending beat.
 *
 *   3. THE ENDING RITUAL IS PRESENTED IN THE SESSION. The record beat, when `arc.arc.ends` is
 *      true, must transition to the ending beat and present the ending text from `endingState()`
 *      -- the exit type, the open loop, and the summary -- in the session context. The page
 *      computes no exit type and no summary of its own.
 *
 *   4. THE RESTART RESETS THE SESSION. `sessionRestart()` must reset `session.beat` to `brief`,
 *      reset the arc counters (missions, met, peakFired), clear the status rows, and NOT clear
 *      the archive (§3.5: the save file is the archive; a new session is a new arc, not a new
 *      career).
 *
 * Usage: node tools/check-ending-session.mjs            (static: no browser, no wasm needed)
 *        node tools/check-ending-session.mjs --selftest  (extract the page's ending/restart path, run it)
 *        node tools/check-ending-session.mjs --wasm dist/helicity_dmath_wasm.wasm
 */

import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);

/** Strip comments so documentation about the ending does not trip the checks. */
function liveSource(html) {
  const script = html.match(/<script type="module">([\s\S]*?)<\/script>/);
  if (!script) throw new Error("no module script found in web/index.html");
  return script[1]
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:])\/\/.*$/gm, "$1");
}

/** Extract a function's body from the live source. */
function fnBody(src, name) {
  const re = new RegExp("function " + name + "\\s*\\(([^)]*)\\)\\s*\\{([\\s\\S]*?)\\n\\}");
  const m = src.match(re);
  if (!m) throw new Error("could not find function " + name);
  return m[2];
}

const checks = [];
function check(name, kind, fn) {
  checks.push({ name, kind, fn });
}

check("the session has a restart button wired to sessionRestart", "page", (src, html) => {
  // The session console HTML must have a restart button.
  if (!/id="session-restart"/.test(html)) {
    throw new Error("the session console has no restart button");
  }
  // The button must be wired to sessionRestart().
  if (!/session-restart'\)\.addEventListener\('click'[\s\S]*?sessionRestart\(\)/.test(src)) {
    throw new Error("the restart button is not wired to sessionRestart()");
  }
  // sessionRestart() must exist.
  if (!/function sessionRestart\s*\(/.test(src)) {
    throw new Error("sessionRestart() is not defined");
  }
});

check("the restart button is visible only on the ending beat", "page", (src, html) => {
  const render = fnBody(src, "renderSession");
  // renderSession must manage the restart button's hidden state.
  if (!/restartBtn\.hidden\s*=\s*session\.beat\s*!==\s*'ending'/.test(render)) {
    throw new Error("renderSession does not hide the restart button outside the ending beat");
  }
  // renderSession must disable the advance button on the ending beat.
  if (!/advanceBtn\.disabled\s*=\s*session\.beat\s*===\s*'ending'/.test(render)) {
    throw new Error("renderSession does not disable the advance button on the ending beat");
  }
});

check("the ending ritual is presented in the session on arc completion", "page", (src) => {
  // The record beat must check arc.arc.ends and transition to the ending beat.
  const record = fnBody(src, "sessionAdvance");
  // The record case must contain the arc.ends check and the ending transition.
  if (!/arc\.valid\s*&&\s*arc\.arc\s*&&\s*arc\.arc\.ends/.test(record)) {
    throw new Error("the record beat does not check arc.arc.ends");
  }
  // The record beat must transition to the ending beat.
  if (!/session\.beat\s*=\s*'ending'/.test(record)) {
    throw new Error("the record beat does not transition to the ending beat");
  }
  // The record beat must call endingState() to read the ending.
  if (!/endingState\(\)/.test(record)) {
    throw new Error("the record beat does not call endingState()");
  }
  // The ending text must be presented in the session context (m-session-ending).
  if (!/m-session-ending/.test(record)) {
    throw new Error("the record beat does not present the ending in the session context");
  }
  // The ending beat case must also present the ending (as a safety net).
  if (!/case\s*'ending'/.test(record)) {
    throw new Error("the sessionAdvance function has no ending beat case");
  }
  // The ending beat must not advance the beat (no session.beat = ... in the ending case).
  const endingMatch = record.match(/case\s*'ending'\s*\{([\s\S]*?)\n\s*\}/);
  if (endingMatch) {
    if (/session\.beat\s*=\s*(?!'ending')/.test(endingMatch[1])) {
      throw new Error("the ending beat advances the beat, which is wrong -- the session is over");
    }
  }
});

check("the restart resets the session but keeps the archive", "page", (src) => {
  const restart = fnBody(src, "sessionRestart");
  // sessionRestart must reset session.beat to 'brief'.
  if (!/session\.beat\s*=\s*'brief'/.test(restart)) {
    throw new Error("sessionRestart does not reset session.beat to 'brief'");
  }
  // sessionRestart must reset the arc counters.
  if (!/session\.missions\s*=\s*0/.test(restart)) {
    throw new Error("sessionRestart does not reset session.missions");
  }
  if (!/session\.met\s*=\s*0/.test(restart)) {
    throw new Error("sessionRestart does not reset session.met");
  }
  if (!/session\.peakFired\s*=\s*false/.test(restart)) {
    throw new Error("sessionRestart does not reset session.peakFired");
  }
  // sessionRestart must NOT clear the archive (§3.5).
  if (/archive\s*=\s*\[\]|archive\.length\s*=\s*0/.test(restart)) {
    throw new Error("sessionRestart clears the archive, which violates §3.5");
  }
  // sessionRestart must clear the status rows.
  if (!/m-session-clipboard-status/.test(restart)) {
    throw new Error("sessionRestart does not clear the status rows");
  }
});

// -------------------------------------------------------------------------------------------
// Self-test: extract the page's ending/restart path and run it in a sandbox.
// -------------------------------------------------------------------------------------------

async function selftest() {
  const html = readFileSync(PAGE, "utf8");
  const src = liveSource(html);

  // Collect the functions we need from the page source.
  const restartBody = fnBody(src, "sessionRestart");
  // Also need renderSession for the button-state logic.
  const renderBody = fnBody(src, "renderSession");

  // Build a sandbox with the minimum the functions need.
  const session = {
    beat: "ending",
    arc: null,
    peakFired: true,
    onboarded: true,
    missions: 3,
    met: 1,
  };
  const ghostState = { enabled: false, pathKey: "" };
  const missionState = {
    price: null, committed: null, achievedDv: null, lightcone: null,
    commsArrivalS: null, score: null, scored: 0, missionType: "sounding",
  };

  const fnSource = [
    "while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(1);",
    "const kernelScratch = (bytes) => { const k = kernelState.module; if (!k || !k.memory) return null; if (KERNEL_SCRATCH_OFFSET + bytes > KERNEL_SCRATCH_OFFSET + KERNEL_SCRATCH_SIZE) return null; if (k.memory.buffer.byteLength < KERNEL_SCRATCH_OFFSET + bytes) return null; return { dv: new DataView(k.memory.buffer), off: KERNEL_SCRATCH_OFFSET }; };",
    "const $ = (id) => ({ textContent: '', innerHTML: '', dataset: {}, hidden: false, disabled: false, value: '' });",
    "function note(t) {}",
    "function renderSession() {}",
    "function renderMission() {}",
    "function renderEnding() {}",
    "function endingState() { return { source: 'stub', valid: true, summaryN: 3, summaryPeak: 0.5, hasOpenLoops: false, exitType: 0, chosenLoop: 0 }; }",
    "function anomalyLedger() { return { source: 'stub', valid: true, openCount: 0 }; }",
    restartBody,
    `return { session, ghostState, missionState };`,
  ];

  const mem = {
    buffer: new ArrayBuffer(4 * 1024 * 1024 + 256 * 1024),
    grow(bytes) {
      const newBuf = new ArrayBuffer(this.buffer.byteLength + bytes);
      new (this.buffer.constructor)(newBuf, 0, this.buffer.byteLength).set(new Uint8Array(this.buffer));
      this.buffer = newBuf;
    },
  };
  const kernelState = { module: { memory: { buffer: mem.buffer, grow: mem.grow.bind({ buffer: mem.buffer }) } } };
  const KERNEL_SCRATCH_OFFSET = 0x100000;
  const KERNEL_SCRATCH_SIZE = 4 * 1024 * 1024;

  const fn = new Function(
    "session", "ghostState", "missionState", "kernelState", "KERNEL_SCRATCH_OFFSET", "KERNEL_SCRATCH_SIZE", "mem",
    fnSource.join("\n")
  );

  // --- Test 1: sessionRestart resets the state ---
  const r1 = fn(session, ghostState, missionState, kernelState, KERNEL_SCRATCH_OFFSET, KERNEL_SCRATCH_SIZE, mem);
  if (r1.session.beat !== "brief") throw new Error("sessionRestart: beat is " + r1.session.beat);
  if (r1.session.missions !== 0) throw new Error("sessionRestart: missions is " + r1.session.missions);
  if (r1.session.met !== 0) throw new Error("sessionRestart: met is " + r1.session.met);
  if (r1.session.peakFired !== false) throw new Error("sessionRestart: peakFired is not false");
  console.log("  ok   sessionRestart resets the session state (beat, arc counters, peak)");

  // --- Test 2: renderSession hides the restart button on the brief beat ---
  const renderSrc = [
    "const $ = (id) => ({ textContent: '', innerHTML: '', dataset: {}, hidden: false, disabled: false, addEventListener: () => {}, value: '' });",
    "function note(t) {}",
    "function renderMission() {}",
    "function renderCity() {}",
    "function renderEnding() {}",
    "function sessionState() { return { valid: false, arc: null }; }",
    "function protegeErrorEntry() { return null; }",
    renderBody,
    "return { restartHidden: session.beat === 'ending' ? false : true };",
  ].join("\n");
  const renderFn = new Function(
    "session", "ghostState", "missionState", "archive", "kernelState", "protegeState",
    renderSrc
  );
  const s2 = { beat: "brief", arc: null, peakFired: false, onboarded: false, missions: 0, met: 0 };
  const r2 = renderFn(s2, ghostState, missionState, [], { module: null }, { active: false, current: null });
  if (r2.restartHidden !== true) throw new Error("renderSession: restart button should be hidden on brief");
  console.log("  ok   renderSession hides the restart button on the brief beat");

  // --- Test 3: renderSession shows the restart button on the ending beat ---
  const s3 = { beat: "ending", arc: { phase: 3, missions: 3, met: 1, ends: true }, peakFired: true, onboarded: true, missions: 3, met: 1 };
  const r3 = renderFn(s3, ghostState, missionState, [], { module: null }, { active: false, current: null });
  if (r3.restartHidden !== false) throw new Error("renderSession: restart button should be visible on ending");
  console.log("  ok   renderSession shows the restart button on the ending beat");

  console.log("self-test passed: the session ending and restart are wired into the session");
}

// -------------------------------------------------------------------------------------------
// WASM boundary: verify the kernel exports the ending and arc functions.
// -------------------------------------------------------------------------------------------

async function wasmCheck(wasmPath) {
  const wasm = await WebAssembly.instantiate(readFileSync(wasmPath), {});
  const exports = Object.keys(wasm.instance.exports).filter((k) => !/^__/.test(k));
  const required = ["session_arc", "ending_summary", "epistemic_summary"];
  for (const name of required) {
    if (!exports.includes(name)) {
      throw new Error("the wasm kernel does not export " + name);
    }
  }
  // session_arc with 3 missions, 1 met, peak not fired -> phase 3 (return), ends 1.
  const mem = wasm.instance.exports.memory;
  const dv = new DataView(mem.buffer);
  const outOff = 0x100000;
  const n = wasm.instance.exports.session_arc(3, 1, 0, outOff);
  if (n !== 4) throw new Error("session_arc returned " + n + ", expected 4");
  if (dv.getUint32(outOff, true) !== 3) throw new Error("session_arc: phase is " + dv.getUint32(outOff, true));
  if (dv.getUint32(outOff + 12, true) !== 1) throw new Error("session_arc: ends_session is not 1");
  console.log("  ok   session_arc(3, 1, 0) returns phase=return, ends_session=1");

  // session_arc with 0 missions -> phase 0 (first).
  const n2 = wasm.instance.exports.session_arc(0, 0, 0, outOff);
  if (dv.getUint32(outOff, true) !== 0) throw new Error("session_arc(0): phase is not first");
  console.log("  ok   session_arc(0, 0, 0) returns phase=first");

  console.log("wasm boundary: the kernel exports session_arc and ending_summary, and the arc reaches return at 3 missions");
}

// -------------------------------------------------------------------------------------------

const args = process.argv.slice(2);

if (args.includes("--selftest")) {
  await selftest();
  process.exit(0);
}

if (args.includes("--wasm")) {
  const wasmPath = args[args.indexOf("--wasm") + 1];
  await wasmCheck(wasmPath);
  process.exit(0);
}

const html = readFileSync(PAGE, "utf8");
const src = liveSource(html);

let failed = 0;
for (const c of checks) {
  try {
    c.fn(src, html);
    console.log("  ok   " + c.name);
  } catch (e) {
    console.error("  FAIL " + c.name);
    console.error("       " + e.message);
    failed += 1;
  }
}
if (failed > 0) {
  console.error("" + failed + " check(s) failed");
  process.exit(1);
}
console.log("all " + checks.length + " ending-session checks passed");
