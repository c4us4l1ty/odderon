#!/usr/bin/env node
/**
 * The gate that makes the two visors and the adaptive help a real, kernel-verifiable state rather
 * than a page-side presentation choice (§13.1, §13.2).
 *
 * `web/index.html` shows the visor mode (annotated / raw) and the help that has arrived. §13.1:
 * "visor down (annotated, Eidos, cause-and-effect language) and visor up (raw instruments,
 * ranked). The player flips a physical object to change it. Same physics. No mode-selection
 * menu." §13.2: "when the player is stuck (repeated identical failure), help arrives as a person:
 * a colleague walks over, or the protégé asks a question, or the drawer has a note in someone
 * else's handwriting. Never a popup. Never 'hint'." The gate is those rules made mechanical:
 *
 *   1. THE VISOR MODE IS THE KERNEL'S, NOT A PAGE-COMPUTED PRESENTATION. The visor position is a
 *      player input (a physical object flipped), but what each position SHOWS is the kernel's
 *      rule: the page must call the kernel's `visor_mode` export and read the mode back. The page
 *      must NOT decide what a visor displays -- no `mode = position ? ... : ...`, no hardcoded
 *      annotated/raw mapping on the page.
 *
 *   2. THE STUCK VERDICT AND HELP KIND ARE THE KERNEL'S. "Repeated identical failure" is a
 *      property of the mission log, not a page-side counter. The page must call the kernel's
 *      `help_state` export and read the stuck flag, the help kind and the streak back. The page
 *      must NOT compute stuckness or pick a help kind itself -- no streak counter, no help rule.
 *
 *   3. THE HELP IS BUILT FROM THE ARCHIVE'S OUTCOMES. The page must read each mission's outcome
 *      from the archive (whether its achieved Δv met its budget), write the outcomes into linear
 *      memory, hand them to the kernel, and read the verdict back.
 *
 *   4. THE RENDER SHOWS THE MODE, THE HELP, AND THE DEBRIEF. The panel must show the visor mode,
 *      the help that has arrived, and a debrief that states the mode and, when stuck, the help --
 *      which arrives as a person, never a popup.
 *
 *   5. THE KERNEL VISOR/HELP MODEL IS PROPER AND REFUSING. The mode maps down→annotated,
 *      up→raw and refuses an invalid visor code; the help folds the trailing run of misses,
 *      derives stuck at the threshold, escalates the help with the streak depth (colleague →
 *      protégé → drawer note), a met mission breaks the streak, and the thresholds are pinned in
 *      a design hash.
 *
 * Usage: node tools/check-visor.mjs            (static: no browser, no wasm needed)
 *        node tools/check-visor.mjs --selftest  (extract the page's visor, run it on a shim)
 *        node tools/check-visor.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the visor depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/visor.rs", import.meta.url);

/** Strip comments so documentation about the visor does not trip the checks that hunt for locals. */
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

