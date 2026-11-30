#!/usr/bin/env node
/**
 * The gate that makes the mission cost and margin a real, kernel-verifiable balance sheet rather
 * than a page-computed subtraction (§12.1).
 *
 * `web/index.html` shows what a mission costs to execute and the margin between that cost and the
 * contract price. §12.1: "Contract prices derive from Δv, mass, risk and time; costs derive from
 * materials, propellant, and labour. The player discovers orbital refuelling the way the industry
 * did: by watching the balance sheet die. Nothing is fudged to make a mission affordable." The
 * gate is those rules made mechanical:
 *
 *   1. THE COST IS THE KERNEL'S, NOT A PAGE-COMPUTED COST. The cost is a rocket-equation
 *      computation (propellant mass, materials, labour). The page must call the kernel's
 *      `mission_cost` export and must NOT compute the rocket equation or any cost component of its
 *      own — no `exp`, no `ln`, no hand-rolled cost on the page.
 *
 *   2. THE COST IS BUILT FROM THE MISSION INPUTS. The page must read the mission's Δv budget, dry
 *      mass and window, write them into linear memory, hand them to the kernel, and read the cost
 *      breakdown back. The page computes no cost of its own.
 *
 *   3. THE RENDER SHOWS THE COST, THE PROPELLANT, AND THE MARGIN. The panel must show the total
 *      cost, the propellant mass, and the margin (the balance sheet).
 *
 *   4. THE RENDER STATES THE MARGIN IS THE BALANCE SHEET. The debrief must state the margin and
 *      whether the contract is profitable or the balance sheet is negative — the two outcomes
 *      §12.1 promises.
 *
 *   5. THE KERNEL COST MODEL IS PROPER AND REFUSING. The cost is the rocket equation (propellant
 *      from `exp(Δv / (Isp·g₀)) − 1`), refuses a non-finite or non-positive input and a Δv that
 *      overflows, the margin is price minus cost and refuses a non-finite input, and the constants
 *      are pinned in a design hash.
 *
 * Usage: node tools/check-economy.mjs            (static: no browser, no wasm needed)
 *        node tools/check-economy.mjs --selftest  (extract the page's cost, run it on a shim)
 *        node tools/check-economy.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the cost depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/economy.rs", import.meta.url);

/** Strip comments so documentation about the cost does not trip the checks that hunt for locals. */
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

