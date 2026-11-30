#!/usr/bin/env node
/**
 * The gate that makes the company balance sheet and the bankruptcy ending a real, kernel-verifiable
 * state rather than a page-computed total (§12.2).
 *
 * `web/index.html` shows the company's running balance, whether it is bankrupt, and the recovery
 * path. §12.2: "Bankruptcy is real, recoverable (you keep your knowledge and your Akashi), and
 * moves you to a different path — the backyard shed, the freelancer, the pirate. A game about
 * competence must allow you to lose the company without losing the skill." The gate is those rules
 * made mechanical:
 *
 *   1. THE BALANCE IS THE KERNEL'S, NOT A PAGE-COMPUTED TOTAL. The balance is a fold of the
 *      missions' margins. The page must call the kernel's `company_balance` export and must NOT
 *      accumulate the margins itself -- no running total, no `+=` over the margins, no balance
 *      assignment on the page.
 *
 *   2. THE BALANCE IS BUILT FROM THE ARCHIVE'S MARGINS. The page must read each mission's margin
 *      from the archive, write them into linear memory, hand them to the kernel, and read the
 *      balance back. The page computes no balance of its own.
 *
 *   3. THE STATE IS THE KERNEL'S. The page must call `company_state` and read the recovery path
 *      and the bankrupt flag back. The path is a function of the balance, not a page-side rule.
 *
 *   4. THE RENDER SHOWS THE BALANCE, THE PATH, AND THE DEBRIEF. The panel must show the balance,
 *      the path, and a debrief that states whether the company is solvent or bankrupt.
 *
 *   5. THE KERNEL BALANCE MODEL IS PROPER AND REFUSING. The balance is the sum of the margins,
 *      refuses a non-finite margin and an overflow, the state derives the bankrupt flag and the
 *      recovery path (solvent → the company; bankrupt → shed / freelancer / pirate by debt depth),
 *      refuses a non-finite balance, and the tiers are pinned in a design hash.
 *
 * Usage: node tools/check-company.mjs            (static: no browser, no wasm needed)
 *        node tools/check-company.mjs --selftest  (extract the page's company, run it on a shim)
 *        node tools/check-company.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the balance depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/company.rs", import.meta.url);

/** Strip comments so documentation about the balance does not trip the checks that hunt for locals. */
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

check("the balance is not a page-computed total", (src) => {
  const state = fnBody(src, "companyState");
  // The page must call the kernel's company_balance export -- the balance is the kernel's.
  if (!state.includes("company_balance")) throw new Error("companyState does not call the kernel's company_balance");
  // The page must NOT accumulate the margins or assign a balance of its own.
  if (/\bbalance\s*(\+=|=)\s*[^=]/.test(state) && !/dv\.getFloat64\(balanceOff/.test(state)) {
    throw new Error("companyState assigns or accumulates a balance on the page -- the balance must be the kernel's");
  }
  if (/margins\.reduce|margins\.forEach\([^)]*\+\+|for \([^)]*\) \{[^}]*balance \+=/.test(state)) {
    throw new Error("companyState accumulates the margins on the page -- the balance must be the kernel's fold");
  }
  // The summary call must be ACTIVE.
  if (/false\s*&&\s*k\.company_balance/.test(state)) throw new Error("companyState disables the balance call with 'false &&'");
});

