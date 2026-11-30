#!/usr/bin/env node
/**
 * The gate that makes Block 21 -- the orbital mission in the playable session -- a real,
 * kernel-verifiable extension of the session loop rather than an unwired panel.
 *
 * `web/index.html` flies two mission types in the session: a sounding rocket (suborbital launch,
 * Block 20) and an orbital mission (rendezvous transfer + lightcone + comms, Block 21). The kernel
 * already owns the rendezvous transfer Δv, the transfer time, the phase angle, the window, the
 * lightcone radius, the reachability, and the comms arrival -- all validated by their own checkers
 * (`check-rendezvous`, `check-lightcone`, `check-lighttime`). What Block 21 adds is the session
 * wiring: the mission type is derived from the kernel's contract, the execute beat flies the
 * orbital mission through the kernel's rendezvous functions, and the debrief presents the
 * kernel's lightcone reading.
 *
 * The gate is those rules made mechanical:
 *
 *   1. THE MISSION TYPE IS DERIVED FROM THE KERNEL'S CONTRACT. `loadContract` must branch on the
 *      contract's Δv budget against the orbital threshold. The threshold is a page constant pinned
 *      to the kernel's own reference (`DV_REF_KM_S`), so the boundary is not a tuned number.
 *
 *   2. THE EXECUTE BEAT BRANCHES ON MISSION TYPE. `missionFly` must dispatch to `orbitalFly` when
 *      the mission type is 'orbital', and the sounding path must remain unchanged.
 *
 *   3. THE ORBITAL FLIGHT IS THE KERNEL'S. `orbitalFly` must call the kernel's rendezvous
 *      functions (`rendezvous_transfer_dv`, etc.) through `rendezvousReadings`, and must read the
 *      kernel's lightcone readings. The page computes no transfer Δv and no lightcone radius.
 *
 *   4. THE ORBITAL MISSION IS RECORDED IN THE ARCHIVE. `recordMission` must store the rendezvous
 *      radii, the lead angle, and the lightcone reading, so a verifier can re-derive the transfer
 *      Δv from the archived entry.
 *
 *   5. THE DEBRIEF PRESENTS THE KERNEL'S LIGHTCONE. The debrief beat must present the lightcone
 *      reading the kernel produced at execution time.
 *
 * Usage: node tools/check-orbital-session.mjs            (static: no browser, no wasm needed)
 *        node tools/check-orbital-session.mjs --selftest  (extract the page's orbital path, run it)
 *        node tools/check-orbital-session.mjs --wasm dist/helicity_dmath_wasm.wasm
 */

import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";

const PAGE = new URL("../web/index.html", import.meta.url);

/** Strip comments so documentation about the orbital mission does not trip the checks. */
function liveSource(html) {
  const script = html.match(/<script type="module">([\s\S]*?)<\/script>/);
  if (!script) throw new Error("no module script found in web/index.html");
  return script[1]
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:])\/\/.*$/gm, "$1");
}

/** Extract a function's body from the live source. */
function fnBody(src, name) {
  const re = new RegExp("function " + name + "\\s*\\([^)]*\\)\\s*\\{([\\s\\S]*?)\\n\\}");
  const m = src.match(re);
  if (!m) throw new Error("could not find function " + name);
  return m[1];
}

const checks = [];
function check(name, kind, fn) {
  checks.push({ name, kind, fn });
}

check("the mission type is derived from the kernel's contract", "page", (src) => {
  const load = fnBody(src, "loadContract");
  // loadContract must set missionState.missionType from the contract's Δv.
  if (!/missionState\.missionType\s*=/.test(load)) {
    throw new Error("loadContract does not set missionState.missionType");
  }
  // The branch must compare the contract's Δv against the orbital threshold.
  if (!/ct\.dv_km_s\s*>=\s*ORBITAL_DV_THRESHOLD_KM_S/.test(load)) {
    throw new Error("loadContract does not branch on ct.dv_km_s >= ORBITAL_DV_THRESHOLD_KM_S");
  }
  // The threshold constant must exist and be pinned to the kernel's reference.
  if (!/const ORBITAL_DV_THRESHOLD_KM_S\s*=\s*7\.8/.test(src)) {
    throw new Error("ORBITAL_DV_THRESHOLD_KM_S is not pinned to 7.8 (the kernel's DV_REF_KM_S)");
  }
  // Both mission types must be produced.
  if (!/'orbital'/.test(load) || !/'sounding'/.test(load)) {
    throw new Error("loadContract does not produce both 'orbital' and 'sounding' mission types");
  }
});

