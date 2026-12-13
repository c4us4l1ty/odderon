#!/usr/bin/env node
/**
 * Does the settle frame actually shade at the higher resolution, and does input take it back?
 *
 * ## Why this gate exists
 *
 * The page caps its drawing buffer at the 1.068 Mpx clause (`MAX_PIXELS`) and lets CSS upscale it, which is
 * how R2 is met on a device that cannot afford an unbudgeted canvas. The settle frame spends ONE frame above
 * that cap when the player stops, so the image they stare at is drawn at the window's own resolution.
 *
 * This is easy to get wrong in a way that looks like success. The first version set `canvas.width` and called
 * `requestFrame()`, and the frame that arrived took the BLIT path -- the cache was resized, so it re-shaded,
 * but only because `cacheResize()` happens to invalidate; the toast is that a bigger buffer with a blitted
 * cache is a NEAREST upscale, i.e. MORE pixels and NO more information, and a screenshot of it looks sharper
 * than the frame before it. So this gate does not measure `canvas.width`. It asks the renderer's own view
 * (`gl.drawingBufferWidth`), and it counts the full shades, because "one frame at 2.25x" means exactly one
 * expensive pass -- not a bigger canvas, and not two.
 *
 * ## What it cannot do
 *
 * It cannot say whether 2.25x is affordable on Reference B: this sandbox is SwiftShader and every timing here
 * is fiction. The cost guard that decides that is `settleAffordable()`; this gate runs the path with
 * `?settle=force` so the geometry can be checked on a rasteriser whose frame time is not a phone's.
 *
 * Usage:
 *   node tools/check-settle.mjs
 *   node tools/check-settle.mjs --url http://127.0.0.1:8080/?sun=...
 *
 * The sandbox needs `LD_LIBRARY_PATH=/tmp/al2023/lib`; see tools/README.md §3.
 */

