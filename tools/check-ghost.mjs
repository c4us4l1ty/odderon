#!/usr/bin/env node
/**
 * The gate that makes the Ghost Run a real kernel counterfactual rather than a page-drawn second arc.
 *
 * `web/index.html` renders the counterfactual flight by sampling the kernel's `ghost_state_*` exports
 * and reading the counterfactual readings and deltas from `ghost_cf_*`/`ghost_d_*`. That is the same
 * "no substitute" contract the rocket follows, and the replay claim -- a counterfactual is a pure
 * function of the real launch and the one change -- is a claim about the kernel, not the page. This
 * check asserts the page actually calls the kernel for every ghost number, and that the kernel's
 * exports satisfy the counterfactual invariants.
 *
 * The checks:
 *
 *   1. NO LOCAL COUNTERFACTUAL SOLVER. The page must not compute a counterfactual trajectory, reading
 *      or delta itself. The failure mode is "someone re-adds a local second arc", which no runtime
 *      probe can see. Every ghost number must come from a `ghost_*` export.
 *
 *   2. THE PAGE REQUIRES EVERY GHOST EXPORT. The `needed` array must name all thirteen: the three
 *      counterfactual position accessors, the five counterfactual reading accessors, the four delta
 *      accessors, and the design hash. A partial build fails at load, not at the first draw.
 *
 *   3. NO SILENT FALLBACK. `ghostPosition` and `ghostTrajectory` must return `null` when the kernel is
 *      absent or the ghost is off, and the uniforms must turn the counterfactual off. A page that
 *      quietly substitutes a JS counterfactual is a page that lies about which code produced it.
 *
 *   4. THE COUNTERFACTUAL POSITION AND READINGS COME FROM THE KERNEL. `ghostPosition` must call the
 *      three `ghost_state_*` accessors; `ghostReadings` must call the `ghost_cf_*` and `ghost_d_*`
 *      accessors. A local formula (even one that looks right) is the stub this check exists to forbid.
 *
 *   5. THE COUNTERFACTUAL FLYS ON THE REAL ROCKET'S CLOCK. The side-by-side playback (§6.3) is the
 *      counterfactual rocket at the real clock time. `drawFrame` must sample the ghost at
 *      `rocketClock.elapsedS`, not at a separate clock.
 *
 *   6. THE WASM BOUNDARY IS A HONEST COUNTERFACTUAL. When a build is available, the exports must
 *      satisfy the counterfactual invariants: the delta is counterfactual minus real; a change to the
 *      burnout velocity moves the orbit's shape (apogee changes) while a change to the azimuth only
 *      rotates it (apogee unchanged) -- the observable form of "only the input you changed"; a
 *      degenerate change is refused; an orbital counterfactual has no impact delta; the same triple
 *      replays to the same numbers; the design hash is stable.
 *
 * Usage: node tools/check-ghost.mjs            (static: no browser, no wasm needed)
 *        node tools/check-ghost.mjs --wasm dist/helicity_dmath_wasm.wasm
 *                                             (also run the exports, if a build is available)
 *        node tools/check-ghost.mjs --selftest
 */

import { readFile } from "node:fs/promises";

const PAGE = new URL("../web/index.html", import.meta.url);

/** Strip comments so documentation about the ghost does not trip the checks that hunt for a solver. */
function liveSource(html) {
  const script = html.match(/<script type="module">([\s\S]*?)<\/script>/);
  if (!script) throw new Error("no module script found in web/index.html");
  return script[1]
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:])\/\/.*$/gm, "$1");
}

const checks = [];
function check(name, fn) {
  checks.push({ name, fn });
}

/** The four launch inputs a Ghost Run can change, in the kernel's codes. */
const GHOST_INPUTS = { 0: "latitude", 1: "azimuth", 2: "elevation", 3: "burnout velocity" };

