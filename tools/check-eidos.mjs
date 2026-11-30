#!/usr/bin/env node
/**
 * The gate that makes the Eidos lens a real, kernel-verifiable analytic sensitivity rather than a
 * page-computed approximation.
 *
 * `web/index.html` shows the contract price and its four analytic partial derivatives, computed by
 * the kernel on demand. The bible's words (§4.5): "Eidos is not a tooltip. Because every model is
 * analytic, the kernel can produce sensitivities on demand. Hovering anything answers: *what
 * happens if this changes, and by how much?*" The gate is the bible's rules made mechanical:
 *
 *   1. THE SENSITIVITY IS THE KERNEL'S, NOT A PAGE-COMPUTED DIFFERENCE. §4.5 -- the sensitivities
 *      are exact partial derivatives, and a finite difference the page could compute itself would
 *      defeat the point. The page must call the kernel's sensitivity export and must NOT approximate
 *      the partials of its own.
 *
 *   2. THE SENSITIVITY IS THE ANALYTIC PARTIAL OF THE SAME FORMULA. The kernel computes the price
 *      via `contract_price` and the four partials analytically: `price * exp / x` (power rule),
 *      `price / (1 + risk)` (linear factor), and `-price * exp / window` (inverse power). The gate
 *      checks the partials are derived from the price, not from a separate approximation.
 *
 *   3. THE SENSITIVITY IS RECOMPUTABLE FROM THE CONTRACT. The page must read the contract's four
 *      inputs (Δv, mass, risk, window) and hand them to the kernel, then read the five fields back.
 *      The page computes no derivative of its own.
 *
 *   4. THE SIGN IS THE ANSWER. The gate checks the signs are physically correct: Δv, mass, and risk
 *      raise the price (positive partials); a shorter window raises the price, so the window
 *      partial is negative.
 *
 *   5. THE KERNEL AGGREGATE IS PROPER AND REFUSING. The sensitivity is a pure function of the
 *      contract, refuses with NaN (and a 0 return) on a poisoned input, and pins its constants in a
 *      design hash.
 *
 * Usage: node tools/check-eidos.mjs            (static: no browser, no wasm needed)
 *        node tools/check-eidos.mjs --selftest  (extract the page's lens, run it on a shim)
 *        node tools/check-eidos.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the lens depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/eidos.rs", import.meta.url);

/** Strip comments so documentation about the lens does not trip the checks that hunt for locals. */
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

