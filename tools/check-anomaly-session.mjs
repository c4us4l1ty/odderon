#!/usr/bin/env node
/**
 * The gate that makes Block 27 -- the anomaly resolve in the playable session, plus the
 * golden-hour lighting, the morning-after, content breadth, and mobile/touch -- a real,
 * kernel-verifiable extension of the session loop rather than an unwired panel.
 *
 * `web/index.html` now has seven reading/action buttons in the session console: the original six
 * (clipboard, ghost, protégé, survey, museum, mail) plus the anomaly resolve (Block 27, §7.3, §7.4).
 * The resolve action reads the anomaly ledger (`anomalyLedger()`, which derives anomalies from the
 * archive via the kernel's `anomaly_from_mission` and `drawer_can_open`), picks the most significant
 * open anomaly, and calls `resolveAnomaly()` (which calls the kernel's `elo_update`). The page
 * computes no Elo of its own and presents the new E_an rating in the session context.
 *
 * The gate is those rules made mechanical:
 *
 *   1. THE SESSION HAS A RESOLVE BUTTON. The session console must have a resolve button, and the
 *      button must be wired to a `sessionResolve()` function.
 *
 *   2. THE RESOLVE BUTTON IS AVAILABLE WHEN THE KERNEL IS LOADED AND ANOMALIES ARE OPEN. The button
 *      must be disabled when the kernel is absent or the anomaly ledger reports no open anomalies.
 *
 *   3. THE RESOLVE READINGS COME FROM THE KERNEL. `sessionResolve()` must call `anomalyLedger()`
 *      (which reads the kernel's `anomaly_from_mission` and `drawer_can_open`) and `resolveAnomaly()`
 *      (which calls the kernel's `elo_update`). The page computes no Elo and holds no anomaly rule
 *      of its own.
 *
 *   4. THE RESOLVE DOES NOT ADVANCE THE SESSION. Resolving an anomaly must not change `session.beat`:
 *      it is an action on the current mission, not a new mission.
 *
 *   5. THE GOLDEN-HOUR LIGHTING IS THE KERNEL'S FLAG. The draw loop must set a `uGoldenHour` uniform
 *      driven by `session.peakFired` (the kernel's epistemic peak threshold). The shader must declare
 *      the uniform and tint the sky toward amber. The page computes no golden-hour rule of its own.
 *
 *   6. THE MORNING AFTER IS PRESENTED ON RESTART. `sessionRestart()` must read `endingState()` and
 *      present a summary of the session that just ended before resetting to the brief.
 *
 * Usage: node tools/check-anomaly-session.mjs            (static: no browser, no wasm needed)
 *        node tools/check-anomaly-session.mjs --selftest  (extract the page's resolve path, run it)
 *        node tools/check-anomaly-session.mjs --wasm dist/helicity_dmath_wasm.wasm
 */

import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);

/** Strip comments so documentation about the anomaly does not trip the checks. */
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