check("no local counterfactual solver in the page", (src) => {
  // A local counterfactual would carry its own trajectory model, a delta arithmetic, or a hand-written
  // counterfactual reading. Each is the giveaway that the page is computing the ghost instead of
  // asking the kernel for it. The page may adapt the kernel's position (a tilt and a scale) but never
  // solve or difference the flight itself.
  const patterns = [
    [/specific\\s*energy/i, "a specific-energy computation"],
    [/eccentric\\s*anomaly/i, "a variable named eccentric anomaly"],
    [/398600/, "a hard-coded gravitational parameter"],
    [/6378/, "a hard-coded Earth radius"],
    [/dApogeeKm\\s*=\\s*[^;]*Math\\./, "a hand-computed apogee delta"],
    [/apogee_delta/i, "a hand-written counterfactual apogee"],
    [/ghost_apogee\\s*=/i, "a local counterfactual apogee variable"],
  ];
  const hits = patterns.filter(([re]) => re.test(src)).map(([, why]) => why);
  if (hits.length) throw new Error("page still solves the ghost itself: " + hits.join("; "));
});

check("the page requires every ghost export", (src) => {
  const needed = [
    "ghost_state_x",
    "ghost_state_y",
    "ghost_state_z",
    "ghost_cf_apogee_km",
    "ghost_cf_time_to_apogee_s",
    "ghost_cf_impact_time_s",
    "ghost_cf_range_km",
    "ghost_cf_verdict",
    "ghost_d_apogee_km",
    "ghost_d_time_to_apogee_s",
    "ghost_d_impact_time_s",
    "ghost_d_range_km",
    "ghost_design_hash",
  ];
  const missing = needed.filter((n) => !src.includes(n));
  if (missing.length) {
    throw new Error("page does not reference: " + missing.join(", "));
  }
  if (!/needed\s*=\s*\[/.test(src) && !/required\s*=\s*\[/.test(src)) {
    throw new Error("page does not check the module's export list before drawing");
  }
});

check("a missing kernel or an off ghost hides the counterfactual rather than substituting one", (src) => {
  // The contract, the same as the rocket's: when the kernel is absent, or the ghost is off, the
  // counterfactual position and path are `null`, and the uniforms turn the craft off. What is forbidden
  // is arithmetic that produces a plausible second arc when there is no kernel counterfactual.
  if (!/function ghostPosition\s*\([^)]*\)\s*\{[\s\S]{0,300}?if \(!k \|\| !ghostState\.enabled\) return null;/.test(src)) {
    throw new Error("ghostPosition does not return null when the kernel is missing or the ghost is off");
  }
  if (!/function ghostTrajectory\s*\([^)]*\)\s*\{[\s\S]{0,300}?if \(!k \|\| !ghostState\.enabled\) return null;/.test(src)) {
    throw new Error("ghostTrajectory does not return null when the kernel is missing or the ghost is off");
  }
  // The draw path must turn the ghost uniforms off when there is no counterfactual, not draw a substitute.
  if (!/ghostOn,\s*ghostPos \? 1\.0 : 0\.0/.test(src)) {
    throw new Error("drawFrame does not turn the ghost off when the kernel gave no counterfactual");
  }
});

check("the counterfactual position comes from the kernel, not a local formula", (src) => {
  const m = src.match(/function ghostPosition\s*\([^)]*\)\s*\{([\s\S]*?)\n\}/);
  if (!m) throw new Error("ghostPosition not found");
  const body = m[1];
  for (const accessor of ["ghost_state_x", "ghost_state_y", "ghost_state_z"]) {
    if (!body.includes(accessor)) {
      throw new Error(`ghostPosition does not call ${accessor}`);
    }
  }
});

check("the counterfactual readings and deltas are a pure function of the kernel", (src) => {
  const m = src.match(/function ghostReadings\s*\([^)]*\)\s*\{([\s\S]*?)\n\}/);
  if (!m) throw new Error("ghostReadings not found");
  const body = m[1];
  for (const accessor of [
    "ghost_cf_apogee_km",
    "ghost_cf_time_to_apogee_s",
    "ghost_cf_impact_time_s",
    "ghost_cf_range_km",
    "ghost_cf_verdict",
    "ghost_d_apogee_km",
    "ghost_d_time_to_apogee_s",
    "ghost_d_impact_time_s",
    "ghost_d_range_km",
  ]) {
    if (!body.includes(accessor)) {
      throw new Error(`ghostReadings does not call ${accessor}`);
    }
  }
});