import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
import { spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

const checks = [];
const ok = (m) => checks.push(["ok  ", m]);
const fail = (m) => checks.push(["FAIL", m]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const urlArg = process.argv.indexOf("--url");
let server = null;
// A port nobody else in the suite uses. `check-settle` and `check-shell` overlapping on one port is a
// failure mode this project has already paid for once -- see the note in `check-cache.mjs`.
const port = 8941;
const baseUrl = urlArg > -1 ? process.argv[urlArg + 1] : `http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z&settle=force`;
if (urlArg === -1) {
  server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
  await sleep(900);
}

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  protocolTimeout: 400000,
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

let report = null;
try {
  const page = await browser.newPage();
  page.on("pageerror", (e) => fail(`page error: ${String(e).slice(0, 200)}`));
  await page.setViewport({ width: 1600, height: 1000 });
  page.setDefaultNavigationTimeout(300000);
  await page.goto(baseUrl, { waitUntil: "domcontentloaded" });

  const read = () =>
    page.evaluate(() => {
      const h = window.__helicity;
      const s = h.settle();
      return {
        buffer: s.buffer,
        canvas: s.canvas,
        budget: s.budget,
        maxPixels: s.maxPixels,
        active: s.active,
        settles: s.frames,
        shades: h.render().fullShades,
        settleShades: s.settleShades,
        drawn: h.bench.framesDrawn,
      };
    });

  const waitFor = async (fn, ms, label) => {
    const t0 = Date.now();
    while (Date.now() - t0 < ms) {
      const r = await read();
      if (fn(r)) return r;
      await sleep(250);
    }
    fail(`timed out waiting for ${label}`);
    return await read();
  };

  await page.waitForFunction(() => window.__helicity?.bench?.framesDrawn > 0, { timeout: 300000 }).catch(() => {});
  // The room clock runs for the first 20 s of a load and the settle refuses while it does, so this waits
  // for a settle rather than assuming one has already happened.
  const boot = await waitFor((r) => r.active, 180000, "the settle frame after boot");
  if (!boot) throw new Error("no page");
  report = boot;

  const f = Math.sqrt(boot.budget / boot.maxPixels);
  ok(`settle raised the budget: ${boot.maxPixels} -> ${boot.budget} px (factor ${f.toFixed(2)})`);

  // THE RENDERER'S SIZE, NOT THE ELEMENT'S. `canvas.width` is what the settle sets; `drawingBufferWidth`
  // is what the driver was told to fill, and those agreeing is the fact being claimed.
  if (boot.buffer[0] === boot.canvas[0] && boot.buffer[1] === boot.canvas[1]) ok(`drawing buffer ${boot.buffer.join("x")} = canvas ${boot.canvas.join("x")}`);
  else fail(`drawing buffer ${boot.buffer.join("x")} != canvas ${boot.canvas.join("x")}`);

  const capX = Math.max(1, Math.round(1600 * Math.sqrt(boot.maxPixels / (1600 * 1000))));
  if (boot.buffer[0] > capX) ok(`settled buffer ${boot.buffer[0]} px wide is above the clause width ${capX}`);
  else fail(`settled buffer ${boot.buffer[0]} px wide is not above the clause width ${capX}`);

  // ---- input takes it back ---------------------------------------------------------------------
  // A real input, through the real handler, because `dropSettle` is wired into `requestFrame` and a test
  // that sets the budget directly would prove nothing about the path a player takes.
  const beforeInput = await read();
  await page.mouse.click(800, 500);
  await page.keyboard.down("w");
  await sleep(120);
  await page.keyboard.up("w");
  const back = await waitFor((r) => !r.active && r.buffer[0] === capX, 60000, "the budget to snap back on input");
  if (!back.active && back.buffer[0] === capX && back.budget === back.maxPixels) ok(`input restored the clause frame: ${back.buffer.join("x")}, budget ${back.budget}`);
  else fail(`input did not restore the clause frame: ${back.buffer.join("x")}, budget ${back.budget}, active ${back.active}`);

  // ---- the settle costs exactly one shade ------------------------------------------------------
  // `settleShades` counts full shades drawn WHILE the buffer was above the clause, so this does not have
  // to guess which of the intervening shades was the walk and which was the settle.
  const baseSettles = back.settleShades;
  const again = await waitFor((r) => r.active && r.settleShades > baseSettles, 180000, "the settle to re-shade");
  if (again.settleShades === baseSettles + 1) ok(`the pause cost exactly one shade above the clause (${baseSettles} -> ${again.settleShades}), at ${again.buffer.join("x")}`);
  else fail(`the pause cost ${again.settleShades - baseSettles} shades above the clause, expected 1`);

  // ---- the invariant: a frame request never leaves the clause behind ----------------------
  //
  // The settle is only allowed to cost one frame because `dropSettle()` is the FIRST line of
  // `requestFrame()`: whatever asks for the next frame gets the clause budget before that frame is drawn.
  // The first version of `runSettle` armed a flag so its own `resize()` could get through that, and cleared
  // the flag on the next TIMER turn -- so an input that arrived before that timer was swallowed and the frame
  // the player moved in was shaded at 2.25x. The flag is now released synchronously, and this asserts the
  // invariant rather than the flag: an input, then the frame request every input path ends in, then a read in
  // the SAME task -- no timer of any kind can have run in between.
  const armed = await page.evaluate(() => {
    const h = window.__helicity;
    const canvas = document.querySelector("canvas");
    const before = h.settle().budget;
    canvas.dispatchEvent(new KeyboardEvent("keydown", { key: "w", code: "KeyW", bubbles: true }));
    h.requestFrame();                       // what a keydown, a drag and a resize all end up calling
    const after = h.settle();
    canvas.dispatchEvent(new KeyboardEvent("keyup", { key: "w", code: "KeyW", bubbles: true }));
    return { before, after: after.budget, active: after.active, max: after.maxPixels };
  });
  if (armed.before > armed.max && armed.after === armed.max && !armed.active) ok(`a frame request snaps the budget back in the same task (${armed.before} -> ${armed.after} of ${armed.max})`);
  else fail(`a frame request left the budget at ${armed.after} of ${armed.max} (was ${armed.before}, active ${armed.active})`);

  const quietA = await read();
  await sleep(2500);
  const quietB = await read();
  if (quietB.drawn === quietA.drawn) ok(`nothing drawn after the settle (${quietA.drawn} frames, held for 2.5 s)`);
  else fail(`${quietB.drawn - quietA.drawn} frames drawn after the settle — the settle is looping`);

  // ---- the settled frame is an image, not a blank buffer --------------------------------------
  // `preserveDrawingBuffer` is false, so the readback has to happen inside a draw; `requestCapture` is the
  // page's door for that, and it costs one forced frame.
  const px = await page.evaluate(async () => {
    const o = window.__helicity;
    const p = o.requestCapture(48);
    const ev = new PointerEvent("pointermove", { clientX: 10, clientY: 10 });
    document.querySelector("canvas").dispatchEvent(ev);
    return await Promise.race([p, new Promise((r) => setTimeout(() => r({ error: "capture timed out" }), 60000))]);
  });
  if (px.error) fail(`pixel capture failed: ${px.error}`);
  else if (px.distinctColours < 12) fail(`settled image is nearly flat (${px.distinctColours} distinct colours)`);
  else ok(`settled image has ${px.distinctColours} distinct colours, mean luma ${px.meanLuma.toFixed(1)}`);
} finally {
  await browser.close();
  if (server) server.kill();
}

let failed = 0;
for (const [tag, msg] of checks) {
  if (tag === "FAIL") failed++;
  console.log(tag, msg);
}
if (report) console.log("\nbuffer  :", report.buffer.join("x"), "budget", report.budget, "of", report.maxPixels, "shades", report.shades);
console.log(failed === 0 ? `\nsettle check passed (${checks.length})` : `\nsettle check FAILED (${failed} of ${checks.length})`);
process.exit(failed === 0 ? 0 : 1);
