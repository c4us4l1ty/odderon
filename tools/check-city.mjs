#!/usr/bin/env node
/**
 * The gate that makes the city — the quest board — a real, kernel-verifiable contract generation
 * rather than a page-side random draw (§11.1).
 *
 * `web/index.html` requests a contract from the city and shows the work it asks for (Δv, mass,
 * risk, window), its price, and the channel it arrives through. §11.1: *"No quest markers.
 * Contracts arrive as paper, phone calls, people at the gate, and bulletin boards. Jobs are
 * generated from real catalogs and real economics, so they are infinite without being random
 * nonsense."* The gate is those rules made mechanical:
 *
 *   1. THE GENERATION IS THE KERNEL'S, NOT A PAGE-COMPUTED DRAW. The page must call the kernel's
 *      `contract_generate` export and must NOT generate a contract itself -- no parameter drawing,
 *      no price computation, no channel picking on the page.
 *
 *   2. THE CONTRACT IS BUILT FROM THE SEED AND THE COMPANY'S ECONOMIC STATE. The page must write
 *      the seed and the company's path code (from Block 16's companyState) into linear memory,
 *      hand them to the kernel, and read the contract, its price, and its channel back. The page
 *      computes no contract of its own.
 *
 *   3. THE RENDER SHOWS THE CONTRACT, THE PRICE, AND THE CHANNEL. The panel must show the
 *      contract's parameters, its price, the arrival channel, and a debrief.
 *
 *   4. THE KERNEL CONTRACT MODEL IS PROPER AND REFUSING. The generation is deterministic (the
 *      same seed and path give the same contract), the parameters are modulated by the company's
 *      path ("real economics"), the price is the kernel's price model, the channel is derived
 *      from the contract's own price and risk, an invalid path code refuses, and the constants
 *      are pinned in a design hash.
 *
 * Usage: node tools/check-city.mjs            (static: no browser, no wasm needed)
 *        node tools/check-city.mjs --selftest  (extract the page's city, run it on a shim)
 *        node tools/check-city.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the contract depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/city.rs", import.meta.url);

/** Strip comments so documentation about the contract does not trip the checks that hunt for locals. */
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