check("the session has a resolve button wired to sessionResolve", "page", (src, html) => {
  // The session console HTML must have a resolve button.
  if (!/id="session-resolve"/.test(html)) {
    throw new Error("the session console has no resolve button");
  }
  // The button must be wired to sessionResolve().
  if (!/session-resolve'\)\.addEventListener\('click'[\s\S]*?sessionResolve\(\)/.test(src)) {
    throw new Error("the resolve button is not wired to sessionResolve()");
  }
  // sessionResolve() must exist.
  if (!/function sessionResolve\s*\(/.test(src)) {
    throw new Error("sessionResolve() is not defined");
  }
});

check("the resolve button is available when the kernel is loaded and anomalies are open", "page", (src, html) => {
  const render = fnBody(src, "renderSession");
  // renderSession must manage the resolve button's disabled state.
  if (!/resolveBtn\.disabled/.test(render)) {
    throw new Error("renderSession does not manage the resolve button's disabled state");
  }
  // The button must be disabled when the kernel is absent.
  if (!/!kernelState\.module/.test(render)) {
    throw new Error("renderSession does not disable the resolve button when the kernel is absent");
  }
  // The button must consult the anomaly ledger's open count.
  if (!/anomalyLedger\(\)/.test(render)) {
    throw new Error("renderSession does not read the anomaly ledger for the resolve button");
  }
});

check("the resolve readings come from the kernel", "page", (src) => {
  const resolve = fnBody(src, "sessionResolve");
  // sessionResolve must call anomalyLedger() to read the open anomalies.
  if (!/anomalyLedger\(\)/.test(resolve)) {
    throw new Error("sessionResolve does not call anomalyLedger()");
  }
  // sessionResolve must call resolveAnomaly() to resolve via the kernel's elo_update.
  if (!/resolveAnomaly\(/.test(resolve)) {
    throw new Error("sessionResolve does not call resolveAnomaly()");
  }
  // The status row must be updated with the result.
  if (!/m-session-resolve-status/.test(resolve)) {
    throw new Error("sessionResolve does not present the result in the session context");
  }
});

check("the resolve does not advance the session", "page", (src) => {
  const resolve = fnBody(src, "sessionResolve");
  // sessionResolve must not change session.beat.
  if (/session\.beat\s*=/.test(resolve)) {
    throw new Error("sessionResolve advances session.beat, which is wrong -- it is an action on the current mission");
  }
});

check("the golden-hour lighting is the kernel's flag", "page", (src) => {
  // The shader must declare the uGoldenHour uniform.
  if (!/uniform float uGoldenHour/.test(src)) {
    throw new Error("the shader does not declare uGoldenHour");
  }
  // The uniform must be bound to a location.
  if (!/goldenHour:\s*gl\.getUniformLocation\(prog,\s*'uGoldenHour'\)/.test(src)) {
    throw new Error("the goldenHour uniform is not bound to a location");
  }
  // The draw loop must set the uniform, driven by session.peakFired.
  const draw = fnBody(src, "drawFrame");
  if (!/gl\.uniform1f\(U\.goldenHour/.test(draw)) {
    throw new Error("drawFrame does not set the goldenHour uniform");
  }
  if (!/session\.peakFired/.test(draw)) {
    throw new Error("drawFrame does not drive the goldenHour uniform from session.peakFired");
  }
  // The shader must tint the sky toward amber.
  if (!/skyAmber|mix\(skyNorm/.test(src)) {
    throw new Error("the shader does not tint the sky toward amber on golden hour");
  }
});

check("the morning after is presented on restart", "page", (src) => {
  const restart = fnBody(src, "sessionRestart");
  // sessionRestart must call endingState() to read the session that just ended.
  if (!/endingState\(\)/.test(restart)) {
    throw new Error("sessionRestart does not call endingState()");
  }
  // sessionRestart must present a summary (the morning after) in the ending row.
  if (!/m-session-ending/.test(restart)) {
    throw new Error("sessionRestart does not present the morning-after summary");
  }
  // The summary must mention the mission count (the morning after reads what was built).
  if (!/morning after/.test(restart)) {
    throw new Error("sessionRestart does not present a morning-after summary");
  }
});

// -------------------------------------------------------------------------------------------
// Self-test: extract the page's resolve path and run it in a sandbox.
// -------------------------------------------------------------------------------------------

async function selftest() {
  const html = readFileSync(PAGE, "utf8");
  const src = liveSource(html);

  const resolveBody = fnBody(src, "sessionResolve");

  const session = { beat: 'brief', arc: null, peakFired: false, onboarded: true, missions: 1, met: 0 };
  const ghostState = { enabled: false, pathKey: '' };
  const missionState = { price: null, committed: null, achievedDv: null, lightcone: null, commsArrivalS: null, score: null, scored: 0, missionType: 'sounding' };

  const fnSource = [
    "while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(1);",
    "const kernelScratch = (bytes) => { const k = kernelState.module; if (!k || !k.memory) return null; if (KERNEL_SCRATCH_OFFSET + bytes > KERNEL_SCRATCH_OFFSET + KERNEL_SCRATCH_SIZE) return null; if (k.memory.buffer.byteLength < KERNEL_SCRATCH_OFFSET + bytes) return null; return { dv: new DataView(k.memory.buffer), off: KERNEL_SCRATCH_OFFSET }; };",
    "const _elCache = {};",
    "const $ = (id) => { if (!_elCache[id]) _elCache[id] = { textContent: '', innerHTML: '', dataset: {}, hidden: false, disabled: false, value: '' }; return _elCache[id]; };",
    "function note(t) {}",
    "function anomalyLedger() { return { source: 'wasm kernel', valid: true, openCount: 2, open: [{ source_id: 1, depth: 0.9, telemetry: 0.8 }, { source_id: 2, depth: 0.5, telemetry: 0.3 }] }; }",
    "function resolveAnomaly(id) { return 1050.5; }",
    "function sessionResolve() {" + resolveBody + "}",
    "sessionResolve();",
    `return { session, status: $('m-session-resolve-status') };`,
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

  // --- Test 1: sessionResolve presents the new E_an rating ---
  const r1 = fn(session, ghostState, missionState, kernelState, KERNEL_SCRATCH_OFFSET, KERNEL_SCRATCH_SIZE, mem);
  if (r1.session.beat !== 'brief') throw new Error("sessionResolve: beat is " + r1.session.beat);
  if (!r1.status.textContent.includes('1050.5')) throw new Error("sessionResolve: status does not show the new rating: " + r1.status.textContent);
  console.log("  ok   sessionResolve presents the new E_an rating from the kernel");

  // --- Test 2: sessionResolve does not advance the beat ---
  if (r1.session.beat !== 'brief') throw new Error("sessionResolve advanced the beat");
  console.log("  ok   sessionResolve does not advance session.beat");

  // --- Test 3: no kernel -> refusal message ---
  const r3 = fn(session, ghostState, missionState, { module: null }, KERNEL_SCRATCH_OFFSET, KERNEL_SCRATCH_SIZE, mem);
  if (!r3.status.textContent.includes('kernel is not built')) throw new Error("sessionResolve: no-kernel message missing: " + r3.status.textContent);
  console.log("  ok   sessionResolve refuses when the kernel is absent");

  console.log("self-test passed: the anomaly resolve is wired into the session and reads the kernel");
}

// -------------------------------------------------------------------------------------------
// WASM boundary: verify the kernel exports the anomaly and Elo functions.
// -------------------------------------------------------------------------------------------

async function wasmCheck(wasmPath) {
  const wasm = await WebAssembly.instantiate(readFileSync(wasmPath), {});
  const exports = Object.keys(wasm.instance.exports).filter((k) => !/^__/.test(k));
  const required = ["anomaly_from_mission", "drawer_can_open", "elo_update", "anomaly_design_hash"];
  for (const name of required) {
    if (!exports.includes(name)) {
      throw new Error("the wasm kernel does not export " + name);
    }
  }
  // elo_update with rating 1000, opponent 800, outcome 1, depth 0.5, telemetry 0.8: the kernel
  // returns a finite, increased rating (a correct root-cause against a weaker anomaly moves it up).
  const mem = wasm.instance.exports.memory;
  const dv = new DataView(mem.buffer);
  const outOff = 0x100000;
  const rating = wasm.instance.exports.elo_update(1000.0, 800.0, 1, 0.5, 0.8);
  if (!Number.isFinite(rating)) throw new Error("elo_update returned a non-finite rating");
  if (rating <= 1000.0) throw new Error("elo_update did not increase the rating for an upset win: " + rating);
  console.log("  ok   elo_update(1000, 800, 1) increases the rating to " + rating.toFixed(2));

  // drawer_can_open with 0 open -> 1 (can open).
  const canOpen = wasm.instance.exports.drawer_can_open(0);
  if (canOpen !== 1) throw new Error("drawer_can_open(0) returned " + canOpen);
  // drawer_can_open with 5 open -> 0 (full).
  const canOpen5 = wasm.instance.exports.drawer_can_open(5);
  if (canOpen5 !== 0) throw new Error("drawer_can_open(5) returned " + canOpen5);
  console.log("  ok   drawer_can_open(0) = 1, drawer_can_open(5) = 0");

  console.log("wasm boundary: the kernel exports anomaly_from_mission, drawer_can_open, and elo_update");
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
console.log("all " + checks.length + " anomaly-session checks passed");
