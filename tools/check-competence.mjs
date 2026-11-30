#!/usr/bin/env node
/**
 * The gate that makes the Competence Mirror a real, kernel-verifiable debrief rather than a page-kept
 * average.
 *
 * `web/index.html` aggregates the archive's scored missions into the §2.2a debrief -- the last
 * prediction's relative error, the mean error, and the signed bias. The bible's words: "a specific,
 * numeric, personal statement of growing competence. It is not praise. It cannot be faked and it
 * cannot be ground out. It is the antidote to the felt-learning paradox, and it is also the seed of
 * Esse. It costs us nothing to compute, because we already have both curves." The gate is the bible's
 * rules made mechanical:
 *
 *   1. THE AGGREGATE IS THE KERNEL'S, NOT A PAGE-KEPT RUNNING MEAN. §2.2a -- the debrief is a
 *      statement of growing competence, and a running mean the page keeps would be exactly the
 *      simplification the Esse ledger already forbids. The page must call the kernel's mirror export
 *      and must NOT keep a running mirror mean of its own.
 *
 *   2. THE DEBRIEF IS RECOMPUTABLE FROM THE MISSION LOG. The page must build the point-prediction log
 *      from the archive (the verified replay) -- each mission's committed Δv budget (the predicted
 *      value) against the achieved Δv (the actual) -- hand it to the kernel, and read the debrief
 *      back. The page computes no error and no bias of its own.
 *
 *   3. THE MIRROR IS PROVISIONAL UNTIL N ≥ 9. §2.2a -- the bible's debrief example speaks of "your
 *      last nine predictions." A mirror from too few samples is a claim, not a measurement.
 *
 *   4. THE THREE NUMBERS ARE REPORTED. The last prediction's error, the mean error, and the signed
 *      bias -- the debrief's specific-then-personal structure.
 *
 *   5. THE BIAS CARRIES ITS SIGN. Positive reads as overestimation, negative as underestimation --
 *      the debrief's "you consistently overestimate" is the sign, and "that bias is your next lesson"
 *      is the consequence.
 *
 *   6. THE KERNEL AGGREGATE IS PROPER AND REFUSING. The mirror is a pure function of the slice,
 *      refuses with NaN on an empty or poisoned log or a zero actual, and pins its constant in a
 *      design hash.
 *
 * Usage: node tools/check-competence.mjs            (static: no browser, no wasm needed)
 *        node tools/check-competence.mjs --selftest  (extract the page's mirror, run it on a shim)
 *        node tools/check-competence.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the mirror depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/competence.rs", import.meta.url);

/** Strip comments so documentation about the mirror does not trip the checks that hunt for locals. */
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
function check(name, fn) {
  checks.push({ name, fn });
}

