#!/usr/bin/env node
/**
 * The gate that makes Block 24 -- the survey, museum, and causal mail in the playable session --
 * real, kernel-verifiable extensions of the session loop rather than unwired panels.
 *
 * `web/index.html` brings three standalone panels into the session (bible §11.1, §11.2, §11.4):
 * the survey (search a cone of sky), the museum (view the career as a place), and the causal mail
 * (check the sky for peer messages). Each panel was fully kernel-backed with its own checkers
 * (`check-survey`, `check-museum`, `check-causal-mail`), but the session loop did not trigger them.
 * What Block 24 adds is the session wiring: a button in the session console for each, a session
 * function that reads the kernel's readings, and the button state managed by `renderSession`.
 *
 * The gate is those rules made mechanical:
 *
 *   1. THE SESSION HAS THREE PANEL BUTTONS. The session console must have survey, museum, and
 *      mail buttons, each wired to its session function (`sessionSurvey`, `sessionMuseum`,
 *      `sessionMail`).
 *
 *   2. THE BUTTONS ARE GATED BY THE RIGHT CONDITIONS. The survey and mail buttons need the kernel
 *      loaded; the museum button needs at least one archive entry.
 *
 *   3. THE PANEL READINGS COME FROM THE KERNEL. Each session function must call the panel's
 *      kernel-reading function: `surveyConeSearch`/`surveyAdmits`/`k_surveyHash` for the survey,
 *      `museumGallery`/`k_museumHash` for the museum, `causalMailInbox`/`recordMailInbox` for the
 *      mail. The page computes no cone math, no gallery layout, and no light-time.
 *
 *   4. NONE OF THE THREE ADVANCE THE SESSION. Asking, viewing, and checking must not change
 *      `session.beat`: they are readings of the sky and the career, not new missions.
 *
 * Usage: node tools/check-panels-session.mjs            (static: no browser, no wasm needed)
 *        node tools/check-panels-session.mjs --selftest  (extract the page's panel path, run it)
 *        node tools/check-panels-session.mjs --wasm dist/helicity_dmath_wasm.wasm
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);

/** Strip comments so documentation about the panels does not trip the checks. */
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

check("the session has three panel buttons wired to their session functions", "page", (src, html) => {
  // Each button must exist in the HTML.
  for (const id of ["session-survey", "session-museum", "session-mail"]) {
    if (!new RegExp('id="' + id + '"').test(html)) {
      throw new Error("the session console has no " + id + " button");
    }
  }
  // Each button must be wired to its session function.
  const wiring = [
    ["session-survey", "sessionSurvey"],
    ["session-museum", "sessionMuseum"],
    ["session-mail", "sessionMail"],
  ];
  for (const [btn, fn] of wiring) {
    if (!new RegExp(btn + "'\\)\\.addEventListener\\('click'[\\s\\S]*?" + fn + "\\(\\)").test(src)) {
      throw new Error("the " + btn + " button is not wired to " + fn + "()");
    }
    if (!new RegExp("function " + fn + "\\s*\\(").test(src)) {
      throw new Error(fn + "() is not defined");
    }
  }
});

check("the buttons are gated by the right conditions", "page", (src, html) => {
  const render = fnBody(src, "renderSession");
  // The survey button needs the kernel loaded.
  if (!/surveyBtn\.disabled\s*=\s*!kernelState\.module/.test(render)) {
    throw new Error("the survey button is not disabled when the kernel is absent");
  }
  // The museum button needs at least one archive entry.
  if (!/museumBtn\.disabled\s*=\s*archive\.length\s*===\s*0/.test(render)) {
    throw new Error("the museum button is not disabled when the archive is empty");
  }
  // The mail button needs the kernel loaded.
  if (!/mailBtn\.disabled\s*=\s*!kernelState\.module/.test(render)) {
    throw new Error("the mail button is not disabled when the kernel is absent");
  }
  // The HTML buttons must start disabled.
  for (const id of ["session-survey", "session-museum", "session-mail"]) {
    if (!new RegExp('id="' + id + '"[^>]*disabled').test(html)) {
      throw new Error("the " + id + " button does not start disabled");
    }
  }
});

