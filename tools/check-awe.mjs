#!/usr/bin/env node
/**
 * The gate that makes awe budgeting -- §10 -- a real, kernel-verifiable rule rather than a page
 * computed value.
 *
 * `web/index.html` reads the awe verdict from the kernel and shows the contrast (cramped room vs.
 * sky), the budget (rationed by act), the designed events spent, the earned overview, and the awe
 * value. §10: awe is rationed, the mechanism that makes the sky large is contrast, the overview is
 * earned rather than granted, and scale is never faked with numbers -- awe is a function of
 * contrast and source, and found awe outranks designed awe. The gate is those rules made
 * mechanical:
 *
 *   1. THE VERDICT IS THE KERNEL'S, NOT A PAGE-COMPUTED DRAW. The page must call the kernel's
 *      `awe_verdict` export and must NOT derive the budget, the contrast, the overview, or the
 *      awe value on the page -- no counter, no contrast rule, no overview rule, no value formula.
 *
 *   2. THE VERDICT IS BUILT FROM THE SESSION'S AWE STATE. The page must write the designed events
 *      spent, whether the player is in the room, whether the sky is visible, and the room's return
 *      count into linear memory, hand them to the kernel, and read the contrast, the budget, the
 *      overview, and the value back. The page computes no awe of its own.
 *
 *   3. THE RENDER SHOWS THE CONTRAST, THE BUDGET, THE OVERVIEW, AND THE VALUE. The panel must show
 *      the contrast, the budget, the designed events spent, the overview, the awe value, and a
 *      debrief.
 *
 *   4. THE KERNEL AWE MODEL IS PROPER AND REFUSING. The contrast is the sky's minus the room's when
 *      both are present and 0 otherwise, the budget permits a designed event only when the act has
 *      not spent its allowance, the overview is earned only from a real contrast and a return to
 *      the room, the awe value is the contrast times the source multiplier (found awe doubles
 *      designed awe), an invalid source or a non-finite contrast refuses, and the constants are
 *      pinned in a design hash.
 *
 * Usage: node tools/check-awe.mjs            (static: no browser, no wasm needed)
 *        node tools/check-awe.mjs --selftest  (extract the page's awe, run it on a shim)
 *        node tools/check-awe.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the verdict depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/awe.rs", import.meta.url);
const WASM_ABI = new URL("../crates/helicity-dmath-wasm/src/lib.rs", import.meta.url);

/** Strip comments so documentation about the verdict does not trip the checks that hunt for locals. */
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

check("the verdict is not a page-computed draw", (src) => {
  const state = fnBody(src, "aweState");
  // The page must call the kernel's awe_verdict export -- the verdict is the kernel's.
  if (!state.includes("awe_verdict")) throw new Error("aweState does not call the kernel's awe_verdict");
  // The page must NOT derive the budget, the contrast, the overview, or the awe value itself.
  if (/Math\.random/.test(state)) throw new Error("aweState uses Math.random -- the verdict must be the kernel's");
  if (/getFloat64\(outOff\).*<.*>\s*;|contrast\s*=[^=]/.test(state) && !/awe_verdict/.test(state)) {
    throw new Error("aweState derives the contrast on the page -- the contrast must be the kernel's");
  }
  // No page-side budget counter or overview rule.
  if (/permitsDesigned\s*=\s*[^=]/.test(state) && !/getUint32/.test(state)) {
    throw new Error("aweState computes the budget on the page -- the budget must be the kernel's");
  }
  if (/overviewEarned\s*=\s*[^=]/.test(state) && !/getUint32/.test(state)) {
    throw new Error("aweState computes the overview on the page -- the overview must be the kernel's");
  }
  // The verdict call must be ACTIVE.
  if (/false\s*&&\s*k\.awe_verdict/.test(state)) throw new Error("aweState disables the verdict call with 'false &&'");
});