check("the execute beat branches on mission type", "page", (src) => {
  const fly = fnBody(src, "missionFly");
  // missionFly must dispatch to orbitalFly when the mission type is orbital.
  if (!/missionState\.missionType\s*===\s*'orbital'[\s\S]*?return\s*orbitalFly\(\)/.test(fly)) {
    throw new Error("missionFly does not dispatch to orbitalFly for orbital missions");
  }
  // The sounding path must remain: it calls the kernel's achieved_dv.
  if (!/achieved_dv/.test(fly)) {
    throw new Error("missionFly's sounding path does not call the kernel's achieved_dv");
  }
  // The execute beat in sessionAdvance must handle the orbital refusal.
  const advance = fnBody(src, "sessionAdvance");
  if (!/missionState\.missionType\s*===\s*'orbital'/.test(advance)) {
    throw new Error("sessionAdvance's execute beat does not branch on mission type");
  }
});

check("the orbital flight is the kernel's", "page", (src) => {
  const fly = fnBody(src, "orbitalFly");
  // orbitalFly must call rendezvousReadings (which calls the kernel's rendezvous functions).
  if (!/rendezvousReadings\(/.test(fly)) {
    throw new Error("orbitalFly does not call rendezvousReadings (the kernel's rendezvous)");
  }
  // It must read the kernel's lightcone readings.
  if (!/lightconeReadings\(/.test(fly)) {
    throw new Error("orbitalFly does not call lightconeReadings (the kernel's lightcone)");
  }
  // It must store the achieved Δv from the kernel's rendezvous result.
  if (!/missionState\.achievedDv\s*=\s*r\.dv/.test(fly)) {
    throw new Error("orbitalFly does not store the kernel's rendezvous Δv as the achieved Δv");
  }
  // It must store the lightcone reading for the debrief.
  if (!/missionState\.lightcone\s*=/.test(fly)) {
    throw new Error("orbitalFly does not store the lightcone reading for the debrief");
  }
  // The page must NOT compute a transfer Δv of its own.
  if (/dv\s*=\s*[^=].*\*.*\*.*\/\s*\*|Hohmann|transfer_dv\s*=/.test(fly)) {
    throw new Error("orbitalFly computes a transfer Δv on the page -- the kernel owns it");
  }
});

check("the orbital mission is recorded in the archive", "page", (src) => {
  const record = fnBody(src, "recordMission");
  // recordMission must store the mission type.
  if (!/missionType/.test(record)) {
    throw new Error("recordMission does not store the mission type");
  }
  // It must store the rendezvous radii and lead angle for orbital missions.
  if (!/r1:/.test(record) || !/r2:/.test(record) || !/thetaDeg:/.test(record)) {
    throw new Error("recordMission does not store the rendezvous radii and lead angle");
  }
  // It must store the lightcone reading.
  if (!/lightconeReachable/.test(record) || !/lightconeRadiusKm/.test(record)) {
    throw new Error("recordMission does not store the lightcone reading");
  }
  // The orbital fields must be conditional on the mission type (null for sounding).
  if (!/isOrbital\s*=\s*missionState\.missionType\s*===\s*'orbital'/.test(record)) {
    throw new Error("recordMission does not branch on the mission type for the orbital fields");
  }
});

check("the debrief presents the kernel's lightcone", "page", (src) => {
  const advance = fnBody(src, "sessionAdvance");
  // The debrief beat must branch on mission type and present the lightcone.
  const debriefSection = advance.match(/case 'debrief'[\s\S]*?break;/);
  if (!debriefSection) throw new Error("sessionAdvance has no debrief beat");
  const debrief = debriefSection[0];
  if (!/missionState\.missionType\s*===\s*'orbital'/.test(debrief)) {
    throw new Error("the debrief beat does not branch on mission type");
  }
  if (!/missionState\.lightcone/.test(debrief)) {
    throw new Error("the debrief beat does not present the lightcone reading");
  }
  if (!/reachable/.test(debrief)) {
    throw new Error("the debrief beat does not present the lightcone reachability");
  }
});

// ---------------------------------------------------------------------------------------
// self-test: extract the page's orbital functions and run them on a shim kernel.
// ---------------------------------------------------------------------------------------
function extract(src, name) {
  const re = new RegExp("function " + name + "\\s*\\(([^)]*)\\)\\s*\\{([\\s\\S]*?)\\n\\}");
  const m = src.match(re);
  if (!m) throw new Error("could not find function " + name);
  return "function " + name + "(" + m[1] + ") {\n" + m[2] + "\n}";
}

async function selftest() {
  const html = await readFile(PAGE, "utf8");
  const src = liveSource(html);

  // A shim WebAssembly.Memory and a shim kernel with the exports orbitalFly needs.
  const mem = new WebAssembly.Memory({ initial: 16, maximum: 512 });
  // Grow past the kernelScratch offset (4 MB + 256 KB), one page at a time.
  while (mem.buffer.byteLength < 4 * 1024 * 1024 + 256 * 1024) mem.grow(1);

  const shimKernel = {
    memory: mem,
    orbit_mu: () => 398600.4418,
    rendezvous_transfer_dv: (r1, r2, mu) => 3.8540,
    rendezvous_transfer_time_s: (r1, r2, mu) => 18900.0,
    rendezvous_phase_angle: (r1, r2, mu) => 1.5708,
    rendezvous_window_s: (r1, r2, theta, mu) => 0.0,
    rendezvous_design_hash: () => 0x1234n,
    light_cone_radius_km: (dt) => 299792.458 * dt,
    signal_distance_km: (x, y, z) => Math.sqrt(x*x + y*y + z*z),
    doppler_factor_from_vecs: () => 1.0,
    causal_reachable: (r, dt) => r <= 299792.458 * dt ? 1 : 0,
    signal_power_ratio: (r, ref) => ref / r,
    lightcone_design_hash: () => 0x5678n,
    peer_vel_x: () => 0, peer_vel_y: () => 0, peer_vel_z: () => 0,
    session_arc: (m, met, peak, off) => {
      const dv = new DataView(mem.buffer);
      dv.setUint32(off, m >= 3 ? 3 : 0, true);
      dv.setUint32(off + 4, m, true);
      dv.setUint32(off + 8, met, true);
      dv.setUint32(off + 12, 0, true);
      return 4;
    },
    session_design_hash: () => 999n,
    contract_price: () => 207070,
    log_score: () => 1.6,
    epistemic_summary: (a, b, c, d, e, f, g, n, s) => {
      const dv = new DataView(mem.buffer);
      dv.setUint32(g, 0, true);
      dv.setFloat64(s, 0, true);
      return 10;
    },
    company_state: (balance, outOff) => {
      const dv = new DataView(mem.buffer);
      dv.setUint32(outOff, 0, true);
      dv.setUint32(outOff + 4, 0, true);
      return 2;
    },
    company_balance: (marginsOff, n, outOff) => {
      const dv = new DataView(mem.buffer);
      dv.setFloat64(outOff, 50000, true);
      return 1;
    },
    contract_generate: (seed, path, outOff) => {
      const dv = new DataView(mem.buffer);
      dv.setFloat64(outOff, 8.89, true);      // dv_km_s (>= 7.8 → orbital)
      dv.setFloat64(outOff + 8, 623, true);    // mass_kg
      dv.setFloat64(outOff + 16, 0.35, true);  // risk
      dv.setFloat64(outOff + 24, 30.2, true);  // window_days
      dv.setFloat64(outOff + 32, 207070, true); // price_mcu
      dv.setUint32(outOff + 40, 0, true);      // channel
      return 6;
    },
  };

  // The mission functions the session calls. In the real page these call the kernel; here they
  // read from the shim so the session can advance through every beat.
  const missionPrice = () => ({ source: "wasm kernel", valid: true, price: 207070 });
  const missionCommit = () => ({ p: 0.8, atMs: 0 });
  const missionFly = () => 8.89;
  const missionScore = () => 1.6;
  const peakState = () => ({ valid: true, goldenHour: false });
  const renderSession = () => {};
  const renderMission = () => {};
  const renderEconomy = () => {};
  const renderEssence = () => {};
  const renderMirror = () => {};
  const renderPeak = () => {};
  const renderEnding = () => {};
  const renderEidos = () => {};
  const renderPareto = () => {};
  const renderProof = () => {};
  const renderCompany = () => {};
  const renderVisor = () => {};
  const renderCity = () => {};
  const renderAwe = () => {};
  const renderLightcone = () => {};
  const openAnomaly = () => {};
  const noop = () => {};
  const stubEl = new Proxy({}, { get: () => noop, set: () => true });
  const $ = () => stubEl;

  const fnSource = [
    "function kernelScratch(bytes) {",
    "  const k = kernelState.module;",
    "  if (!k || !k.memory) return null;",
    "  const off = 4 * 1024 * 1024;",
    "  if (k.memory.buffer.byteLength < off + bytes) return null;",
    "  return { dv: new DataView(k.memory.buffer), off: off };",
    "}",
    "const kernelState = { module: shimKernel };",
    "const ORBITAL_DV_THRESHOLD_KM_S = 7.8;",
    "const missionState = { dvBudget: 7.8, mass: 500, risk: 0, window: 30, missionType: 'sounding', r1: 6778.137, r2: 42164.0, thetaDeg: 0, price: null, committed: null, achievedDv: null, lightcone: null, commsArrivalS: null, score: null, scored: 0 };",
    "const city = { seed: 0 };",
    "const session = { beat: 'brief', arc: null, peakFired: false, onboarded: false, missions: 0, met: 0 };",
    "const rocketParams = { burnoutVelocity: 7.8, launchAngle: 45, latitudeDeg: 0, azimuthDeg: 0, elevationDeg: 45 };",
    "const archive = [];",
    "const rocketClock = { elapsedS: 0, lastLaunchMs: 0 };",
    "const commsState = { arrivalS: null, sent: false, arrived: false };",
    "const groundStation = { latitudeDeg: 0, longitudeDeg: 0 };",
    "const CAUSAL_PEERS = [];",
    "const causalMailSendTime = () => 0;",
    "const causalMailReadings = () => ({ valid: false });",
    "const peerP = () => ({ mu: 398600, a: 6778, e: 0, i: 0, raan: 0, argp: 0, nu: 0 });",
    extract(src, "cityState"),
    extract(src, "companyState"),
    extract(src, "rendezvousReadings"),
    extract(src, "lightconeReadings"),
    extract(src, "epistemicPeak"),
    extract(src, "loadContract"),
    extract(src, "missionFly"),
    extract(src, "orbitalFly"),
    extract(src, "sessionAdvance"),
  ].join("\n");

  const sandbox = {
    shimKernel, missionPrice, missionCommit, missionFly, missionScore, peakState,
    renderSession, renderMission, renderEconomy, renderEssence, renderMirror, renderPeak,
    renderEnding, renderEidos, renderPareto, renderProof, renderCompany, renderVisor, renderCity,
    renderAwe, renderLightcone, openAnomaly, $,
    // The archive functions missionScore → recordMission → archivePush needs. Stubbed because the
    // selftest is about the orbital mission path, not the archive's own mechanics.
    archiveHash: () => 0n,
    saveArchive: () => {},
    renderArchive: () => {},
    renderMuseum: () => {},
    renderSurvey: () => {},
    archivePush: (entry) => entry,
    economyState: () => ({ margin: 0 }),
  };
  const fn = new Function(...Object.keys(sandbox), fnSource + "\nreturn { missionState, session, sessionAdvance, missionFly, orbitalFly };");
  const { missionState: ms, session, sessionAdvance } = fn(...Object.values(sandbox));

  const results = [];

  // 1. A contract with Δv >= 7.8 produces an orbital mission type.
  session.beat = 'brief';
  sessionAdvance();
  results.push([
    "a contract at 8.89 km/s produces an orbital mission type",
    ms.missionType === 'orbital',
  ]);

  // 2. The orbital execute beat flies through orbitalFly and stores the kernel's Δv.
  //    Advance: brief → design → predict → execute.
  sessionAdvance(); // design
  sessionAdvance(); // predict
  sessionAdvance(); // execute → orbitalFly
  results.push([
    "the orbital execute beat flies through orbitalFly",
    ms.achievedDv !== null && Math.abs(ms.achievedDv - 3.8540) < 0.001,
  ]);

  // 3. The orbital flight stores the lightcone reading.
  results.push([
    "the orbital flight stores the kernel's lightcone reading",
    ms.lightcone !== null && ms.lightcone.valid === true && Number.isFinite(ms.lightcone.radius),
  ]);

  // 4. The debrief beat presents the lightcone and scores the mission.
  sessionAdvance(); // debrief
  results.push([
    "the orbital debrief scores the mission and reaches record",
    session.beat === 'record',
  ]);

  // 5. A contract with Δv < 7.8 produces a sounding mission type.
  //    Override the shim's contract_generate to return a sounding Δv.
  shimKernel.contract_generate = (seed, path, outOff) => {
    const dv = new DataView(mem.buffer);
    dv.setFloat64(outOff, 5.0, true);        // dv_km_s (< 7.8 → sounding)
    dv.setFloat64(outOff + 8, 500, true);
    dv.setFloat64(outOff + 16, 0.2, true);
    dv.setFloat64(outOff + 24, 30.0, true);
    dv.setFloat64(outOff + 32, 100000, true);
    dv.setUint32(outOff + 40, 0, true);
    return 6;
  };
  session.beat = 'brief';
  ms.missionType = 'sounding';
  ms.achievedDv = null;
  ms.lightcone = null;
  ms.score = null;
  sessionAdvance(); // brief → loads a sounding contract
  results.push([
    "a contract at 5.0 km/s produces a sounding mission type",
    ms.missionType === 'sounding',
  ]);

  // Report.
  let pass = 0;
  for (const [name, ok] of results) {
    console.log((ok ? "  ok  " : "  FAIL ") + name);
    if (ok) pass++;
  }
  if (pass !== results.length) {
    console.error(`\n${results.length - pass} orbital-session self-test(s) FAILED`);
    process.exit(1);
  }
  console.log("\nself-test passed: the orbital mission is wired into the session and flows through the kernel");
}

// ---------------------------------------------------------------------------------------
// wasm boundary: verify the kernel exports the rendezvous and lightcone functions the session uses.
// ---------------------------------------------------------------------------------------
async function verifyWasm(wasmPath) {
  const bytes = readFileSync(wasmPath);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const ex = instance.exports;

  const need = [
    "rendezvous_transfer_dv", "rendezvous_transfer_time_s", "rendezvous_phase_angle",
    "rendezvous_window_s", "light_cone_radius_km", "causal_reachable",
    "doppler_factor_from_vecs", "signal_power_ratio", "lightcone_design_hash",
    "rendezvous_design_hash", "achieved_dv", "log_score",
  ];
  const missing = need.filter((n) => typeof ex[n] !== "function");
  if (missing.length) throw new Error("module is missing: " + missing.join(", "));

  // The rendezvous transfer Δv for LEO → GEO is the canonical Hohmann value: ~3.854 km/s.
  const mu = ex.orbit_mu();
  const dv = ex.rendezvous_transfer_dv(6778.137, 42164.0, mu);
  if (Math.abs(dv - 3.854) > 0.01) {
    throw new Error(`rendezvous_transfer_dv(LEO, GEO) = ${dv}, expected ~3.854`);
  }

  // The lightcone radius at 1 s is the speed of light in km/s.
  const r = ex.light_cone_radius_km(1.0);
  if (Math.abs(r - 299792.458) > 1.0) {
    throw new Error(`light_cone_radius_km(1.0) = ${r}, expected ~299792`);
  }

  console.log("  ok   the kernel exports the rendezvous and lightcone functions the session uses");
  console.log("  ok   rendezvous_transfer_dv(LEO, GEO) = " + dv.toFixed(4) + " km/s (the Hohmann value)");
  console.log("  ok   light_cone_radius_km(1.0) = " + r.toFixed(1) + " km (the speed of light)");
}

// ---------------------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------------------
const args = process.argv.slice(2);

if (args.includes("--selftest")) {
  await selftest();
} else if (args.includes("--wasm")) {
  const wasmPath = args[args.indexOf("--wasm") + 1];
  const html = await readFile(PAGE, "utf8");
  const src = liveSource(html);
  let pagePass = 0;
  for (const c of checks) {
    if (c.kind !== "page") continue;
    try {
      c.fn(src);
      console.log("  ok   " + c.name);
      pagePass++;
    } catch (e) {
      console.error("  FAIL " + c.name + "\n       " + e.message);
    }
  }
  await verifyWasm(wasmPath);
  if (pagePass !== checks.filter((c) => c.kind === "page").length) {
    process.exit(1);
  }
  console.log("\nall " + pagePass + " orbital-session checks passed");
} else {
  const html = await readFile(PAGE, "utf8");
  const src = liveSource(html);
  let pass = 0;
  for (const c of checks) {
    if (c.kind !== "page") continue;
    try {
      c.fn(src);
      console.log("  ok   " + c.name);
      pass++;
    } catch (e) {
      console.error("  FAIL " + c.name + "\n       " + e.message);
    }
  }
  if (pass !== checks.filter((c) => c.kind === "page").length) {
    process.exit(1);
  }
  console.log("\nall " + pass + " orbital-session checks passed");
}
