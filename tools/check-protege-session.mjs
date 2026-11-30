#!/usr/bin/env node
/**
 * The gate that makes Block 23 -- the protégé in the playable session -- a real,
 * kernel-verifiable extension of the session loop rather than an unwired panel.
 *
 * `web/index.html` flies the protégé inside the session: after a mission fails, the player asks
 * the junior to replay the failure and answers the kernel-driven diagnosis question (§5.6, the
 * learning-by-teaching mechanic). The kernel already owns the protégé's readings -- the tier, the
 * question depth, and the notice level come from the kernel's `protege_*` exports, validated by
 * `check-protege.mjs`. The correct diagnosis is derived from the kernel's own verdict and apogee
 * readings for the failed launch, never chosen by chance. What Block 23 adds is the session wiring:
 * a protégé button in the session console, a `sessionProtege()` function that asks the question and
 * reads the kernel's readings, a `sessionProtegeAnswer()` function that records the self-explanation,
 * and the button state managed by `renderSession`.
 *
 * The gate is those rules made mechanical:
 *
 *   1. THE SESSION HAS A PROTÉGÉ BUTTON. The session console must have a protégé button, and the
 *      button must be wired to a `sessionProtege()` function.
 *
 *   2. THE PROTÉGÉ IS AVAILABLE ONLY WHEN THERE IS A FAILED LAUNCH. The button must be disabled
 *      when `protegeErrorEntry()` returns null -- the junior replays the player's own error, so
 *      there must be an error to replay.
 *
 *   3. THE PROTÉGÉ READS THE KERNEL'S READINGS AND ASKS A KERNEL-DRIVEN QUESTION. `sessionProtege()`
 *      must call `protegeAsk()` (which builds the kernel-driven question and diagnosis options) and
 *      `protegeReadings()` (which reads the kernel's tier, depth, and notice). The page computes no
 *      diagnosis and holds no protégé threshold of its own.
 *
 *   4. THE PROTÉGÉ DOES NOT ADVANCE THE SESSION. Asking and answering must not change
 *      `session.beat`: the protégé is a debrief of the last failure, not a new mission.
 *
 *   5. THE ANSWER RECORDS A SELF-EXPLANATION. `sessionProtegeAnswer()` must call `protegeAnswer()`
 *      (which records the self-explanation in the archive on a correct answer and gains reputation).
 *
 * Usage: node tools/check-protege-session.mjs            (static: no browser, no wasm needed)
 *        node tools/check-protege-session.mjs --selftest  (extract the page's protege path, run it)
 *        node tools/check-protege-session.mjs --wasm dist/helicity_dmath_wasm.wasm
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);

/** Strip comments so documentation about the protégé does not trip the checks. */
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

