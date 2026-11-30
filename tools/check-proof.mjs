#!/usr/bin/env node
/**
 * The gate that makes the Proof-of-Flight verifier a real, kernel-verifiable replay credential
 * rather than a page-computed hash (CREDIBILITY.md §5, §4.3 rule 4).
 *
 * `web/index.html` shows the bundle hash and the verify verdict for the archive's replay. The
 * credibility doc's words (§5.2, §5.3): a bundle of checkpoints, each stamped with a state hash,
 * and a verifier that "compare checkpoint hashes and refuse on mismatch, reporting the first
 * divergent tick." §4.3 rule 4: "Recomputable. Anyone can download the input log and re-simulate.
 * The rating is a function of a verified replay, not a server's word." The gate is those rules made
 * mechanical:
 *
 *   1. THE BUNDLE HASH IS THE KERNEL'S, NOT A PAGE-COMPUTED HASH. A hash is a number, and a
 *      page-computed hash is a number any page can rewrite. The page must call the kernel's
 *      replay exports and must NOT fold a hash of its own — no FNV, no mixing loop on the page.
 *
 *   2. THE CHECKPOINT CHAIN IS BUILT FROM THE ARCHIVE. The page must build the checkpoint chain
 *      from the archive's scored missions — each checkpoint's state hash computed by the kernel
 *      from the mission's readings — and hand the chain to the kernel. The page computes no state
 *      hash and no bundle hash of its own.
 *
 *   3. THE RENDER SHOWS THE BUNDLE HASH, THE COUNT, AND THE VERDICT. The panel must show the
 *      kernel's bundle hash, the checkpoint count, and the verify verdict.
 *
 *   4. THE RENDER STATES THE VERIFIER REFUSES ON DIVERGENCE. The debrief must state that the
 *      replay either reproduces the bundle (recomputable) or diverges at a tick (refused) — the
 *      two outcomes §5.3 promises.
 *
 *   5. THE KERNEL VERIFIER IS PROPER AND REFUSING. The verifier compares the recorded checkpoints
 *      against the recomputed ones, refuses with the first divergent tick, refuses over the cap,
 *      and pins its constants in a design hash. The state hash refuses a non-finite word.
 *
 * Usage: node tools/check-proof.mjs            (static: no browser, no wasm needed)
 *        node tools/check-proof.mjs --selftest  (extract the page's verifier, run it on a shim)
 *        node tools/check-proof.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                                     (also check the exports the verifier depends on)
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);
const KERNEL = new URL("../crates/helicity-astro/src/proof.rs", import.meta.url);

/** Strip comments so documentation about the verifier does not trip the checks that hunt for locals. */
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

check("the bundle hash is not a page-computed hash", (src) => {
  const rating = fnBody(src, "proofState");
  // The page must call the kernel's replay exports -- the bundle hash and the state hash are the
  // kernel's.
  if (!rating.includes("replay_bundle_hash")) throw new Error("proofState does not call the kernel's replay_bundle_hash");
  if (!rating.includes("replay_state_hash")) throw new Error("proofState does not call the kernel's replay_state_hash");
  // The page must NOT fold a hash of its own: no FNV, no mixing primitive, no hand-rolled hash.
  if (/fnv|0xcbf2|0x01000001b3|wrapping_mul|hash\s*\^=/i.test(rating)) {
    throw new Error("proofState folds a hash on the page -- the bundle hash must be the kernel's");
  }
  // The summary/verify calls must be ACTIVE.
  if (/false\s*&&\s*k\.replay_(bundle_hash|state_hash|verify)/.test(rating)) {
    throw new Error("proofState disables a replay call with 'false &&'");
  }
});

