#!/usr/bin/env node
/**
 * Cross-platform determinism check: native vs wasm.
 *
 * The kernel's transcendentals must produce identical bits on every platform, or a replay cannot be
 * verified and an Esse rating is worthless (docs/CREDIBILITY.md §5). The native side is checked by
 * `cargo test` in CI. This script checks the *other* side: it loads a wasm build of the kernel (CI's
 * artifact or a local cargo build) and compares the same golden hash.
 *
 * Usage:
 *   node tools/determinism.mjs [path/to/helicity_dmath_wasm.wasm]
 *
 * Exit code 0 on match, 1 on mismatch, missing artifact or missing golden file. No browser required — Node runs wasm
 * natively, which is why the compile/run split across CI and this sandbox works at all.
 */

import { readFileSync, existsSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

// With no argument: a fetched artifact in `dist/`, else cargo's own output. `tools/serve.mjs` uses the same order.
const candidates = process.argv[2]
  ? [process.argv[2]]
  : ["dist/helicity_dmath_wasm.wasm", "target/wasm32-unknown-unknown/release/helicity_dmath_wasm.wasm"];
const wasmPaths = candidates.map((p) => resolve(root, p));
const wasmPath = wasmPaths.find((p) => existsSync(p));
const goldenPath = resolve(root, "crates/helicity-dmath/tests/golden.txt");

if (!wasmPath) {
  console.error(`no wasm at ${wasmPaths.join(" or ")}`);
  console.error("  build: cargo build -p helicity-dmath-wasm --release --target wasm32-unknown-unknown");
  console.error("  or fetch CI's: npm run fetch:wasm");
  process.exit(1);
}

// Wasm modules built from this crate are standalone (no imports). If that ever changes, the missing
// imports will be listed here, which is more useful than a generic instantiation failure.
const imports = {};
const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), imports);
const wasm = instance.exports;

const required = ["golden", "sin", "cos", "ln", "atan2", "probe_count"];
const missing = required.filter((n) => !(n in wasm));
if (missing.length) {
  console.error(`wasm is missing exports: ${missing.join(", ")}`);
  console.error(`available: ${Object.keys(wasm).join(", ")}`);
  process.exit(1);
}

// `u64` above 2^63 crosses the C ABI as a signed `i64`, so JS hands back a negative BigInt. Reading
// it as signed would render a minus sign and compare unequal for identical values.
const fmt = (h) => "0x" + BigInt.asUintN(64, h).toString(16).padStart(16, "0");
const wasmHash = fmt(wasm.golden());

console.log(`wasm      : ${wasmPath}`);
console.log(`probes    : ${wasm.probe_count()}`);
console.log(`wasm hash : ${wasmHash}`);

if (!existsSync(goldenPath)) {
  console.error(`\nFAIL: no golden file at ${goldenPath}, so nothing was compared.`);
  console.error(`To arm the gate, write this single line there:\n${wasmHash}`);
  process.exit(1);
}

const expected = readFileSync(goldenPath, "utf8").trim();
console.log(`golden    : ${expected}`);

if (wasmHash !== expected) {
  console.error("\nFAIL: wasm and the committed golden hash disagree.");
  console.error("Either the artefact is stale, or a change altered the arithmetic.");
  console.error("A real change means updating golden.txt AND noting it in docs/DETERMINISM.md.");
  process.exit(1);
}

console.log("\nPASS: wasm reproduces the golden hash bit-for-bit.");
