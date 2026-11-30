#!/usr/bin/env node
/**
 * The gate that makes Block 22 -- the ghost run in the playable session -- a real,
 * kernel-verifiable extension of the session loop rather than an unwired panel.
 *
 * `web/index.html` flies a ghost run inside the session: after a mission is scored, the player
 * re-flies it with exactly one input changed and reads what that single change did (§6.3). The
 * kernel already owns the counterfactual -- the ghost trajectory, the counterfactual readings, and
 * the deltas against the real flight all come from the kernel's `ghost_*` exports, validated by
 * `check-ghost.mjs`. What Block 22 adds is the session wiring: a ghost button in the session
 * console, a `sessionGhost()` function that reads the kernel's counterfactual, and the button
 * state managed by `renderSession`.
 *
 * The gate is those rules made mechanical:
 *
 *   1. THE SESSION HAS A GHOST BUTTON. The session console must have a ghost run button, and the
 *      button must be wired to a `sessionGhost()` function.
 *
 *   2. THE GHOST IS AVAILABLE ONLY AFTER A MISSION IS SCORED. The button must be disabled until
 *      `missionState.score` is non-null: the ghost re-flies the last mission, so there must be a
 *      last mission to re-fly.
 *
 *   3. THE GHOST READS THE KERNEL'S COUNTERFACTUAL. `sessionGhost()` must call the kernel's
 *      ghost readings (`ghostReadings`) and present the counterfactual readings and deltas. The
 *      page computes no counterfactual and holds no ghost constant.
 *
 *   4. THE GHOST DOES NOT ADVANCE THE SESSION. Enabling the ghost must not change `session.beat`:
 *      the ghost is a reading of the last mission, not a new mission.
 *
 * Usage: node tools/check-ghost-session.mjs            (static: no browser, no wasm needed)
 *        node tools/check-ghost-session.mjs --selftest  (extract the page's ghost path, run it)
 *        node tools/check-ghost-session.mjs --wasm dist/helicity_dmath_wasm.wasm
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);

/** Strip comments so documentation about the ghost does not trip the checks. */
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

