#!/usr/bin/env node
/**
 * The gate that makes the Epistemic Peak a real, kernel-verifiable session-ending detector rather than
 * a page-kept score.
 *
 * `web/index.html` aggregates the archive's scored missions into the §9.5 peak score -- the session's
 * sharpest moment, detected by `|δ|/σ × convergence × stakes × novelty`, and the golden-hour lighting
 * parameter that fires the ending choreography. The bible's words: "the ending is not authored
 * content; it is a reaction to a measured property of the player's own session. It cannot be
 * exploited (it fires on real δ), it cannot be repeated for reward (novelty decays), and it turns the
 * peak–end rule from a thing we hope for into a thing we schedule." The gate is the bible's rules
 * made mechanical:
 *
 *   1. THE PEAK IS THE KERNEL'S, NOT A PAGE-KEPT SCORE. §9.5 -- the ending is a reaction to a
 *      measured property, and a score the page keeps would be exactly the kind of page-side
 *      aggregation every other module forbids. The page must call the kernel's peak export and must
 *      NOT keep a running peak score of its own.
 *
 *   2. THE PEAK IS RECOMPUTABLE FROM THE MISSION LOG. The page must build the session's sample log
 *      from the archive (the verified replay) -- each mission's predicted Δv budget against the
 *      achieved Δv, the stated uncertainty, the stakes, and the divergence class -- hand it to the
 *      kernel, and read the peak back. The page computes no score and no lighting parameter of its
 *      own.
 *
 *   3. THE PEAK IS PROVISIONAL UNTIL N ≥ 5. §9.5 -- a peak from too few samples is a claim, not a
 *      measurement of the session's best moment.
 *
 *   4. THE FOUR FACTORS ARE REPORTED. The surprise, convergence, stakes, and novelty factors of the
 *      session's best moment, plus the peak score and the golden-hour state.
 *
 *   5. THE GOLDEN HOUR FIRES AT THE THRESHOLD. The golden-hour parameter is full amber when the peak
 *      crosses the threshold, zero when it does not, and `threshold_crossed` matches.
 *
 *   6. THE KERNEL AGGREGATE IS PROPER AND REFUSING. The peak is a pure function of the slice,
 *      refuses with NaN on an empty or poisoned batch or a zero uncertainty, and pins its constants
 *      in a design hash.
 *
 * Usage: node tools/check-epistemic.mjs            (static: no browser, no wasm needed)
 *        node tools/check-epistemic.mjs --selftest  (extract the page's peak, run it on a shim)
 *        node tools/check-epistemic.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the peak depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/epistemic.rs", import.meta.url);

/** Strip comments so documentation about the peak does not trip the checks that hunt for locals. */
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