check("the mirror aggregate is not a page-kept running mean", (src) => {
  const mirror = fnBody(src, "competenceMirror");
  // The page must call the kernel's summary export -- the debrief is the kernel's.
  if (!mirror.includes("competence_summary")) throw new Error("competenceMirror does not call the kernel's competence_summary");
  // The page must NOT keep a running mirror mean of its own. §2.2a -- a page-side mean is the
  // simplification the Esse ledger already forbids. Catch both an assignment and a field on the
  // state object.
  if (/missionState\.mirror\s*=/.test(src)) throw new Error("the page assigns a missionState.mirror running mean -- §2.2a forbids it");
  const msObj = src.match(/const missionState\s*=\s*\{([\s\S]*?)\n\};/);
  if (msObj && /\bmirror\s*:/.test(msObj[1])) throw new Error("missionState declares a mirror field -- the page keeps an aggregate, §2.2a forbids it");
  if (/mirror\s*=\s*mirror\s*\+\s*\(/.test(mirror)) throw new Error("competenceMirror updates a running mean");
  // The summary call must be ACTIVE. A call left in the source but disabled behind `false &&` (or an
  // `if (false)` guard) never executes, so the debrief is not read even though the string is present.
  if (/false\s*&&\s*k\.competence_summary/.test(mirror)) throw new Error("competenceMirror disables the summary call with 'false &&'");
  if (/if\s*\(\s*false\s*\)\s*\{?\s*k\.competence_summary/.test(mirror)) throw new Error("competenceMirror guards the summary call behind 'if (false)'");
});

check("the debrief is recomputable from the mission log", (src) => {
  const mirror = fnBody(src, "competenceMirror");
  // The point-prediction log is built from the archive -- the verified replay -- not from a session
  // tally.
  if (!/for\s*\(const e of archive\)/.test(mirror)) throw new Error("competenceMirror does not build the log from the archive");
  if (!/e\.params\.dv/.test(mirror)) throw new Error("competenceMirror does not read each mission's committed Δv budget (the predicted value)");
  if (!/e\.readings\.dv/.test(mirror)) throw new Error("competenceMirror does not read each mission's achieved Δv (the actual)");
  // The page hands the log to the kernel's memory and reads the debrief back. It computes no error.
  if (!/competence_summary\(/.test(mirror)) throw new Error("competenceMirror does not hand the log to the kernel");
  // The page must not compute the relative error or the bias itself -- the kernel owns them.
  if (/Math\.abs\([^)]*\)\s*\/\s*Math\.abs\(/.test(mirror)) throw new Error("competenceMirror computes a relative error on the page -- the error must be the kernel's");
  if (/(predicted\s*-\s*actual)\s*\/\s*actual/.test(mirror)) throw new Error("competenceMirror computes a bias on the page -- the bias must be the kernel's");
});

check("the mirror is provisional until N ≥ 9", (src) => {
  const render = fnBody(src, "renderMirror");
  // The page reports the provisional status, and the threshold it names is 9.
  if (!/provisional/.test(render)) throw new Error("renderMirror does not report the provisional status");
  if (!/N < 9/.test(render) && !/N ≥ 9/.test(render)) throw new Error("renderMirror does not name the N ≥ 9 threshold");
});

check("the three numbers are reported", (src) => {
  const render = fnBody(src, "renderMirror");
  if (!/m-mirror-err/.test(render)) throw new Error("renderMirror does not report the last prediction's error");
  if (!/m-mirror-mean/.test(render)) throw new Error("renderMirror does not report the mean error");
  if (!/m-mirror-bias/.test(render)) throw new Error("renderMirror does not report the signed bias");
  if (!/lastError/.test(render)) throw new Error("renderMirror does not read the last error");
  if (!/meanError/.test(render)) throw new Error("renderMirror does not read the mean error");
  if (!/bias/.test(render)) throw new Error("renderMirror does not read the bias");
});

check("the bias carries its sign", (src) => {
  const render = fnBody(src, "renderMirror");
  // The debrief reads the lean from the sign: overestimate, underestimate, or balanced.
  if (!/overestimate/.test(render)) throw new Error("renderMirror does not read the overestimate sign");
  if (!/underestimate/.test(render)) throw new Error("renderMirror does not read the underestimate sign");
  // The debrief states the bias is the lesson -- the bible's "that bias is your next lesson."
  if (!/next lesson/.test(render)) throw new Error("renderMirror does not state the bias is the lesson");
});

check("the kernel aggregate is proper and refusing", (rust) => {
  // The mirror is a pure function of the slice: no hidden state, no accuracy.
  if (/accuracy/i.test(rust)) throw new Error("competence.rs computes an accuracy -- §2.2a forbids it");
  // The relative error divides by the actual (the ground truth), and the bias is signed.
  if (!/fabs\(.*actual\)/.test(rust)) throw new Error("competence.rs does not measure the error against the actual");
  if (!/(predicted\s*-\s*[\w.]+actual\s*\)\s*\/\s*[\w.]+actual)/.test(rust)) throw new Error("competence.rs does not compute a signed bias");
  // The provisional threshold is pinned at 9.
  if (!/MIRROR_PROVISIONAL_N\s*:\s*usize\s*=\s*9/.test(rust)) throw new Error("competence.rs does not pin MIRROR_PROVISIONAL_N at 9");
  // A poisoned or empty log refuses the whole mirror with NaN, never a fabricated number.
  if (!/f64::NAN/.test(rust)) throw new Error("competence.rs does not refuse with NaN");
  if (!/is_finite/.test(rust)) throw new Error("competence.rs does not validate the predictions");
  // A zero actual refuses -- a relative error against zero is a division by zero, not a measurement.
  if (!/actual\s*==\s*0\.0/.test(rust)) throw new Error("competence.rs does not refuse a zero actual");
  // The only transcendental is none: the mirror is pure arithmetic. No host sqrt/ln.
  if (/\.sqrt\(/.test(rust)) throw new Error("competence.rs uses a host .sqrt");
  if (/\.ln\(/.test(rust)) throw new Error("competence.rs uses a host .ln");
  if (!/helicity_dmath::\{[^}]*fabs/.test(rust) && !/use helicity_dmath::[^;]*fabs/.test(rust)) {
    throw new Error("competence.rs does not import fabs from helicity_dmath");
  }
});

/**
 * The exports the mirror depends on. `competence_summary` aggregates a career log written into linear
 * memory; `competence_design_hash` pins the mirror's constants. The boundary must be physical: a
 * consistent overestimate reads as overestimating with a positive bias, an underestimate reads as
 * underestimating, the mirror is provisional below N=9 and measured at N≥9, an empty or poisoned log
 * or a zero actual refuses with NaN, and the debrief is deterministic.
 */
function verifyExports(ex) {
  const need = ["competence_summary", "competence_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the mirror's buffers");

  const problems = [];
  const mem = ex.memory;
  // The wasm data segments live at the start of linear memory; the mirror's buffers are written well
  // past them. Grow the memory until OFF is comfortably in bounds rather than assuming a fixed size.
  const NEED_BYTES = 1 << 20; // 1 MiB
  while (mem.buffer.byteLength < NEED_BYTES + (1 << 20)) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OFF = NEED_BYTES;

  const writeLog = (preds) => {
    const n = preds.length;
    const predOff = OFF, actOff = OFF + n * 8, sumOff = actOff + n * 8;
    for (let i = 0; i < n; i++) {
      dv.setFloat64(predOff + i * 8, preds[i][0], true);
      dv.setFloat64(actOff + i * 8, preds[i][1], true);
    }
    return { n, predOff, actOff, sumOff };
  };

  const readSummary = (sumOff) => ({
    n: Math.round(dv.getFloat64(sumOff, true)),
    lastPredicted: dv.getFloat64(sumOff + 8, true),
    lastActual: dv.getFloat64(sumOff + 16, true),
    lastError: dv.getFloat64(sumOff + 24, true),
    meanError: dv.getFloat64(sumOff + 32, true),
    bias: dv.getFloat64(sumOff + 40, true),
    overestimates: dv.getFloat64(sumOff + 48, true) === 1,
    provisional: dv.getFloat64(sumOff + 56, true) === 1,
  });

  // A consistent overestimate: every prediction overshoots. Bias positive, reads as overestimating.
  const overshoot = Array.from({ length: 9 }, () => [110.0, 100.0]);
  let w = writeLog(overshoot);
  if (ex.competence_summary(w.predOff, w.actOff, w.n, w.sumOff) !== 8) problems.push("competence_summary refused a valid log");
  const ov = readSummary(w.sumOff);
  if (ov.n !== 9) problems.push(`overshoot N ${ov.n} != 9`);
  if (ov.overestimates !== true) problems.push("a consistent overestimate does not read as overestimating");
  if (!(ov.bias > 0)) problems.push(`a consistent overestimate has bias ${ov.bias}, not positive`);
  // The last prediction's error: |110 - 100| / 100 = 0.1.
  if (Math.abs(ov.lastError - 0.1) > 1e-12) problems.push(`overshoot last error ${ov.lastError} != 0.1`);
  // The mean error equals the last error when every prediction is identical.
  if (Math.abs(ov.meanError - ov.lastError) > 1e-12) problems.push("the mean error does not match for identical predictions");
  if (ov.provisional !== false) problems.push("N=9 is not measured");

  // A consistent underestimate: bias negative, does not read as overestimating.
  const undershoot = Array.from({ length: 9 }, () => [90.0, 100.0]);
  w = writeLog(undershoot);
  ex.competence_summary(w.predOff, w.actOff, w.n, w.sumOff);
  const us = readSummary(w.sumOff);
  if (us.overestimates !== false) problems.push("a consistent underestimate reads as overestimating");
  if (!(us.bias < 0)) problems.push(`a consistent underestimate has bias ${us.bias}, not negative`);

  // A balanced sequence: overshoot and undershoot by the same relative amount, in equal numbers.
  // Bias zero. 5 overshoots (+0.1 each) and 5 undershoots (-0.1 each) cancel to zero.
  const balanced = [
    [110.0, 100.0], [90.0, 100.0], [110.0, 100.0], [90.0, 100.0], [110.0, 100.0],
    [90.0, 100.0], [110.0, 100.0], [90.0, 100.0], [110.0, 100.0], [90.0, 100.0],
  ];
  w = writeLog(balanced);
  ex.competence_summary(w.predOff, w.actOff, w.n, w.sumOff);
  const bal = readSummary(w.sumOff);
  if (Math.abs(bal.bias) > 1e-12) problems.push(`a balanced sequence has bias ${bal.bias}, not 0`);
  if (bal.overestimates !== false) problems.push("a zero bias reads as overestimating");

  // Provisional threshold: N=8 provisional, N=9 measured.
  const at8 = Array.from({ length: 8 }, () => [42.0, 43.1]);
  w = writeLog(at8);
  ex.competence_summary(w.predOff, w.actOff, w.n, w.sumOff);
  if (readSummary(w.sumOff).provisional !== true) problems.push("N=8 is not provisional");
  const at9 = Array.from({ length: 9 }, () => [42.0, 43.1]);
  w = writeLog(at9);
  ex.competence_summary(w.predOff, w.actOff, w.n, w.sumOff);
  if (readSummary(w.sumOff).provisional !== false) problems.push("N=9 is not measured");

  // The bible's example: predicted 42.0, actual 43.1. Error |42-43.1|/43.1 ≈ 0.02552.
  w = writeLog([[42.0, 43.1]]);
  ex.competence_summary(w.predOff, w.actOff, w.n, w.sumOff);
  const bible = readSummary(w.sumOff);
  const bibleErr = Math.abs(42.0 - 43.1) / 43.1;
  if (Math.abs(bible.lastError - bibleErr) > 1e-12) problems.push(`bible last error ${bible.lastError} != ${bibleErr}`);
  const bibleBias = (42.0 - 43.1) / 43.1;
  if (Math.abs(bible.bias - bibleBias) > 1e-12) problems.push(`bible bias ${bible.bias} != ${bibleBias}`);
  if (bible.overestimates !== false) problems.push("the bible example is an underestimate, not an overestimate");

  // Refusals: an empty log, a poisoned prediction, and a zero actual refuse with NaN.
  w = writeLog([]);
  ex.competence_summary(w.predOff, w.actOff, 0, w.sumOff);
  if (Number.isFinite(readSummary(w.sumOff).meanError)) problems.push("an empty log did not refuse with NaN");
  w = writeLog([[NaN, 43.1]]);
  ex.competence_summary(w.predOff, w.actOff, 1, w.sumOff);
  if (Number.isFinite(readSummary(w.sumOff).meanError)) problems.push("a poisoned prediction did not refuse with NaN");
  w = writeLog([[42.0, 0.0]]);
  ex.competence_summary(w.predOff, w.actOff, 1, w.sumOff);
  if (Number.isFinite(readSummary(w.sumOff).meanError)) problems.push("a zero actual did not refuse with NaN");

  // Determinism: the same log gives the same debrief.
  w = writeLog(overshoot);
  ex.competence_summary(w.predOff, w.actOff, w.n, w.sumOff);
  const a = readSummary(w.sumOff);
  ex.competence_summary(w.predOff, w.actOff, w.n, w.sumOff);
  const b = readSummary(w.sumOff);
  if (a.bias !== b.bias || a.meanError !== b.meanError) problems.push("the debrief is not deterministic");

  // The design hash pins the mirror's constant: stable, and a u64 (BigInt).
  const h = ex.competence_design_hash();
  if (typeof h !== "bigint") problems.push("competence_design_hash is not a u64 (BigInt)");
  if (h !== ex.competence_design_hash()) problems.push("the competence design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the mirror: " + problems.join("; "));
  return `overshoot reads as overestimating, undershoot as underestimating, provisional-until-9, refusals NaN, design-hash stable`;
}

/** Load a built module and verify the exports the mirror depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's mirror builds the log from the archive, hands it to the kernel, and
 * reads the debrief back -- and that it does NOT keep a running mean. The shim kernel mimics the ABI
 * contract (writes the summary into the caller's buffer); the real physics is checked in --wasm.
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

  // A shim wasm memory + kernel. The shim writes a summary into the caller's buffer exactly as the
  // ABI contract specifies, so the page's readback and layout are exercised. The physics itself is
  // the kernel's, checked in --wasm.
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
    competence_summary(predOff, actOff, n, outOff) {
      const dv = new DataView(mem.buffer);
      // A shim aggregate: last prediction echoed, error and bias computed in JS from the written
      // log. The physics is the kernel's -- this only exercises the page's readback and layout.
      const preds = [];
      for (let i = 0; i < n; i++) preds.push([dv.getFloat64(predOff + i * 8, true), dv.getFloat64(actOff + i * 8, true)]);
      const last = preds.length ? preds[preds.length - 1] : [NaN, NaN];
      const lastError = last[1] !== 0 ? Math.abs(last[0] - last[1]) / Math.abs(last[1]) : NaN;
      const meanError = preds.length ? preds.reduce((s, [p, a]) => s + (a !== 0 ? Math.abs(p - a) / Math.abs(a) : NaN), 0) / preds.length : NaN;
      const bias = preds.length ? preds.reduce((s, [p, a]) => s + (a !== 0 ? (p - a) / a : NaN), 0) / preds.length : NaN;
      const over = Number.isFinite(bias) && bias > 0;
      const prov = preds.length < 9 ? 1 : 0;
      dv.setFloat64(outOff, preds.length, true);
      dv.setFloat64(outOff + 8, last[0], true);
      dv.setFloat64(outOff + 16, last[1], true);
      dv.setFloat64(outOff + 24, lastError, true);
      dv.setFloat64(outOff + 32, meanError, true);
      dv.setFloat64(outOff + 40, bias, true);
      dv.setFloat64(outOff + 48, over ? 1 : 0, true);
      dv.setFloat64(outOff + 56, prov, true);
      return 8;
    },
    competence_design_hash: () => 999n,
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
    extract("competenceMirror"),
    extract("renderMirror"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel }, archive };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { competenceMirror, renderMirror };");
  const { competenceMirror } = fn(...Object.values(sandbox));

  const results = [];

  // No scored missions: the mirror is valid but empty (N=0).
  const empty = competenceMirror();
  results.push(["the mirror reads the kernel", empty.valid === true && empty.source === "wasm kernel"]);
  results.push(["an empty log gives N=0", empty.n === 0]);

  // Two scored missions in the archive: the mirror builds the log from them and reads N=2.
  archive.push(
    { type: "mission", params: { dv: 7.8, p: 0.8 }, readings: { dv: 8.0, score: 0.2 } },
    { type: "mission", params: { dv: 9.0, p: 0.6 }, readings: { dv: 7.0, score: 0.5 } },
  );
  const m = competenceMirror();
  results.push(["the mirror builds the log from the archive", m.n === 2]);
  results.push(["the mirror reads the debrief back", Number.isFinite(m.meanError)]);
  results.push(["the mirror reports the bias", Number.isFinite(m.bias)]);
  results.push(["the mirror reports the last prediction", m.lastPredicted === 9.0 && m.lastActual === 7.0]);
  results.push(["the mirror reports provisional status", m.provisional === true]);

  // The page holds no mirror aggregate of its own: competenceMirror returns the kernel's debrief, not
  // a value accumulated across calls.
  results.push(["the mirror is the kernel's, not a page-kept mean", competenceMirror().bias === m.bias]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the mirror builds the log from the archive and reads the kernel's debrief");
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
  console.log(`${failed} competence check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} competence checks passed`);
