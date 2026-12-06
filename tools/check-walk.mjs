#!/usr/bin/env node
/**
 * Can the player move, and can the pointer name what it is looking at?
 *
 * ## Why this gate exists
 *
 * `docs/INTERACTION.md` §2 records the finding that opened this work: the room was a picture with a
 * camera bolted to a tripod, `tools/check-scene.mjs` measured `picking: NONE`, and nothing was touchable.
 * Two claims replaced that, and both are measurable in a real page:
 *
 *   1. THE BODY MOVES. Holding a movement key for a known wall-clock duration moves the eye by
 *      WALK_SPEED x duration, within tolerance, and walking does not turn the head.
 *   2. THE POINTER NAMES THINGS. `pick()` returns a surface id the manifest already knows, for a ray aimed
 *      at the floor, at the ceiling, and at the props -- and it never returns something behind the eye.
 *
 * ## What it cannot do
 *
 * It cannot judge whether the room is *interesting*. It measures that the two mechanical claims are true,
 * which is exactly the boundary `check-scene.mjs` draws for itself: coverage and movement are provable,
 * taste is not.
 *
 * Usage:
 *   node tools/check-walk.mjs                 # starts its own server
 *   node tools/check-walk.mjs --url http://127.0.0.1:8080/
 *
 * The sandbox needs `LD_LIBRARY_PATH=/tmp/al2023/lib` and `node tools/unpack-chromium.mjs` once; see
 * tools/README.md §3. Timing here is SwiftShader, so the check measures DISTANCE, not frame rate.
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

const urlArg = process.argv.indexOf("--url");
let server = null;
let baseUrl = urlArg > -1 ? process.argv[urlArg + 1] : null;

if (!baseUrl) {
  const port = 8099;
  baseUrl = `http://127.0.0.1:${port}/`;
  server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
  await new Promise((r) => setTimeout(r, 900));
}

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

try {
  const page = await browser.newPage();
  await page.setViewport({ width: 1000, height: 700 });
  await page.goto(baseUrl, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 1200));

  // --- 1. the body moves, by the distance the page claims ---
  const spawn0 = await page.evaluate(() => ({
    x: window.__helicity.walker.x,
    z: window.__helicity.walker.z,
    yaw: window.__helicity.walker.yaw,
  }));
  const HOLD_MS = 1000;
  const tDown = Date.now();
  await page.keyboard.down("KeyW");
  await new Promise((r) => setTimeout(r, HOLD_MS));
  await page.keyboard.up("KeyW");
  const HOLD_WALL_MS = Date.now() - tDown;
  // The keyup handler settles the last stretch, and it runs inside the page: wait for it to be applied
  // before reading the eye, or the measurement races the fix it is measuring.
  await new Promise((r) => setTimeout(r, 250));
  const spawn1 = await page.evaluate(() => ({
    x: window.__helicity.walker.x,
    z: window.__helicity.walker.z,
    yaw: window.__helicity.walker.yaw,
  }));

  const walked = Math.hypot(spawn1.x - spawn0.x, spawn1.z - spawn0.z);
  // DISTANCE ALONE IS NOT SPEED. This check first compared the distance against a window -- 1.1 to 1.9 m
  // for a one-second hold -- and passed at 1.15 m, which is 1.15 m/s against a claim of 1.55. The window
  // was wide enough to hide a 26 % shortfall, because a wall-clock hold is not exactly one second and the
  // tolerance was sized for that uncertainty rather than for the claim. The fix is to divide by the time
  // that actually elapsed instead of assuming it: speed is the thing that was promised, so speed is what
  // gets measured.
  const mps = walked / (HOLD_WALL_MS / 1000);
  if (mps > 1.30 && mps < 1.75) {
    ok(`holding W for ~1 s moved the body ${walked.toFixed(2)} m at ${mps.toFixed(2)} m/s (claim 1.55)`);
  } else {
    fail(`holding W for 1 s moved the body ${walked.toFixed(2)} m at ${mps.toFixed(2)} m/s; claim 1.55`);
  }
  if (Math.abs(spawn1.yaw - spawn0.yaw) < 1e-9) {
    ok("walking did not turn the head");
  } else {
    fail("walking changed the yaw -- moving and looking are wired to the same value");
  }

  // --- 1b. THE PICTURE MOVES, not just the body ---
  //
  // This is the check that was missing, and its absence is why a player could report "I still can't move"
  // while every test passed. `requestFrame()` re-blits the CACHED texture; the body changes uniforms, so
  // unless the cache is invalidated the picture is frozen while `walker.x` advances. Measuring `walker` is
  // therefore not measuring movement -- measuring the FRAME is.
  const shot = async () => Buffer.from(await page.screenshot({ encoding: "binary" }));
  const shotA = await shot();
  const shadesA = await page.evaluate(() => window.__helicity.render().fullShades);
  await page.keyboard.down("KeyW");
  await new Promise((r) => setTimeout(r, 700));
  await page.keyboard.up("KeyW");
  await new Promise((r) => setTimeout(r, 700));
  const shotB = await shot();
  const shadesB = await page.evaluate(() => window.__helicity.render().fullShades);

  const identical = shotA.length === shotB.length && shotA.equals(shotB);
  if (!identical) {
    ok(`walking changed the frame (${shotA.length} vs ${shotB.length} bytes)`);
  } else {
    fail("the body moved and the FRAME DID NOT -- the cache is re-blitting a stale image");
  }
  if (shadesB > shadesA) {
    ok(`walking re-shaded: fullShades ${shadesA} -> ${shadesB}`);
  } else {
    fail(`walking did not re-shade the cache (fullShades stayed ${shadesA})`);
  }

  // --- 2. the body is bounded by the room ---
  await page.evaluate(() => {
    window.__helicity.walker.x = 99;
    window.__helicity.walker.z = 99;
  });
  // nudge with a key so clampWalker runs through the normal path
  await page.keyboard.down("KeyD");
  await new Promise((r) => setTimeout(r, 120));
  await page.keyboard.up("KeyD");
  const bounded = await page.evaluate(() => ({
    x: window.__helicity.walker.x,
    z: window.__helicity.walker.z,
  }));
  if (bounded.x <= 2.6 && bounded.z <= 2.4) {
    ok(`a body pushed out of the room is clamped back inside (x ${bounded.x.toFixed(2)}, z ${bounded.z.toFixed(2)})`);
  } else {
    fail(`the body escaped the room: x ${bounded.x}, z ${bounded.z}`);
  }

  // --- 3. the pointer names surfaces, and only ones in front of it ---
  const aims = await page.evaluate(() => {
    const c = document.getElementById("gl");
    const W = c.width, H = c.height;
    const w = window.__helicity.walker;
    const out = {};
    const look = (yaw, pitch) => {
      w.yaw = yaw;
      w.pitch = pitch;
      w.x = 0.3;
      w.z = 1.6;
      return window.__helicity.pick(W / 2, H / 2, W, H);
    };
    out.floor = (look(Math.PI, -1.0) || { id: null }).id;
    out.ceiling = (look(Math.PI, 0.9) || { id: null }).id;
    // The desk is left of the window and below eye height; these two aims were measured against the real
    // room rather than guessed, because the first guesses named the floor and the ceiling.
    out.desk = (look(Math.PI + 0.18, -0.25) || { id: null }).id;
    // A ray that leaves through the window and hits nothing must be null, never a surface behind the eye.
    out.throughWindow = (look(Math.PI - 0.24, 0.06) || { id: null }).id;
    return out;
  });

  if (aims.floor === "floor") ok("aiming down names the floor");
  else fail(`aiming down named ${JSON.stringify(aims.floor)}, not the floor`);

  if (aims.ceiling === "ceiling") ok("aiming up names the ceiling");
  else fail(`aiming up named ${JSON.stringify(aims.ceiling)}, not the ceiling`);

  if (aims.desk === "desk") ok("aiming at the desk names the desk");
  else fail(`aiming at the desk named ${JSON.stringify(aims.desk)}`);

  // The one that matters: nothing behind the eye. The ceiling plane used to return t = -7.7 for a
  // downward ray, so the nearest hit under a floor-facing crosshair was a ceiling over the player's head.
  if (aims.throughWindow === null || aims.throughWindow === "outside-ground") {
    ok(`a ray leaving through the window names ${JSON.stringify(aims.throughWindow)}, not an interior surface`);
  } else {
    fail(`a ray leaving through the window named ${JSON.stringify(aims.throughWindow)} -- a pick behind the eye`);
  }

  // --- 4. the picker agrees with the shader about where the curtain is ---
  const curtain = await page.evaluate(() => {
    const c = document.getElementById("gl");
    const W = c.width, H = c.height;
    const w = window.__helicity.walker;
    w.x = 0.9; w.z = 1.4;
    w.yaw = Math.PI; w.pitch = 0.0;          // straight at the window wall
    const open = window.__helicity.pick(W / 2, H / 2, W, H);
    window.__helicity.setCurtain(true);
    const closed = window.__helicity.pick(W / 2, H / 2, W, H);
    window.__helicity.setCurtain(false);
    return { open: open && open.id, closed: closed && closed.id };
  });
  if (curtain.open === null || curtain.open === "outside-ground" || curtain.open === "wall") {
    ok(`with the curtain open the window is a hole (picked ${JSON.stringify(curtain.open)})`);
  } else {
    fail(`with the curtain open the picker found ${JSON.stringify(curtain.open)} in the opening`);
  }
  if (curtain.closed === "curtain") {
    ok("with the curtain closed the picker finds the curtain in the opening -- the cloth is real");
  } else {
    fail(`with the curtain closed the picker found ${JSON.stringify(curtain.closed)}, not the curtain`);
  }
} finally {
  await browser.close();
  if (server) server.kill();
}

let failed = 0;
for (const [tag, m] of checks) {
  console.log(`  ${tag} ${m}`);
  if (tag === "FAIL") failed++;
}
console.log(failed === 0 ? "\nwalk check passed" : `\nwalk check FAILED (${failed})`);
process.exit(failed === 0 ? 0 : 1);
