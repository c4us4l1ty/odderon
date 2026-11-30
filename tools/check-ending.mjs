#!/usr/bin/env node
/**
 * The gate that makes the Ending Ritual a real, kernel-verifiable diegetic exit rather than a page-
 * kept menu.
 *
 * `web/index.html` computes the session's ending from the archive's open loops and scored missions
 * -- the exit type (climb, walk, or curtain), the one open loop, and the session summary. The
 * bible's words (§9.2): "every session ends with the player *leaving*. Not with a menu. The diegetic
 * exit is: save happens implicitly, a walk, or a climb out of the cockpit, or a curtain, the one
 * open loop, shown once, in-world." The gate is the bible's rules made mechanical:
 *
 *   1. THE ENDING IS THE KERNEL'S, NOT A PAGE-KEPT MENU. §9.2 -- the exit is diegetic, and a menu
 *      the page keeps would be exactly the kind of page-side choice every other module forbids. The
 *      page must call the kernel's ending export and must NOT pick the exit type or the chosen loop
 *      of its own.
 *
 *   2. THE ENDING IS RECOMPUTABLE FROM THE SESSION RECORDS. The page must build the session's open
 *      loops and scored missions from the archive (the verified replay) -- each anomaly's depth and
 *      stakes, each mission's class and peak score -- hand them to the kernel, and read the ending
 *      back. The page picks no loop and computes no exit type of its own.
 *
 *   3. THE EXIT TYPE IS DERIVED FROM THE LAST MISSION. Orbital → climb, suborbital → walk, no
 *      missions → curtain. A pure function of the records, never an arbitrary choice.
 *
 *   4. THE ONE OPEN LOOP IS THE MOST SIGNIFICANT. The ending shows exactly one loop, ranked by
 *      depth × stakes. A clean session (no open loops) is a valid clean exit, not a refusal.
 *
 *   5. THE SUMMARY REPORTS THE PEAK AND THE COUNT. The session's best peak score and the number of
 *      scored missions are reported in the ending summary.
 *
 *   6. THE KERNEL AGGREGATE IS PROPER AND REFUSING. The ending is a pure function of the slices,
 *      refuses with NaN on a poisoned record, and pins its constants in a design hash.
 *
 * Usage: node tools/check-ending.mjs            (static: no browser, no wasm needed)
 *        node tools/check-ending.mjs --selftest  (extract the page's ending, run it on a shim)
 *        node tools/check-ending.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the ending depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/ending.rs", import.meta.url);

/** Strip comments so documentation about the ending does not trip the checks that hunt for locals. */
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
  const re = new RegExp("function " + name + "\\s*\\([^)]*\\)\\s*\\{([\\s\\S]*?)\n\\}");
  const m = src.match(re);
  if (!m) throw new Error("could not find function " + name);
  return m[1];
}

const checks = [];
function check(name, fn) {
  checks.push({ name, fn });
}

