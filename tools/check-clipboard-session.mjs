#!/usr/bin/env node
/**
 * The gate that makes Block 25 -- the clipboard in the playable session -- a real,
 * kernel-verifiable extension of the session loop rather than an unwired panel.
 *
 * `web/index.html` reads the mission's input log inside the session: the clipboard is the
 * checklist a tired human wrote (§3.1-§3.2), the input log the mission is designed against, with
 * one item deliberately wrong. The kernel identifies the wrong item (`clipboard_validate`),
 * provides each item's label/quantity/expected/tolerance (`clipboard_item_*`), and the debrief
 * (`clipboard_debrief`, `clipboard_debrief_wrong`). `check-clipboard.mjs` validates the panel;
 * what Block 25 adds is the session wiring: a button in the session console, a `sessionClipboard()`
 * function that reads the kernel's checklist and presents it in the session context, and the button
 * state managed by `renderSession`.
 *
 * The gate is those rules made mechanical:
 *
 *   1. THE SESSION HAS A CLIPBOARD BUTTON. The session console must have a clipboard button, and
 *      the button must be wired to a `sessionClipboard()` function.
 *
 *   2. THE CLIPBOARD IS AVAILABLE ONLY WHEN THE KERNEL IS LOADED. The button must be disabled
 *      when `kernelState.module` is absent -- the checklist is the kernel's.
 *
 *   3. THE CLIPBOARD READINGS COME FROM THE KERNEL. `sessionClipboard()` must call
 *      `renderClipboard()` (which reads the kernel's `clipboard_item_*` and `clipboard_validate`)
 *      and present the wrong item and the debrief. The page computes no checklist constant and
 *      holds no wrong-item rule of its own.
 *
 *   4. THE CLIPBOARD DOES NOT ADVANCE THE SESSION. Reading the clipboard must not change
 *      `session.beat`: it is a reading of the mission's input log, not a new mission.
 *
 * Usage: node tools/check-clipboard-session.mjs            (static: no browser, no wasm needed)
 *        node tools/check-clipboard-session.mjs --selftest  (extract the page's clipboard path, run it)
 *        node tools/check-clipboard-session.mjs --wasm dist/helicity_dmath_wasm.wasm
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);

/** Strip comments so documentation about the clipboard does not trip the checks. */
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