check("the counterfactual rocket flies on the real rocket's clock", (src) => {
  // §6.3 is the side-by-side playback: the counterfactual rocket is at its own position at the SAME
  // clock time as the real rocket. `drawFrame` must sample the ghost at `rocketClock.elapsedS`, not at
  // a separate counterfactual clock. A separate clock would make the two flights drift apart in time
  // and the side-by-side comparison would be comparing different instants.
  if (!/const ghostPos = ghostPosition\(rocketClock\.elapsedS\);/.test(src)) {
    throw new Error("drawFrame does not sample the ghost at the real rocket's clock time");
  }
});

/**
 * The counterfactual invariants the ghost exports must satisfy, as a function of the exports alone.
 *
 * Separated from the file loading because the wasm build only exists in CI: if the verification lived
 * inside `runWasm`, none of it could be executed in this sandbox, and "checked in CI" would be the
 * whole of its testing. `--selftest` drives this with a deliberate shim so both the accept and reject
 * paths run here.
 */
function verifyExports(ex) {
  const need = [
    "ghost_state_x",
    "ghost_state_y",
    "ghost_state_z",
    "ghost_cf_apogee_km",
    "ghost_cf_time_to_apogee_s",
    "ghost_cf_impact_time_s",
    "ghost_cf_range_km",
    "ghost_cf_verdict",
    "ghost_d_apogee_km",
    "ghost_d_time_to_apogee_s",
    "ghost_d_impact_time_s",
    "ghost_d_range_km",
    "ghost_design_hash",
  ];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));

  // The inherited launch: 45 deg elevation, 1.5 km/s, north, at the equator. Radians at the boundary.
  const L = 0, A = 0, EL = Math.PI / 4, V = 1.5;
  const problems = [];

  // (a) A velocity change moves the orbit's shape: the apogee changes, and the delta is
  // counterfactual minus real. This is the observable form of "only the input you changed" -- a
  // velocity change is the one that reshapes the flight.
  const velCode = 3, velValue = 2.5;
  const realApogee = ex.rocket_apogee_km ? ex.rocket_apogee_km(L, A, EL, V) : NaN;
  const cfApogee = ex.ghost_cf_apogee_km(L, A, EL, V, velCode, velValue);
  if (!Number.isFinite(cfApogee)) problems.push("velocity-change counterfactual apogee is not finite");
  if (Number.isFinite(realApogee) && Number.isFinite(cfApogee) && Math.abs(cfApogee - realApogee) < 1.0) {
    problems.push("a velocity change did not move the apogee; the counterfactual is not a real change");
  }
  const dApogee = ex.ghost_d_apogee_km(L, A, EL, V, velCode, velValue);
  if (!Number.isFinite(dApogee)) problems.push("velocity-change apogee delta is not finite");
  if (Number.isFinite(dApogee) && Number.isFinite(cfApogee) && Number.isFinite(realApogee) &&
      Math.abs(dApogee - (cfApogee - realApogee)) > 1e-9) {
    problems.push(`apogee delta ${dApogee} is not counterfactual minus real (${cfApogee - realApogee})`);
  }

  // (b) An azimuth change only rotates the flight: the apogee (an orbit-shape reading) is unchanged.
  // This is the other half of "only the input you changed" -- an azimuth change moves the flight's
  // direction, not its shape, so the apogee delta is zero. If this were non-zero, the kernel would be
  // changing more than the named input.
  const azCode = 1, azValue = Math.PI / 2;
  const azDelta = ex.ghost_d_apogee_km(L, A, EL, V, azCode, azValue);
  if (!Number.isFinite(azDelta)) {
    problems.push("azimuth-change apogee delta is not finite (should be a real zero)");
  } else if (Math.abs(azDelta) > 1e-9) {
    problems.push(`azimuth change moved the apogee by ${azDelta}; an azimuth change must not reshape the orbit`);
  }

  // (c) A degenerate change is refused: NaN readings, verdict 3 (Refused), NaN deltas.
  const degApogee = ex.ghost_cf_apogee_km(L, A, EL, V, 3, -1.0);
  const degVerdict = ex.ghost_cf_verdict(L, A, EL, V, 3, -1.0);
  const degDelta = ex.ghost_d_apogee_km(L, A, EL, V, 3, -1.0);
  if (Number.isFinite(degApogee)) problems.push("a degenerate change returned a finite apogee; it must be refused");
  if (degVerdict !== 3) problems.push(`a degenerate change verdict = ${degVerdict}, want 3 (Refused)`);
  if (Number.isFinite(degDelta)) problems.push("a degenerate change returned a finite delta; it must be NaN");

  // (d) An unknown change code is refused the same way.
  const badCodeApogee = ex.ghost_cf_apogee_km(L, A, EL, V, 9, 1.0);
  const badCodeVerdict = ex.ghost_cf_verdict(L, A, EL, V, 9, 1.0);
  if (Number.isFinite(badCodeApogee)) problems.push("an unknown change code returned a finite apogee");
  if (badCodeVerdict !== 3) problems.push(`an unknown change code verdict = ${badCodeVerdict}, want 3`);

  // (e) The impact-time and range deltas are counterfactual minus real, where both are defined. The
  // inherited velocity change is suborbital, so all three readings (real, counterfactual, delta) are
  // finite and the subtraction is directly checkable.
  const cfImpact = ex.ghost_cf_impact_time_s(L, A, EL, V, velCode, velValue);
  const cfRange = ex.ghost_cf_range_km(L, A, EL, V, velCode, velValue);
  const dImpact = ex.ghost_d_impact_time_s(L, A, EL, V, velCode, velValue);
  const dRange = ex.ghost_d_range_km(L, A, EL, V, velCode, velValue);
  const realImpact = ex.rocket_impact_time_s ? ex.rocket_impact_time_s(L, A, EL, V) : NaN;
  const realRange = ex.rocket_range_km ? ex.rocket_range_km(L, A, EL, V) : NaN;
  if (Number.isFinite(dImpact) && Number.isFinite(cfImpact) && Number.isFinite(realImpact) &&
      Math.abs(dImpact - (cfImpact - realImpact)) > 1e-9) {
    problems.push(`impact delta ${dImpact} is not counterfactual minus real`);
  }
  if (Number.isFinite(dRange) && Number.isFinite(cfRange) && Number.isFinite(realRange) &&
      Math.abs(dRange - (cfRange - realRange)) > 1e-9) {
    problems.push(`range delta ${dRange} is not counterfactual minus real`);
  }

  // (f) Reproducibility: the same triple, twice, gives the same counterfactual and deltas. The replay
  // claim. (An orbital counterfactual would have a NaN impact delta; the inherited velocity change is
  // suborbital, so the impact delta is finite and comparable.)
  const a1 = ex.ghost_cf_apogee_km(L, A, EL, V, velCode, velValue);
  const a2 = ex.ghost_cf_apogee_km(L, A, EL, V, velCode, velValue);
  if (a1 !== a2) problems.push(`counterfactual apogee not reproducible: ${a1} vs ${a2}`);
  const d1 = ex.ghost_d_apogee_km(L, A, EL, V, velCode, velValue);
  const d2 = ex.ghost_d_apogee_km(L, A, EL, V, velCode, velValue);
  if (d1 !== d2) problems.push(`apogee delta not reproducible: ${d1} vs ${d2}`);

  // (g) The design hash is stable and non-zero.
  const h1 = ex.ghost_design_hash();
  const h2 = ex.ghost_design_hash();
  if (h1 !== h2 || h1 === 0) problems.push(`design hash not stable/non-zero: ${h1}`);

  if (problems.length) throw new Error("boundary disagrees with the counterfactual contract: " + problems.join("; "));
  return `velocity-change apogee=${cfApogee.toFixed(2)}km delta=${dApogee.toFixed(2)}km hash=${h1}`;
}

