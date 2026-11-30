#!/usr/bin/env node
/**
 * Probe: load the page in the headless browser, confirm it boots without JS errors, the ghost exports
 * are present, and enabling a Ghost Run updates the counterfactual readings from the kernel. This
 * separates "my change broke the page" from "the known SwiftShader timing flake". Progress is written
 * unbuffered to a file so a timeout kill does not lose it. Run with LD_LIBRARY_PATH=/tmp/al2023/lib.
 */
import { spawn } from "node:child_process";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { writeSync, openSync } from "node:fs";

const here = dirname(fileURLToPath(import.meta.url));
const LOG = openSync("/tmp/probe-ghost.log", "w");
const log = (...a) => writeSync(LOG, (a.join(" ") + "\n"));

const port = 8792;
log("starting server on", port);
const server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], {
  stdio: ["ignore", "pipe", "pipe"],
});
server.stdout.on("data", (d) => log("[serve out]", d.toString().trim()));
server.stderr.on("data", (d) => log("[serve err]", d.toString().trim()));

log("waiting for server...");
await new Promise((resolve) => {
  const iv = setInterval(() => {
    fetch(`http://127.0.0.1:${port}/index.html`).then((resp) => { if (resp.ok) { clearInterval(iv); log("server up"); resolve(); } }).catch(() => {});
  }, 200);
});

log("launching browser...");
const puppeteer = (await import("puppeteer-core")).default;
const chromium = (await import("@sparticuz/chromium")).default;
const browser = await puppeteer.launch({
  args: [...chromium.args, "--enable-unsafe-swiftshader", "--use-gl=angle"],
  executablePath: await chromium.executablePath(),
  headless: true,
  protocolTimeout: 120000,
});
log("browser launched");

const page = await browser.newPage();
const errors = [];
page.on("console", (m) => { if (m.type() === "error") errors.push("console: " + m.text()); });
page.on("pageerror", (e) => errors.push("pageerror: " + e.message));

log("goto...");
await page.goto(`http://127.0.0.1:${port}/index.html`, { waitUntil: "domcontentloaded", timeout: 60000 });
log("page dom loaded");

await new Promise((r) => setTimeout(r, 3000));
log("settled 3s; evaluating...");

const probe = await page.evaluate(async () => {
  const out = {};
  const k = window.__helicity.kernel.module;
  out.hasKernel = !!k;
  out.kernelStatus = window.__helicity.kernel.status;
  out.ghostExports = k ? [
    typeof k.ghost_state_x, typeof k.ghost_cf_apogee_km, typeof k.ghost_d_apogee_km,
    typeof k.ghost_cf_verdict, typeof k.ghost_design_hash,
  ].join(",") : "no-kernel";
  out.ghostVerdictOff = document.getElementById("m-ghost-verdict").textContent;
  document.getElementById("ghost-run").click();
  await new Promise((r) => setTimeout(r, 50));
  out.ghostVerdictOn = document.getElementById("m-ghost-verdict").textContent;
  out.ghostApogee = document.getElementById("m-ghost-apogee").textContent;
  out.ghostDApogee = document.getElementById("m-ghost-d-apogee").textContent;
  if (k) {
    const lat = 0, az = 0, el = 45 * Math.PI / 180, v = 1.5;
    out.kernelCfApogee = k.ghost_cf_apogee_km(lat, az, el, v, 3, 2.5).toFixed(2);
    const r = window.__helicity.ghostReadings();
    out.pageCfApogee = r.apogeeKm.toFixed(2);
    out.pageMatchesKernel = Math.abs(r.apogeeKm - k.ghost_cf_apogee_km(lat, az, el, v, 3, 2.5)) < 1e-9;
  }
  const cv = document.querySelector("canvas");
  out.canvasW = cv ? cv.width : -1;
  return out;
});

log("probe:", JSON.stringify(probe, null, 2));
log("errors:", errors.length ? errors : "none");

await browser.close();
server.kill();
log("done");
process.exit(errors.length ? 1 : 0);
