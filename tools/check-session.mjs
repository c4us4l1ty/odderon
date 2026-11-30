#!/usr/bin/env node
/**
 * The gate that makes the playable session -- §3.2, §3.3, §8 -- a real, kernel-verifiable game
 * rather than a dashboard of buttons.
 *
 * `web/index.html` runs a mission inside a session. The mission loop is
 * `BRIEF → DESIGN → PREDICT → EXECUTE → DEBRIEF → RECORD` (§3.2), inside a session arc that rises
 * through first contact → struggle → the moment it works → a quiet return (§3.3), ending on the
 * designed ending and one open loop. §3.2: *"Every mission, however small, contains all six
 * beats."* §3.3: *"Ends on a designed ending and one open loop. Never ends on a failure screen."*
 * The gate is those rules made mechanical:
 *
 *   1. THE SESSION IS A PLAYABLE LOOP, NOT A DASHBOARD. The page must have a session state machine
 *      with the §3.2 beats and a console that shows the goal, the current beat, what to do now, and
 *      the arc. The player advances through the beats; the session is the game.
 *
 *   2. THE ARC IS THE KERNEL'S, NOT A PAGE-COMPUTED FLAG. The page must call the kernel's
 *      `session_arc` export and must NOT derive the arc phase or the end verdict on the page -- no
 *      arc counter, no phase rule, no end rule.
 *
 *   3. EVERY BEAT'S MECHANIC IS THE KERNEL'S. The session orchestrates the beats (game flow) but
 *      each beat's action calls a kernel-backed function: the contract (city), the price
 *      (missionPrice), the achieved Δv (missionFly), the score (missionScore), the ending
 *      (endingState). The page computes no price, no Δv, no score, and no ending of its own.
 *
 *   4. THE SESSION ADVANCES AND ENDS BY THE KERNEL'S RULE. The beats advance in §3.2 order, the
 *      arc is read from the kernel after each mission, and the session ends on the designed ending
 *      when the kernel's arc says so -- never on a failure screen.
 *
 *   5. THE KERNEL SESSION MODEL IS PROPER AND REFUSING. The arc is a pure function of the
 *      missions' outcomes and the peak state: first contact before any mission, struggle when
 *      predictions are missed, works when every prediction is met, return at the pinned mission
 *      count. The peak closes a session that has turned but never a struggle session. The constants
 *      are pinned in a design hash.
 *
 * Usage: node tools/check-session.mjs            (static: no browser, no wasm needed)
 *        node tools/check-session.mjs --selftest  (extract the page's session, run it on a shim)
 *        node tools/check-session.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the arc depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/session.rs", import.meta.url);

/** Strip comments so documentation about the session does not trip the checks that hunt for locals. */
function liveSource(html) {
  const script = html.match(/<script type="module">([\s\S]*?)<\/script>/);
  if (!script) throw new Error("no module script found in web/index.html");
  return script[1]
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:])\/\/.*$/gm, "$1");
}

/** Strip Rust comments. */
function liveRust(rs) {
  return rs.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:])\/\/.*$/gm, "$1");
}

/** Extract a function's body from the live source. */
function fnBody(src, name) {
  const re = new RegExp("function " + name + "\\s*\\([^)]*\\)\\s*\\{([\\s\\S]*?)\\n\\}");
  const m = src.match(re);
  if (!m) throw new Error("could not find function " + name);
  return m[1];
}

const checks = [];
// `kind` decides the source handed to the check: "page" reads the live page script, "kernel"
// reads the live Rust session model. Name substring matching is not used -- several page checks
// talk about the kernel and would be misrouted.
function check(name, kind, fn) {
  checks.push({ name, kind, fn });
}