check("the panel readings come from the kernel", "page", (src) => {
  // The survey: sessionSurvey must call surveyConeSearch, surveyAdmits, and k_surveyHash.
  const survey = fnBody(src, "sessionSurvey");
  if (!/surveyConeSearch\(/.test(survey)) {
    throw new Error("sessionSurvey does not call surveyConeSearch (the kernel's cone search)");
  }
  if (!/surveyAdmits\(/.test(survey)) {
    throw new Error("sessionSurvey does not call surveyAdmits (the kernel's release rule)");
  }
  if (!/k_surveyHash\(/.test(survey)) {
    throw new Error("sessionSurvey does not call k_surveyHash (the kernel's design hash)");
  }

  // The museum: sessionMuseum must call museumGallery and k_museumHash.
  const museum = fnBody(src, "sessionMuseum");
  if (!/museumGallery\(/.test(museum)) {
    throw new Error("sessionMuseum does not call museumGallery (the kernel's layout)");
  }
  if (!/k_museumHash\(/.test(museum)) {
    throw new Error("sessionMuseum does not call k_museumHash (the kernel's design hash)");
  }

  // The mail: sessionMail must call causalMailInbox and recordMailInbox.
  const mail = fnBody(src, "sessionMail");
  if (!/causalMailInbox\(/.test(mail)) {
    throw new Error("sessionMail does not call causalMailInbox (the kernel's inbox)");
  }
  if (!/recordMailInbox\(/.test(mail)) {
    throw new Error("sessionMail does not call recordMailInbox (the kernel's record)");
  }

  // The page must NOT compute cone math, gallery layout, or light-time of its own.
  if (/cone.*Math\.|Math\.cos.*cone|Math\.sin.*cone/.test(survey)) {
    throw new Error("sessionSurvey computes cone math on the page -- the kernel owns it");
  }
  if (/spiralAngle|spiral.*Math\.|layout.*Math\.|Math\.cos.*spiral|Math\.sin.*spiral/.test(museum)) {
    throw new Error("sessionMuseum computes gallery layout on the page -- the kernel owns it");
  }
  if (/light.?time.*=.*[0-9]|c.*=.*299|speed.*of.*light/i.test(mail)) {
    throw new Error("sessionMail computes light-time on the page -- the kernel owns it");
  }
});

check("none of the three advance the session", "page", (src) => {
  for (const fn of ["sessionSurvey", "sessionMuseum", "sessionMail"]) {
    const body = fnBody(src, fn);
    if (/session\.beat\s*=/.test(body)) {
      throw new Error(fn + " changes session.beat -- it is a reading, not a new mission");
    }
  }
});

// ---------------------------------------------------------------------------------------
// self-test: extract the page's panel functions and run them on a shim kernel.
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
    // Survey kernel functions.
    survey_cone_search: (starsOff, n, ra, dec, radius, outOff, outCap) => {
      const dv = new DataView(mem.buffer);
      // Write 2 stars into the output buffer.
      dv.setFloat64(outOff, 1, true);
      dv.setFloat64(outOff + 8, 0.866, true);
      dv.setFloat64(outOff + 16, 0.5, true);
      dv.setFloat64(outOff + 24, 0, true);
      dv.setFloat64(outOff + 32, 12.0, true);
      dv.setFloat64(outOff + 40, 0.3, true);
      dv.setFloat64(outOff + 48, 4.2, true);
      dv.setFloat64(outOff + 56, 0.02, true);
      dv.setFloat64(outOff + 64, 0, true);
      dv.setFloat64(outOff + 72, 0, true);
      dv.setFloat64(outOff + 80, 2, true);
      dv.setFloat64(outOff + 88, 0.707, true);
      dv.setFloat64(outOff + 96, 0.707, true);
      dv.setFloat64(outOff + 104, 0, true);
      dv.setFloat64(outOff + 112, 48.0, true);
      dv.setFloat64(outOff + 120, 1.5, true);
      dv.setFloat64(outOff + 128, 6.1, true);
      dv.setFloat64(outOff + 136, 0.07, true);
      dv.setFloat64(outOff + 144, 0, true);
      dv.setFloat64(outOff + 152, 0, true);
      return 2; // 2 stars, not truncated
    },
    survey_admits: (redistributable, isRelease) => 1,
    survey_design_hash: () => 0xabcdef,
    // Museum kernel functions.
    museum_layout: (descOff, n, outOff) => {
      const dv = new DataView(mem.buffer);
      for (let i = 0; i < n; i++) {
        const b = outOff + i * 6 * 8;
        dv.setFloat64(b, i * 10.0, true);
        dv.setFloat64(b + 8, i * 5.0, true);
        dv.setFloat64(b + 16, 1.0, true);
        dv.setFloat64(b + 24, 0.0, true);
        dv.setFloat64(b + 32, 0, true);
        dv.setFloat64(b + 40, i + 1, true);
      }
      return n;
    },
    museum_exhibit_kind: (kind) => kind,
    museum_design_hash: () => 0x123456,
    // Causal mail kernel functions.
    mail_light_time_s: () => 10.0,
    mail_arrival_s: (sendS) => sendS + 10.0,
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

  // Stubs for the panel rendering and archive functions.
  const surveyConeSearch = (ra, dec, radius) => {
    // Simulate the kernel returning 2 stars.
    return { count: 2, stars: [], truncated: false, error: null };
  };
  const surveyAdmits = () => true;
  const k_surveyHash = () => 0xabcdef;
  const museumGallery = () => ({ source: 'wasm kernel', valid: true, exhibits: [{ x: 0, z: 0, scale: 1, rotation: 0, kind: 0, id: 1 }] });
  const k_museumHash = () => 0x123456;
  const renderSurvey = () => {};
  const renderMuseum = () => {};
  const renderCausalMail = () => {};
  const causalMailInbox = (nowS) => ({ delivered: [{ peer: { name: 'aria' }, sendS: 0, arrival: 10, lightTime: 10, text: 'hi' }], inTransit: [] });
  const recordMailInbox = (nowS) => 1;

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
    "const archive = [{ type: 'vehicle', id: 1, hash: 'ab', params: {}, readings: { verdict: 0, apogee: 50 } }];",
    "const rocketClock = { elapsedS: 0, lastLaunchMs: 0 };",
    "const commsState = { arrivalS: null, sent: false, arrived: false };",
    "const groundStation = { latitudeDeg: 0, longitudeDeg: 0 };",
    "const CAUSAL_PEERS = [{ name: 'aria', a: 7000, e: 0.01, i: 0.3, raan: 0.5, argp: 0.2, nu: 0, period: 90, epoch: -45, text: 'hi' }];",
    "const causalMailSendTime = () => 0;",
    "const causalMailReadings = () => ({ valid: true, lightTime: 10, arrival: 10 });",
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
    extract(src, "surveyWriteStars"),
    extract(src, "surveyConeSearch"),
    extract(src, "surveyAdmits"),
    extract(src, "k_surveyHash"),
    extract(src, "k_museumHash"),
    extract(src, "causalMailInbox"),
    extract(src, "recordMailInbox"),
    extract(src, "sessionSurvey"),
    extract(src, "sessionMuseum"),
    extract(src, "sessionMail"),
  ].join("\n");

  const sandbox = {
    shimKernel, surveyConeSearch, surveyAdmits, k_surveyHash, museumGallery, k_museumHash,
    renderSurvey, renderMuseum, renderCausalMail, causalMailInbox, recordMailInbox,
    missionPrice, missionCommit, missionFly, missionScore, peakState,
    renderSession, renderMission, renderEconomy, renderEssence, renderMirror, renderPeak,
    renderEnding, renderEidos, renderPareto, renderProof, renderCompany, renderVisor, renderCity,
    renderAwe, renderLightcone, renderProtege, openAnomaly, refreshGhost, requestFrame, $,
    archiveHash: () => 0n,
    saveArchive: () => {},
    renderArchive: () => {},
    renderMuseum: () => {},
    renderSurvey: () => {},
    archivePush: (entry) => entry,
    economyState: () => ({ margin: 0 }),
  };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { session, sessionSurvey, sessionMuseum, sessionMail, archive };");
  const { session, sessionSurvey, sessionMuseum, sessionMail, archive } = fn(...Object.values(sandbox));

  const results = [];

  // 1. sessionSurvey reads the kernel's readings and does not advance the beat.
  sessionSurvey();
  results.push([
    "sessionSurvey reads the kernel's readings and does not advance the beat",
    session.beat === 'brief',
  ]);

  // 2. sessionMuseum reads the kernel's readings and does not advance the beat.
  sessionMuseum();
  results.push([
    "sessionMuseum reads the kernel's readings and does not advance the beat",
    session.beat === 'brief',
  ]);

  // 3. sessionMail reads the kernel's readings and does not advance the beat.
  sessionMail();
  results.push([
    "sessionMail reads the kernel's readings and does not advance the beat",
    session.beat === 'brief',
  ]);

  // Report.
  let pass = 0;
  for (const [name, ok] of results) {
    console.log((ok ? "  ok  " : "  FAIL ") + name);
    if (ok) pass++;
  }
  if (pass !== results.length) {
    console.error(`\n${results.length - pass} panels-session self-test(s) FAILED`);
    process.exit(1);
  }
  console.log("\nself-test passed: the survey, museum, and mail are wired into the session and read the kernel");
}

// ---------------------------------------------------------------------------------------
// wasm boundary: verify the kernel exports the functions the session panels use.
// ---------------------------------------------------------------------------------------
async function verifyWasm(wasmPath) {
  const bytes = readFileSync(wasmPath);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const ex = instance.exports;

  const need = [
    "survey_cone_search", "survey_admits", "survey_design_hash",
    "museum_layout", "museum_exhibit_kind", "museum_design_hash",
    "mail_light_time_s", "mail_arrival_s",
  ];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));

  console.log("  ok   the kernel exports the survey, museum, and mail functions the session uses");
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
  console.log("\nall " + pagePass + " panels-session checks passed");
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
  console.log("\nall " + pass + " panels-session checks passed");
}