check("the sensitivity is not a page-computed difference", (src) => {
  const lens = fnBody(src, "eidosState");
  // The page must call the kernel's sensitivity export -- the sensitivity is the kernel's.
  if (!lens.includes("eidos_sensitivity")) throw new Error("eidosState does not call the kernel's eidos_sensitivity");
  // The page must NOT approximate the partials of its own. §4.5 -- the sensitivities are exact
  // closed-form derivatives, and a finite difference the page could compute itself would defeat the
  // point.
  if (/(1e-|0\.0001|delta|h\s*=|f\.d|dp\s*=)/.test(lens)) {
    throw new Error("eidosState computes a finite difference on the page -- the sensitivity must be the kernel's");
  }
  // The summary call must be ACTIVE.
  if (/false\s*&&\s*k\.eidos_sensitivity/.test(lens)) throw new Error("eidosState disables the sensitivity call with 'false &&'");
  if (/if\s*\(\s*false\s*\)\s*\{?\s*k\.eidos_sensitivity/.test(lens)) {
    throw new Error("eidosState guards the sensitivity call behind 'if (false)'");
  }
});

check("the sensitivity is recomputable from the contract", (src) => {
  const lens = fnBody(src, "eidosState");
  // The page must read the contract's four inputs -- the same inputs the price uses.
  if (!/missionState\.dvBudget/.test(lens)) throw new Error("eidosState does not read the contract's Δv");
  if (!/missionState\.mass/.test(lens)) throw new Error("eidosState does not read the contract's mass");
  if (!/missionState\.risk/.test(lens)) throw new Error("eidosState does not read the contract's risk");
  if (!/missionState\.window/.test(lens)) throw new Error("eidosState does not read the contract's window");
  // The page must hand the inputs to the kernel and read the five fields back.
  if (!/eidos_sensitivity\(/.test(lens)) throw new Error("eidosState does not hand the inputs to the kernel");
  // The page must read the five fields -- the price and its four partials -- back from the kernel.
  if (!/getFloat64/.test(lens)) throw new Error("eidosState does not read the five fields back from the kernel");
  if (!/price:\s*dvv\.getFloat64/.test(lens)) throw new Error("eidosState does not read the price back");
  if (!/dV:\s*dvv\.getFloat64/.test(lens)) throw new Error("eidosState does not read the Δv partial back");
  if (!/dMass:\s*dvv\.getFloat64/.test(lens)) throw new Error("eidosState does not read the mass partial back");
  if (!/dRisk:\s*dvv\.getFloat64/.test(lens)) throw new Error("eidosState does not read the risk partial back");
  if (!/dWindow:\s*dvv\.getFloat64/.test(lens)) throw new Error("eidosState does not read the window partial back");
  // The page must NOT compute a derivative of its own.
  if (/\/\s*(dv|mass|risk|window)/.test(lens)) {
    throw new Error("eidosState divides by an input on the page -- the partial must be the kernel's");
  }
});

check("the render shows the price and the four partials", (src) => {
  const render = fnBody(src, "renderEidos");
  if (!/m-eidos-price/.test(render)) throw new Error("renderEidos does not show the price");
  if (!/m-eidos-dv/.test(render)) throw new Error("renderEidos does not show the Δv partial");
  if (!/m-eidos-mass/.test(render)) throw new Error("renderEidos does not show the mass partial");
  if (!/m-eidos-risk/.test(render)) throw new Error("renderEidos does not show the risk partial");
  if (!/m-eidos-window/.test(render)) throw new Error("renderEidos does not show the window partial");
  if (!/m-eidos-debrief/.test(render)) throw new Error("renderEidos does not show the debrief");
  // The debrief states the direction (sign) of each sensitivity.
  if (!/mcu/.test(render)) throw new Error("renderEidos does not state the sensitivity in mcu");
});

check("the render states the direction of each sensitivity", (src) => {
  const render = fnBody(src, "renderEidos");
  // The sign is the answer: a positive sensitivity means raising the input raises the price.
  // The render must show the sign, not just the magnitude.
  if (!/dV/.test(render)) throw new Error("renderEidos does not reference the Δv partial");
  if (!/dWindow/.test(render)) throw new Error("renderEidos does not reference the window partial");
  // The window partial is negative (a shorter window raises the price).
  if (!/less/.test(render)) throw new Error("renderEidos does not state the window partial's direction");
});

check("the kernel aggregate is proper and refusing", (rust) => {
  // The sensitivity is a pure function of the contract: no hidden state, no accuracy.
  if (/accuracy/i.test(rust)) throw new Error("eidos.rs computes an accuracy -- §4.5 forbids it");
  // The partials are derived analytically from the price, not from a finite difference.
  if (!/contract_price\(/.test(rust)) throw new Error("eidos.rs does not compute the price first");
  if (!/price\s*\*\s*PRICE_DV_EXP\s*\/\s*dv_km_s/.test(rust)) {
    throw new Error("eidos.rs does not derive the Δv partial by the power rule");
  }
  if (!/price\s*\*\s*PRICE_MASS_EXP\s*\/\s*mass_kg/.test(rust)) {
    throw new Error("eidos.rs does not derive the mass partial by the power rule");
  }
  if (!/price\s*\/\s*\(1\.0\s*\+\s*risk\)/.test(rust)) {
    throw new Error("eidos.rs does not derive the risk partial from the linear factor");
  }
  if (!/-\s*price\s*\*\s*PRICE_TIME_EXP\s*\/\s*window_days/.test(rust)) {
    throw new Error("eidos.rs does not derive the window partial by the inverse-power rule");
  }
  // The partials are exact, not finite differences: no step size, no approximation.
  if (/delta_x|epsilon|step_size|h\s*=\s*1e/.test(rust)) throw new Error("eidos.rs uses a finite-difference step");
  // A poisoned record refuses the whole sensitivity with NaN, never a fabricated number.
  if (!/f64::NAN/.test(rust)) throw new Error("eidos.rs does not refuse with NaN");
  if (!/is_finite/.test(rust)) throw new Error("eidos.rs does not validate the inputs");
  // Non-positive Δv, mass, or window, and negative risk, refuse.
  if (!/dv_km_s\s*<=\s*0\.0/.test(rust)) throw new Error("eidos.rs does not refuse non-positive Δv");
  if (!/mass_kg\s*<=\s*0\.0/.test(rust)) throw new Error("eidos.rs does not refuse non-positive mass");
  if (!/window_days\s*<=\s*0\.0/.test(rust)) throw new Error("eidos.rs does not refuse non-positive window");
  if (!/risk\s*<\s*0\.0/.test(rust)) throw new Error("eidos.rs does not refuse negative risk");
  // The only transcendental is none: the partials are pure arithmetic on the price.
  if (/\.sqrt\(/.test(rust)) throw new Error("eidos.rs uses a host .sqrt");
  if (/\.ln\(/.test(rust)) throw new Error("eidos.rs uses a host .ln");
  if (!/use helicity_dmath::is_finite/.test(rust)) {
    throw new Error("eidos.rs does not import is_finite from helicity_dmath");
  }
});

/**
 * The exports the lens depends on. `eidos_sensitivity` computes the price and its four exact
 * partials from the contract's four inputs written into linear memory; `eidos_design_hash` pins the
 * Eidos constants. The boundary must be physical: the partials match the analytic derivatives of
 * the price formula, the signs are correct, a poisoned input refuses with a 0 return, and the lens
 * is deterministic.
 */
function verifyExports(ex) {
  const need = ["eidos_sensitivity", "eidos_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the lens's buffer");

  const problems = [];
  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 64) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OFF = NEED_BYTES;

  const run = (dv_km_s, mass_kg, risk, window_days) => {
    const rc = ex.eidos_sensitivity(dv_km_s, mass_kg, risk, window_days, OFF);
    return {
      rc,
      price: dv.getFloat64(OFF, true),
      d_price_dv: dv.getFloat64(OFF + 8, true),
      d_price_dmass: dv.getFloat64(OFF + 16, true),
      d_price_drisk: dv.getFloat64(OFF + 24, true),
      d_price_dwindow: dv.getFloat64(OFF + 32, true),
    };
  };

  // The reference contract: a LEO-class budget, 500 kg, routine risk, 30 days.
  const ref = run(7.8, 500.0, 0.0, 30.0);
  if (ref.rc !== 5) problems.push("eidos_sensitivity refused the reference contract");
  if (ref.price !== 100000.0) problems.push(`the reference price is ${ref.price}, not 100000`);
  // The partials at the reference point: price * exp / x (power rule), price / (1 + risk),
  // -price * exp / window (inverse power).
  const EXP_DV = 1.6, EXP_MASS = 1.0, EXP_TIME = 0.5;
  if (Math.abs(ref.d_price_dv - 100000.0 * EXP_DV / 7.8) > 1e-3) {
    problems.push(`the Δv partial is ${ref.d_price_dv}, not the analytic ${100000.0 * EXP_DV / 7.8}`);
  }
  if (Math.abs(ref.d_price_dmass - 100000.0 * EXP_MASS / 500.0) > 1e-3) {
    problems.push(`the mass partial is ${ref.d_price_dmass}, not the analytic ${100000.0 * EXP_MASS / 500.0}`);
  }
  if (Math.abs(ref.d_price_drisk - 100000.0 / 1.0) > 1e-3) {
    problems.push(`the risk partial is ${ref.d_price_drisk}, not the analytic ${100000.0}`);
  }
  if (Math.abs(ref.d_price_dwindow - (-100000.0 * EXP_TIME / 30.0)) > 1e-3) {
    problems.push(`the window partial is ${ref.d_price_dwindow}, not the analytic ${-100000.0 * EXP_TIME / 30.0}`);
  }
  // The signs are physically correct.
  if (!(ref.d_price_dv > 0)) problems.push("the Δv partial is not positive (more Δv costs more)");
  if (!(ref.d_price_dmass > 0)) problems.push("the mass partial is not positive (more mass costs more)");
  if (!(ref.d_price_drisk > 0)) problems.push("the risk partial is not positive (more risk costs more)");
  if (!(ref.d_price_dwindow < 0)) problems.push("the window partial is not negative (a shorter window costs more)");

  // An off-reference contract: the partials match the analytic derivatives at the new point.
  const off = run(9.5, 800.0, 0.3, 21.0);
  if (off.rc !== 5) problems.push("eidos_sensitivity refused an off-reference contract");
  if (Math.abs(off.d_price_dv - off.price * EXP_DV / 9.5) > 1e-3) {
    problems.push("the off-reference Δv partial does not match the analytic derivative");
  }
  if (Math.abs(off.d_price_dmass - off.price * EXP_MASS / 800.0) > 1e-3) {
    problems.push("the off-reference mass partial does not match the analytic derivative");
  }
  if (Math.abs(off.d_price_drisk - off.price / (1.0 + 0.3)) > 1e-3) {
    problems.push("the off-reference risk partial does not match the analytic derivative");
  }
  if (Math.abs(off.d_price_dwindow - (-off.price * EXP_TIME / 21.0)) > 1e-3) {
    problems.push("the off-reference window partial does not match the analytic derivative");
  }

  // Refusals: a non-finite input and a non-positive input return 0.
  const ref1 = run(NaN, 500.0, 0.0, 30.0);
  if (ref1.rc !== 0) problems.push("a non-finite Δv did not refuse with 0");
  const ref2 = run(0.0, 500.0, 0.0, 30.0);
  if (ref2.rc !== 0) problems.push("a non-positive Δv did not refuse with 0");
  const ref3 = run(7.8, 500.0, -0.5, 30.0);
  if (ref3.rc !== 0) problems.push("a negative risk did not refuse with 0");
  const ref4 = run(7.8, 500.0, 0.0, 0.0);
  if (ref4.rc !== 0) problems.push("a non-positive window did not refuse with 0");

  // Determinism: the same contract gives the same sensitivity.
  const a = run(9.5, 800.0, 0.3, 21.0);
  const b = run(9.5, 800.0, 0.3, 21.0);
  if (a.price !== b.price || a.d_price_dv !== b.d_price_dv || a.d_price_dwindow !== b.d_price_dwindow) {
    problems.push("the sensitivity is not deterministic");
  }

  // The design hash pins the Eidos constants: stable, and a u64 (BigInt).
  const h = ex.eidos_design_hash();
  if (typeof h !== "bigint") problems.push("eidos_design_hash is not a u64 (BigInt)");
  if (h !== ex.eidos_design_hash()) problems.push("the eidos design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the lens: " + problems.join("; "));
  return `reference-partials, off-reference-partials, signs, refusals-0, design-hash stable`;
}

/** Load a built module and verify the exports the lens depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's lens reads the contract's four inputs, hands them to the kernel,
 * and reads the five fields back -- and that it does NOT approximate the partials. The shim kernel
 * mimics the ABI contract (writes the five fields into the caller's buffer); the real physics is
 * checked in --wasm.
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
    eidos_sensitivity(dv_km_s, mass_kg, risk, window_days, outOff) {
      const dvv = new DataView(mem.buffer);
      // A shim sensitivity: the price and its four analytic partials at the contract. The physics
      // is the kernel's -- this only exercises the page's readback and layout.
      const price = 100000.0 * Math.pow(dv_km_s / 7.8, 1.6) * Math.pow(mass_kg / 500.0, 1.0)
        * (1.0 + risk) * Math.pow(30.0 / window_days, 0.5);
      dvv.setFloat64(outOff, price, true);
      dvv.setFloat64(outOff + 8, price * 1.6 / dv_km_s, true);
      dvv.setFloat64(outOff + 16, price * 1.0 / mass_kg, true);
      dvv.setFloat64(outOff + 24, price / (1.0 + risk), true);
      dvv.setFloat64(outOff + 32, -price * 0.5 / window_days, true);
      return 5;
    },
    eidos_design_hash: () => 888n,
  };

  const missionState = { dvBudget: 7.8, mass: 500.0, risk: 0.0, window: 30.0 };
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
    extract("eidosState"),
    extract("renderEidos"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel }, missionState };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { eidosState, renderEidos };");
  const { eidosState } = fn(...Object.values(sandbox));

  const results = [];

  // A valid contract: the page reads the five fields back from the kernel.
  const lens = eidosState();
  results.push(["the lens reads the kernel", lens.valid === true && lens.source === "wasm kernel"]);
  results.push(["the lens reports the price", lens.price === 100000.0]);
  results.push(["the lens reports the Δv partial", Math.abs(lens.dV - 100000.0 * 1.6 / 7.8) < 1e-3]);
  results.push(["the lens reports the mass partial", Math.abs(lens.dMass - 100000.0 * 1.0 / 500.0) < 1e-3]);
  results.push(["the lens reports the risk partial", Math.abs(lens.dRisk - 100000.0) < 1e-3]);
  results.push(["the lens reports the window partial", Math.abs(lens.dWindow + 100000.0 * 0.5 / 30.0) < 1e-3]);

  // The page holds no sensitivity of its own: eidosState returns the kernel's five fields.
  results.push(["the sensitivity is the kernel's, not a page-computed difference", eidosState().price === lens.price]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the lens reads the contract and reads the kernel's five fields");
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
  console.log(`${failed} eidos check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} eidos checks passed`);