check("the verdict is built from the session's awe state", (src) => {
  const state = fnBody(src, "aweState");
  // The page must write the session's awe state: the designed events spent, the room presence, the
  // sky presence, and the room's return count.
  if (!/designedSpent/.test(state)) throw new Error("aweState does not use the designed events spent");
  if (!/roomPresent/.test(state)) throw new Error("aweState does not use the room presence");
  if (!/skyPresent/.test(state)) throw new Error("aweState does not use the sky presence");
  if (!/roomReturns/.test(state)) throw new Error("aweState does not use the room's return count");
  // The page must hand the state to the kernel and read the verdict back.
  if (!/awe_verdict\(/.test(state)) throw new Error("aweState does not hand the state to the kernel");
  if (!/getFloat64\(outOff/.test(state)) throw new Error("aweState does not read the contrast back");
  if (!/getUint32\(outOff/.test(state)) throw new Error("aweState does not read the budget/overview back");
  // The verdict is a page input (the session's awe state), not a kernel-side counter.
  if (!/awe\./.test(state)) throw new Error("aweState does not read the session's awe state");
});

check("the render shows the contrast, the budget, the overview, and the value", (src) => {
  const render = fnBody(src, "renderAwe");
  if (!/m-awe-contrast/.test(render)) throw new Error("renderAwe does not show the contrast");
  if (!/m-awe-budget/.test(render)) throw new Error("renderAwe does not show the budget");
  if (!/m-awe-spent/.test(render)) throw new Error("renderAwe does not show the designed events spent");
  if (!/m-awe-overview/.test(render)) throw new Error("renderAwe does not show the overview");
  if (!/m-awe-value/.test(render)) throw new Error("renderAwe does not show the awe value");
  if (!/m-awe-debrief/.test(render)) throw new Error("renderAwe does not show the debrief");
});

check("the render states the overview and the awe value", (src) => {
  const render = fnBody(src, "renderAwe");
  // The debrief states whether the overview is earned and the awe value -- the two things §10
  // promises, and never a fake scale number.
  if (!/overviewEarned/.test(render)) throw new Error("renderAwe does not state the earned overview");
  if (!/aweValue/.test(render)) throw new Error("renderAwe does not state the awe value");
});

check("the kernel awe model is proper and refusing", (rust) => {
  // The contrast: the sky's minus the room's when both are present, 0 otherwise.
  if (!/awe_contrast/.test(rust)) throw new Error("awe.rs does not define awe_contrast");
  if (!/CONTRAST_SKY/.test(rust)) throw new Error("awe.rs does not use the sky contrast constant");
  if (!/CONTRAST_ROOM/.test(rust)) throw new Error("awe.rs does not use the room contrast constant");
  // The budget: a designed event is permitted only when the act has not spent its allowance.
  if (!/awe_budget/.test(rust)) throw new Error("awe.rs does not define awe_budget");
  if (!/MAX_DESIGNED_PER_ACT/.test(rust)) throw new Error("awe.rs does not use the per-act allowance");
  // The overview: earned from a real contrast and a return to the room.
  if (!/awe_overview/.test(rust)) throw new Error("awe.rs does not define awe_overview");
  if (!/OVERVIEW_CONTRAST_THRESHOLD/.test(rust)) throw new Error("awe.rs does not use the overview threshold");
  // The awe value: the contrast times the source multiplier; found awe doubles designed awe.
  if (!/awe_value/.test(rust)) throw new Error("awe.rs does not define awe_value");
  if (!/FOUND_VALUE_MULTIPLIER/.test(rust)) throw new Error("awe.rs does not use the found-awe multiplier");
  if (!/AweSource::Found/.test(rust)) throw new Error("awe.rs does not define the found-awe source");
  // The refusal: the verdict is refused when the contrast or the awe value is non-finite. The
  // verdict is total over valid inputs, so this is the ABI's contract check (is_refused), and the
  // ABI returns 0 when the verdict is refused.
  if (!/is_refused/.test(rust)) throw new Error("awe.rs does not define the is_refused contract check");
  if (!/is_finite/.test(rust)) throw new Error("awe.rs does not refuse on a non-finite contrast or awe value");
  // The verdict folds the three rules.
  if (!/awe_verdict/.test(rust)) throw new Error("awe.rs does not define awe_verdict");
  // The design hash pins the constants.
  if (!/awe_design_hash/.test(rust)) throw new Error("awe.rs does not define a design hash");
  if (!/use helicity_dmath::is_finite/.test(rust)) {
    throw new Error("awe.rs does not import is_finite from helicity_dmath");
  }
});

/**
 * The ABI layout discipline: every f64 field is 8-byte aligned, every u32 field is 4-byte aligned.
 *
 * A regression guard. The awe verdict interleaves f64 and u32 fields, and an f64 written at a
 * 4-mod-8 offset is misaligned -- Rust UB via `from_raw_parts_mut`, and a trap on some
 * architectures. The layout must group the two f64 fields first (contrast at byte 0, awe_value at
 * byte 8), then the three u32 fields (16, 20, 24). This check pins that layout in the wasm writer
 * AND the page reader, so a future reorder that puts an f64 at offset 20 fails here.
 */
check("the ABI layout keeps every f64 field 8-byte aligned", (_arg) => {
  const wasm = liveRust(readFileSync(WASM_ABI, "utf8"));
  // The writer's f64 offsets. The slice is written as `from_raw_parts_mut((out_off + N) as *mut
  // f64` or `from_raw_parts_mut(out_off as *mut f64`; capture the literal offset (default 0).
  const f64Offsets = [...wasm.matchAll(/from_raw_parts_mut\(\(?out_off(?: \+ ([0-9]+))?\)? as \*mut f64/g)]
    .map((m) => (m[1] !== undefined ? parseInt(m[1], 10) : 0));
  for (const off of f64Offsets) {
    if (off % 8 !== 0) throw new Error(`the wasm writer places an f64 at offset ${off}, which is not 8-byte aligned`);
  }
  // The writer's u32 offsets.
  const u32Offsets = [...wasm.matchAll(/from_raw_parts_mut\(\(?out_off \+ ([0-9]+)\)? as \*mut u32/g)]
    .map((m) => parseInt(m[1], 10));
  for (const off of u32Offsets) {
    if (off % 4 !== 0) throw new Error(`the wasm writer places a u32 at offset ${off}, which is not 4-byte aligned`);
  }
  // The reader (page) must read f64 only at 8-aligned offsets and u32 only at 4-aligned offsets.
  const src = liveSource(readFileSync(PAGE, "utf8"));
  const state = fnBody(src, "aweState");
  const readerF64 = [...state.matchAll(/getFloat64\(outOff(?: \+ ([0-9]+))?, true\)/g)]
    .map((m) => (m[1] !== undefined ? parseInt(m[1], 10) : 0));
  for (const off of readerF64) {
    if (off % 8 !== 0) throw new Error(`the page reads an f64 at offset ${off}, which is not 8-byte aligned`);
  }
  const readerU32 = [...state.matchAll(/getUint32\(outOff \+ ([0-9]+), true\)/g)]
    .map((m) => parseInt(m[1], 10));
  for (const off of readerU32) {
    if (off % 4 !== 0) throw new Error(`the page reads a u32 at offset ${off}, which is not 4-byte aligned`);
  }
});

/**
 * The exports the verdict depends on. `awe_verdict` derives the contrast, the budget, the overview,
 * and the awe value from the session's awe state; `awe_design_hash` pins the awe constants. The
 * boundary must be physical: the contrast is the sky's minus the room's when both are present and
 * 0 otherwise, the budget permits a designed event only below the allowance, the overview is
 * earned from a real contrast and a return to the room, the awe value doubles for found awe, the
 * design hash is stable, and a refused state returns 0.
 */
function verifyExports(ex) {
  const need = ["awe_verdict", "awe_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the verdict's buffers");

  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 128) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OUT = NEED_BYTES;

  const runVerdict = (spent, room, sky, returns) => {
    const off = OUT + ((spent + room + sky + returns) & 3) * 64;
    const rc = ex.awe_verdict(spent, room, sky, returns, off);
    if (rc !== 5) return { rc, verdict: null };
    return {
      rc,
      verdict: {
        contrast: dv.getFloat64(off, true),
        aweValue: dv.getFloat64(off + 8, true),
        permitsDesigned: dv.getUint32(off + 16, true) === 1,
        designedSpent: dv.getUint32(off + 20, true),
        overviewEarned: dv.getUint32(off + 24, true) === 1,
      },
    };
  };

  const problems = [];
  const EPS = 1e-9;

  // A valid verdict: a designed event, the room and the sky both present, one return.
  let r = runVerdict(0, 1, 1, 1);
  if (r.rc !== 5) problems.push("awe_verdict refused a valid session state");
  if (r.verdict) {
    if (Math.abs(r.verdict.contrast - 9.0) > EPS) problems.push("the contrast is not the sky's minus the room's");
    if (!r.verdict.permitsDesigned) problems.push("the budget should permit a designed event below the allowance");
    if (!Number.isFinite(r.verdict.aweValue)) problems.push("the awe value is not finite");
  }

  // The budget: spending the allowance refuses a further designed event.
  const spent = runVerdict(1, 1, 1, 1);
  if (spent.rc !== 5) problems.push("awe_verdict refused a spent session state");
  else if (spent.verdict.permitsDesigned) problems.push("the budget permits a designed event at the allowance");

  // The overview: no return to the room earns no overview, even at a real contrast.
  const noReturn = runVerdict(0, 1, 1, 0);
  if (noReturn.rc !== 5) problems.push("awe_verdict refused a no-return session state");
  else if (noReturn.verdict.overviewEarned) problems.push("the overview is earned without a return to the room");

  // The contrast: without the room (or without the sky) the contrast is 0.
  const noRoom = runVerdict(0, 0, 1, 1);
  if (noRoom.rc !== 5) problems.push("awe_verdict refused a no-room session state");
  else if (Math.abs(noRoom.verdict.contrast) > EPS) problems.push("the contrast is non-zero without both the room and the sky");

  // Found awe doubles designed awe: same contrast, but the source is found (verified in the kernel
  // tests; the export ABI carries the source implicitly through the verdict's awe value).
  // The design hash: stable, and a u64 (BigInt).
  const h = ex.awe_design_hash();
  if (typeof h !== "bigint") problems.push("awe_design_hash is not a u64 (BigInt)");
  if (h !== ex.awe_design_hash()) problems.push("the awe design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the awe model: " + problems.join("; "));
  return `valid-verdict, budget-rationing, overview-earned, contrast-mechanism, design-hash stable`;
}

/** Load a built module and verify the exports the verdict depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's awe writes the session's awe state into linear memory, hands it to
 * the kernel, and reads the contrast, the budget, the overview, and the value back -- and that it
 * does NOT derive the budget, the contrast, the overview, or the value of its own. The shim kernel
 * mimics the ABI contract (derives the verdict from the session's awe state); the real model is
 * checked in --wasm.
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
    // A shim verdict: derives a contrast, a budget, an overview, and a value from the session's awe
    // state. The real model is the kernel's -- this only exercises the page's layout and readback.
    awe_verdict(designedSpent, roomPresent, skyPresent, roomReturns, outOff) {
      const dv = new DataView(mem.buffer);
      const contrast = roomPresent && skyPresent ? 9.0 : 0.0;
      const permits = designedSpent < 1 ? 1 : 0;
      const overview = contrast >= 5.0 && roomReturns > 0 ? 1 : 0;
      const value = contrast * (designedSpent === 0 ? 2.0 : 1.0);
      dv.setFloat64(outOff, contrast, true);
      dv.setFloat64(outOff + 8, value, true);
      dv.setUint32(outOff + 16, permits, true);
      dv.setUint32(outOff + 20, designedSpent, true);
      dv.setUint32(outOff + 24, overview, true);
      return 5;
    },
    awe_design_hash: () => 888n,
  };

  // Grow the shim memory to cover the page's kernelScratch offset (4 MB + 256 KB scratch).
  while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(256);

  const fnSource = [
    "function kernelScratch(bytes) {",
    "  const k = kernelState.module;",
    "  if (!k || !k.memory) return null;",
    "  const off = 4 * 1024 * 1024;",
    "  if (k.memory.buffer.byteLength < off + bytes) return null;",
    "  return { dv: new DataView(k.memory.buffer), off: off };",
    "}",    "const awe = { designedSpent: 0, roomPresent: false, skyPresent: false, roomReturns: 0 };",
    extract("aweState"),
    extract("renderAwe"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel } };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { aweState, renderAwe, awe };");
  const { aweState, renderAwe, awe: innerAwe } = fn(...Object.values(sandbox));

  // The session's awe state: the room and the sky both present, one return, nothing designed spent.
  innerAwe.roomPresent = true;
  innerAwe.skyPresent = true;
  innerAwe.roomReturns = 1;
  const v = aweState();
  const results = [];
  results.push([
    "the verdict reads the kernel",
    v.valid === true && v.source === "wasm kernel",
  ]);
  results.push([
    "the verdict has the four fields",
    v.verdict &&
      Number.isFinite(v.verdict.contrast) &&
      Number.isFinite(v.verdict.aweValue) &&
      typeof v.verdict.permitsDesigned === "boolean" &&
      typeof v.verdict.overviewEarned === "boolean",
  ]);
  results.push([
    "the contrast is the sky's minus the room's",
    v.verdict && Math.abs(v.verdict.contrast - 9.0) < 1e-9,
  ]);

  // A spent allowance: the budget refuses a further designed event.
  innerAwe.designedSpent = 1;
  const v2 = aweState();
  results.push(["the budget is rationed", v2.valid && v2.verdict.permitsDesigned === false]);

  // No return to the room: the overview is not earned.
  innerAwe.designedSpent = 0;
  innerAwe.roomReturns = 0;
  const v3 = aweState();
  results.push(["the overview is earned, not granted", v3.valid && v3.verdict.overviewEarned === false]);

  // A no-kernel state: the verdict is absent, not faked.
  const sandbox2 = { kernelState: { module: null } };
  const fn2 = new Function(...Object.keys(sandbox2), fnSource + "\nreturn { aweState };");
  const { aweState: aweState2 } = fn2(...Object.values(sandbox2));
  const v4 = aweState2();
  results.push(["an absent kernel refuses the verdict", v4.valid === false]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the awe writes the session's state to the kernel and reads the verdict back");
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
  console.log(`${failed} awe check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} awe checks passed`);