check("the generation is not a page-computed draw", (src) => {
  const state = fnBody(src, "cityState");
  // The page must call the kernel's contract_generate export -- the generation is the kernel's.
  if (!state.includes("contract_generate")) throw new Error("cityState does not call the kernel's contract_generate");
  // The page must NOT draw the parameters, compute the price, or pick the channel itself.
  if (/Math\.random/.test(state)) throw new Error("cityState uses Math.random -- the generation must be the kernel's");
  if (/contract_price\(/.test(state) && !/contract_price\(.*outOff/.test(state)) {
    throw new Error("cityState computes a price on the page -- the price must be the kernel's");
  }
  // The summary call must be ACTIVE.
  if (/false\s*&&\s*k\.contract_generate/.test(state)) throw new Error("cityState disables the generation call with 'false &&'");
});

check("the contract is built from the seed and the company state", (src) => {
  const state = fnBody(src, "cityState");
  // The page must read the company's economic state (the path code from companyState).
  if (!/companyState/.test(state)) throw new Error("cityState does not read the company's economic state");
  if (!/pathCode/.test(state)) throw new Error("cityState does not use the company's path code");
  // The page must hand the seed and the path code to the kernel and read the contract back.
  if (!/contract_generate\(/.test(state)) throw new Error("cityState does not hand the seed to the kernel");
  if (!/getFloat64\(outOff/.test(state)) throw new Error("cityState does not read the contract's parameters back");
  if (!/getUint32\(outOff/.test(state)) throw new Error("cityState does not read the channel code back");
  // The seed is a page input (the next job requested), not a kernel-side counter.
  if (!/city\.seed/.test(state) && !/seed/.test(state)) throw new Error("cityState does not use a seed");
});

check("the render shows the contract, the price, and the channel", (src) => {
  const render = fnBody(src, "renderCity");
  if (!/m-city-dv/.test(render)) throw new Error("renderCity does not show the contract's Δv");
  if (!/m-city-mass/.test(render)) throw new Error("renderCity does not show the contract's mass");
  if (!/m-city-risk/.test(render)) throw new Error("renderCity does not show the contract's risk");
  if (!/m-city-window/.test(render)) throw new Error("renderCity does not show the contract's window");
  if (!/m-city-price/.test(render)) throw new Error("renderCity does not show the contract's price");
  if (!/m-city-channel/.test(render)) throw new Error("renderCity does not show the arrival channel");
  if (!/m-city-debrief/.test(render)) throw new Error("renderCity does not show the debrief");
});

check("the render states the arrival channel and the price", (src) => {
  const render = fnBody(src, "renderCity");
  // The debrief states the arrival channel and the price -- the two things §11.1 promises.
  if (!/CHANNEL_NAMES/.test(render)) throw new Error("renderCity does not name the arrival channel");
  if (!/price_mcu/.test(render)) throw new Error("renderCity does not state the price");
});

check("the kernel contract model is proper and refusing", (rust) => {
  // The generation is deterministic: the same seed and path give the same contract.
  if (!/contract_generate/.test(rust)) throw new Error("city.rs does not define contract_generate");
  // The refusal: an invalid path code.
  if (!/path_code/.test(rust)) throw new Error("city.rs does not take a path code");
  if (!/return Contract::refused/.test(rust)) throw new Error("city.rs does not refuse an invalid path code");
  // The price is the kernel's price model.
  if (!/contract_price/.test(rust)) throw new Error("city.rs does not use the kernel's contract_price");
  // The channel is derived from the contract's own price and risk.
  if (!/derive_channel/.test(rust)) throw new Error("city.rs does not derive the channel");
  if (!/PHONE_PRICE_THRESHOLD_MCU/.test(rust)) throw new Error("city.rs does not use the phone price threshold");
  if (!/PHONE_RISK_THRESHOLD/.test(rust)) throw new Error("city.rs does not use the phone risk threshold");
  // The path modulation: "real economics."
  if (!/PathMod/.test(rust)) throw new Error("city.rs does not modulate by the company's path");
  if (!/SHED_DV_MULT/.test(rust)) throw new Error("city.rs does not use the shed Δv multiplier");
  if (!/PIRATE_DV_MULT/.test(rust)) throw new Error("city.rs does not use the pirate Δv multiplier");
  // The four channels.
  if (!/ContractChannel::Paper/.test(rust)) throw new Error("city.rs does not define the paper channel");
  if (!/ContractChannel::Phone/.test(rust)) throw new Error("city.rs does not define the phone channel");
  if (!/ContractChannel::Gate/.test(rust)) throw new Error("city.rs does not define the gate channel");
  if (!/ContractChannel::Bulletin/.test(rust)) throw new Error("city.rs does not define the bulletin channel");
  // The design hash pins the constants.
  if (!/city_design_hash/.test(rust)) throw new Error("city.rs does not define a design hash");
  if (!/use helicity_dmath::is_finite/.test(rust)) {
    throw new Error("city.rs does not import is_finite from helicity_dmath");
  }
});

/**
 * The exports the contract depends on. `contract_generate` generates a contract from a seed and
 * the company's path code, writes the parameters and the price, and derives the channel;
 * `city_design_hash` pins the generation constants. The boundary must be physical: the same seed
 * and path give the same contract (determinism), an invalid path code refuses with 0, different
 * paths give different contracts, the price is finite, the channel is one of the four, and the
 * design hash is stable.
 */
function verifyExports(ex) {
  const need = ["contract_generate", "city_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the contract's buffers");

  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 128) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OUT = NEED_BYTES;

  const runGenerate = (seed, path) => {
    const rc = ex.contract_generate(BigInt(seed), path, OUT);
    if (rc !== 6) return { rc, contract: null };
    return {
      rc,
      contract: {
        dv_km_s: dv.getFloat64(OUT, true),
        mass_kg: dv.getFloat64(OUT + 8, true),
        risk: dv.getFloat64(OUT + 16, true),
        window_days: dv.getFloat64(OUT + 24, true),
        price_mcu: dv.getFloat64(OUT + 32, true),
        channel: dv.getUint32(OUT + 40, true),
      },
    };
  };

  const problems = [];
  const EPS = 1e-9;

  // A valid contract: a rocket company, seed 42.
  let r = runGenerate(42, 0);
  if (r.rc !== 6) problems.push("contract_generate refused a valid seed and path");
  if (r.contract) {
    if (!Number.isFinite(r.contract.dv_km_s)) problems.push("the contract's Δv is not finite");
    if (!Number.isFinite(r.contract.mass_kg)) problems.push("the contract's mass is not finite");
    if (r.contract.risk < 0 || r.contract.risk > 1) problems.push("the contract's risk is not in [0, 1]");
    if (!Number.isFinite(r.contract.price_mcu)) problems.push("the contract's price is not finite");
    if (![0, 1, 2, 3].includes(r.contract.channel)) problems.push("the contract's channel is not one of the four");
  }

  // Determinism: the same seed and path give the same contract.
  const a = runGenerate(12345, 0);
  const b = runGenerate(12345, 0);
  if (a.rc !== 6 || b.rc !== 6) problems.push("determinism check refused a valid contract");
  else if (a.contract.dv_km_s !== b.contract.dv_km_s || a.contract.price_mcu !== b.contract.price_mcu || a.contract.channel !== b.contract.channel) {
    problems.push("the same seed and path gave different contracts");
  }

  // Different paths give different contracts (the path modulates the generation).
  const rocket = runGenerate(42, 0);
  const pirate = runGenerate(42, 3);
  if (rocket.rc !== 6 || pirate.rc !== 6) problems.push("the path-modulation check refused a valid contract");
  else if (rocket.contract.dv_km_s === pirate.contract.dv_km_s && rocket.contract.mass_kg === pirate.contract.mass_kg) {
    problems.push("different paths gave the same contract -- the path does not modulate");
  }

  // Refusal: an invalid path code.
  if (runGenerate(42, 99).rc !== 0) problems.push("an invalid path code did not refuse with 0");

  // The design hash: stable, and a u64 (BigInt).
  const h = ex.city_design_hash();
  if (typeof h !== "bigint") problems.push("city_design_hash is not a u64 (BigInt)");
  if (h !== ex.city_design_hash()) problems.push("the city design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the contract model: " + problems.join("; "));
  return `valid-contract, determinism, path-modulation, refusal-0, channel-valid, design-hash stable`;
}

/** Load a built module and verify the exports the contract depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's city writes the seed and the company's path code into linear
 * memory, hands them to the kernel, and reads the contract, its price, and its channel back -- and
 * that it does NOT generate a contract of its own. The shim kernel mimics the ABI contract
 * (generates a contract from the seed and path); the real model is checked in --wasm.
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
  const CHANNEL_NAMES = { 0: "paper", 1: "phone call", 2: "at the gate", 3: "bulletin board" };
  const shimKernel = {
    memory: mem,
    // A shim contract: generates a deterministic contract from the seed and path. The real model
    // is the kernel's -- this only exercises the page's layout and readback.
    contract_generate(seed, path, outOff) {
      if (path !== 0 && path !== 1 && path !== 2 && path !== 3) return 0;
      const dv = new DataView(mem.buffer);
      const s = Number(seed);
      dv.setFloat64(outOff, 7.0 + (s % 3), true);
      dv.setFloat64(outOff + 8, 500.0 + s, true);
      dv.setFloat64(outOff + 16, 0.4, true);
      dv.setFloat64(outOff + 24, 30.0, true);
      dv.setFloat64(outOff + 32, 100000.0 + s * 1000, true);
      dv.setUint32(outOff + 40, s % 4, true);
      return 6;
    },
    city_design_hash: () => 777n,
  };

  // The company state the page reads: a solvent rocket company (path 0).
  const companyState = () => ({ source: "wasm kernel", valid: true, balance: 0, pathCode: 0, bankrupt: false });

  // Grow the shim memory to cover the page's kernelScratch offset (4 MB + 256 KB scratch).
  while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(256);

  const fnSource = [
    "function kernelScratch(bytes) {",
    "  const k = kernelState.module;",
    "  if (!k || !k.memory) return null;",
    "  const off = 4 * 1024 * 1024;",
    "  if (k.memory.buffer.byteLength < off + bytes) return null;",
    "  return { dv: new DataView(k.memory.buffer), off: off };",
    "}",    "const city = { seed: 0 };",
    extract("cityState"),
    extract("renderCity"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel }, companyState };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { cityState, renderCity, city };");
  const { cityState, city: innerCity } = fn(...Object.values(sandbox));

  const results = [];
  const c = cityState();
  results.push(["the contract reads the kernel", c.valid === true && c.source === "wasm kernel"]);
  results.push(["the contract has finite parameters", c.contract && Number.isFinite(c.contract.dv_km_s) && Number.isFinite(c.contract.price_mcu)]);
  results.push(["the contract reports the channel", c.contract && [0, 1, 2, 3].includes(c.contract.channelCode)]);

  // A different seed: the page advances the seed and the kernel generates a new contract.
  innerCity.seed = 5;
  const c2 = cityState();
  results.push(["a new seed generates a new contract", c2.valid && c2.contract.dv_km_s !== c.contract.dv_km_s]);

  // A refusal: an invalid company state (path code) makes the contract refuse.
  const sandbox2 = { kernelState: { module: shimKernel }, companyState: () => ({ source: "wasm kernel", valid: false, balance: NaN, pathCode: null, bankrupt: false }) };
  const fn2 = new Function(...Object.keys(sandbox2), fnSource + "\nreturn { cityState };");
  const { cityState: cityState2 } = fn2(...Object.values(sandbox2));
  const c3 = cityState2();
  results.push(["an invalid company state refuses the contract", c3.valid === false]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the city writes the seed and the company state to the kernel and reads the contract back");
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
  console.log(`${failed} city check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} city checks passed`);