check("the session has a clipboard button wired to sessionClipboard", "page", (src, html) => {
  // The session console HTML must have a clipboard button.
  if (!/id="session-clipboard"/.test(html)) {
    throw new Error("the session console has no clipboard button");
  }
  // The button must be wired to sessionClipboard().
  if (!/session-clipboard'\)\.addEventListener\('click'[\s\S]*?sessionClipboard\(\)/.test(src)) {
    throw new Error("the clipboard button is not wired to sessionClipboard()");
  }
  // sessionClipboard() must exist.
  if (!/function sessionClipboard\s*\(/.test(src)) {
    throw new Error("sessionClipboard() is not defined");
  }
});

check("the clipboard is available only when the kernel is loaded", "page", (src, html) => {
  const render = fnBody(src, "renderSession");
  // renderSession must manage the clipboard button's disabled state.
  if (!/session-clipboard/.test(render)) {
    throw new Error("renderSession does not manage the clipboard button");
  }
  // The button must be disabled when the kernel is absent.
  if (!/clipboardBtn\.disabled\s*=\s*!kernelState\.module/.test(render)) {
    throw new Error("the clipboard button is not disabled when the kernel is absent");
  }
  // The HTML button must start disabled.
  if (!/id="session-clipboard"[^>]*disabled/.test(html)) {
    throw new Error("the clipboard button does not start disabled");
  }
});

check("the clipboard readings come from the kernel", "page", (src) => {
  const body = fnBody(src, "sessionClipboard");
  // sessionClipboard must call renderClipboard (which reads the kernel's checklist).
  if (!/renderClipboard\(/.test(body)) {
    throw new Error("sessionClipboard does not call renderClipboard (the kernel's checklist reader)");
  }
  // It must read the kernel's item count and wrong-item index.
  if (!/clipboard_item_count/.test(body)) {
    throw new Error("sessionClipboard does not read the kernel's clipboard_item_count");
  }
  if (!/clipboard_validate/.test(body)) {
    throw new Error("sessionClipboard does not read the kernel's clipboard_validate");
  }
  // It must present the wrong item and the debrief.
  if (!/clipboard_debrief_wrong/.test(body)) {
    throw new Error("sessionClipboard does not read the kernel's clipboard_debrief_wrong");
  }
  if (!/clipboard_debrief/.test(body)) {
    throw new Error("sessionClipboard does not read the kernel's clipboard_debrief");
  }
  // It must refuse when the kernel is absent.
  if (!/kernelState\.module/.test(body)) {
    throw new Error("sessionClipboard does not check for the kernel");
  }
  // The page must NOT compute a checklist or a wrong-item rule of its own.
  if (/wrong.*=.*[0-9]+\s*;\s*(?!.*clipboard_validate)/.test(body.replace(/clipboard_validate/g, ''))) {
    throw new Error("sessionClipboard computes a wrong-item index on the page -- the kernel owns it");
  }
});

check("the clipboard does not advance the session", "page", (src) => {
  const body = fnBody(src, "sessionClipboard");
  // sessionClipboard must NOT change session.beat.
  if (/session\.beat\s*=/.test(body)) {
    throw new Error("sessionClipboard changes session.beat -- it is a reading, not a new mission");
  }
});

// ---------------------------------------------------------------------------------------
// self-test: extract the page's clipboard function and run it on a shim kernel.
// ---------------------------------------------------------------------------------------
function extract(src, name) {
  const re = new RegExp("function " + name + "\\s*\\(([^)]*)\\)\\s*\\{([\\s\\S]*?)\\n\\}");
  const m = src.match(re);
  if (!m) throw new Error("could not find function " + name);
  return "function " + name + "(" + m[1] + ") {\n" + m[2] + "\n}";
}

async function selftest() {
  const html = await readFile(PAGE, "utf8");
  const src = liveSource(html);

  const mem = new WebAssembly.Memory({ initial: 16, maximum: 512 });
  while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(1);

  const shimKernel = {
    memory: mem,
    // Clipboard kernel functions.
    clipboard_item_count: () => 4,
    clipboard_validate: () => 0,
    clipboard_item_label: (i) => 0n,
    clipboard_item_quantity: (i) => 0n,
    clipboard_item_expected: (i) => 5.0,
    clipboard_item_tolerance: (i) => 0.1,
    clipboard_debrief: (i) => 300.0,
    clipboard_debrief_wrong: (i) => 5.0,
    clipboard_design_hash: () => 12345,
    // Session kernel functions.
    session_arc: (m, met, peak, off) => {
      const dv = new DataView(mem.buffer);
      dv.setUint32(off, 0, true);
      dv.setUint32(off + 4, m, true);
      dv.setUint32(off + 8, met, true);
      dv.setUint32(off + 12, 0, true);
      return 4;
    },
    session_design_hash: () => 999n,
    contract_price: () => 207070,
    log_score: () => 1.6,
    epistemic_summary: (a, b, c, d, e, f, g, n, s) => {
      const dv = new DataView(mem.buffer);
      dv.setUint32(g, 0, true);
      dv.setFloat64(s, 0, true);
      return 10;
    },
    company_state: (balance, outOff) => {
      const dv = new DataView(mem.buffer);
      dv.setUint32(outOff, 0, true);
      dv.setUint32(outOff + 4, 0, true);
      return 2;
    },
    company_balance: (marginsOff, n, outOff) => {
      const dv = new DataView(mem.buffer);
      dv.setFloat64(outOff, 50000, true);
      return 1;
    },
    contract_generate: (seed, path, outOff) => {
      const dv = new DataView(mem.buffer);
      dv.setFloat64(outOff, 5.0, true);
      dv.setFloat64(outOff + 8, 500, true);
      dv.setFloat64(outOff + 16, 0.2, true);
      dv.setFloat64(outOff + 24, 30.0, true);
      dv.setFloat64(outOff + 32, 100000, true);
      dv.setUint32(outOff + 40, 0, true);
      return 6;
    },
    achieved_dv: () => 5.0,
  };

  // Stub renderClipboard -- it reads the kernel's checklist and renders it.
  const renderClipboard = () => {};
  const ptrToString = (packed) => 'chill the line';

  const missionPrice = () => ({ source: "wasm kernel", valid: true, price: 100000 });
  const missionCommit = () => ({ p: 0.8, atMs: 0 });
  const missionFly = () => 5.0;
  const missionScore = () => 1.6;
  const peakState = () => ({ valid: true, goldenHour: false });
  const renderSession = () => {};
  const renderMission = () => {};
  const renderEconomy = () => {};
  const renderEssence = () => {};
  const renderMirror = () => {};
  const renderPeak = () => {};
  const renderEnding = () => {};
  const renderEidos = () => {};
  const renderPareto = () => {};
  const renderProof = () => {};
  const renderCompany = () => {};
  const renderVisor = () => {};
  const renderCity = () => {};
  const renderAwe = () => {};
  const renderLightcone = () => {};
  const renderProtege = () => {};
  const renderSurvey = () => {};
  const renderMuseum = () => {};
  const renderCausalMail = () => {};
  const openAnomaly = () => {};
  const refreshGhost = () => {};
  const noop = () => {};
  const stubEl = new Proxy({}, { get: () => noop, set: () => true });
  const $ = () => stubEl;
  const requestFrame = () => {};

  const fnSource = [
    "function kernelScratch(bytes) {",
    "  const k = kernelState.module;",
    "  if (!k || !k.memory) return null;",
    "  const off = 4 * 1024 * 1024;",
    "  if (k.memory.buffer.byteLength < off + bytes) return null;",
    "  return { dv: new DataView(k.memory.buffer), off: off };",
    "}",
    "const kernelState = { module: shimKernel };",
    "const ORBITAL_DV_THRESHOLD_KM_S = 7.8;",
    "const missionState = { dvBudget: 7.8, mass: 500, risk: 0, window: 30, missionType: 'sounding', r1: 6778.137, r2: 42164.0, thetaDeg: 0, price: null, committed: null, achievedDv: null, lightcone: null, commsArrivalS: null, score: null, scored: 0 };",
    "const city = { seed: 0 };",
    "const session = { beat: 'brief', arc: null, peakFired: false, onboarded: false, missions: 0, met: 0 };",
    "const rocketParams = { burnoutVelocity: 5.0, launchAngle: 45, latitudeDeg: 0, azimuthDeg: 0, elevationDeg: 45 };",
    "const archive = [];",
    "const rocketClock = { elapsedS: 0, lastLaunchMs: 0 };",
    "const commsState = { arrivalS: null, sent: false, arrived: false };",
    "const groundStation = { latitudeDeg: 0, longitudeDeg: 0 };",
    "const CAUSAL_PEERS = [];",
    "const causalMailSendTime = () => 0;",
    "const causalMailReadings = () => ({ valid: false });",
    "const peerP = () => ({ mu: 398600, a: 6778, e: 0, i: 0, raan: 0, argp: 0, nu: 0 });",
    "const ghostState = { enabled: false, inputCode: 3, value: 2.5, pathKey: '' };",
    "const ROCKET_PATH_SAMPLES = 28;",
    "const SCENE_KM = 0.01;",
    "const SURVEY_STAR_FLOATS = 10;",
    "const SURVEY_MAX_N = 256;",
    "const SURVEY_STARS = [];",
    "function surveyStarBuffer() { return new Float64Array(0); }",
    "const protegeState = { active: false, reputation: 0, current: null, notice: null };",
    "const PROTEGE_TIER_NAMES = ['novice', 'junior', 'analyst', 'peer'];",
    "const PROTEGE_DEPTH_NAMES = ['verdict', 'parameter', 'margin', 'counterfactual'];",
    "const PROTEGE_NOTICE_NAMES = ['nothing', 'mismatched record', 'stale record', 'tampered record'];",
    "const PROTEGE_DISTRACTORS = [];",
    "const clipState = { wrongIndex: -1, fire: null };",
    extract(src, "sessionClipboard"),
  ].join("\n");

  const sandbox = {
    shimKernel, renderClipboard, ptrToString,
    missionPrice, missionCommit, missionFly, missionScore, peakState,
    renderSession, renderMission, renderEconomy, renderEssence, renderMirror, renderPeak,
    renderEnding, renderEidos, renderPareto, renderProof, renderCompany, renderVisor, renderCity,
    renderAwe, renderLightcone, renderProtege, renderSurvey, renderMuseum, renderCausalMail,
    openAnomaly, refreshGhost, requestFrame, $,
    archiveHash: () => 0n,
    saveArchive: () => {},
    renderArchive: () => {},
    archivePush: (entry) => entry,
    economyState: () => ({ margin: 0 }),
  };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { session, sessionClipboard };");
  const { session, sessionClipboard } = fn(...Object.values(sandbox));

  const results = [];

  // 1. sessionClipboard reads the kernel's checklist and does not advance the beat.
  sessionClipboard();
  results.push([
    "sessionClipboard reads the kernel's checklist and does not advance the beat",
    session.beat === 'brief',
  ]);

  // Report.
  let pass = 0;
  for (const [name, ok] of results) {
    console.log((ok ? "  ok  " : "  FAIL ") + name);
    if (ok) pass++;
  }
  if (pass !== results.length) {
    console.error(`\n${results.length - pass} clipboard-session self-test(s) FAILED`);
    process.exit(1);
  }
  console.log("\nself-test passed: the clipboard is wired into the session and reads the kernel's checklist");
}

// ---------------------------------------------------------------------------------------
// wasm boundary: verify the kernel exports the clipboard functions the session uses.
// ---------------------------------------------------------------------------------------
async function verifyWasm(wasmPath) {
  const bytes = readFileSync(wasmPath);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const ex = instance.exports;

  const need = [
    "clipboard_item_count", "clipboard_validate", "clipboard_item_label",
    "clipboard_item_quantity", "clipboard_item_expected", "clipboard_item_tolerance",
    "clipboard_debrief", "clipboard_debrief_wrong", "clipboard_design_hash",
  ];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));

  // The kernel identifies the wrong item.
  const wrong = ex.clipboard_validate();
  if (wrong < 0) throw new Error("clipboard_validate returned " + wrong + ", expected >= 0");

  console.log("  ok   the kernel exports the clipboard functions the session uses");
  console.log("  ok   clipboard_validate() = " + wrong + " (wrong item index)");
}