check("the session has a ghost button wired to sessionGhost", "page", (src, html) => {
  // The session console HTML must have a ghost button.
  if (!/id="session-ghost"/.test(html)) {
    throw new Error("the session console has no ghost button");
  }
  // The button must be wired to sessionGhost().
  if (!/session-ghost'\)\.addEventListener\('click'[\s\S]*?sessionGhost\(\)/.test(src)) {
    throw new Error("the ghost button is not wired to sessionGhost()");
  }
  // sessionGhost() must exist.
  if (!/function sessionGhost\s*\(/.test(src)) {
    throw new Error("sessionGhost() is not defined");
  }
});

check("the ghost is available only after a mission is scored", "page", (src, html) => {
  const render = fnBody(src, "renderSession");
  // renderSession must manage the ghost button's disabled state.
  if (!/session-ghost/.test(render)) {
    throw new Error("renderSession does not manage the ghost button");
  }
  // The button must be disabled when missionState.score is null.
  if (!/ghostBtn\.disabled\s*=\s*missionState\.score\s*===\s*null/.test(render)) {
    throw new Error("the ghost button is not disabled when missionState.score is null");
  }
  // The HTML button must start disabled.
  if (!/id="session-ghost"[^>]*disabled/.test(html)) {
    throw new Error("the ghost button does not start disabled");
  }
});

check("the ghost reads the kernel's counterfactual", "page", (src) => {
  const ghost = fnBody(src, "sessionGhost");
  // sessionGhost must call the kernel's ghost readings.
  if (!/ghostReadings\(/.test(ghost)) {
    throw new Error("sessionGhost does not call ghostReadings (the kernel's counterfactual)");
  }
  // It must present the counterfactual readings and deltas.
  if (!/apogeeKm/.test(ghost) || !/dApogeeKm/.test(ghost)) {
    throw new Error("sessionGhost does not present the counterfactual apogee and its delta");
  }
  if (!/rangeKm/.test(ghost) || !/dRangeKm/.test(ghost)) {
    throw new Error("sessionGhost does not present the counterfactual range and its delta");
  }
  // It must refuse when no mission has been scored.
  if (!/missionState\.score\s*===\s*null/.test(ghost)) {
    throw new Error("sessionGhost does not refuse when no mission has been scored");
  }
  // The page must NOT compute a counterfactual of its own.
  if (/counterfactual\s*=\s*[^=].*\*.*\*|ghost_cf_.*=\s*[^k]/.test(ghost)) {
    throw new Error("sessionGhost computes a counterfactual on the page -- the kernel owns it");
  }
});

check("the ghost does not advance the session", "page", (src) => {
  const ghost = fnBody(src, "sessionGhost");
  // sessionGhost must NOT change session.beat.
  if (/session\.beat\s*=/.test(ghost)) {
    throw new Error("sessionGhost changes session.beat -- the ghost is a reading, not a new mission");
  }
  // It must enable the ghost state.
  if (!/ghostState\.enabled\s*=\s*true/.test(ghost)) {
    throw new Error("sessionGhost does not enable the ghost state");
  }
  // It must request a re-shade so the ghost path is drawn.
  if (!/requestFrame\(\)/.test(ghost)) {
    throw new Error("sessionGhost does not request a re-shade for the ghost path");
  }
});

// ---------------------------------------------------------------------------------------
// self-test: extract the page's ghost functions and run them on a shim kernel.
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
    orbit_mu: () => 398600.4418,
    // The ghost kernel functions: the counterfactual is a slightly different flight.
    ghost_cf_verdict: () => 0,
    ghost_cf_apogee_km: () => 172.3,
    ghost_cf_time_to_apogee_s: () => 120.0,
    ghost_cf_impact_time_s: () => 240.0,
    ghost_cf_range_km: () => 670.8,
    ghost_d_apogee_km: () => -8441.1,
    ghost_d_time_to_apogee_s: () => -120.0,
    ghost_d_impact_time_s: () => -240.0,
    ghost_d_range_km: () => -12633.9,
    ghost_state_x: () => 0,
    ghost_state_y: () => 0,
    ghost_state_z: () => 0,
    ghost_design_hash: () => 0xabcdn,
    session_arc: (m, met, peak, off) => {
      const dv = new DataView(mem.buffer);
      dv.setUint32(off, m >= 3 ? 3 : 0, true);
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
      dv.setFloat64(outOff, 5.0, true);       // dv_km_s (< 7.8 → sounding)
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
    extract(src, "ghostChange"),
    extract(src, "ghostReadings"),
    extract(src, "sessionGhost"),
  ].join("\n");

  const sandbox = {
    shimKernel, missionPrice, missionCommit, missionFly, missionScore, peakState,
    renderSession, renderMission, renderEconomy, renderEssence, renderMirror, renderPeak,
    renderEnding, renderEidos, renderPareto, renderProof, renderCompany, renderVisor, renderCity,
    renderAwe, renderLightcone, openAnomaly, refreshGhost, requestFrame, $,
    archiveHash: () => 0n,
    saveArchive: () => {},
    renderArchive: () => {},
    renderMuseum: () => {},
    renderSurvey: () => {},
    archivePush: (entry) => entry,
    economyState: () => ({ margin: 0 }),
  };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { ghostState, session, missionState, sessionGhost };");
  const { ghostState, session, missionState, sessionGhost } = fn(...Object.values(sandbox));

  const results = [];

  // 1. sessionGhost refuses when no mission has been scored.
  sessionGhost();
  results.push([
    "sessionGhost refuses when no mission has been scored",
    ghostState.enabled === false,
  ]);

  // 2. After a mission is scored, sessionGhost enables the ghost and reads the kernel's counterfactual.
  missionState.score = 1.6;
  sessionGhost();
  results.push([
    "sessionGhost enables the ghost after a mission is scored",
    ghostState.enabled === true,
  ]);

  // 3. The ghost does not advance the session beat.
  results.push([
    "the ghost does not advance the session beat",
    session.beat === 'brief',
  ]);

  // Report.
  let pass = 0;
  for (const [name, ok] of results) {
    console.log((ok ? "  ok  " : "  FAIL ") + name);
    if (ok) pass++;
  }
  if (pass !== results.length) {
    console.error(`\n${results.length - pass} ghost-session self-test(s) FAILED`);
    process.exit(1);
  }
  console.log("\nself-test passed: the ghost run is wired into the session and reads the kernel's counterfactual");
}

// ---------------------------------------------------------------------------------------
// wasm boundary: verify the kernel exports the ghost functions the session uses.
// ---------------------------------------------------------------------------------------
async function verifyWasm(wasmPath) {
  const bytes = readFileSync(wasmPath);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const ex = instance.exports;

  const need = [
    "ghost_cf_verdict", "ghost_cf_apogee_km", "ghost_cf_time_to_apogee_s",
    "ghost_cf_impact_time_s", "ghost_cf_range_km", "ghost_d_apogee_km",
    "ghost_d_time_to_apogee_s", "ghost_d_impact_time_s", "ghost_d_range_km",
    "ghost_state_x", "ghost_state_y", "ghost_state_z", "ghost_design_hash",
  ];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));

  // The counterfactual verdict: 0 = suborbital, 1 = orbital, 2 = escape, 3 = refused.
  const verdict = ex.ghost_cf_verdict(0, 0, Math.PI / 4, 5.0, 3, 2.5);
  if (verdict !== 0 && verdict !== 1 && verdict !== 2) {
    throw new Error(`ghost_cf_verdict returned ${verdict}, expected 0/1/2 (or 3 for refusal)`);
  }

  console.log("  ok   the kernel exports the ghost functions the session uses");
  console.log("  ok   ghost_cf_verdict(0, 0, 45°, 5.0 km/s, v→2.5) = " + verdict + " (suborbital/orbital/escape)");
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
  console.log("\nall " + pagePass + " ghost-session checks passed");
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
  console.log("\nall " + pass + " ghost-session checks passed");
}