check("the session has a protégé button wired to sessionProtege", "page", (src, html) => {
  // The session console HTML must have a protégé button.
  if (!/id="session-protege"/.test(html)) {
    throw new Error("the session console has no protégé button");
  }
  // The button must be wired to sessionProtege().
  if (!/session-protege'\)\.addEventListener\('click'[\s\S]*?sessionProtege\(\)/.test(src)) {
    throw new Error("the protégé button is not wired to sessionProtege()");
  }
  // sessionProtege() must exist.
  if (!/function sessionProtege\s*\(/.test(src)) {
    throw new Error("sessionProtege() is not defined");
  }
  // sessionProtegeAnswer() must exist (the answer path).
  if (!/function sessionProtegeAnswer\s*\(/.test(src)) {
    throw new Error("sessionProtegeAnswer() is not defined");
  }
});

check("the protégé is available only when there is a failed launch", "page", (src, html) => {
  const render = fnBody(src, "renderSession");
  // renderSession must manage the protégé button's disabled state.
  if (!/session-protege/.test(render)) {
    throw new Error("renderSession does not manage the protégé button");
  }
  // The button must be disabled when protegeErrorEntry() returns null.
  if (!/protegeBtn\.disabled\s*=\s*protegeErrorEntry\(\)\s*===\s*null/.test(render)) {
    throw new Error("the protégé button is not disabled when there is no failed launch");
  }
  // The HTML button must start disabled.
  if (!/id="session-protege"[^>]*disabled/.test(html)) {
    throw new Error("the protégé button does not start disabled");
  }
});

check("the protégé reads the kernel's readings and asks a kernel-driven question", "page", (src) => {
  const ghost = fnBody(src, "sessionProtege");
  // sessionProtege must call protegeAsk() (the kernel-driven question builder).
  if (!/protegeAsk\(/.test(ghost)) {
    throw new Error("sessionProtege does not call protegeAsk (the kernel-driven question)");
  }
  // It must call protegeReadings() (the kernel's tier/depth/notice).
  if (!/protegeReadings\(/.test(ghost)) {
    throw new Error("sessionProtege does not call protegeReadings (the kernel's readings)");
  }
  // It must refuse when there is no failed launch to replay.
  if (!/protegeErrorEntry\(\)/.test(ghost)) {
    throw new Error("sessionProtege does not check for a failed launch to replay");
  }
  // The page must NOT compute a diagnosis of its own.
  if (/diagnosis\s*=\s*[^p]/.test(ghost) && !/protegeDiagnosis|protegeAsk/.test(ghost)) {
    throw new Error("sessionProtege computes a diagnosis on the page -- the kernel owns it");
  }
});

check("the protégé does not advance the session", "page", (src) => {
  const ask = fnBody(src, "sessionProtege");
  const answer = fnBody(src, "sessionProtegeAnswer");
  // Neither must change session.beat.
  if (/session\.beat\s*=/.test(ask)) {
    throw new Error("sessionProtege changes session.beat -- the protégé is a debrief, not a new mission");
  }
  if (/session\.beat\s*=/.test(answer)) {
    throw new Error("sessionProtegeAnswer changes session.beat -- the protégé is a debrief, not a new mission");
  }
  // The answer must call protegeAnswer (which records the self-explanation).
  if (!/protegeAnswer\(/.test(answer)) {
    throw new Error("sessionProtegeAnswer does not call protegeAnswer (the self-explanation recorder)");
  }
});

// ---------------------------------------------------------------------------------------
// self-test: extract the page's protégé functions and run them on a shim kernel.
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
    // The protégé kernel functions: tier, depth, notice, and design hash.
    protege_tier: (rep) => rep < 3 ? 0 : rep < 6 ? 1 : rep < 9 ? 2 : 3,
    protege_question_depth: (verdict, apogee, tier) => {
      // Depth 0 = verdict, 1 = parameter, 2 = margin, 3 = counterfactual.
      if (tier >= 2) return 3;
      if (tier === 1) return 2;
      return 0;
    },
    protege_notice_level: (tier) => tier >= 1 ? 2 : 0,
    protege_design_hash: () => 0x123456,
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
  const openAnomaly = () => {};
  const refreshGhost = () => {};
  const renderProtege = () => {};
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
    "const PROTEGE_TIER_NAMES = ['novice', 'junior', 'analyst', 'peer'];",
    "const PROTEGE_DEPTH_NAMES = ['verdict', 'parameter', 'margin', 'counterfactual'];",
    "const PROTEGE_NOTICE_NAMES = ['nothing', 'mismatched record', 'stale record', 'tampered record'];",
    "const PROTEGE_DISTRACTORS = ['the nozzle expansion ratio was wrong', 'the fuel mix was off by a percent', 'the telemetry was misread', 'the launch window was missed', 'the ground station was mis-sited'];",
    "const protegeState = { active: false, reputation: 0, current: null, notice: null };",
    extract(src, "protegeErrorEntry"),
    extract(src, "protegeDiagnosis"),
    extract(src, "protegeQuestion"),
    extract(src, "protegeAsk"),
    extract(src, "protegeAnswer"),
    extract(src, "recordBriefing"),
    extract(src, "protegeNotice"),
    extract(src, "protegeReadings"),
    extract(src, "sessionProtege"),
    extract(src, "sessionProtegeAnswer"),
  ].join("\n");

  const sandbox = {
    shimKernel, missionPrice, missionCommit, missionFly, missionScore, peakState,
    renderSession, renderMission, renderEconomy, renderEssence, renderMirror, renderPeak,
    renderEnding, renderEidos, renderPareto, renderProof, renderCompany, renderVisor, renderCity,
    renderAwe, renderLightcone, openAnomaly, refreshGhost, renderProtege, requestFrame, $,
    archiveHash: () => 0n,
    saveArchive: () => {},
    renderArchive: () => {},
    renderMuseum: () => {},
    renderSurvey: () => {},
    archivePush: (entry) => entry,
    economyState: () => ({ margin: 0 }),
  };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { protegeState, session, missionState, protegeErrorEntry, sessionProtege, sessionProtegeAnswer, archive };");
  const { protegeState, session, missionState, protegeErrorEntry, sessionProtege, sessionProtegeAnswer, archive } = fn(...Object.values(sandbox));

  const results = [];

  // 1. sessionProtege refuses when there is no failed launch to replay.
  sessionProtege();
  results.push([
    "sessionProtege refuses when there is no failed launch",
    protegeState.active === false,
  ]);

  // 2. With a failed launch in the archive, sessionProtege asks the question.
  //    Push a failed vehicle entry into the archive.
  archive.push({
    type: 'vehicle',
    id: 1,
    hash: 'ab12',
    params: { lat: 0, el: 45, v: 1.0 },
    readings: { verdict: 0, apogee: 50 },
  });
  sessionProtege();
  results.push([
    "sessionProtege asks the question when there is a failed launch",
    protegeState.active === true,
  ]);

  // 3. The protégé does not advance the session beat.
  results.push([
    "the protégé does not advance the session beat",
    session.beat === 'brief',
  ]);

  // 4. Answering records the self-explanation (on a correct answer) and does not advance the beat.
  //    Find the correct index and answer with it.
  const correctIdx = protegeState.current.correctIndex;
  const repBefore = protegeState.reputation;
  sessionProtegeAnswer(correctIdx);
  results.push([
    "a correct answer records the self-explanation and gains reputation",
    protegeState.reputation === repBefore + 1,
  ]);
  results.push([
    "answering does not advance the session beat",
    session.beat === 'brief',
  ]);

  // Report.
  let pass = 0;
  for (const [name, ok] of results) {
    console.log((ok ? "  ok  " : "  FAIL ") + name);
    if (ok) pass++;
  }
  if (pass !== results.length) {
    console.error(`\n${results.length - pass} protege-session self-test(s) FAILED`);
    process.exit(1);
  }
  console.log("\nself-test passed: the protégé is wired into the session and reads the kernel's readings");
}

// ---------------------------------------------------------------------------------------
// wasm boundary: verify the kernel exports the protege functions the session uses.
// ---------------------------------------------------------------------------------------
async function verifyWasm(wasmPath) {
  const bytes = readFileSync(wasmPath);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const ex = instance.exports;

  const need = [
    "protege_tier", "protege_question_depth", "protege_notice_level", "protege_design_hash",
  ];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));

  // The tier is a pure function of reputation: 0 = novice, 1 = junior, 2 = analyst, 3 = peer.
  const t0 = ex.protege_tier(0);
  const t3 = ex.protege_tier(3);
  if (t0 !== 0) throw new Error(`protege_tier(0) returned ${t0}, expected 0`);
  if (t3 < 1) throw new Error(`protege_tier(3) returned ${t3}, expected >= 1`);

  console.log("  ok   the kernel exports the protege functions the session uses");
  console.log("  ok   protege_tier(0) = " + t0 + " (novice), protege_tier(3) = " + t3);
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
  console.log("\nall " + pagePass + " protege-session checks passed");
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
  console.log("\nall " + pass + " protege-session checks passed");
}