check("the peak score is not a page-kept running score", (src) => {
  const peak = fnBody(src, "epistemicPeak");
  // The page must call the kernel's summary export -- the peak is the kernel's.
  if (!peak.includes("epistemic_summary")) throw new Error("epistemicPeak does not call the kernel's epistemic_summary");
  // The page must NOT keep a running peak score of its own. §9.5 -- a page-side score is the
  // simplification every other module forbids. Catch both an assignment and a field on the state
  // object.
  if (/missionState\.peak\s*=/.test(src)) throw new Error("the page assigns a missionState.peak running score -- §9.5 forbids it");
  if (/peakScore\s*=\s*peakScore\s*\+\s*\(/.test(peak)) throw new Error("epistemicPeak updates a running score");
  // The summary call must be ACTIVE. A call left in the source but disabled behind `false &&` (or an
  // `if (false)` guard) never executes, so the peak is not read even though the string is present.
  if (/false\s*&&\s*k\.epistemic_summary/.test(peak)) throw new Error("epistemicPeak disables the summary call with 'false &&'");
  if (/if\s*\(\s*false\s*\)\s*\{?\s*k\.epistemic_summary/.test(peak)) throw new Error("epistemicPeak guards the summary call behind 'if (false)'");
});

check("the peak is recomputable from the mission log", (src) => {
  const peak = fnBody(src, "epistemicPeak");
  // The sample log is built from the archive -- the verified replay -- not from a session tally.
  if (!/for\s*\(const e of archive\)/.test(peak)) throw new Error("epistemicPeak does not build the log from the archive");
  if (!/e\.params\.dv/.test(peak)) throw new Error("epistemicPeak does not read each mission's committed Δv budget (the predicted value)");
  if (!/e\.readings\.dv/.test(peak)) throw new Error("epistemicPeak does not read each mission's achieved Δv (the actual)");
  // The page hands the log to the kernel's memory and reads the peak back. It computes no score.
  if (!/epistemic_summary\(/.test(peak)) throw new Error("epistemicPeak does not hand the log to the kernel");
  // The page must not compute the peak score, the surprise, or the golden-hour parameter itself --
  // the kernel owns them.
  if (/Math\.abs\([^)]*\)\s*\/\s*\w+\.uncertainty/.test(peak)) throw new Error("epistemicPeak computes a surprise on the page -- the surprise must be the kernel's");
  if (/peakScore\s*=\s*surprise\s*\*\s*convergence/.test(peak)) throw new Error("epistemicPeak computes a peak score on the page -- the score must be the kernel's");
});

check("the peak is provisional until N ≥ 5", (src) => {
  const render = fnBody(src, "renderPeak");
  // The page reports the provisional status, and the threshold it names is 5.
  if (!/provisional/.test(render)) throw new Error("renderPeak does not report the provisional status");
  if (!/N < 5/.test(render) && !/N ≥ 5/.test(render)) throw new Error("renderPeak does not name the N ≥ 5 threshold");
});

check("the four factors are reported", (src) => {
  const render = fnBody(src, "renderPeak");
  if (!/m-peak-surprise/.test(render)) throw new Error("renderPeak does not report the surprise factor");
  if (!/m-peak-convergence/.test(render)) throw new Error("renderPeak does not report the convergence factor");
  if (!/m-peak-stakes/.test(render)) throw new Error("renderPeak does not report the stakes factor");
  if (!/m-peak-novelty/.test(render)) throw new Error("renderPeak does not report the novelty factor");
  if (!/surprise/.test(render)) throw new Error("renderPeak does not read the surprise factor");
  if (!/convergence/.test(render)) throw new Error("renderPeak does not read the convergence factor");
  if (!/stakes/.test(render)) throw new Error("renderPeak does not read the stakes factor");
  if (!/novelty/.test(render)) throw new Error("renderPeak does not read the novelty factor");
});

check("the golden hour fires at the threshold", (src) => {
  const render = fnBody(src, "renderPeak");
  // The golden-hour row reflects the threshold state: amber when crossed, clear when not.
  if (!/golden/i.test(render)) throw new Error("renderPeak does not report the golden-hour state");
  if (!/threshold/i.test(render)) throw new Error("renderPeak does not name the threshold");
  if (!/thresholdCrossed/.test(render)) throw new Error("renderPeak does not read the threshold-crossed flag");
});

check("the kernel aggregate is proper and refusing", (rust) => {
  // The peak is a pure function of the slice: no hidden state, no accuracy.
  if (/accuracy/i.test(rust)) throw new Error("epistemic.rs computes an accuracy -- §9.5 forbids it");
  // The four factors are the bible's: surprise is |δ|/σ, convergence is clamped, stakes is the
  // product, novelty decays on repeat.
  if (!/delta\s*\/\s*s\.uncertainty/.test(rust) || !/fabs\(s\.predicted - s\.actual\)/.test(rust)) {
    throw new Error("epistemic.rs does not compute the surprise as |δ| / σ");
  }
  if (!/s\.mass\s*\*\s*s\.energy\s*\*\s*s\.irreversibility/.test(rust)) {
    throw new Error("epistemic.rs does not compute the stakes as mass × energy × irreversibility");
  }
  if (!/NOVELTY_DECAY/.test(rust)) throw new Error("epistemic.rs does not apply the novelty decay");
  // The provisional threshold is pinned at 5.
  if (!/PEAK_PROVISIONAL_N\s*:\s*usize\s*=\s*5/.test(rust)) throw new Error("epistemic.rs does not pin PEAK_PROVISIONAL_N at 5");
  // The threshold constant is pinned.
  if (!/PEAK_THRESHOLD\s*:\s*f64/.test(rust)) throw new Error("epistemic.rs does not pin PEAK_THRESHOLD");
  // A poisoned or empty batch refuses the whole peak with NaN, never a fabricated number.
  if (!/f64::NAN/.test(rust)) throw new Error("epistemic.rs does not refuse with NaN");
  if (!/is_finite/.test(rust)) throw new Error("epistemic.rs does not validate the samples");
  // A zero uncertainty refuses -- a surprise against zero uncertainty is a division by zero.
  if (!/uncertainty\s*==\s*0\.0/.test(rust)) throw new Error("epistemic.rs does not refuse a zero uncertainty");
  // The golden-hour parameter is the pinned constant when crossed, zero when not.
  if (!/GOLDEN_HOUR_FULL/.test(rust)) throw new Error("epistemic.rs does not reference the golden-hour full value");
  // The only transcendental is none: the peak is pure arithmetic and a short power loop.
  if (/\.sqrt\(/.test(rust)) throw new Error("epistemic.rs uses a host .sqrt");
  if (/\.ln\(/.test(rust)) throw new Error("epistemic.rs uses a host .ln");
  if (!/helicity_dmath::\{[^}]*fabs/.test(rust) && !/use helicity_dmath::[^;]*fabs/.test(rust)) {
    throw new Error("epistemic.rs does not import fabs from helicity_dmath");
  }
});

/**
 * The exports the peak depends on. `epistemic_summary` aggregates a session's sample log written into
 * linear memory; `epistemic_design_hash` pins the peak's constants. The boundary must be physical: a
 * high-stakes surprise on a first-sighting divergence crosses the threshold and fires the golden hour,
 * a low-stakes routine mission does not, the peak is provisional below N=5 and measured at N≥5, an
 * empty or poisoned batch or a zero uncertainty refuses with NaN, and the peak is deterministic.
 */
function verifyExports(ex) {
  const need = ["epistemic_summary", "epistemic_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the peak's buffers");

  const problems = [];
  const mem = ex.memory;
  // The wasm data segments live at the start of linear memory; the peak's buffers are written well
  // past them. Grow the memory until OFF is comfortably in bounds rather than assuming a fixed size.
  const NEED_BYTES = 1 << 20; // 1 MiB
  while (mem.buffer.byteLength < NEED_BYTES + (1 << 20)) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OFF = NEED_BYTES;

  // Write n samples into the seven field arrays. Returns the offsets and the summary offset.
  const writeSamples = (samples) => {
    const n = samples.length;
    const predOff = OFF, actOff = OFF + n * 8, uncOff = actOff + n * 8;
    const massOff = uncOff + n * 8, energyOff = massOff + n * 8, irrOff = energyOff + n * 8;
    const classOff = irrOff + n * 8, sumOff = classOff + n * 8;
    for (let i = 0; i < n; i++) {
      dv.setFloat64(predOff + i * 8, samples[i][0], true);
      dv.setFloat64(actOff + i * 8, samples[i][1], true);
      dv.setFloat64(uncOff + i * 8, samples[i][2], true);
      dv.setFloat64(massOff + i * 8, samples[i][3], true);
      dv.setFloat64(energyOff + i * 8, samples[i][4], true);
      dv.setFloat64(irrOff + i * 8, samples[i][5], true);
      dv.setFloat64(classOff + i * 8, samples[i][6], true);
    }
    return { n, predOff, actOff, uncOff, massOff, energyOff, irrOff, classOff, sumOff };
  };

  const readSummary = (sumOff) => ({
    n: Math.round(dv.getFloat64(sumOff, true)),
    peakScore: dv.getFloat64(sumOff + 8, true),
    bestIndex: Math.round(dv.getFloat64(sumOff + 16, true)),
    surprise: dv.getFloat64(sumOff + 24, true),
    convergence: dv.getFloat64(sumOff + 32, true),
    stakes: dv.getFloat64(sumOff + 40, true),
    novelty: dv.getFloat64(sumOff + 48, true),
    goldenHour: dv.getFloat64(sumOff + 56, true),
    thresholdCrossed: dv.getFloat64(sumOff + 64, true) === 1,
    provisional: dv.getFloat64(sumOff + 72, true) === 1,
  });

  // A high-stakes surprise on a first-sighting divergence: crosses the threshold, fires the golden
  // hour. predicted 10, actual 11, σ = 0.5 (surprise = 2.0), convergence = 1 - 1.0/1.5 = 0.333,
  // stakes = 100 * 1e6 * 0.5 = 5e7, novelty = 1.0. Score = 2.0 * 0.333 * 5e7 = 3.33e7 — well above
  // the threshold of 1.0.
  const highStake = [[10.0, 11.0, 0.5, 100.0, 1e6, 0.5, 0]];
  let w = writeSamples(highStake);
  if (ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, w.n, w.sumOff) !== 10) {
    problems.push("epistemic_summary refused a valid batch");
  }
  const hs = readSummary(w.sumOff);
  if (hs.n !== 1) problems.push(`high-stake N ${hs.n} != 1`);
  if (!(hs.peakScore > 1.0)) problems.push(`high-stake peak score ${hs.peakScore} is not above the threshold`);
  if (hs.thresholdCrossed !== true) problems.push("a high-stake surprise does not cross the threshold");
  if (Math.abs(hs.goldenHour - 1.0) > 1e-12) problems.push(`golden hour ${hs.goldenHour} is not full amber when crossed`);
  if (Math.abs(hs.surprise - 2.0) > 1e-12) problems.push(`high-stake surprise ${hs.surprise} != 2.0`);
  if (Math.abs(hs.stakes - 5e7) > 1e-6) problems.push(`high-stake stakes ${hs.stakes} != 5e7`);
  if (Math.abs(hs.novelty - 1.0) > 1e-12) problems.push(`high-stake novelty ${hs.novelty} != 1.0 (first sighting)`);

  // A low-stakes routine mission: zero stakes, so the score is zero and the golden hour does not fire.
  const lowStake = [[42.0, 43.0, 1.0, 1.0, 1.0, 0.0, 0]];
  w = writeSamples(lowStake);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, w.n, w.sumOff);
  const ls = readSummary(w.sumOff);
  if (ls.thresholdCrossed !== false) problems.push("a low-stake routine mission crosses the threshold");
  if (Math.abs(ls.goldenHour - 0.0) > 1e-12) problems.push(`golden hour ${ls.goldenHour} is not zero when not crossed`);

  // Novelty decay: three samples, same divergence class. The first gets novelty 1.0, the second
  // 0.5, the third 0.25. The first is the best (identical factors, highest novelty).
  const repeat = [
    [42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 3],
    [42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 3],
    [42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 3],
  ];
  w = writeSamples(repeat);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, w.n, w.sumOff);
  const rp = readSummary(w.sumOff);
  if (rp.bestIndex !== 0) problems.push(`the first sighting must be the best, got index ${rp.bestIndex}`);
  if (Math.abs(rp.novelty - 1.0) > 1e-12) problems.push(`the best novelty ${rp.novelty} != 1.0 (first sighting)`);

  // A different divergence class does not decay novelty: the second sample has higher stakes and a
  // different class, so it wins with full novelty.
  const differentClass = [
    [42.0, 43.0, 1.0, 10.0, 1e5, 0.5, 0],
    [42.0, 43.0, 1.0, 100.0, 1e6, 0.5, 1],
  ];
  w = writeSamples(differentClass);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, w.n, w.sumOff);
  const dc = readSummary(w.sumOff);
  if (dc.bestIndex !== 1) problems.push("the higher-stakes sample must win when classes differ");
  if (Math.abs(dc.novelty - 1.0) > 1e-12) problems.push("a different divergence class must not decay novelty");

  // Provisional threshold: N=4 provisional, N=5 measured.
  const at4 = Array.from({ length: 4 }, (_, i) => [42.0, 43.0, 1.0, 100.0, 1e6, 0.5, i]);
  w = writeSamples(at4);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, w.n, w.sumOff);
  if (readSummary(w.sumOff).provisional !== true) problems.push("N=4 is not provisional");
  const at5 = Array.from({ length: 5 }, (_, i) => [42.0, 43.0, 1.0, 100.0, 1e6, 0.5, i]);
  w = writeSamples(at5);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, w.n, w.sumOff);
  if (readSummary(w.sumOff).provisional !== false) problems.push("N=5 is not measured");

  // Refusals: an empty batch, a poisoned sample, and a zero uncertainty refuse with NaN.
  w = writeSamples([]);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, 0, w.sumOff);
  if (Number.isFinite(readSummary(w.sumOff).peakScore)) problems.push("an empty batch did not refuse with NaN");
  w = writeSamples([[NaN, 43.0, 1.0, 100.0, 1e6, 0.5, 0]]);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, 1, w.sumOff);
  if (Number.isFinite(readSummary(w.sumOff).peakScore)) problems.push("a poisoned sample did not refuse with NaN");
  w = writeSamples([[42.0, 43.0, 0.0, 100.0, 1e6, 0.5, 0]]);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, 1, w.sumOff);
  if (Number.isFinite(readSummary(w.sumOff).peakScore)) problems.push("a zero uncertainty did not refuse with NaN");

  // Determinism: the same samples give the same peak.
  w = writeSamples(highStake);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, w.n, w.sumOff);
  const a = readSummary(w.sumOff);
  ex.epistemic_summary(w.predOff, w.actOff, w.uncOff, w.massOff, w.energyOff, w.irrOff, w.classOff, w.n, w.sumOff);
  const b = readSummary(w.sumOff);
  if (a.peakScore !== b.peakScore || a.surprise !== b.surprise) problems.push("the peak is not deterministic");

  // The design hash pins the peak's constants: stable, and a u64 (BigInt).
  const h = ex.epistemic_design_hash();
  if (typeof h !== "bigint") problems.push("epistemic_design_hash is not a u64 (BigInt)");
  if (h !== ex.epistemic_design_hash()) problems.push("the epistemic design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the peak: " + problems.join("; "));
  return `high-stake crosses the threshold and fires the golden hour, low-stake does not, novelty decays on repeat, provisional-until-5, refusals NaN, design-hash stable`;
}