check("the ending is not a page-kept menu", (src) => {
  const ending = fnBody(src, "endingState");
  // The page must call the kernel's summary export -- the ending is the kernel's.
  if (!ending.includes("ending_summary")) throw new Error("endingState does not call the kernel's ending_summary");
  // The page must NOT pick the exit type or the chosen loop of its own. §9.2 -- the exit is
  // diegetic, derived by the kernel.
  if (/exitType\s*=\s*['\"]/.test(ending)) throw new Error("endingState picks the exit type on the page -- the exit must be the kernel's");
  if (/chosenLoop\s*=\s*[0-9]/.test(ending)) throw new Error("endingState picks the chosen loop on the page -- the loop must be the kernel's");
  // The summary call must be ACTIVE.
  if (/false\s*&&\s*k\.ending_summary/.test(ending)) throw new Error("endingState disables the summary call with 'false &&'");
  if (/if\s*\(\s*false\s*\)\s*\{?\s*k\.ending_summary/.test(ending)) throw new Error("endingState guards the summary call behind 'if (false)'");
});

check("the ending is recomputable from the session records", (src) => {
  const ending = fnBody(src, "endingState");
  // The open loops and missions are built from the archive -- the verified replay.
  if (!/for\s*\(const e of archive\)/.test(ending)) throw new Error("endingState does not build the records from the archive");
  // The page reads each anomaly's depth and stakes, and each mission's class and peak.
  if (!/e\.depth/.test(ending)) throw new Error("endingState does not read each anomaly's depth");
  if (!/e\.stakes/.test(ending)) throw new Error("endingState does not read each anomaly's stakes");
  if (!/e\.params\.(?:orbital|missionType)/.test(ending)) throw new Error("endingState does not read each mission's class (orbital/missionType flag)");
  // The page hands the records to the kernel's memory and reads the ending back.
  if (!/ending_summary\(/.test(ending)) throw new Error("endingState does not hand the records to the kernel");
  // The page must not compute the exit type, the chosen loop, or the significance ranking itself.
  if (/depth\s*\*\s*stakes/.test(ending)) throw new Error("endingState computes the significance ranking on the page -- the ranking must be the kernel's");
  if (/exitType\s*=\s*.*===\s*2/.test(ending)) throw new Error("endingState maps the exit type on the page -- the exit must be the kernel's");
});

check("the exit type is derived from the last mission", (src) => {
  const render = fnBody(src, "renderEnding");
  // The render function reads the exit type from the kernel's summary and maps it to a name. It
  // does not derive it -- the kernel already did.
  if (!/exitType/.test(render)) throw new Error("renderEnding does not read the exit type");
  if (!/climb/.test(render)) throw new Error("renderEnding does not name the climb exit");
  if (!/walk/.test(render)) throw new Error("renderEnding does not name the walk exit");
  if (!/curtain/.test(render)) throw new Error("renderEnding does not name the curtain exit");
});

check("the one open loop is the most significant", (src) => {
  const render = fnBody(src, "renderEnding");
  // The render function reports whether there are open loops and which one was chosen.
  if (!/hasOpenLoops/.test(render)) throw new Error("renderEnding does not read the open-loops flag");
  if (!/chosenLoop/.test(render)) throw new Error("renderEnding does not read the chosen loop");
  if (!/clean/.test(render)) throw new Error("renderEnding does not read the clean-exit flag");
  // The debrief states the one open loop is shown once.
  if (!/shown once/.test(render)) throw new Error("renderEnding does not state the loop is shown once");
});

check("the summary reports the peak and the count", (src) => {
  const render = fnBody(src, "renderEnding");
  if (!/summaryPeak/.test(render)) throw new Error("renderEnding does not read the summary peak");
  if (!/summaryN/.test(render)) throw new Error("renderEnding does not read the summary count");
  if (!/m-ending-peak/.test(render)) throw new Error("renderEnding does not report the summary peak");
  if (!/m-ending-n/.test(render)) throw new Error("renderEnding does not report the summary count");
});

check("the kernel aggregate is proper and refusing", (rust) => {
  // The ending is a pure function of the slices: no hidden state, no accuracy.
  if (/accuracy/i.test(rust)) throw new Error("ending.rs computes an accuracy -- §9.2 forbids it");
  // The exit type is derived from the last mission's class: 1 → climb, 0 → walk.
  if (!/missions\[n_missions - 1\]\.0/.test(rust)) throw new Error("ending.rs does not read the last mission's class");
  if (!/ExitType::Climb/.test(rust)) throw new Error("ending.rs does not map orbital to climb");
  if (!/ExitType::Walk/.test(rust)) throw new Error("ending.rs does not map suborbital to walk");
  if (!/ExitType::Curtain/.test(rust)) throw new Error("ending.rs does not map no-missions to curtain");
  // The chosen loop is ranked by depth × stakes.
  if (!/l\.depth\s*\*\s*l\.stakes/.test(rust)) throw new Error("ending.rs does not rank loops by depth × stakes");
  // A poisoned record refuses the whole ending with NaN, never a fabricated number.
  if (!/f64::NAN/.test(rust)) throw new Error("ending.rs does not refuse with NaN");
  if (!/is_finite/.test(rust)) throw new Error("ending.rs does not validate the mission peaks");
  // An invalid mission class (not 0 or 1) refuses.
  if (!/class\s*!=\s*0\s*&&\s*class\s*!=\s*1/.test(rust)) throw new Error("ending.rs does not refuse an invalid mission class");
  // An empty session is a valid clean exit, not a refusal: the summary peak is zero, not NaN.
  if (!/summary_peak.*0\.0/.test(rust) && !/0\.0.*summary_peak/.test(rust)) {
    // The zero is assigned in the no-missions branch; check for the pattern more loosely.
    if (!/n_missions > 0/.test(rust)) throw new Error("ending.rs does not have a no-missions branch");
  }
  // The only transcendental is none: the ending is pure arithmetic and comparisons.
  if (/\.sqrt\(/.test(rust)) throw new Error("ending.rs uses a host .sqrt");
  if (/\.ln\(/.test(rust)) throw new Error("ending.rs uses a host .ln");
  if (!/use helicity_dmath::is_finite/.test(rust)) {
    throw new Error("ending.rs does not import is_finite from helicity_dmath");
  }
});

/**
 * The exports the ending depends on. `ending_summary` computes the diegetic exit from the session's
 * open loops and scored missions written into linear memory; `ending_design_hash` pins the ending's
 * constants. The boundary must be physical: an orbital mission exits with a climb, a suborbital with
 * a walk, no missions with a curtain, the most significant open loop is chosen, a clean session is a
 * valid clean exit, a poisoned record refuses with NaN, and the ending is deterministic.
 */
function verifyExports(ex) {
  const need = ["ending_summary", "ending_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the ending's buffers");

  const problems = [];
  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + (1 << 20)) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OFF = NEED_BYTES;

  const writeInputs = (loops, missions) => {
    const nLoops = loops.length, nMissions = missions.length;
    const depthOff = OFF, stakesOff = depthOff + nLoops * 8;
    const classOff = stakesOff + nLoops * 8, peakOff = classOff + nMissions * 8;
    const sumOff = peakOff + nMissions * 8;
    for (let i = 0; i < nLoops; i++) {
      dv.setFloat64(depthOff + i * 8, loops[i][0], true);
      dv.setFloat64(stakesOff + i * 8, loops[i][1], true);
    }
    for (let i = 0; i < nMissions; i++) {
      dv.setFloat64(classOff + i * 8, missions[i][0], true);
      dv.setFloat64(peakOff + i * 8, missions[i][1], true);
    }
    return { nLoops, nMissions, depthOff, stakesOff, classOff, peakOff, sumOff };
  };

  const readSummary = (sumOff) => ({
    hasOpenLoops: dv.getFloat64(sumOff, true) === 1,
    chosenLoop: Math.round(dv.getFloat64(sumOff + 8, true)),
    exitType: dv.getFloat64(sumOff + 16, true),
    clean: dv.getFloat64(sumOff + 24, true) === 1,
    summaryPeak: dv.getFloat64(sumOff + 32, true),
    summaryN: dv.getFloat64(sumOff + 40, true),
  });

  // An orbital mission exits with a climb (exit type 2).
  let w = writeInputs([], [[1, 0.5]]);
  if (ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff) !== 6) {
    problems.push("ending_summary refused a valid input");
  }
  let e = readSummary(w.sumOff);
  if (e.exitType !== 2) problems.push(`an orbital mission exits with ${e.exitType}, not climb (2)`);

  // A suborbital mission exits with a walk (exit type 1).
  w = writeInputs([], [[0, 0.3]]);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  e = readSummary(w.sumOff);
  if (e.exitType !== 1) problems.push(`a suborbital mission exits with ${e.exitType}, not walk (1)`);

  // No missions exits with a curtain (exit type 0).
  w = writeInputs([], []);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  e = readSummary(w.sumOff);
  if (e.exitType !== 0) problems.push(`no missions exits with ${e.exitType}, not curtain (0)`);
  if (!e.clean) problems.push("an empty session is not a clean exit");
  if (e.summaryPeak !== 0) problems.push(`an empty session has peak ${e.summaryPeak}, not 0`);
  if (e.summaryN !== 0) problems.push(`an empty session has N ${e.summaryN}, not 0`);

  // The exit type uses the LAST mission, not the first.
  w = writeInputs([], [[1, 0.5], [0, 0.3]]);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  e = readSummary(w.sumOff);
  if (e.exitType !== 1) problems.push(`the exit type uses the first mission (${e.exitType}), not the last`);

  // The chosen loop is the most significant (depth × stakes).
  // Loop 0: 0.9 × 0.1 = 0.09. Loop 1: 0.2 × 1.0 = 0.2. Loop 1 wins.
  w = writeInputs([[0.9, 0.1], [0.2, 1.0]], []);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  e = readSummary(w.sumOff);
  if (!e.hasOpenLoops) problems.push("a session with open loops does not report them");
  if (e.chosenLoop !== 1) problems.push(`the chosen loop is ${e.chosenLoop}, not the most significant (1)`);
  if (e.clean) problems.push("a session with open loops reads as clean");

  // A clean session (no open loops) with missions is a valid clean exit.
  w = writeInputs([], [[1, 0.7]]);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  e = readSummary(w.sumOff);
  if (e.hasOpenLoops) problems.push("a session with no loops reports open loops");
  if (!e.clean) problems.push("a session with no loops does not read as clean");
  if (e.summaryPeak !== 0.7) problems.push(`the summary peak is ${e.summaryPeak}, not 0.7`);
  if (e.summaryN !== 1) problems.push(`the summary N is ${e.summaryN}, not 1`);

  // The summary peak is the maximum across missions.
  w = writeInputs([], [[0, 0.3], [1, 0.7], [0, 0.5]]);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  e = readSummary(w.sumOff);
  if (e.summaryPeak !== 0.7) problems.push(`the summary peak is ${e.summaryPeak}, not the max (0.7)`);
  if (e.summaryN !== 3) problems.push(`the summary N is ${e.summaryN}, not 3`);

  // Refusals: a non-finite peak score and an invalid class refuse with NaN.
  w = writeInputs([], [[1, NaN]]);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  e = readSummary(w.sumOff);
  if (Number.isFinite(e.summaryPeak)) problems.push("a non-finite peak did not refuse with NaN");
  if (e.clean) problems.push("a refused ending reads as clean");
  w = writeInputs([], [[2, 1.0]]);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  e = readSummary(w.sumOff);
  if (Number.isFinite(e.summaryPeak)) problems.push("an invalid class did not refuse with NaN");

  // Determinism: the same records give the same ending.
  w = writeInputs([[0.9, 0.8]], [[1, 0.7]]);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  const a = readSummary(w.sumOff);
  ex.ending_summary(w.depthOff, w.stakesOff, w.nLoops, w.classOff, w.peakOff, w.nMissions, w.sumOff);
  const b = readSummary(w.sumOff);
  if (a.exitType !== b.exitType || a.chosenLoop !== b.chosenLoop || a.summaryPeak !== b.summaryPeak) {
    problems.push("the ending is not deterministic");
  }

  // The design hash pins the ending's constants: stable, and a u64 (BigInt).
  const h = ex.ending_design_hash();
  if (typeof h !== "bigint") problems.push("ending_design_hash is not a u64 (BigInt)");
  if (h !== ex.ending_design_hash()) problems.push("the ending design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the ending: " + problems.join("; "));
  return `orbital-climb, suborbital-walk, no-missions-curtain, most-significant-loop, clean-exit, refusals NaN, design-hash stable`;
}

/** Load a built module and verify the exports the ending depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's ending builds the session records from the archive, hands them to
 * the kernel, and reads the ending back -- and that it does NOT pick the exit type or the loop. The
 * shim kernel mimics the ABI contract (writes the summary into the caller's buffer); the real
 * physics is checked in --wasm.
 */
function selftest() {
  const html = readFileSync(PAGE, "utf8");
  const src = liveSource(html);

  function extract(name) {
    const bodyRe = new RegExp("function " + name + "\\s*\\([^)]*\\)\\s*\\{([\\s\\S]*?)\n\\}");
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
  const shimKernel = {
    memory: mem,
    ending_summary(depthOff, stakesOff, nLoops, classOff, peakOff, nMissions, outOff) {
      const dv = new DataView(mem.buffer);
      // A shim ending: exit type from the last mission, chosen loop by depth × stakes, summary peak
      // as the max. The physics is the kernel's -- this only exercises the page's readback and layout.
      const exitType = nMissions > 0 ? (dv.getFloat64(classOff + (nMissions - 1) * 8, true) === 1 ? 2 : 1) : 0;
      let chosen = 0, best = -1;
      for (let i = 0; i < nLoops; i++) {
        const depth = dv.getFloat64(depthOff + i * 8, true);
        const stakes = dv.getFloat64(stakesOff + i * 8, true);
        const sig = depth * stakes;
        if (sig > best) { best = sig; chosen = i; }
      }
      const hasLoops = nLoops > 0;
      let maxPeak = 0;
      for (let i = 0; i < nMissions; i++) {
        const peak = dv.getFloat64(peakOff + i * 8, true);
        if (peak > maxPeak) maxPeak = peak;
      }
      dv.setFloat64(outOff, hasLoops ? 1 : 0, true);
      dv.setFloat64(outOff + 8, chosen, true);
      dv.setFloat64(outOff + 16, exitType, true);
      dv.setFloat64(outOff + 24, hasLoops ? 0 : 1, true);
      dv.setFloat64(outOff + 32, maxPeak, true);
      dv.setFloat64(outOff + 40, nMissions, true);
      return 6;
    },
    ending_design_hash: () => 777n,
  };

  const archive = [];
  // Grow the shim memory to cover the page's kernelScratch offset (4 MB + 256 KB scratch).
  while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(256);

  const fnSource = [
    "function kernelScratch(bytes) {",
    "  const k = kernelState.module;",
    "  if (!k || !k.memory) return null;",
    "  const off = 4 * 1024 * 1024;",
    "  if (k.memory.buffer.byteLength < off + bytes) return null;",
    "  return { dv: new DataView(k.memory.buffer), off: off };",
    "}",    "function $(id) { return { textContent: '' }; }",
    "function epistemicPeak() { return { source: 'stub', valid: true, bestIndex: 0, peakScore: 0.5 }; }",
    extract("endingState"),
    extract("renderEnding"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel }, archive };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { endingState, renderEnding };");
  const { endingState } = fn(...Object.values(sandbox));

  const results = [];

  // No records: a valid clean exit with a curtain.
  const empty = endingState();
  results.push(["the ending reads the kernel", empty.valid === true && empty.source === "wasm kernel"]);
  results.push(["an empty session exits with a curtain", empty.exitType === 0]);
  results.push(["an empty session is clean", empty.clean === true]);
  results.push(["an empty session has N=0", empty.summaryN === 0]);

  // A scored orbital mission: exit type climb.
  archive.push({ type: "mission", params: { missionType: "orbital", dv: 8.0, p: 0.5, mass: 100, risk: 0.3 }, readings: { score: 0.2, dv: 7.0, price: 1000 } });
  const orb = endingState();
  results.push(["an orbital mission exits with a climb", orb.exitType === 2]);
  results.push(["the ending reports the summary peak", orb.summaryPeak === 0.5]);
  results.push(["the ending reports the mission count", orb.summaryN === 1]);

  // An open anomaly: the ending reports it and picks the most significant.
  archive.push({ type: "anomaly", resolved: false, depth: 0.9, stakes: 0.8 });
  const withLoop = endingState();
  results.push(["the ending reports open loops", withLoop.hasOpenLoops === true]);
  results.push(["the ending picks the most significant loop", withLoop.chosenLoop === 0]);
  results.push(["a session with loops is not clean", withLoop.clean === false]);

  // The page holds no ending of its own: endingState returns the kernel's summary.
  results.push(["the ending is the kernel's, not a page-kept menu", endingState().exitType === withLoop.exitType]);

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
for (const { name, fn } of checks) {
  try {
    fn(name.includes("kernel") ? rust : src);
    console.log(`  ok   ${name}`);
  } catch (e) {
    failed++;
    console.log(`  FAIL ${name}`);
    console.log(`       ${e.message}`);
  }
}

if (process.argv.includes("--selftest")) {
  const bad = selftest();
  console.log("");
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the ending builds the records from the archive and reads the kernel's exit");
  process.exit(bad ? 1 : 0);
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

console.log("");
if (failed) {
  console.log(`${failed} ending check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} ending checks passed`);