check("the session is a playable loop, not a dashboard", "page", (src) => {
  // The page must have a session state machine with the §3.2 beats.
  if (!/const session = \{/.test(src)) throw new Error("the page has no session state object");
  if (!/session\.beat/.test(src)) throw new Error("the session has no beat state");
  // The §3.2 beats must all be present in the advance logic.
  for (const beat of ["brief", "design", "predict", "execute", "debrief", "record"]) {
    if (!new RegExp("case '" + beat + "'").test(src)) {
      throw new Error("the session advance logic does not handle the '" + beat + "' beat");
    }
  }
  // The console must show the beat, the arc, and the guidance.
  const render = fnBody(src, "renderSession");
  if (!/m-session-beat/.test(render)) throw new Error("renderSession does not show the beat");
  if (!/m-session-arc/.test(render)) throw new Error("renderSession does not show the arc");
  if (!/m-session-guide/.test(render)) throw new Error("renderSession does not show the guidance");
});

check("the arc is the kernel's, not a page-computed flag", "page", (src) => {
  const state = fnBody(src, "sessionState");
  // The page must call the kernel's session_arc export.
  if (!state.includes("session_arc")) throw new Error("sessionState does not call the kernel's session_arc");
  // The page must NOT derive the arc phase or the end verdict itself.
  if (/phase\s*=\s*[^=]/.test(state) && !/getUint32/.test(state)) {
    throw new Error("sessionState computes the arc phase on the page -- the arc must be the kernel's");
  }
  if (/ends\s*=\s*[^=]/.test(state) && !/getUint32/.test(state)) {
    throw new Error("sessionState computes the end verdict on the page -- the end must be the kernel's");
  }
  // The arc call must be ACTIVE.
  if (/false\s*&&\s*k\.session_arc/.test(state)) throw new Error("sessionState disables the arc call with 'false &&'");
});

check("every beat's mechanic is the kernel's", "page", (src) => {
  const advance = fnBody(src, "sessionAdvance");
  // The design beat calls the kernel's price.
  if (!/missionPrice\(\)/.test(advance)) throw new Error("the design beat does not call missionPrice (the kernel's price)");
  // The predict beat calls the kernel's commit.
  if (!/missionCommit\(\)/.test(advance)) throw new Error("the predict beat does not call missionCommit");
  // The execute beat calls the kernel's flight (achieved Δv).
  if (!/missionFly\(\)/.test(advance)) throw new Error("the execute beat does not call missionFly (the kernel's Δv)");
  // The debrief beat calls the kernel's score.
  if (!/missionScore\(\)/.test(advance)) throw new Error("the debrief beat does not call missionScore (the kernel's score)");
  // The record/ending beats read the kernel's arc and ending.
  if (!/sessionState\(\)/.test(advance)) throw new Error("the record beat does not read the kernel's arc");
});

check("the session advances and ends by the kernel's rule", "page", (src) => {
  const advance = fnBody(src, "sessionAdvance");
  // The beats advance in §3.2 order: brief → design → predict → execute → debrief → record.
  const order = ["brief", "design", "predict", "execute", "debrief", "record"];
  for (let i = 0; i < order.length - 1; i++) {
    if (!new RegExp("session\\.beat = '" + order[i + 1] + "'").test(advance)) {
      throw new Error(`the session does not advance from '${order[i]}' to '${order[i + 1]}'`);
    }
  }
  // The session ends on the designed ending when the kernel's arc says so.
  if (!/arc\.ends/.test(advance)) throw new Error("the session does not end on the kernel's arc end verdict");
  if (!/ending/.test(advance)) throw new Error("the session does not transition to the ending beat");
  // A beat whose prerequisite is not met does not advance (the gating is the session's flow, but
  // the result is the kernel's).
  if (!/return;/.test(advance)) throw new Error("the session does not refuse to advance when a beat's action fails");
});

check("the kernel session model is proper and refusing", "kernel", (rust) => {
  // The arc is a pure function of the missions' outcomes and the peak.
  if (!/session_arc/.test(rust)) throw new Error("session.rs does not define session_arc");
  if (!/ARC_COMPLETE_MISSIONS/.test(rust)) throw new Error("session.rs does not use the arc-complete mission count");
  // The four phases.
  if (!/SessionPhase::First/.test(rust)) throw new Error("session.rs does not define the first-contact phase");
  if (!/SessionPhase::Struggle/.test(rust)) throw new Error("session.rs does not define the struggle phase");
  if (!/SessionPhase::Works/.test(rust)) throw new Error("session.rs does not define the works phase");
  if (!/SessionPhase::Return/.test(rust)) throw new Error("session.rs does not define the return phase");
  // The refusal: the arc is refused on an out-of-range phase code.
  if (!/is_refused/.test(rust)) throw new Error("session.rs does not define the is_refused contract check");
  // The peak never ends a struggle session (§3.3: never a failure screen).
  if (!/peak_fired/.test(rust)) throw new Error("session.rs does not take the peak firing state");
  // The design hash pins the constants.
  if (!/session_design_hash/.test(rust)) throw new Error("session.rs does not define a design hash");
});

/**
 * The exports the arc depends on. `session_arc` derives the arc phase and the end verdict from the
 * session's outcomes; `session_design_hash` pins the arc constants. The boundary must be physical:
 * the phase advances through first contact → struggle → works → return, the arc completes at the
 * pinned mission count, the peak closes a turned session but never a struggle session, the end
 * verdict is the kernel's, and the design hash is stable.
 */
function verifyExports(ex) {
  const need = ["session_arc", "session_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the arc's buffers");

  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 128) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OUT = NEED_BYTES;

  const runArc = (missions, met, peak, off) => {
    const rc = ex.session_arc(missions, met, peak, off);
    if (rc !== 4) return { rc, arc: null };
    return {
      rc,
      arc: {
        phase: dv.getUint32(off, true),
        missions: dv.getUint32(off + 4, true),
        met: dv.getUint32(off + 8, true),
        ends: dv.getUint32(off + 12, true) === 1,
      },
    };
  };

  const problems = [];

  // No missions: first contact, no end.
  let r = runArc(0, 0, 0, OUT);
  if (r.rc !== 4) problems.push("session_arc refused a valid empty session");
  if (r.arc) {
    if (r.arc.phase !== 0) problems.push("an empty session is not first contact");
    if (r.arc.ends) problems.push("an empty session should not end");
  }

  // A missed prediction: struggle, no end (§3.3: never a failure screen).
  const struggle = runArc(1, 0, 0, OUT + 64);
  if (struggle.rc !== 4) problems.push("session_arc refused a struggle session");
  else if (struggle.arc.phase !== 1) problems.push("a missed prediction is not the struggle phase");
  else if (struggle.arc.ends) problems.push("a struggle session should not end");

  // Meeting every prediction: works, no end (the quiet return is still to come).
  const works = runArc(1, 1, 0, OUT + 128);
  if (works.rc !== 4) problems.push("session_arc refused a works session");
  else if (works.arc.phase !== 2) problems.push("meeting every prediction is not the works phase");
  else if (works.arc.ends) problems.push("the works phase is not the end -- the return is still to come");

  // The peak never ends a struggle session.
  const strugglePeak = runArc(1, 0, 1, OUT + 192);
  if (strugglePeak.rc !== 4) problems.push("session_arc refused a struggle-with-peak session");
  else if (strugglePeak.arc.ends) problems.push("the peak ended a struggle session -- §3.3 forbids a failure-screen end");

  // The peak closes a turned session.
  const worksPeak = runArc(1, 1, 1, OUT + 256);
  if (worksPeak.rc !== 4) problems.push("session_arc refused a works-with-peak session");
  else if (!worksPeak.arc.ends) problems.push("the peak did not close a turned session");

  // The arc completes at the pinned mission count: return, end.
  const returnArc = runArc(3, 3, 0, OUT + 320);
  if (returnArc.rc !== 4) problems.push("session_arc refused a complete session");
  else if (returnArc.arc.phase !== 3) problems.push("a complete session is not the return phase");
  else if (!returnArc.arc.ends) problems.push("a complete session should end on the designed ending");

  // The design hash: stable, and a u64 (BigInt).
  const h = ex.session_design_hash();
  if (typeof h !== "bigint") problems.push("session_design_hash is not a u64 (BigInt)");
  if (h !== ex.session_design_hash()) problems.push("the session design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the session model: " + problems.join("; "));
  return `first-contact, struggle, works, return, peak-refusal, peak-close, arc-complete, design-hash stable`;
}