/** Load a built module and verify the exports the peak depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's peak builds the session log from the archive, hands it to the
 * kernel, and reads the peak back -- and that it does NOT keep a running score. The shim kernel
 * mimics the ABI contract (writes the summary into the caller's buffer); the real physics is checked
 * in --wasm.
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
    epistemic_summary(predOff, actOff, uncOff, massOff, energyOff, irrOff, classOff, n, outOff) {
      const dv = new DataView(mem.buffer);
      // A shim aggregate: peak score computed in JS from the written samples. The physics is the
      // kernel's -- this only exercises the page's readback and layout.
      const samples = [];
      for (let i = 0; i < n; i++) {
        samples.push([
          dv.getFloat64(predOff + i * 8, true),
          dv.getFloat64(actOff + i * 8, true),
          dv.getFloat64(uncOff + i * 8, true),
          dv.getFloat64(massOff + i * 8, true),
          dv.getFloat64(energyOff + i * 8, true),
          dv.getFloat64(irrOff + i * 8, true),
          dv.getFloat64(classOff + i * 8, true),
        ]);
      }
      let peakScore = NaN, bestIndex = 0, surprise = NaN, convergence = NaN, stakes = NaN, novelty = NaN;
      if (n > 0) {
        let best = -1;
        for (let i = 0; i < n; i++) {
          const [pred, act, unc, mass, energy, irr, cls] = samples[i];
          if (!Number.isFinite(pred) || !Number.isFinite(act) || !Number.isFinite(unc) || unc === 0) continue;
          const delta = Math.abs(pred - act);
          const s = delta / unc;
          const c = Math.max(0, 1 - delta / (3 * unc));
          const st = mass * energy * irr;
          let reps = 0;
          for (let j = 0; j < i; j++) if (samples[j][6] === cls) reps++;
          let nov = 1;
          for (let r = 0; r < reps; r++) nov *= 0.5;
          const score = s * c * st * nov;
          if (score > best) { best = score; bestIndex = i; surprise = s; convergence = c; stakes = st; novelty = nov; peakScore = score; }
        }
      }
      const golden = peakScore >= 1.0 ? 1.0 : 0.0;
      dv.setFloat64(outOff, n, true);
      dv.setFloat64(outOff + 8, peakScore, true);
      dv.setFloat64(outOff + 16, bestIndex, true);
      dv.setFloat64(outOff + 24, surprise, true);
      dv.setFloat64(outOff + 32, convergence, true);
      dv.setFloat64(outOff + 40, stakes, true);
      dv.setFloat64(outOff + 48, novelty, true);
      dv.setFloat64(outOff + 56, golden, true);
      dv.setFloat64(outOff + 64, peakScore >= 1.0 ? 1 : 0, true);
      dv.setFloat64(outOff + 72, n < 5 ? 1 : 0, true);
      return 10;
    },
    epistemic_design_hash: () => 888n,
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
    extract("epistemicPeak"),
    extract("renderPeak"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel }, archive };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { epistemicPeak, renderPeak };");
  const { epistemicPeak } = fn(...Object.values(sandbox));

  const results = [];

  // No scored missions: the peak is valid but empty (N=0).
  const empty = epistemicPeak();
  results.push(["the peak reads the kernel", empty.valid === true && empty.source === "wasm kernel"]);
  results.push(["an empty log gives N=0", empty.n === 0]);

  // Two scored missions in the archive: the peak builds the log from them and reads N=2.
  archive.push(
    { type: "mission", params: { dv: 7.8, mass: 500, risk: 0, p: 0.8 }, readings: { dv: 8.0, score: 0.2, price: 100000 } },
    { type: "mission", params: { dv: 9.0, mass: 500, risk: 0, p: 0.6 }, readings: { dv: 7.0, score: 0.5, price: 120000 } },
  );
  const p = epistemicPeak();
  results.push(["the peak builds the log from the archive", p.n === 2]);
  results.push(["the peak reads the summary back", Number.isFinite(p.peakScore)]);
  results.push(["the peak reports the surprise", Number.isFinite(p.surprise)]);
  results.push(["the peak reports the stakes", Number.isFinite(p.stakes)]);
  results.push(["the peak reports the novelty", Number.isFinite(p.novelty)]);
  results.push(["the peak reports provisional status", p.provisional === true]);

  // The page holds no peak score of its own: epistemicPeak returns the kernel's summary, not a value
  // accumulated across calls.
  results.push(["the peak is the kernel's, not a page-kept score", epistemicPeak().peakScore === p.peakScore]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the peak builds the log from the archive and reads the kernel's summary");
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
  console.log(`${failed} epistemic check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} epistemic checks passed`);
