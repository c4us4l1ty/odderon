#!/usr/bin/env node
/**
 * End-to-end gate for the first playable web flight.
 *
 * Loads the exact wasm artifact CI stages for release, verifies the physics/scoring contract, then plays the
 * browser flow in headless Chromium. No stand-in JavaScript orbit or invented answer can satisfy this.
 */
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));
const wasmPath = resolve(root, "dist/helicity_dmath_wasm.wasm");
const bytes = await readFile(wasmPath);
const { instance } = await WebAssembly.instantiate(bytes, {});
const api = instance.exports;

const required = [
  "orbit_state_x", "orbit_state_y", "orbit_state_z", "orbit_period_s", "orbit_radius_km",
  "orbit_altitude_km", "orbit_speed_km_s", "orbit_specific_energy_km2_s2", "orbit_iterations",
  "orbit_unconverged", "orbit_phase_separation_km", "orbit_period_crps_minutes",
];
for (const name of required) assert.equal(typeof api[name], "function", `wasm export ${name} exists`);

const period = api.orbit_period_s();
assert.ok(period > 9_000 && period < 11_000, `reference period sane: ${period}`);
assert.equal(api.orbit_unconverged(0), 0, "periapsis propagation converged");
assert.ok(api.orbit_iterations(0) > 0, "iteration count is exposed");
assert.ok(api.orbit_altitude_km(0) > 0, "reference orbit clears Earth");
assert.ok(api.orbit_altitude_km(period / 2) - api.orbit_altitude_km(0) > 5_000, "apoapsis differs from periapsis");
assert.ok(api.orbit_speed_km_s(0) > api.orbit_speed_km_s(period / 2), "speed follows the orbit state");
assert.ok(api.orbit_phase_separation_km(0, period) < 0.001, "state closes after one kernel period");
const startEnergy = api.orbit_specific_energy_km2_s2(0);
const closedEnergy = api.orbit_specific_energy_km2_s2(period);
assert.ok(Math.abs(startEnergy - closedEnergy) < 1e-8, "specific energy is conserved at closure");
const periodMinutes = period / 60;
const tightScore = api.orbit_period_crps_minutes(periodMinutes - 0.5, periodMinutes + 0.5);
const badScore = api.orbit_period_crps_minutes(30, 60);
assert.ok(Number.isFinite(tightScore) && tightScore >= 0 && tightScore < 0.5, `tight interval scores: ${tightScore}`);
assert.ok(Number.isFinite(badScore) && badScore > tightScore, `poor forecast is penalized: ${badScore}`);
assert.ok(Number.isNaN(api.orbit_period_crps_minutes(60, 60)), "invalid interval refuses as NaN");

const html = await readFile(resolve(root, "web/index.html"), "utf8");
const app = await readFile(resolve(root, "web/app.js"), "utf8");
for (const id of ["orbit-canvas", "timeline", "capture-button", "prediction-form", "period-low", "period-high"]) {
  assert.ok(html.includes(`id="${id}"`), `page includes ${id}`);
}
for (const name of required) assert.ok(app.includes(name), `presenter consumes ${name}`);
assert.ok(app.includes("No JavaScript physics fallback"), "kernel failure remains explicit");
assert.ok(!app.includes("G_SI") && !app.includes("MU_EARTH"), "presenter does not fork the gravity model");

const { default: puppeteer } = await import("puppeteer-core");
const { default: chromium } = await import("@sparticuz/chromium");
const port = 18931;
const server = spawn(process.execPath, ["tools/serve.mjs", String(port)], { cwd: root, stdio: ["ignore", "pipe", "pipe"] });
let serverOutput = "";
server.stdout.on("data", (chunk) => { serverOutput += String(chunk); });
server.stderr.on("data", (chunk) => { serverOutput += String(chunk); });
let browser;
try {
  await new Promise((resolveReady, reject) => {
    const timeout = setTimeout(() => reject(new Error(`server did not start: ${serverOutput}`)), 10_000);
    server.stdout.on("data", (chunk) => {
      if (String(chunk).includes("shell on http")) { clearTimeout(timeout); resolveReady(); }
    });
    server.once("error", (error) => { clearTimeout(timeout); reject(error); });
    server.once("exit", (code) => { clearTimeout(timeout); reject(new Error(`server exited ${code}: ${serverOutput}`)); });
  });
  browser = await puppeteer.launch({
    args: [...chromium.args, "--enable-unsafe-swiftshader", "--use-gl=angle"],
    defaultViewport: { width: 1280, height: 980, deviceScaleFactor: 1 },
    executablePath: await chromium.executablePath(),
    headless: true,
  });
  const page = await browser.newPage();
  const pageErrors = [];
  page.on("pageerror", (error) => pageErrors.push(String(error)));
  await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: "networkidle0" });
  await page.waitForFunction(() => document.getElementById("kernel-label")?.textContent === "PHYSICS KERNEL ONLINE", { timeout: 10_000 });
  assert.equal(await page.$eval("#timeline", (element) => element.disabled), false, "mission clock enabled with wasm");
  assert.equal(await page.$eval("#capture-button", (element) => element.disabled), false, "capture enabled with converged state");

  await page.click("#capture-button");
  await page.$eval("#timeline", (element, value) => {
    element.value = String(value);
    element.dispatchEvent(new Event("input", { bubbles: true }));
  }, periodMinutes);
  await page.click("#capture-button");
  await page.waitForFunction(() => document.getElementById("phase-match")?.textContent.includes("PHASE CLOSED"));
  assert.equal(await page.$eval("#submit-prediction", (element) => element.disabled), false, "matching observations unlock prediction");

  await page.$eval("#period-low", (element, value) => { element.value = String(value); }, periodMinutes - 1);
  await page.$eval("#period-high", (element, value) => { element.value = String(value); }, periodMinutes + 1);
  await page.click("#submit-prediction");
  await page.waitForFunction(() => document.getElementById("result-card")?.textContent.includes("PREDICTION HELD"));
  assert.equal(await page.$eval("#period-low", (element) => element.disabled), true, "committed forecast locks after reveal");
  assert.deepEqual(pageErrors, [], "browser has no uncaught errors");
} finally {
  if (browser) await browser.close();
  server.kill("SIGTERM");
}

console.log(`orbit lab e2e: wasm ${bytes.length} B; period ${periodMinutes.toFixed(4)} min; kernel invariants and browser mission pass`);