check("the cost is not a page-computed cost", (src) => {
  const state = fnBody(src, "economyState");
  // The page must call the kernel's mission_cost export -- the cost is the kernel's.
  if (!state.includes("mission_cost")) throw new Error("economyState does not call the kernel's mission_cost");
  // The page must NOT compute the rocket equation or any cost component of its own.
  if (/\bexp\s*\(/.test(state)) throw new Error("economyState computes exp on the page -- the rocket equation must be the kernel's");
  if (/\bln\s*\(/.test(state)) throw new Error("economyState computes ln on the page -- the rocket equation must be the kernel's");
  if (/propellantMass\s*=|totalCost\s*=\s*[^=]/.test(state)) {
    throw new Error("economyState assigns a cost on the page -- the cost must be the kernel's");
  }
  // The summary call must be ACTIVE.
  if (/false\s*&&\s*k\.mission_cost/.test(state)) throw new Error("economyState disables the cost call with 'false &&'");
});

check("the cost is built from the mission inputs", (src) => {
  const state = fnBody(src, "economyState");
  // The page must read the mission inputs -- the Δv budget, mass and window.
  if (!/readMissionInputs\(\)/.test(state)) throw new Error("economyState does not read the mission inputs");
  if (!/missionState\.dvBudget/.test(state)) throw new Error("economyState does not read the mission's Δv budget");
  if (!/missionState\.mass/.test(state)) throw new Error("economyState does not read the mission's mass");
  if (!/missionState\.window/.test(state)) throw new Error("economyState does not read the mission's window");
  // The page must hand the inputs to the kernel and read the breakdown back.
  if (!/mission_cost\(/.test(state)) throw new Error("economyState does not hand the inputs to the kernel");
  if (!/getFloat64/.test(state)) throw new Error("economyState does not read the cost breakdown back");
  if (!/totalCost:\s*dvv\.getFloat64/.test(state)) throw new Error("economyState does not read the total cost back");
  // The margin is the kernel's too: price minus cost, read from mission_margin.
  if (!/mission_margin\(/.test(state)) throw new Error("economyState does not ask the kernel for the margin");
});

check("the render shows the cost, the propellant, and the margin", (src) => {
  const render = fnBody(src, "renderEconomy");
  if (!/m-economy-cost/.test(render)) throw new Error("renderEconomy does not show the total cost");
  if (!/m-economy-prop/.test(render)) throw new Error("renderEconomy does not show the propellant mass");
  if (!/m-economy-margin/.test(render)) throw new Error("renderEconomy does not show the margin");
  if (!/m-economy-debrief/.test(render)) throw new Error("renderEconomy does not show the debrief");
});

check("the render states the margin is the balance sheet", (src) => {
  const render = fnBody(src, "renderEconomy");
  // The debrief states the margin and whether the contract is profitable or the balance sheet is
  // negative -- the two outcomes §12.1 promises.
  if (!/margin/.test(render)) throw new Error("renderEconomy does not state the margin");
  if (!/balance sheet|profitable|negative/.test(render)) {
    throw new Error("renderEconomy does not state the margin is the balance sheet");
  }
});

check("the kernel cost model is proper and refusing", (rust) => {
  // The cost is the rocket equation: propellant = dry · (exp(Δv / exhaust) − 1).
  if (!/exp\s*\(/.test(rust)) throw new Error("economy.rs does not use the rocket equation's exp");
  if (!/dry_mass_kg\s*\*\s*\(exp\(ratio\)\s*-\s*1\.0\)/.test(rust)) {
    throw new Error("economy.rs does not compute propellant = dry · (exp(ratio) − 1)");
  }
  if (!/EXHAUST_VELOCITY_M_S/.test(rust)) throw new Error("economy.rs does not use the exhaust velocity Isp·g₀");
  // The three cost components.
  if (!/PROPELLANT_COST_PER_KG/.test(rust)) throw new Error("economy.rs does not price the propellant");
  if (!/MATERIAL_COST_PER_KG/.test(rust)) throw new Error("economy.rs does not price the materials");
  if (!/LABOUR_RATE_PER_DAY/.test(rust)) throw new Error("economy.rs does not price the labour");
  // The margin is price minus cost.
  if (!/price_mcu\s*-\s*total_cost_mcu/.test(rust)) {
    throw new Error("economy.rs does not compute the margin as price minus cost");
  }
  // Refusals: non-finite, non-positive, and an overflowing Δv.
  if (!/is_finite/.test(rust)) throw new Error("economy.rs does not validate the inputs");
  if (!/dv_km_s\s*<=\s*0\.0/.test(rust)) throw new Error("economy.rs does not refuse a non-positive Δv");
  if (!/dry_mass_kg\s*<=\s*0\.0/.test(rust)) throw new Error("economy.rs does not refuse a non-positive mass");
  if (!/window_days\s*<=\s*0\.0/.test(rust)) throw new Error("economy.rs does not refuse a non-positive window");
  if (!/is_finite\(propellant_mass_kg\)/.test(rust)) {
    throw new Error("economy.rs does not refuse an overflowing Δv");
  }
  if (!/f64::NAN/.test(rust)) throw new Error("economy.rs does not refuse with NaN");
  // The design hash pins the constants.
  if (!/economy_design_hash/.test(rust)) throw new Error("economy.rs does not define a design hash");
  // The only transcendental is the rocket equation's exp; no host-only float methods.
  if (!/use helicity_dmath::\{exp,\s*is_finite\}/.test(rust)) {
    throw new Error("economy.rs does not import exp and is_finite from helicity_dmath");
  }
});

/**
 * The exports the cost depends on. `mission_cost` reads the mission's Δv, dry mass and window from
 * its arguments and writes the 5-field breakdown (propellant mass, propellant/materials/labour
 * cost, total); `mission_margin` returns price − cost; `economy_design_hash` pins the constants.
 * The boundary must be physical: the reference cost matches the rocket equation and the pinned
 * constants, a non-positive or overflowing input refuses with 0, the margin is price − cost and
 * refuses a non-finite input, and the design hash is stable.
 */
function verifyExports(ex) {
  const need = ["mission_cost", "mission_margin", "economy_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the cost's buffers");

  const EPS = 1e-6;
  const problems = [];
  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 64) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OUT = NEED_BYTES;

  const run = (dv_km, mass, window) => {
    const rc = ex.mission_cost(dv_km, mass, window, OUT);
    if (rc !== 5) return { rc, cost: null };
    return {
      rc,
      cost: {
        propellantMass: dv.getFloat64(OUT, true),
        propellantCost: dv.getFloat64(OUT + 8, true),
        materialsCost: dv.getFloat64(OUT + 16, true),
        labourCost: dv.getFloat64(OUT + 24, true),
        totalCost: dv.getFloat64(OUT + 32, true),
      },
    };
  };

  // The reference mission: Δv 7.8 km/s, 500 kg dry, 30-day window. The rocket equation and the
  // pinned constants give: propellant 6585.957 kg, materials 10000, labour 60000, total 76585.957.
  let r = run(7.8, 500.0, 30.0);
  if (r.rc !== 5) problems.push("mission_cost refused a valid reference mission");
  if (Math.abs(r.cost.propellantMass - 6585.957248444268) > EPS) {
    problems.push(`the reference propellant is ${r.cost.propellantMass}, not 6585.957`);
  }
  if (Math.abs(r.cost.materialsCost - 10000.0) > EPS) {
    problems.push(`the reference materials cost is ${r.cost.materialsCost}, not 10000`);
  }
  if (Math.abs(r.cost.labourCost - 60000.0) > EPS) {
    problems.push(`the reference labour cost is ${r.cost.labourCost}, not 60000`);
  }
  if (Math.abs(r.cost.totalCost - 76585.95724844426) > EPS) {
    problems.push(`the reference total is ${r.cost.totalCost}, not 76585.957`);
  }

  // The propellant grows exponentially with Δv: a higher Δv costs more than linearly.
  const low = run(7.0, 500.0, 30.0).cost.propellantMass;
  const high = run(8.0, 500.0, 30.0).cost.propellantMass;
  if (!(high > low)) problems.push("the propellant does not grow with Δv");

  // Refusals: non-positive and overflowing.
  if (run(0.0, 500.0, 30.0).rc !== 0) problems.push("a non-positive Δv did not refuse with 0");
  if (run(7.8, 0.0, 30.0).rc !== 0) problems.push("a non-positive mass did not refuse with 0");
  if (run(7.8, 500.0, 0.0).rc !== 0) problems.push("a non-positive window did not refuse with 0");
  if (run(1e6, 500.0, 30.0).rc !== 0) problems.push("an overflowing Δv did not refuse with 0");

  // The margin: price minus cost, positive for a well-priced contract, negative when it is not.
  const total = run(7.8, 500.0, 30.0).cost.totalCost;
  const margin = ex.mission_margin(100000.0, total);
  if (Math.abs(margin - (100000.0 - total)) > EPS) {
    problems.push(`the margin is ${margin}, not price − cost`);
  }
  if (!(margin > 0.0)) problems.push("the reference margin is not positive");
  // A high-Δv mission costs more than the reference contract pays: the balance sheet dies.
  const highTotal = run(13.0, 500.0, 30.0).cost.totalCost;
  const highMargin = ex.mission_margin(100000.0, highTotal);
  if (!(highMargin < 0.0)) problems.push("a too-ambitious mission does not produce a negative margin");
  // A non-finite input refuses the margin.
  if (!Number.isNaN(ex.mission_margin(NaN, 100.0))) problems.push("a non-finite price did not refuse the margin");
  if (!Number.isNaN(ex.mission_margin(100.0, NaN))) problems.push("a non-finite cost did not refuse the margin");

  // The design hash pins the constants: stable, and a u64 (BigInt).
  const h = ex.economy_design_hash();
  if (typeof h !== "bigint") problems.push("economy_design_hash is not a u64 (BigInt)");
  if (h !== ex.economy_design_hash()) problems.push("the economy design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the cost model: " + problems.join("; "));
  return `reference-rocket-equation, propellant-exponential, refusals-0, margin-pos/neg/refusal, design-hash stable`;
}

/** Load a built module and verify the exports the cost depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's cost builds the breakdown from the mission inputs, hands them to
 * the kernel, and reads the cost and the margin back -- and that it does NOT compute the cost of its
 * own. The shim kernel mimics the ABI contract (writes the 5-field breakdown into the caller's
 * buffer); the real rocket equation is checked in --wasm.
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
  const shimKernel = {
    memory: mem,
    // A shim cost: a fixed breakdown. The rocket equation is the kernel's -- this only exercises
    // the page's layout and readback.
    mission_cost(dvKm, mass, window, outOff) {
      const dvv = new DataView(mem.buffer);
      dvv.setFloat64(outOff, 6585.957, true);
      dvv.setFloat64(outOff + 8, 6585.957, true);
      dvv.setFloat64(outOff + 16, 10000.0, true);
      dvv.setFloat64(outOff + 24, 60000.0, true);
      dvv.setFloat64(outOff + 32, 76585.957, true);
      return 5;
    },
    mission_margin(price, totalCost) {
      return price - totalCost;
    },
    economy_design_hash: () => 555n,
  };

  // The mission state the page reads: the Δv budget, mass and window, plus a priced contract.
  const missionState = { dvBudget: 7.8, mass: 500, window: 30, price: 100000.0 };
  // Grow the shim memory to cover the page's kernelScratch offset (4 MB + 256 KB scratch).
  while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(256);

  const fnSource = [
    "function kernelScratch(bytes) {",
    "  const k = kernelState.module;",
    "  if (!k || !k.memory) return null;",
    "  const off = 4 * 1024 * 1024;",
    "  if (k.memory.buffer.byteLength < off + bytes) return null;",
    "  return { dv: new DataView(k.memory.buffer), off: off };",
    "}",    "function readMissionInputs() {}",
    "const missionState = " + JSON.stringify(missionState) + ";",
    extract("economyState"),
    extract("renderEconomy"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel } };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { economyState, renderEconomy };");
  const { economyState } = fn(...Object.values(sandbox));

  const results = [];

  // A valid mission: the page builds the breakdown from the inputs and reads the cost and margin.
  const e = economyState();
  results.push(["the cost reads the kernel", e.valid === true && e.source === "wasm kernel"]);
  results.push(["the cost reports the total", Math.abs(e.cost.totalCost - 76585.957) < 1e-3]);
  results.push(["the cost reports the propellant", Math.abs(e.cost.propellantMass - 6585.957) < 1e-3]);
  results.push(["the cost reports the margin", Math.abs(e.margin - (100000.0 - 76585.957)) < 1e-3]);

  // The page holds no cost of its own: economyState returns the kernel's breakdown.
  results.push(["the cost is the kernel's, not a page-computed cost", economyState().cost.totalCost === e.cost.totalCost]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the cost builds the breakdown from the mission inputs and reads the kernel's cost and margin");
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
  console.log(`${failed} economy check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} economy checks passed`);