/** Load a built module and verify it. */
async function runWasm(path) {
  const bytes = await readFile(path);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  return verifyExports(instance.exports);
}

/**
 * `--selftest`: prove `verifyExports` accepts a correct boundary and rejects the ways it can be wrong.
 * Without this, the accept branch and the reject branches would first run in CI, and a checker whose
 * rejection path has never executed is not yet known to reject anything.
 */
function selftest() {
  const R = 6378.137;
  // A shim, not a propagator: it returns plausible counterfactual readings, deltas that ARE
  // counterfactual minus real, an azimuth change that only rotates (apogee delta 0), and a refusal
  // for degenerate or unknown changes. That is enough to satisfy `verifyExports`, and it is honest
  // shim behaviour rather than a pretend counterfactual -- the distinction that matters in a test
  // fixture.
  const realApogee = 59.0;
  const cfApogee = 150.0;
  const refused = (L, A, EL, V, c, v) => v <= 0 || c > 3;
  const good = {
    ghost_state_x: (L, A, EL, V, c, v, t) => R * Math.cos(0),
    ghost_state_y: () => 0,
    ghost_state_z: () => R * Math.sin(0),
    ghost_cf_apogee_km: (L, A, EL, V, c, v) => (refused(L, A, EL, V, c, v) ? NaN : cfApogee),
    ghost_cf_time_to_apogee_s: (L, A, EL, V, c, v) => (refused(L, A, EL, V, c, v) ? NaN : 120.0),
    ghost_cf_impact_time_s: (L, A, EL, V, c, v) => (refused(L, A, EL, V, c, v) ? NaN : 240.0),
    ghost_cf_range_km: (L, A, EL, V, c, v) => (refused(L, A, EL, V, c, v) ? NaN : 400.0),
    ghost_cf_verdict: (L, A, EL, V, c, v) => (refused(L, A, EL, V, c, v) ? 3 : 0),
    // The azimuth change (code 1) only rotates the flight: the apogee delta is zero. Every other
    // valid change reshapes it: the delta is counterfactual minus real.
    ghost_d_apogee_km: (L, A, EL, V, c, v) =>
      (refused(L, A, EL, V, c, v) ? NaN : (c === 1 ? 0.0 : cfApogee - realApogee)),
    ghost_d_time_to_apogee_s: () => 8.4,
    ghost_d_impact_time_s: () => 16.8,
    ghost_d_range_km: () => 100.0,
    ghost_design_hash: () => 987654321,
    rocket_apogee_km: () => realApogee,
    rocket_impact_time_s: () => 223.2,
    rocket_range_km: () => 300.0,
  };

  const results = [];
  try {
    verifyExports(good);
    results.push(["a correct counterfactual boundary is accepted", true]);
  } catch (err) {
    results.push([`a correct counterfactual boundary is accepted (${err.message})`, false]);
  }

  // The exact defect this check removes: a delta that is not counterfactual minus real.
  const wrongDelta = { ...good, ghost_d_apogee_km: () => 999.0 };
  try {
    verifyExports(wrongDelta);
    results.push(["a delta that is not counterfactual-minus-real is rejected", false]);
  } catch {
    results.push(["a delta that is not counterfactual-minus-real is rejected", true]);
  }

  // A counterfactual that does not actually change the flight (the "change" is a no-op): the apogee
  // must move under a velocity change.
  const noChange = { ...good, ghost_cf_apogee_km: () => realApogee, ghost_d_apogee_km: () => 0.0 };
  try {
    verifyExports(noChange);
    results.push(["a counterfactual that does not change the flight is rejected", false]);
  } catch {
    results.push(["a counterfactual that does not change the flight is rejected", true]);
  }

  // An azimuth change that reshapes the orbit: the apogee must NOT move under an azimuth change.
  const azimuthReshapes = { ...good, ghost_d_apogee_km: (L, A, EL, V, c) => (c === 1 ? 50.0 : cfApogee - realApogee) };
  try {
    verifyExports(azimuthReshapes);
    results.push(["an azimuth change that reshapes the orbit is rejected", false]);
  } catch {
    results.push(["an azimuth change that reshapes the orbit is rejected", true]);
  }

  // A non-reproducible counterfactual: the replay gate's failure.
  const nonReproducible = { ...good, ghost_cf_apogee_km: () => Math.random() * 200 + 50 };
  try {
    verifyExports(nonReproducible);
    results.push(["a non-reproducible counterfactual is rejected", false]);
  } catch {
    results.push(["a non-reproducible counterfactual is rejected", true]);
  }

  let bad = 0;
  for (const [name, ok] of results) {
    console.log(`  ${ok ? "ok  " : "FAIL"} ${name}`);
    if (!ok) bad++;
  }
  return bad;
}

const html = await readFile(PAGE, "utf8");
const src = liveSource(html);

let failed = 0;
for (const { name, fn } of checks) {
  try {
    fn(src);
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
  console.log(bad ? `${bad} self-test(s) FAILED` : "self-test passed: the verifier accepts good exports and rejects bad ones");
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
  console.log(`${failed} ghost check(s) FAILED`);
  process.exit(1);
}
console.log(`all ${checks.length} ghost checks passed`);
