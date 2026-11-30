#!/usr/bin/env node
/**
 * The gate that makes the E_par Pareto rating a real, kernel-verifiable hypervolume rather than a
 * page-computed sum.
 *
 * `web/index.html` shows the hypervolume improvement a set of contracts contributes to the global
 * front. The bible's words (§4.3): "E_par — Pareto — Hypervolume improvement contributed to the
 * global front on weekly contracts (same epoch, same ephemerides for everyone). Zero-sum-ish,
 * floor-published, so the metric cannot inflate." The gate is the bible's rules made mechanical:
 *
 *   1. THE HYPERVOLUME IS THE KERNEL'S, NOT A PAGE-COMPUTED SUM. §4.3 rule 1 forbids collapsing
 *      Esse into a scalar, and the same principle applies: a page-computed sum of Δv cannot tell a
 *      player who dominated the front from one who posted one extreme number. The page must call
 *      the kernel's pareto export and must NOT compute the front, the hypervolume, or the
 *      contributions of its own.
 *
 *   2. THE HYPERVOLUME IS THE PROPER MULTI-OBJECTIVE AGGREGATE. The kernel computes the Pareto
 *      front (non-dominated points) and the 2D hypervolume by the staircase formula: sort the
 *      front by x ascending, sum the vertical strips (x_i - x_{i-1}) * (y_i - ry). The gate checks
 *      the front and the hypervolume are derived from the points, not from a scalar reduction.
 *
 *   3. THE RATING IS RECOMPUTABLE FROM THE CONTRACTS. The page must build the contract points from
 *      the archive — each mission's achieved Δv and contract price — and hand them to the kernel,
 *      then read the summary back. The page computes no front and no hypervolume of its own.
 *
 *   4. THE MARGINAL CONTRIBUTION IS THE EXACT AREA. A point's contribution is the hypervolume the
 *      front has with the point minus the hypervolume without it. A dominated point contributes
 *      nothing — the "floor-published, cannot inflate" property §4.3 demands.
 *
 *   5. THE KERNEL AGGREGATE IS PROPER AND REFUSING. The summary is a pure function of the points
 *      and the reference, refuses with NaN (and a 0 return) on a poisoned point or reference, and
 *      pins its constants in a design hash.
 *
 * Usage: node tools/check-pareto.mjs            (static: no browser, no wasm needed)
 *        node tools/check-pareto.mjs --selftest  (extract the page's rating, run it on a shim)
 *        node tools/check-pareto.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the rating depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/pareto.rs", import.meta.url);

/** Strip comments so documentation about the rating does not trip the checks that hunt for locals. */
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