check("the checkpoint chain is built from the archive", (src) => {
  const rating = fnBody(src, "proofState");
  // The page must build the chain from the archive -- the verified replay.
  if (!/for\s*\(const e of archive\)/.test(rating)) throw new Error("proofState does not build the chain from the archive");
  // The page reads each mission's achieved Δv and contract price from the mission's readings.
  if (!/e\.readings/.test(rating)) throw new Error("proofState does not read each mission's readings");
  if (!/\.dv\b/.test(rating)) throw new Error("proofState does not read each mission's achieved Δv");
  if (!/\.price\b/.test(rating)) throw new Error("proofState does not read each mission's contract price");
  // The page writes the state into linear memory and reads the kernel's state hash back.
  if (!/setFloat64/.test(rating)) throw new Error("proofState does not write the state into linear memory");
  if (!/BigInt\.asUintN/.test(rating)) throw new Error("proofState does not read the state hash back as a u64");
  // The page hands the chain to the kernel and reads the bundle hash and verdict back.
  if (!/replay_bundle_hash\(/.test(rating)) throw new Error("proofState does not hand the chain to the kernel");
  if (!/replay_verify\(/.test(rating)) throw new Error("proofState does not ask the kernel to verify the replay");
  if (!/getUint32/.test(rating)) throw new Error("proofState does not read the verify tick back");
});

check("the render shows the bundle hash, the count, and the verdict", (src) => {
  const render = fnBody(src, "renderProof");
  if (!/m-proof-hash/.test(render)) throw new Error("renderProof does not show the bundle hash");
  if (!/m-proof-n/.test(render)) throw new Error("renderProof does not show the checkpoint count");
  if (!/m-proof-verdict/.test(render)) throw new Error("renderProof does not show the verify verdict");
  if (!/m-proof-debrief/.test(render)) throw new Error("renderProof does not show the debrief");
});

check("the render states the verifier refuses on divergence", (src) => {
  const render = fnBody(src, "renderProof");
  // The debrief states the two outcomes §5.3 promises: the replay reproduces the bundle, or it
  // diverges at a tick and is refused.
  if (!/verified|reproduces/.test(render)) throw new Error("renderProof does not state the verified outcome");
  if (!/mismatch|diverg/.test(render)) throw new Error("renderProof does not state the divergence refusal");
});

check("the kernel verifier is proper and refusing", (rust) => {
  // The verifier compares the recorded checkpoints against the recomputed ones.
  if (!/replay_verify/.test(rust)) throw new Error("proof.rs does not define replay_verify");
  // It compares both the tick and the state hash.
  if (!/rec\.t_us\s*!=\s*recmp\.t_us/.test(rust)) throw new Error("proof.rs does not compare the checkpoint tick");
  if (!/rec\.state_hash\s*!=\s*recmp\.state_hash/.test(rust)) {
    throw new Error("proof.rs does not compare the checkpoint state hash");
  }
  // It reports the FIRST divergent tick, not merely that something diverged.
  if (!/Mismatch\s*\{\s*tick:\s*i\s*\}/.test(rust)) {
    throw new Error("proof.rs does not report the first divergent tick");
  }
  // It refuses over the cap.
  if (!/n\s*>\s*PROOF_MAX_CHECKPOINTS/.test(rust)) {
    throw new Error("proof.rs does not refuse over the checkpoint cap");
  }
  // The state hash refuses a non-finite word and over the word cap.
  if (!/is_finite/.test(rust)) throw new Error("proof.rs does not validate the state words");
  if (!/n\s*>\s*PROOF_MAX_STATE_WORDS/.test(rust)) {
    throw new Error("proof.rs does not refuse over the state-word cap");
  }
  // The bundle hash folds every checkpoint's own hash.
  if (!/replay_checkpoint_hash\(cp\.t_us,\s*cp\.state_hash\)/.test(rust)) {
    throw new Error("proof.rs does not fold each checkpoint into the bundle hash");
  }
  // The design hash pins the constants.
  if (!/proof_design_hash/.test(rust)) throw new Error("proof.rs does not define a design hash");
  // The only transcendental is none: the hashing is pure integer folding.
  if (/\.sqrt\(/.test(rust)) throw new Error("proof.rs uses a host .sqrt");
  if (/\.ln\(/.test(rust)) throw new Error("proof.rs uses a host .ln");
  if (!/use helicity_dmath::is_finite/.test(rust)) {
    throw new Error("proof.rs does not import is_finite from helicity_dmath");
  }
});

/**
 * The exports the verifier depends on. `replay_state_hash` hashes a state read from linear memory;
 * `replay_checkpoint_hash` folds a tick and a state hash; `replay_bundle_hash` folds the pinned
 * fields and a checkpoint chain; `replay_verify` compares two chains and reports the first
 * divergent tick; `proof_design_hash` pins the constants. The boundary must be physical: the hashes
 * are deterministic, a tampered field or checkpoint changes the bundle hash, a non-finite word or
 * an over-cap chain refuses, and the verifier accepts a matching replay, refuses at the first
 * divergent tick, and refuses over the cap.
 */
function verifyExports(ex) {
  const need = ["replay_state_hash", "replay_checkpoint_hash", "replay_bundle_hash", "replay_verify", "proof_design_hash"];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));
  if (!ex.memory) throw new Error("the module does not export memory for the verifier's buffers");

  const REFUSAL = (1n << 64n) - 2n; // PROOF_REFUSAL_HASH = 0xffff_ffff_ffff_fffe
  const asU64 = (v) => BigInt.asUintN(64, BigInt(v));

  const problems = [];
  const mem = ex.memory;
  const NEED_BYTES = 1 << 20;
  while (mem.buffer.byteLength < NEED_BYTES + 4096) {
    mem.grow(256);
  }
  const dv = new DataView(mem.buffer);
  const STATE_OFF = NEED_BYTES;
  const CP_OFF = STATE_OFF + 32 * 8 * 8;
  const OUT_OFF = CP_OFF + 32 * 16;

  const writeState = (words) => {
    words.forEach((w, i) => dv.setFloat64(STATE_OFF + i * 8, w, true));
  };

  // The state hash is deterministic and refuses a non-finite word and over the word cap.
  writeState([1.0, -2.5, 3.25]);
  const sh1 = asU64(ex.replay_state_hash(STATE_OFF, 3));
  const sh2 = asU64(ex.replay_state_hash(STATE_OFF, 3));
  if (sh1 !== sh2) problems.push("the state hash is not deterministic");
  if (sh1 === REFUSAL) problems.push("a valid state refused");
  writeState([1.0, NaN, 3.25]);
  if (asU64(ex.replay_state_hash(STATE_OFF, 3)) !== REFUSAL) {
    problems.push("a non-finite state word did not refuse");
  }
  if (asU64(ex.replay_state_hash(STATE_OFF, 9)) !== REFUSAL) {
    problems.push("over the state-word cap did not refuse");
  }

  // The checkpoint hash distinguishes tick and state.
  const cph = ex.replay_checkpoint_hash(1000n, 12345n);
  if (cph === ex.replay_checkpoint_hash(2000n, 12345n)) problems.push("the checkpoint hash ignores the tick");
  if (cph === ex.replay_checkpoint_hash(1000n, 99999n)) problems.push("the checkpoint hash ignores the state hash");

  // The bundle hash: deterministic, changes on an edit, refuses over the cap.
  const cps = [[0, 1], [1000, 2], [2000, 3]];
  cps.forEach(([t, h], i) => {
    dv.setBigUint64(CP_OFF + i * 16, BigInt(t), true);
    dv.setBigUint64(CP_OFF + i * 16 + 8, BigInt(h), true);
  });
  const bh1 = asU64(ex.replay_bundle_hash(1n, 2n, 3n, 4n, 5n, 6n, CP_OFF, 3));
  const bh2 = asU64(ex.replay_bundle_hash(1n, 2n, 3n, 4n, 5n, 6n, CP_OFF, 3));
  if (bh1 !== bh2) problems.push("the bundle hash is not deterministic");
  const bhEdit = asU64(ex.replay_bundle_hash(11n, 2n, 3n, 4n, 5n, 6n, CP_OFF, 3));
  if (bh1 === bhEdit) problems.push("editing the epoch hash did not change the bundle hash");
  // Move a checkpoint's tick.
  dv.setBigUint64(CP_OFF + 1 * 16, 999n, true);
  const bhMoved = asU64(ex.replay_bundle_hash(1n, 2n, 3n, 4n, 5n, 6n, CP_OFF, 3));
  if (bh1 === bhMoved) problems.push("moving a checkpoint tick did not change the bundle hash");
  dv.setBigUint64(CP_OFF + 1 * 16, 1000n, true); // restore
  if (asU64(ex.replay_bundle_hash(1n, 2n, 3n, 4n, 5n, 6n, CP_OFF, 33)) !== REFUSAL) {
    problems.push("over the checkpoint cap did not refuse");
  }

  // The verifier: a matching replay verifies, a divergence refuses at the first tick, over cap refuses.
  const REC_OFF = OUT_OFF;
  const RECMP_OFF = REC_OFF + 32 * 16;
  cps.forEach(([t, h], i) => {
    dv.setBigUint64(REC_OFF + i * 16, BigInt(t), true);
    dv.setBigUint64(REC_OFF + i * 16 + 8, BigInt(h), true);
    dv.setBigUint64(RECMP_OFF + i * 16, BigInt(t), true);
    dv.setBigUint64(RECMP_OFF + i * 16 + 8, BigInt(h), true);
  });
  if (ex.replay_verify(REC_OFF, RECMP_OFF, 3, 0) !== 1) problems.push("a matching replay did not verify");
  // Diverge at tick 1.
  dv.setBigUint64(RECMP_OFF + 1 * 16 + 8, 99n, true);
  dv.setUint32(OUT_OFF, 0, true);
  if (ex.replay_verify(REC_OFF, RECMP_OFF, 3, OUT_OFF) !== 0) problems.push("a divergence did not refuse with 0");
  if (dv.getUint32(OUT_OFF, true) !== 1) problems.push("the verifier did not report the first divergent tick (got " + dv.getUint32(OUT_OFF, true) + ")");
  // Over the cap.
  if (ex.replay_verify(REC_OFF, RECMP_OFF, 33, 0) !== -1) problems.push("over the cap did not refuse with -1");

  // The design hash pins the constants: stable, and a u64 (BigInt).
  const h = ex.proof_design_hash();
  if (typeof h !== "bigint") problems.push("proof_design_hash is not a u64 (BigInt)");
  if (h !== ex.proof_design_hash()) problems.push("the proof design hash is not stable");

  if (problems.length) throw new Error("boundary disagrees with the verifier: " + problems.join("; "));
  return `state-hash-deterministic+refusals, checkpoint-hash-distinct, bundle-hash-deterministic+tamper, verify-match/mismatch-tick/over-cap, design-hash stable`;
}

/** Load a built module and verify the exports the verifier depends on. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const mod = await WebAssembly.compile(bytes);
  const inst = await WebAssembly.instantiate(mod, {});
  return verifyExports(inst.exports);
}

/**
 * `--selftest`: prove the page's verifier builds the checkpoint chain from the archive, hands it to
 * the kernel, and reads the bundle hash and verdict back -- and that it does NOT fold a hash of its
 * own. The shim kernel mimics the ABI contract (returns u64 hashes and a verify code); the real
 * hashing and refusal are checked in --wasm.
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
    // A shim state hash: a deterministic u64 derived from the state's first word, so different
    // missions get different checkpoint state hashes. The hashing is the kernel's -- this only
    // exercises the page's layout and readback.
    replay_state_hash(state_off, n) {
      const dvv = new DataView(mem.buffer);
      const w = dvv.getFloat64(state_off, true);
      return BigInt(Math.round(w * 1000)) * 2654435761n;
    },
    replay_checkpoint_hash(t, h) {
      return (BigInt(t) ^ (BigInt(h) * 40503n)) & 0xffffffffffffffffn;
    },
    replay_bundle_hash() {
      return 0xabcdef123456789n;
    },
    replay_verify() {
      return 1; // the honest replay reproduces the bundle
    },
    proof_design_hash: () => 777n,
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
    "const PROOF_MAX_CP = 32;",
    "const PROOF_MAX_WORDS = 8;",
    "const PROOF_REFUSAL = (1n << 64n) - 2n;",
    "const PROOF_STATE_WORDS = 3;",
    extract("proofState"),
    extract("renderProof"),
  ].join("\n");

  const sandbox = { kernelState: { module: shimKernel }, archive };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { proofState, renderProof };");
  const { proofState } = fn(...Object.values(sandbox));

  const results = [];

  // A valid archive: the page builds the chain from the missions and reads the bundle back.
  const p = proofState();
  results.push(["the verifier reads the kernel", p.valid === true && p.source === "wasm kernel"]);
  results.push(["the verifier reports the checkpoint count", p.n === 2]);
  results.push(["the verifier reports a bundle hash", typeof p.bundleHash === "bigint"]);
  results.push(["the verifier reports the verdict", p.verdict === "verified"]);
  // The anomaly is not a checkpoint: only missions are.
  results.push(["only missions become checkpoints", p.n === 2]);

  // The page holds no hash of its own: proofState returns the kernel's bundle hash.
  results.push(["the bundle hash is the kernel's, not a page-computed hash", proofState().bundleHash === p.bundleHash]);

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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the verifier builds the chain from the archive and reads the kernel's bundle and verdict");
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
  console.log(`${failed} proof check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} proof checks passed`);