check("the visor mode is not a page-computed presentation", (src) => {
  const state = fnBody(src, "visorState");
  // The page must call the kernel's visor_mode export -- the mode is the kernel's rule.
  if (!state.includes("visor_mode")) throw new Error("visorState does not call the kernel's visor_mode");
  // The page must NOT decide what a visor displays. No hardcoded annotated/raw mapping driven by
  // the position on the page.
  if (/modeCode\s*=\s*visorState\.position\s*\?/.test(state)) {
    throw new Error("visorState derives the mode from the position on the page -- the mode must be the kernel's");
  }
  if (/modeName\s*=\s*['\"]annotated['\"]\s*:\s*['\"]raw['\"]/.test(state) && !/modeCode === 0/.test(state)) {
    throw new Error("visorState hardcodes the annotated/raw mapping on the page");
  }
  // The summary call must be ACTIVE.
  if (/false\s*&&\s*k\.visor_mode/.test(state)) throw new Error("visorState disables the mode call with 'false &&'");
});

check("the stuck verdict and help kind are not page-computed", (src) => {
  const state = fnBody(src, "visorState");
  // The page must call the kernel's help_state export and read the verdict back.
  if (!/help_state\(/.test(state)) throw new Error("visorState does not call the kernel's help_state");
  if (!/getUint32\(helpOff/.test(state)) throw new Error("visorState does not read the stuck/help/streak verdict back");
  // The page must NOT compute stuckness or pick a help kind itself -- no streak counter on the
  // page, no help rule.
  if (/streak\s*\+=\s*1/.test(state) && !/streak = dv\.getUint32/.test(state)) {
    throw new Error("visorState accumulates a streak on the page -- the streak must be the kernel's");
  }
  if (/helpCode\s*=\s*streak\s*>=\s*\d/.test(state)) {
    throw new Error("visorState derives the help kind from the streak on the page -- the help must be the kernel's");
  }
  // The summary call must be ACTIVE.
  if (/false\s*&&\s*k\.help_state/.test(state)) throw new Error("visorState disables the help call with 'false &&'");
});

check("the help is built from the archive's outcomes", (src) => {
  const state = fnBody(src, "visorState");
  // The page must read each mission's outcome from the archive.
  if (!/archive/.test(state)) throw new Error("visorState does not read the archive");
  if (!/readings\.dv\s*>=\s*e\.params\.dv/.test(state)) {
    throw new Error("visorState does not read each mission's outcome (met the budget) from the archive");
  }
  // The page must hand the outcomes to the kernel and read the verdict back.
  if (!/help_state\(outOff/.test(state)) throw new Error("visorState does not hand the outcomes to the kernel");
  if (!/setUint8\(outOff/.test(state)) throw new Error("visorState does not write the outcomes into linear memory");
});

check("the render shows the mode, the help, and the debrief", (src) => {
  const render = fnBody(src, "renderVisor");
  if (!/m-visor-mode/.test(render)) throw new Error("renderVisor does not show the visor mode");
  if (!/m-visor-help/.test(render)) throw new Error("renderVisor does not show the help");
  if (!/m-visor-debrief/.test(render)) throw new Error("renderVisor does not show the debrief");
});

check("the render states the mode and the help as a person, never a popup", (src) => {
  const render = fnBody(src, "renderVisor");
  // The debrief states the visor mode.
  if (!/modeName/.test(render)) throw new Error("renderVisor does not state the visor mode");
  // When stuck, the help arrives as a person (§13.2). The debrief must not be a popup or a hint.
  if (/popup|hint/i.test(render) && !/never a popup/.test(render)) {
    throw new Error("renderVisor presents the help as a popup or hint -- §13.2 help arrives as a person");
  }
  if (!/stuck/.test(render)) throw new Error("renderVisor does not state the stuck verdict");
});

check("the kernel visor/help model is proper and refusing", (rust) => {
  // The visor mode: down→annotated, up→raw.
  if (!/Visor::Down\s*=>\s*VisorMode::Annotated/.test(rust)) throw new Error("visor.rs does not map visor down to annotated");
  if (!/Visor::Up\s*=>\s*VisorMode::Raw/.test(rust)) throw new Error("visor.rs does not map visor up to raw");
  // The visor refusal: an invalid code has no mode.
  if (!/from_code/.test(rust)) throw new Error("visor.rs does not parse the visor code with a refusal");
  if (!/_\s*=>\s*None/.test(rust)) throw new Error("visor.rs does not refuse an invalid visor code");
  // The help: the trailing run of misses is counted.
  if (!/iter\(\)\.rev\(\)/.test(rust)) throw new Error("visor.rs does not count the trailing run of misses");
  if (!/if o == 0/.test(rust)) throw new Error("visor.rs does not count a miss as a failure");
  // The stuck threshold and the escalation tiers.
  if (!/streak >= STUCK_STREAK/.test(rust)) throw new Error("visor.rs does not derive stuck at the threshold");
  if (!/COLLEAGUE_STREAK/.test(rust)) throw new Error("visor.rs does not use the colleague tier");
  if (!/PROTEGE_STREAK/.test(rust)) throw new Error("visor.rs does not use the protégé tier");
  if (!/DRAWER_STREAK/.test(rust)) throw new Error("visor.rs does not use the drawer tier");
  if (!/HelpKind::Colleague/.test(rust)) throw new Error("visor.rs does not derive the colleague help");
  if (!/HelpKind::Protege/.test(rust)) throw new Error("visor.rs does not derive the protégé help");
  if (!/HelpKind::DrawerNote/.test(rust)) throw new Error("visor.rs does not derive the drawer-note help");
  if (!/HelpKind::None/.test(rust)) throw new Error("visor.rs does not derive the no-help state");
  // The help arrives as a person (§13.2) -- a type, not a convention.
  if (!/arrives_as_person/.test(rust)) throw new Error("visor.rs does not carry that the help arrives as a person");
  if (!/matches!\(\s*self,\s*HelpKind::Colleague \| HelpKind::Protege \| HelpKind::DrawerNote\s*\)/.test(rust)) {
    throw new Error("visor.rs does not mark every real help as arriving as a person");
  }
  // The design hash pins the thresholds.
  if (!/visor_design_hash/.test(rust)) throw new Error("visor.rs does not define a design hash");
});

/**
 * The exports the visor depends on. `visor_mode` maps the visor position to what it shows;
 * `help_state` folds the missions' outcomes into the stuck verdict, the help kind and the streak;
 * `visor_design_hash` pins the thresholds. The boundary must be physical: the mode maps
 * down/up→annotated/raw and refuses an invalid code, the help derives not-stuck / colleague /
 * protégé / drawer-note by streak depth, a met mission breaks the streak, an over-cap log refuses
 * with 0, and the design hash is stable.
 */
function verifyExports(ex) {
  const need = ["visor_mode", "help_state", "visor_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the help's buffers");

  const problems = [];
  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 64) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const OUT = NEED_BYTES;
  const HELP = NEED_BYTES + 64;

  // The visor mode: down→annotated (0), up→raw (1), invalid→refusal (2).
  if (ex.visor_mode(0) !== 0) problems.push("visor_mode(down) is not annotated");
  if (ex.visor_mode(1) !== 1) problems.push("visor_mode(up) is not raw");
  if (ex.visor_mode(2) !== 2) problems.push("an invalid visor code did not refuse with 2");
  if (ex.visor_mode(99) !== 2) problems.push("an out-of-range visor code did not refuse with 2");

  const runHelp = (outcomes) => {
    outcomes.forEach((o, i) => dv.setUint8(OUT + i, o, true));
    const rc = ex.help_state(OUT, outcomes.length, HELP);
    return {
      rc,
      stuck: rc === 3 ? dv.getUint32(HELP, true) : null,
      kind: rc === 3 ? dv.getUint32(HELP + 4, true) : null,
      streak: rc === 3 ? dv.getUint32(HELP + 8, true) : null,
    };
  };

  // Not stuck: empty, one miss, two misses.
  let r = runHelp([]);
  if (r.rc !== 3 || r.stuck !== 0 || r.kind !== 0 || r.streak !== 0) problems.push("an empty log is not a not-stuck zero streak");
  r = runHelp([1, 0]);
  if (r.rc !== 3 || r.stuck !== 0 || r.streak !== 1) problems.push("a single miss is not a not-stuck streak of 1");
  r = runHelp([1, 0, 0]);
  if (r.rc !== 3 || r.stuck !== 0 || r.streak !== 2) problems.push("two misses are not a not-stuck streak of 2");

  // Stuck and escalating: three misses → colleague, five → protégé, eight → drawer note.
  r = runHelp([1, 0, 0, 0]);
  if (r.rc !== 3 || r.stuck !== 1 || r.kind !== 1 || r.streak !== 3) problems.push("three misses are not stuck-colleague-streak-3");
  r = runHelp([1, 0, 0, 0, 0, 0]);
  if (r.rc !== 3 || r.stuck !== 1 || r.kind !== 2 || r.streak !== 5) problems.push("five misses are not stuck-protégé-streak-5");
  r = runHelp([1, 0, 0, 0, 0, 0, 0, 0, 0]);
  if (r.rc !== 3 || r.stuck !== 1 || r.kind !== 3 || r.streak !== 8) problems.push("eight misses are not stuck-drawer-streak-8");

  // A met mission breaks the trailing run.
  r = runHelp([0, 0, 0, 0, 1]);
  if (r.rc !== 3 || r.stuck !== 0 || r.kind !== 0 || r.streak !== 0) problems.push("a met mission does not break the streak to not-stuck");

  // Refusal: an over-cap log.
  if (ex.help_state(OUT, 999, HELP) !== 0) problems.push("an over-cap log did not refuse with 0");

  // The design hash pins the thresholds: stable, and a u64 (BigInt).
  const h = ex.visor_design_hash();
  if (typeof h !== "bigint") problems.push("visor_design_hash is not a u64 (BigInt)");
  if (h !== ex.visor_design_hash()) problems.push("the visor design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the visor/help model: " + problems.join("; "));
  return `mode-down/up/refusal, help-not-stuck/colleague/protege/drawer/streak-break, refusal-0, design-hash stable`;
}

/** Load a built module and verify the exports the visor depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's visor asks the kernel for the mode, folds the archive's outcomes
 * into the kernel's help verdict, and reads the mode, the stuck flag, the help kind and the streak
 * back -- and that it does NOT compute the mode, the stuckness or the help kind of its own. The
 * shim kernel mimics the ABI contract (maps the visor, folds the outcomes); the real model is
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
  const HELP_NAMES = { 0: "no help", 1: "a colleague walks over", 2: "the protégé asks a question", 3: "a note in the drawer" };
  const shimKernel = {
    memory: mem,
    // A shim mode: maps the visor position to the mode. The real rule is the kernel's -- this
    // only exercises the page's readback.
    visor_mode(code) {
      return code === 0 ? 0 : code === 1 ? 1 : 2;
    },
    // A shim help: folds the trailing run of misses, exactly the kernel's rule. The real model is
    // checked in --wasm; this only exercises the page's layout and readback.
    help_state(outOff, n, helpOff) {
      const dv = new DataView(mem.buffer);
      let streak = 0;
      for (let i = n - 1; i >= 0; i--) {
        if (dv.getUint8(outOff + i, true) === 0) streak++;
        else break;
      }
      const stuck = streak >= 3;
      const kind = !stuck ? 0 : streak >= 8 ? 3 : streak >= 5 ? 2 : 1;
      dv.setUint32(helpOff, stuck ? 1 : 0, true);
      dv.setUint32(helpOff + 4, kind, true);
      dv.setUint32(helpOff + 8, streak, true);
      return 3;
    },
    visor_design_hash: () => 777n,
  };

  // The archive the page reads: a mix of met and missed missions, ending in a run of misses so the
  // player is stuck.
  const archive = [
    { type: "mission", params: { dv: 7.8 }, readings: { dv: 8.0, score: 0.9 } },
    { type: "mission", params: { dv: 7.8 }, readings: { dv: 7.0, score: 0.1 } },
    { type: "mission", params: { dv: 7.8 }, readings: { dv: 7.0, score: 0.1 } },
    { type: "mission", params: { dv: 7.8 }, readings: { dv: 7.0, score: 0.1 } },
    { type: "mission", params: { dv: 7.8 }, readings: { dv: 7.0, score: 0.1 } },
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
    "const visor = { position: 0 };",
    extract("visorState"),
    extract("renderVisor"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel } };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { visorState, renderVisor, visor, archive };");
  const { visorState: vsFn, visor: visorObj, archive: innerArchive } = fn(...Object.values(sandbox));

  const results = [];
  const v = vsFn();
  results.push(["the mode reads the kernel", v.valid === true && v.mode === 0 && v.modeName === "annotated"]);
  results.push(["the help reads the kernel", v.valid === true && v.source === "wasm kernel"]);
  results.push(["a run of misses is stuck", v.stuck === true]);
  results.push(["the streak is the kernel's count", v.streak === 4]);
  results.push(["the help kind is the colleague", v.help === 1 && v.helpName === "a colleague walks over"]);

  // Flip the visor up: the page asks the kernel for the new mode and reads it back.
  visorObj.position = 1;
  const v2 = vsFn();
  results.push(["flipping the visor reads the new mode from the kernel", v2.mode === 1 && v2.modeName === "raw"]);

  // A met mission breaks the streak: the player is no longer stuck.
  innerArchive[4].readings.dv = 8.0;
  const v3 = vsFn();
  results.push(["a met mission breaks the streak", v3.stuck === false && v3.streak === 0 && v3.help === 0]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the visor asks the kernel for the mode and folds the archive's outcomes into the kernel's help verdict");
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
  console.log(`${failed} visor check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} visor checks passed`);