/** Load a built module and verify the exports the arc depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's session advances through the §3.2 beats, calls the kernel for the
 * arc, and ends on the kernel's end verdict -- and that it does NOT derive the arc or the end on
 * the page. The shim kernel mimics the ABI contract (derives the arc from the session's outcomes);
 * the real model is checked in --wasm.
 */
function selftest() {
  const html = readFileSync(PAGE, "utf8");
  const src = liveSource(html);

  function extract(name) {
    const bodyRe = new RegExp("function " + name + "\\s*\\([^)]*\\)\\s*\\{([\\s\\S]*?)\\n\\}");
    const m = src.match(bodyRe);
    if (!m) throw new Error("could not extract " + name + " from the page");
    const paramsRe = new RegExp("function " + name + "\\s*\\(([^)]*)\\)");
    const pm = m[0].match(paramsRe);
    if (!pm) throw new Error("could not read " + name + " params");
    return "function " + name + "(" + pm[1] + ") {" + m[1] + "\n}";
  }

  const mem = {
    buffer: new ArrayBuffer(1 << 20),
    grow(pages) {
      const bigger = new ArrayBuffer(this.buffer.byteLength + pages * 65536);
      new Uint8Array(bigger).set(new Uint8Array(this.buffer));
      this.buffer = bigger;
    },
  };
  // A shim mission runner: the kernel-backed mission functions the beats call. Each returns a
  // valid result so the session can advance. The real models are the kernel's -- this only
  // exercises the page's beat orchestration and arc readback.
  const shimKernel = {
    memory: mem,
    session_arc(missions, met, peak, outOff) {
      const dv = new DataView(mem.buffer);
      const phase = missions >= 3 ? 3 : missions === 0 ? 0 : met < missions ? 1 : 2;
      const ends = phase === 3 || (peak === 1 && phase >= 2);
      dv.setUint32(outOff, phase, true);
      dv.setUint32(outOff + 4, missions, true);
      dv.setUint32(outOff + 8, met, true);
      dv.setUint32(outOff + 12, ends ? 1 : 0, true);
      return 4;
    },
    session_design_hash: () => 999n,
    contract_price: () => 100000,
    log_score: () => 0.5,
    epistemic_summary(predOff, actOff, uncOff, massOff, energyOff, irrOff, classOff, n, sumOff) {
      const dv = new DataView(mem.buffer);
      dv.setUint32(classOff, 0, true);
      dv.setFloat64(sumOff, 0, true);
      return 10;
    },
  };
  // The mission functions the beats call. In the real page these call the kernel; here they read
  // from the shim so the session can advance through every beat.
  const missionPrice = () => ({ source: "wasm kernel", valid: true, price: 100000 });
  const missionCommit = () => ({ p: 0.8, atMs: 0 });
  const missionFly = () => 7.8;
  const missionScore = () => 0.5;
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
  const openAnomaly = () => {};
  // A no-op element: any property read returns a no-op function, any write is swallowed. The
  // session console renders into DOM ids; in the sandbox there is no DOM, so renders are dropped.
  const noop = () => {};
  const stubEl = new Proxy({}, { get: () => noop, set: () => true });
  const $ = () => stubEl;

  // Grow the shim memory to cover the page's kernelScratch offset (4 MB + 256 KB scratch).
  while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(256);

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
    "const rocketParams = { burnoutVelocity: 7.8, launchAngle: 45 };",
    "const archive = [];",
    "const protegeState = { active: false, reputation: 0, current: null, notice: null };",
    "const PROTEGE_TIER_NAMES = ['novice', 'junior', 'analyst', 'peer'];",
    "const PROTEGE_DEPTH_NAMES = ['verdict', 'parameter', 'margin', 'counterfactual'];",
    "const PROTEGE_NOTICE_NAMES = ['nothing', 'mismatched record', 'stale record', 'tampered record'];",
    "function protegeReadings() { return { source: 'absent', tier: 0, depth: 0, notice: 0, hash: 0 }; }",
    "function anomalyLedger() { return { source: 'absent', valid: false, openCount: 0 }; }",
    extract("sessionState"),
    extract("renderSession"),
    extract("loadContract"),
    extract("epistemicPeak"),
    extract("sessionAdvance"),
  ].join("\n");

  const sandbox = {
    shimKernel, missionPrice, missionCommit, missionFly, missionScore, peakState,
    renderSession, renderMission, renderEconomy, renderEssence, renderMirror, renderPeak,
    renderEnding, renderEidos, renderPareto, renderProof, renderCompany, renderVisor, renderCity,
    renderAwe, openAnomaly, $,
    cityState: () => ({ valid: true, seed: 0, contract: { dv_km_s: 7.8, mass_kg: 500, risk: 0.5, window_days: 30, price_mcu: 100000 } }),
    protegeErrorEntry: () => null,
  };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { session, sessionState, sessionAdvance };");
  const { session: innerSession, sessionState, sessionAdvance } = fn(...Object.values(sandbox));

  const results = [];
  // The empty session: first contact, no end.
  const arc0 = sessionState();
  results.push(["the empty session reads the kernel's arc", arc0.valid === true && arc0.arc.phase === 0 && !arc0.arc.ends]);

  // Advance the full loop: brief → design → predict → execute → debrief → record.
  innerSession.beat = 'brief';
  sessionAdvance();
  results.push(["brief advances to design", innerSession.beat === 'design']);
  sessionAdvance();
  results.push(["design advances to predict", innerSession.beat === 'predict']);
  sessionAdvance();
  results.push(["predict advances to execute", innerSession.beat === 'execute']);
  sessionAdvance();
  results.push(["execute advances to debrief", innerSession.beat === 'debrief']);
  sessionAdvance();
  results.push(["debrief advances to record", innerSession.beat === 'record']);

  // After one scored mission, the session's outcome tally is updated.
  results.push(["the debrief updates the session's mission tally", innerSession.missions === 1]);

  // The session does not end after one mission (the arc needs the pinned count).
  const arc1 = sessionState();
  results.push(["one mission does not end the session", arc1.valid && !arc1.arc.ends]);

  // An absent kernel refuses the arc.
  const sandbox2 = {
    shimKernel: null, missionPrice, missionCommit, missionFly, missionScore, peakState,
    renderSession, renderMission, renderEconomy, renderEssence, renderMirror, renderPeak,
    renderEnding, renderEidos, renderPareto, renderProof, renderCompany, renderVisor, renderCity,
    renderAwe, openAnomaly, $,
    cityState: () => ({ valid: true, seed: 0, contract: { dv_km_s: 7.8, mass_kg: 500, risk: 0.5, window_days: 30, price_mcu: 100000 } }),
    protegeErrorEntry: () => null,
  };
  const fn2 = new Function(...Object.keys(sandbox2), fnSource + "\nreturn { sessionState };");
  const { sessionState: sessionState2 } = fn2(...Object.values(sandbox2));
  const arcAbsent = sessionState2();
  results.push(["an absent kernel refuses the arc", arcAbsent.valid === false]);

  let bad = 0;
  for (const [name, ok] of results) {
    console.log(`  ${ok ? "ok  " : "FAIL"} ${name}`);
    if (!ok) bad++;
  }
  return bad;
}

const html = await readFile(PAGE, "utf8");
const src = liveSource(html);
const rust = liveRust(readFileSync(KERNEL, "utf8"));

let failed = 0;
for (const { name, kind, fn } of checks) {
  try {
    fn(kind === "kernel" ? rust : src);
    console.log(`  ok   ${name}`);
  } catch (e) {
    failed++;
    console.log(`  FAIL ${name}`);
    console.log(`       ${e.message}`);
  }
}

const wasmArg = process.argv.indexOf("--wasm");
if (wasmArg !== -1) {
  const path = process.argv[wasmArg + 1];
  try {
    const detail = await runWasm(path);
    console.log(`  ok   wasm boundary: ${detail}`);
  } catch (e) {
    failed++;
    console.log(`  FAIL wasm boundary`);
    console.log(`       ${e.message}`);
  }
} else {
  console.log("  ..   wasm boundary not run (pass --wasm <file> where a build exists)");
}

if (process.argv.includes("--selftest")) {
  const bad = selftest();
  console.log("");
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the session advances the §3.2 beats and reads the arc from the kernel");
  if (bad) failed += bad;
}

console.log("");
if (failed) {
  console.log(`${failed} session check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} session checks passed`);