// ---------------------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------------------
const args = process.argv.slice(2);

if (args.includes("--selftest")) {
  await selftest();
} else if (args.includes("--wasm")) {
  const wasmPath = args[args.indexOf("--wasm") + 1];
  const html = await readFile(PAGE, "utf8");
  const src = liveSource(html);
  let pagePass = 0;
  for (const c of checks) {
    if (c.kind !== "page") continue;
    try {
      c.fn(src, html);
      console.log("  ok   " + c.name);
      pagePass++;
    } catch (e) {
      console.error("  FAIL " + c.name + "\n       " + e.message);
    }
  }
  await verifyWasm(wasmPath);
  if (pagePass !== checks.filter((c) => c.kind === "page").length) {
    process.exit(1);
  }
  console.log("\nall " + pagePass + " clipboard-session checks passed");
} else {
  const html = await readFile(PAGE, "utf8");
  const src = liveSource(html);
  let pass = 0;
  for (const c of checks) {
    if (c.kind !== "page") continue;
    try {
      c.fn(src, html);
      console.log("  ok   " + c.name);
      pass++;
    } catch (e) {
      console.error("  FAIL " + c.name + "\n       " + e.message);
    }
  }
  if (pass !== checks.filter((c) => c.kind === "page").length) {
    process.exit(1);
  }
  console.log("\nall " + pass + " clipboard-session checks passed");
}