check("the balance is built from the archive's margins", (src) => {
  const state = fnBody(src, "companyState");
  // The page must read each mission's margin from the archive.
  if (!/archive/.test(state)) throw new Error("companyState does not read the archive");
  if (!/readings\.margin/.test(state)) throw new Error("companyState does not read each mission's margin");
  // The page must hand the margins to the kernel and read the balance back.
  if (!/company_balance\(/.test(state)) throw new Error("companyState does not hand the margins to the kernel");
  if (!/company_state\(/.test(state)) throw new Error("companyState does not ask the kernel for the state");
  if (!/getFloat64\(balanceOff/.test(state)) throw new Error("companyState does not read the balance back");
  if (!/getUint32\(stateOff/.test(state)) throw new Error("companyState does not read the path and bankrupt flag back");
});

check("the render shows the balance, the path, and the debrief", (src) => {
  const render = fnBody(src, "renderCompany");
  if (!/m-company-balance/.test(render)) throw new Error("renderCompany does not show the balance");
  if (!/m-company-path/.test(render)) throw new Error("renderCompany does not show the path");
  if (!/m-company-debrief/.test(render)) throw new Error("renderCompany does not show the debrief");
});

check("the render states the bankruptcy and the recovery path", (src) => {
  const render = fnBody(src, "renderCompany");
  // The debrief states whether the company is solvent or bankrupt, and on which recovery path --
  // the two outcomes §12.2 promises.
  if (!/bankrupt/.test(render)) throw new Error("renderCompany does not state the bankruptcy");
  if (!/solvent|recovery|shed|freelancer|pirate/.test(render)) {
    throw new Error("renderCompany does not state the recovery path");
  }
});

check("the kernel balance model is proper and refusing", (rust) => {
  // The balance is the sum of the margins -- a fold.
  if (!/let mut balance = 0\.0/.test(rust)) throw new Error("company.rs does not fold the margins from 0");
  if (!/balance \+= \*m/.test(rust)) throw new Error("company.rs does not accumulate the margins");
  // The refusals: a non-finite margin and an overflow.
  if (!/!is_finite\(\*m\)/.test(rust)) throw new Error("company.rs does not refuse a non-finite margin");
  if (!/!is_finite\(balance\)/.test(rust)) throw new Error("company.rs does not refuse an overflow");
  if (!/f64::NAN/.test(rust)) throw new Error("company.rs does not refuse with NaN");
  // The state: bankrupt is a negative balance; the path is a function of the balance.
  if (!/balance_mcu < 0\.0/.test(rust)) throw new Error("company.rs does not derive the bankrupt flag from the balance");
  if (!/SHED_DEBT_LIMIT_MCU/.test(rust)) throw new Error("company.rs does not use the shed tier");
  if (!/FREELANCER_DEBT_LIMIT_MCU/.test(rust)) throw new Error("company.rs does not use the freelancer tier");
  if (!/CompanyPath::Pirate/.test(rust)) throw new Error("company.rs does not derive the pirate path");
  if (!/CompanyPath::BackyardShed/.test(rust)) throw new Error("company.rs does not derive the shed path");
  if (!/CompanyPath::Freelancer/.test(rust)) throw new Error("company.rs does not derive the freelancer path");
  if (!/CompanyPath::RocketCompany/.test(rust)) throw new Error("company.rs does not derive the company path");
  // The refusal: a non-finite balance has no state.
  if (!/!is_finite\(balance_mcu\)/.test(rust)) throw new Error("company.rs does not refuse a non-finite balance");
  if (!/return None/.test(rust)) throw new Error("company.rs does not refuse the state with None");
  // The design hash pins the tiers.
  if (!/company_design_hash/.test(rust)) throw new Error("company.rs does not define a design hash");
  if (!/use helicity_dmath::is_finite/.test(rust)) {
    throw new Error("company.rs does not import is_finite from helicity_dmath");
  }
});

/**
 * The exports the balance depends on. `company_balance` reads the missions' margins from linear
 * memory and folds them into the running balance; `company_state` writes the recovery path and the
 * bankrupt flag; `company_design_hash` pins the debt tiers. The boundary must be physical: the
 * reference balance matches the sum, a non-finite margin or an over-cap log refuses with 0, the
 * state derives solvent / shed / freelancer / pirate and refuses a non-finite balance, and the
 * design hash is stable.
 */
function verifyExports(ex) {
  const need = ["company_balance", "company_state", "company_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the balance's buffers");

  const EPS = 1e-6;
  const problems = [];
  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 64) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const MARGINS = NEED_BYTES;
  const BALANCE = NEED_BYTES + 64;
  const STATE = NEED_BYTES + 128;

  const runBalance = (margins) => {
    margins.forEach((m, i) => dv.setFloat64(MARGINS + i * 8, m, true));
    const rc = ex.company_balance(MARGINS, margins.length, BALANCE);
    return { rc, balance: dv.getFloat64(BALANCE, true) };
  };
  const runState = (balance) => {
    const rc = ex.company_state(balance, STATE);
    return { rc, path: rc === 2 ? dv.getUint32(STATE, true) : null, bankrupt: rc === 2 ? dv.getUint32(STATE + 4, true) : null };
  };

  // The reference margin log: three missions' balance sheets. The balance is their sum.
  const ref = [23_414.04, -10_997.08, 50_000.0];
  let r = runBalance(ref);
  if (r.rc !== 1) problems.push("company_balance refused a valid margin log");
  if (Math.abs(r.balance - 62_416.96) > EPS) {
    problems.push(`the reference balance is ${r.balance}, not 62416.96`);
  }

  // An empty log is a balance of zero.
  r = runBalance([]);
  if (r.rc !== 1 || Math.abs(r.balance) > EPS) problems.push("an empty log is not a zero balance");

  // Refusals: a non-finite margin and an over-cap log.
  if (runBalance([NaN]).rc !== 0) problems.push("a non-finite margin did not refuse with 0");
  if (runBalance([1e308, 1e308]).rc !== 0) problems.push("an overflowing sum did not refuse with 0");
  if (ex.company_balance(MARGINS, 999, BALANCE) !== 0) problems.push("an over-cap log did not refuse with 0");

  // The state: solvent, and the three recovery paths by debt depth.
  let s = runState(62_416.96);
  if (s.rc !== 2 || s.path !== 0 || s.bankrupt !== 0) problems.push("a solvent balance is not the company, not bankrupt");
  s = runState(-1.0);
  if (s.rc !== 2 || s.path !== 1 || s.bankrupt !== 1) problems.push("the shallowest debt is not the shed");
  s = runState(-50_001.0);
  if (s.rc !== 2 || s.path !== 2) problems.push("a deeper debt is not the freelancer");
  s = runState(-250_001.0);
  if (s.rc !== 2 || s.path !== 3) problems.push("the deepest debt is not the pirate");
  // Refusal: a non-finite balance has no state.
  if (runState(NaN).rc !== 0) problems.push("a non-finite balance did not refuse the state with 0");

  // The design hash pins the tiers: stable, and a u64 (BigInt).
  const h = ex.company_design_hash();
  if (typeof h !== "bigint") problems.push("company_design_hash is not a u64 (BigInt)");
  if (h !== ex.company_design_hash()) problems.push("the company design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the balance model: " + problems.join("; "));
  return `reference-sum, empty-zero, refusals-0, state-solvent/shed/freelancer/pirate/refusal, design-hash stable`;
}

/** Load a built module and verify the exports the balance depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's company builds the balance from the archive's margins, hands them
 * to the kernel, and reads the balance, the path and the bankrupt flag back -- and that it does NOT
 * compute the balance of its own. The shim kernel mimics the ABI contract (folds the margins,
 * derives the state); the real model is checked in --wasm.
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
  const PATH_NAMES = { 0: "rocket company", 1: "backyard shed", 2: "freelancer", 3: "pirate" };
  const shimKernel = {
    memory: mem,
    // A shim balance: folds the margins the page wrote. The real model is the kernel's -- this
    // only exercises the page's layout and readback.
    company_balance(marginsOff, n, balanceOff) {
      let sum = 0;
      const dv = new DataView(mem.buffer);
      for (let i = 0; i < n; i++) sum += dv.getFloat64(marginsOff + i * 8, true);
      dv.setFloat64(balanceOff, sum, true);
      return 1;
    },
    company_state(balance, stateOff) {
      const dv = new DataView(mem.buffer);
      const bankrupt = balance < 0;
      const path = !bankrupt ? 0 : balance <= -1 && balance > -50001 ? 1 : balance > -250001 ? 2 : 3;
      dv.setUint32(stateOff, path, true);
      dv.setUint32(stateOff + 4, bankrupt ? 1 : 0, true);
      return 2;
    },
    company_design_hash: () => 666n,
  };

  // The archive the page reads: two missions with finite margins and one without.
  const archive = [
    { type: "mission", readings: { margin: 23414.04 } },
    { type: "mission", readings: { margin: -10997.08 } },
    { type: "mission", readings: { margin: 50000.0 } },
    { type: "mission", readings: { margin: null } },
    { type: "pad" },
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
    "}",    "const archive = " + JSON.stringify(archive) + ";",
    extract("companyState"),
    extract("renderCompany"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel } };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { companyState, renderCompany, archive };");
  const { companyState, archive: innerArchive } = fn(...Object.values(sandbox));

  const results = [];
  const c = companyState();
  results.push(["the balance reads the kernel", c.valid === true && c.source === "wasm kernel"]);
  results.push(["the balance skips a non-finite margin", c.balance === 23414.04 - 10997.08 + 50000.0]);
  results.push(["the balance reports the bankrupt flag", c.bankrupt === false]);
  results.push(["the state reports the path", c.pathCode === 0]);

  // A negative balance: the page reads the bankrupt flag and the recovery path from the kernel.
  // Mutate the archive the function actually closed over (the one returned above).
  innerArchive[0].readings.margin = -1.0;
  innerArchive[1].readings.margin = 0;
  innerArchive[2].readings.margin = 0;
  const c2 = companyState();
  results.push(["a negative balance is bankrupt", c2.bankrupt === true]);
  results.push(["a negative balance reports the recovery path", c2.pathCode === 1]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the balance folds the archive's margins in the kernel and reads the state back");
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
  console.log(`${failed} company check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} company checks passed`);