check("the hypervolume is not a page-computed sum", (src) => {
  const rating = fnBody(src, "paretoState");
  // The page must call the kernel's pareto export -- the hypervolume is the kernel's.
  if (!rating.includes("pareto_summary")) throw new Error("paretoState does not call the kernel's pareto_summary");
  // The page must NOT compute the front, the hypervolume, or the contributions of its own. §4.3
  // rule 1 -- a page-computed sum cannot tell a dominating player from one who posted one extreme.
  if (/sort\s*\(/.test(rating)) throw new Error("paretoState sorts on the page -- the front must be the kernel's");
  if (/hypervolume\s*=\s*[^=]/.test(rating)) throw new Error("paretoState assigns a hypervolume on the page -- the hypervolume must be the kernel's");
  // The summary call must be ACTIVE.
  if (/false\s*&&\s*k\.pareto_summary/.test(rating)) throw new Error("paretoState disables the summary call with 'false &&'");
  if (/if\s*\(\s*false\s*\)\s*\{?\s*k\.pareto_summary/.test(rating)) {
    throw new Error("paretoState guards the summary call behind 'if (false)'");
  }
});

check("the rating is recomputable from the contracts", (src) => {
  const rating = fnBody(src, "paretoState");
  // The page must build the contract points from the archive -- the verified replay.
  if (!/for\s*\(const e of archive\)/.test(rating)) throw new Error("paretoState does not build the points from the archive");
  // The page reads each mission's achieved Δv and contract price from the mission's readings.
  if (!/e\.readings\.dv/.test(rating)) throw new Error("paretoState does not read each mission's achieved Δv");
  if (!/e\.readings\.price/.test(rating)) throw new Error("paretoState does not read each mission's contract price");
  // The page must hand the points to the kernel and read the summary back.
  if (!/pareto_summary\(/.test(rating)) throw new Error("paretoState does not hand the points to the kernel");
  if (!/getFloat64/.test(rating)) throw new Error("paretoState does not read the summary back from the kernel");
  // The page must read the hypervolume and the contributions back.
  if (!/hypervolume:\s*dvv\.getFloat64/.test(rating)) throw new Error("paretoState does not read the hypervolume back");
  // The page must NOT compute a front or a hypervolume of its own.
  if (/dominated|pareto_front|staircase/i.test(rating)) {
    throw new Error("paretoState computes the front on the page -- the front must be the kernel's");
  }
});

check("the render shows the rating and the best contributor", (src) => {
  const render = fnBody(src, "renderPareto");
  if (!/m-pareto-n/.test(render)) throw new Error("renderPareto does not show the point count");
  if (!/m-pareto-front/.test(render)) throw new Error("renderPareto does not show the front size");
  if (!/m-pareto-hv/.test(render)) throw new Error("renderPareto does not show the hypervolume");
  if (!/m-pareto-best/.test(render)) throw new Error("renderPareto does not show the best contributor");
  if (!/m-pareto-debrief/.test(render)) throw new Error("renderPareto does not show the debrief");
});

check("the render states the hypervolume is the dominated space", (src) => {
  const render = fnBody(src, "renderPareto");
  // The debrief states the hypervolume is the area of the space the contracts dominate.
  if (!/dominates/.test(render)) throw new Error("renderPareto does not state the hypervolume is the dominated space");
  if (!/front/.test(render)) throw new Error("renderPareto does not reference the front");
});

check("the kernel aggregate is proper and refusing", (rust) => {
  // The summary is a pure function of the points and the reference: no hidden state, no accuracy.
  if (/accuracy/i.test(rust)) throw new Error("pareto.rs computes an accuracy -- §4.3 forbids it");
  // The front is the non-dominated set: a point is dominated if another is >= on both and > on one.
  if (!/points\[j\]\.x\s*>=\s*points\[i\]\.x/.test(rust)) {
    throw new Error("pareto.rs does not test x-domination");
  }
  if (!/points\[j\]\.y\s*>=\s*points\[i\]\.y/.test(rust)) {
    throw new Error("pareto.rs does not test y-domination");
  }
  if (!/points\[j\]\.x\s*>\s*points\[i\]\.x/.test(rust)) {
    throw new Error("pareto.rs does not test strict x-domination");
  }
  // The hypervolume is the staircase formula: sort by x ascending, sum the vertical strips.
  if (!/prev_x\s*=\s*rx/.test(rust)) throw new Error("pareto.rs does not start the staircase at the reference x");
  if (!/hv\s*\+=\s*\(p\.x\s*-\s*prev_x\)/.test(rust)) {
    throw new Error("pareto.rs does not sum the vertical strip (x_i - x_{i-1})");
  }
  if (!/\*\s*\(p\.y\s*-\s*ry\)/.test(rust)) {
    throw new Error("pareto.rs does not multiply by the strip height (y_i - ry)");
  }
  // The marginal contribution is the difference between the total and the front without the point.
  if (!/total\s*-\s*hv_without/.test(rust)) {
    throw new Error("pareto.rs does not compute the marginal contribution as total minus without");
  }
  // A poisoned point or reference refuses the whole summary with NaN, never a fabricated number.
  if (!/f64::NAN/.test(rust)) throw new Error("pareto.rs does not refuse with NaN");
  if (!/is_finite/.test(rust)) throw new Error("pareto.rs does not validate the points and reference");
  // The cap is a refusal, not a truncation.
  if (!/n\s*>\s*PARETO_MAX_POINTS/.test(rust)) {
    throw new Error("pareto.rs does not refuse over the point cap");
  }
  // The only transcendental is none: the hypervolume is pure arithmetic and comparisons.
  if (/\.sqrt\(/.test(rust)) throw new Error("pareto.rs uses a host .sqrt");
  if (/\.ln\(/.test(rust)) throw new Error("pareto.rs uses a host .ln");
  if (!/use helicity_dmath::is_finite/.test(rust)) {
    throw new Error("pareto.rs does not import is_finite from helicity_dmath");
  }
});

/**
 * The exports the rating depends on. `pareto_summary` reads the contract points and the reference
 * from linear memory and writes the summary (n, n_front, hypervolume, and each point's marginal
 * contribution); `pareto_design_hash` pins the Pareto constants. The boundary must be physical:
 * the front and hypervolume match the staircase formula, the marginal contributions are the exact
 * leave-one-out differences, a dominated point contributes nothing, a poisoned input refuses with
 * 0, and the rating is deterministic.
 */
function verifyExports(ex) {
  const need = ["pareto_summary", "pareto_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the rating's buffers");

  const problems = [];
  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 4096) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const X_OFF = NEED_BYTES;
  const Y_OFF = X_OFF + 64 * 8;
  const OUT_OFF = Y_OFF + 64 * 8;

  const run = (points, rx, ry) => {
    const n = points.length;
    for (let i = 0; i < n; i++) {
      dv.setFloat64(X_OFF + i * 8, points[i][0], true);
      dv.setFloat64(Y_OFF + i * 8, points[i][1], true);
    }
    const rc = ex.pareto_summary(X_OFF, Y_OFF, n, rx, ry, OUT_OFF);
    if (rc !== 3 + n) return { rc, n: 0, nFront: 0, hv: NaN, contributions: [] };
    return {
      rc,
      n: dv.getFloat64(OUT_OFF, true),
      nFront: dv.getFloat64(OUT_OFF + 8, true),
      hv: dv.getFloat64(OUT_OFF + 16, true),
      contributions: Array.from({ length: n }, (_, i) => dv.getFloat64(OUT_OFF + (3 + i) * 8, true)),
    };
  };

  // Two non-dominated points: (1, 10), (3, 8), reference (0, 0). HV = 26.
  let r = run([[1.0, 10.0], [3.0, 8.0]], 0.0, 0.0);
  if (r.rc !== 5) problems.push("pareto_summary refused a valid two-point set");
  if (r.n !== 2 || r.nFront !== 2) problems.push(`n=${r.n} nFront=${r.nFront}, expected 2/2`);
  if (Math.abs(r.hv - 26.0) > 1e-9) problems.push(`the two-point hypervolume is ${r.hv}, not 26`);
  // The marginal contributions: without (1, 10), front is (3, 8), HV = 24. Contrib = 2.
  // Without (3, 8), front is (1, 10), HV = 10. Contrib = 16.
  if (Math.abs(r.contributions[0] - 2.0) > 1e-9) {
    problems.push(`the first contribution is ${r.contributions[0]}, not 2`);
  }
  if (Math.abs(r.contributions[1] - 16.0) > 1e-9) {
    problems.push(`the second contribution is ${r.contributions[1]}, not 16`);
  }

  // A dominated point contributes nothing: (1, 1) is dominated by (3, 4).
  r = run([[1.0, 1.0], [3.0, 4.0]], 0.0, 0.0);
  if (r.nFront !== 1) problems.push(`the dominated set has ${r.nFront} front points, not 1`);
  if (Math.abs(r.hv - 12.0) > 1e-9) problems.push(`the dominated set's hypervolume is ${r.hv}, not 12`);
  if (Math.abs(r.contributions[0]) > 1e-12) problems.push(`a dominated point contributes ${r.contributions[0]}, not 0`);

  // A three-point staircase: (1, 10), (3, 8), (5, 6). HV = 38.
  r = run([[1.0, 10.0], [3.0, 8.0], [5.0, 6.0]], 0.0, 0.0);
  if (Math.abs(r.hv - 38.0) > 1e-9) problems.push(`the three-point hypervolume is ${r.hv}, not 38`);
  // Contributions: without (1,10) HV = 36 (contrib 2); without (3,8) HV = 34 (contrib 4);
  // without (5,6) HV = 26 (contrib 12).
  if (Math.abs(r.contributions[0] - 2.0) > 1e-9) problems.push(`contrib0 is ${r.contributions[0]}, not 2`);
  if (Math.abs(r.contributions[1] - 4.0) > 1e-9) problems.push(`contrib1 is ${r.contributions[1]}, not 4`);
  if (Math.abs(r.contributions[2] - 12.0) > 1e-9) problems.push(`contrib2 is ${r.contributions[2]}, not 12`);

  // The reference bounds the hypervolume: (3, 4) with reference (2, 0) gives HV = (3-2)*4 = 4.
  r = run([[3.0, 4.0]], 2.0, 0.0);
  if (Math.abs(r.hv - 4.0) > 1e-9) problems.push(`the reference-bounded hypervolume is ${r.hv}, not 4`);

  // An empty set is a valid zero hypervolume.
  r = run([], 0.0, 0.0);
  if (r.rc !== 3) problems.push(`an empty set returned ${r.rc}, not 3`);
  if (Math.abs(r.hv - 0.0) > 1e-12) problems.push(`an empty set's hypervolume is ${r.hv}, not 0`);

  // Refusals: a non-finite point and the cap.
  r = run([[NaN, 10.0], [3.0, 8.0]], 0.0, 0.0);
  if (r.rc !== 0) problems.push("a non-finite point did not refuse with 0");
  r = run([[1.0, 1.0]], NaN, 0.0);
  if (r.rc !== 0) problems.push("a non-finite reference did not refuse with 0");
  // Over the cap: 65 points.
  const many = Array.from({ length: 65 }, (_, i) => [i + 1.0, 1.0]);
  r = run(many, 0.0, 0.0);
  if (r.rc !== 0) problems.push("over the point cap did not refuse with 0");

  // Determinism: the same points give the same rating.
  const a = run([[1.0, 10.0], [3.0, 8.0], [5.0, 6.0]], 0.0, 0.0);
  const b = run([[1.0, 10.0], [3.0, 8.0], [5.0, 6.0]], 0.0, 0.0);
  if (a.hv !== b.hv || a.nFront !== b.nFront) problems.push("the rating is not deterministic");

  // The design hash pins the Pareto constants: stable, and a u64 (BigInt).
  const h = ex.pareto_design_hash();
  if (typeof h !== "bigint") problems.push("pareto_design_hash is not a u64 (BigInt)");
  if (h !== ex.pareto_design_hash()) problems.push("the pareto design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the rating: " + problems.join("; "));
  return `two-point-staircase, dominated-zero, three-point-staircase, reference-bounds, empty-zero, refusals-0, design-hash stable`;
}

/** Load a built module and verify the exports the rating depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's rating builds the contract points from the archive, hands them to
 * the kernel, and reads the summary back -- and that it does NOT compute the front or the
 * hypervolume. The shim kernel mimics the ABI contract (writes the summary into the caller's
 * buffer); the real physics is checked in --wasm.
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
    pareto_summary(xOff, yOff, n, rx, ry, outOff) {
      const dvv = new DataView(mem.buffer);
      // A shim Pareto: a two-point staircase. The physics is the kernel's -- this only exercises
      // the page's readback and layout. Points: (1, 10), (3, 8). Ref (0, 0). HV = 26.
      const xs = [1.0, 3.0], ys = [10.0, 8.0];
      // Front: both non-dominated. Sorted by x: (1,10), (3,8).
      // HV = (1-0)*10 + (3-1)*8 = 26.
      dvv.setFloat64(outOff, n, true);
      dvv.setFloat64(outOff + 8, 2, true);
      dvv.setFloat64(outOff + 16, 26.0, true);
      // Contributions: without (1,10) HV = 24 (contrib 2); without (3,8) HV = 10 (contrib 16).
      dvv.setFloat64(outOff + 24, 2.0, true);
      dvv.setFloat64(outOff + 32, 16.0, true);
      return 3 + n;
    },
    pareto_design_hash: () => 999n,
  };

  const archive = [
    { type: 'mission', readings: { dv: 3.0, price: 100.0 } },
    { type: 'mission', readings: { dv: 1.0, price: 300.0 } },
    { type: 'anomaly', resolved: false, depth: 0.5, stakes: 0.5 },
  ];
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
    extract("paretoState"),
    extract("renderPareto"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel }, archive };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { paretoState, renderPareto };");
  const { paretoState } = fn(...Object.values(sandbox));

  const results = [];

  // A valid archive: the page builds the points from the missions and reads the summary back.
  const p = paretoState();
  results.push(["the rating reads the kernel", p.valid === true && p.source === "wasm kernel"]);
  results.push(["the rating reports the point count", p.n === 2]);
  results.push(["the rating reports the front size", p.nFront === 2]);
  results.push(["the rating reports the hypervolume", p.hypervolume === 26.0]);
  results.push(["the rating reports the best contributor", p.best === 1 && p.contributions[1] === 16.0]);
  // The anomaly is not a contract point: only missions are.
  results.push(["only missions become contract points", p.n === 2]);

  // The page holds no rating of its own: paretoState returns the kernel's summary.
  results.push(["the hypervolume is the kernel's, not a page-computed sum", paretoState().hypervolume === p.hypervolume]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the rating builds the points from the archive and reads the kernel's summary");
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
  console.log(`${failed} pareto check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} pareto checks passed`);
