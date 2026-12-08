#!/usr/bin/env node
/**
 * The furniture gate (R9): the room must be LIVED IN, measured where a person stands.
 *
 * ## Why this exists
 *
 * Before this rung the room held three objects -- a desk, a lamp, a fuse box -- and everything else was shell.
 * Measured through the picker at the spawn pose, 1280x800: the props covered **1.01 %** of the frame and the
 * walls, floor and ceiling covered **96.8 %**. That is not a room somebody lives in; that is a room in a
 * renderer test. The reference image fills the same kind of small space with counter, shelf, plants, lanterns
 * and cloth, and the plan's own note says the room is "a very small living area ... a psychological trick".
 *
 * The measure has to be a MEASURE, because the failure this gate guards against is invisible in code: six boxes
 * with sensible coordinates will pass every test of the shader and still cover two per cent of the frame if
 * they are in the wrong places, the wrong sizes, or facing away. Two rungs in a row (R7's props, R8's sky) the
 * defect was found by looking, and found late. This gate looks first.
 *
 * ## What it measures, and why each clause is the shape it is
 *
 *   A. THE FURNITURE FILLS THE FRAME. The share of the spawn view covered by props, counted through the
 *      picker -- the same picker a hand uses -- so it is the share of the room a person can actually address.
 *      Floor 4 %: the rung shipped 8.7 % and the pre-R9 frame measured 1.01 %. The floor is deliberately well
 *      below the shipped number, because the next person to move a plant should not fail a build; it is
 *      deliberately well above 1 %, because a room with three objects in it must not pass.
 *
 *   B. EVERY PROP IS A ROOM IN THE ROOM. Each id in PROP_TABLE must be visible from at least one real standing
 *      pose. An object that no reachable view contains is in the table and not in the room, and this is the
 *      same clause check-reach enforces across the whole sweep, stated here on the poses a person actually
 *      inhabits so that a failure names the prop and the view.
 *
 *   C. THE ROOM IS STILL A ROOM. The shell must stay the majority of the frame. This is the clause that stops
 *      the rung being "solved" by filling the view with boxes: a living area is mostly floor and wall, and
 *      furniture that covers half the frame is a storage unit. Floor 60 %: shipped 89.2 %.
 *
 *   D. THE LIGHT STILL LANDS ON THE FLOOR. Furniture is placed at the edges, and the reason is in the plan:
 *      the middle of the floor is where a person walks and where the window's beam falls. The beam is the
 *      thing that makes the room warm where the sun lands -- measured as the brightness ratio between the
 *      brightest patch of floor and the mean floor. If furniture has moved into the beam, this falls.
 *
 *   E. NO PROP IS IN THE WALK PATH. The walk path is a band down the middle of the room; the spawn is at the
 *      back of it looking at the window. An object standing in that band blocks the only sightline the room
 *      has. Measured on the picker: no prop may take the centre column of the spawn view below eye height.
 *
 * Usage: node tools/check-furniture.mjs [--json]
 */

import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const URL_ = process.env.HELICITY_URL ?? "http://127.0.0.1:8080/";
const asJson = process.argv.includes("--json");
const results = [];
const ok = (m) => results.push({ ok: true, m });
const fail = (m) => results.push({ ok: false, m });
const say = (r) => { if (!asJson) console.log(`  ${r.ok ? "ok  " : "FAIL"} ${r.m}`); };

// --- the props, read from the page's own declarations -------------------------------------------
//
// NOT a list in this file. A gate with its own copy of the furniture would pass happily while the page drew
// something else -- and the page is where the furniture is. Both declarations are read, and they must agree,
// which is the same defence check-reach uses: PROP_TABLE holds the boxes, PROP_NAME_BY_ID holds the names, and
// a mismatch means one of them is lying about what is in the room.
const pageSrc = readFileSync(resolve(root, "web/index.html"), "utf8");
const tableSrc = pageSrc.match(/const PROP_TABLE = \[([\s\S]*?)\n\];/);
const namesSrc = pageSrc.match(/const PROP_NAME_BY_ID = new Map\(\[([\s\S]*?)\n\]\);/);
if (!tableSrc || !namesSrc) {
  console.error("could not find PROP_TABLE / PROP_NAME_BY_ID in web/index.html");
  process.exit(2);
}
const nameOf = new Map([...namesSrc[1].matchAll(/\[\s*(\d+),\s*'([a-z-]+)'\s*\]/g)].map((m) => [+m[1], m[2]]));
const boxes = [...tableSrc[1].matchAll(
  /c:\s*\[\s*([-\d.]+),\s*([-\d.]+),\s*([-\d.]+)\s*\],\s*h:\s*\[\s*([-\d.]+),\s*([-\d.]+),\s*([-\d.]+)\s*\],\s*id:\s*(\d+)/g,
)].map((m) => ({ c: [+m[1], +m[2], +m[3]], h: [+m[4], +m[5], +m[6]], id: +m[7], name: nameOf.get(+m[7]) ?? `id-${m[7]}` }));
if (boxes.length !== nameOf.size) {
  fail(`PROP_TABLE has ${boxes.length} boxes and PROP_NAME_BY_ID has ${nameOf.size} names -- the two declarations ` +
    `disagree, so at least one prop is either nameless or unplaced`);
} else {
  ok(`${boxes.length} props declared, every one of them named`);
}

// --- the poses ---------------------------------------------------------------------------------
//
// A person CAN stand anywhere in the room, but these are the views the room is FOR: the spawn, the window,
// the desk, and the shelf's own wall. Every prop has to be visible from at least one of them.
const POSES = [
  // 2026-12-08, machiya redesign: the spawn faces the window square on (yaw = PI), as the page's own
  // WALK_SPAWN now does -- the -0.105 it used to stand here aimed the frame dead-on at the condenser's
  // face (centre of frame at z=-1.91 landed at x = 0.6, the condenser's middle) and put the futon's 68
  // sampled rows in the centre column, which measured 47.3 % obstructed. Straight on, the walking band is
  // the open glass and the tatami beyond it: the window is the sightline, which is the point of the room.
  { name: "spawn", x: 0.25, z: 1.5, yaw: Math.PI, pitch: -0.133 },
  { name: "at the window", x: 0.0, z: -0.6, yaw: Math.PI, pitch: 0.02 },
  { name: "at the desk", x: -0.15, z: 0.55, yaw: Math.PI + 1.35, pitch: -0.45 },
  { name: "facing the shelf", x: -0.35, z: 0.35, yaw: 0.15, pitch: -0.48 },
];

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage();
await page.setViewport({ width: 1280, height: 800 });
await page.setCacheEnabled(false);
await page.goto(`${URL_}?sun=2026-12-03T12:00:00Z&bust=${Date.now()}${Math.random()}`, { waitUntil: "networkidle0" });
await new Promise((r) => setTimeout(r, 2400));

const views = [];
for (const pose of POSES) {
  await page.evaluate((p) => {
    const o = window.__helicity;
    Object.assign(o.walker, { x: p.x, z: p.z, yaw: p.yaw, pitch: p.pitch });
    o.requestFrame();
  }, pose);
  await new Promise((r) => setTimeout(r, 1400));
  views.push({
    pose,
    ...(await page.evaluate(() => {
      const o = window.__helicity, cv = document.getElementById("gl"), gl = o.gl, c = o.cache;
      const buf = new Uint8Array(c.w * c.h * 4);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, c.fbo);
      gl.readPixels(0, 0, c.w, c.h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
      const ids = new Map();
      const centre = [];
      let floorLit = 0, floorN = 0, floorMax = 0, floorSum = 0;
      for (let gy = 0; gy < cv.height; gy += 2) {
        for (let gx = 0; gx < cv.width; gx += 2) {
          const h = o.pick(gx, gy, cv.width, cv.height);
          const id = h ? h.id : "NULL";
          ids.set(id, (ids.get(id) ?? 0) + 1);
          // the centre column, from the horizon down: this is where a person walks
          if (Math.abs(gx - cv.width / 2) < 24 && gy > cv.height * 0.5 && gy < cv.height * 0.85) centre.push(id);
          if (id === "floor") {
            // pick is a SCREEN row; the shaded target is bottom-up
            const i = ((c.h - 1 - gy) * c.w + gx) * 4;
            const luma = 0.2126 * buf[i] + 0.7152 * buf[i + 1] + 0.0722 * buf[i + 2];
            floorLit += luma; floorN++;
            floorSum += luma; floorMax = Math.max(floorMax, luma);
          }
        }
      }
      return { ids: [...ids], centre, floorMean: floorN ? floorSum / floorN : 0, floorMax };
    })),
  });
}

const seen = new Set();
for (const v of views) for (const [id, n] of v.ids) if (n > 20) seen.add(id);

// --- A. THE FURNITURE FILLS THE FRAME ----------------------------------------------------------
{
  const spawn = views.find((v) => v.pose.name === "spawn");
  const total = spawn.ids.reduce((a, [, n]) => a + n, 0);
  const propIds = new Set(boxes.map((b) => b.name));
  const propPx = spawn.ids.reduce((a, [id, n]) => a + (propIds.has(id) ? n : 0), 0);
  const share = (100 * propPx) / total;
  const shellPx = spawn.ids.reduce((a, [id, n]) => a + (["walls", "floor", "ceiling"].includes(id) ? n : 0), 0);
  const shellShare = (100 * shellPx) / total;
  if (share < 4) {
    fail(`the furniture covers ${share.toFixed(2)} % of the spawn view (floor 4 %). The room's props are supposed ` +
      `to make a living area; at this share the frame is a room with three things in it, which measured 1.01 % ` +
      `before this rung and is the thing the rung exists to fix`);
  } else {
    ok(`the furniture fills the spawn view: ${share.toFixed(2)} % of the frame is props (was 1.01 % before R9)`);
  }
  if (shellShare < 60) {
    fail(`the shell is only ${shellShare.toFixed(1)} % of the spawn view (floor 60 %). A living area is mostly ` +
      `floor and wall -- furniture that covers half the frame is a storage unit, not a room`);
  } else {
    ok(`the room is still a room: shell is ${shellShare.toFixed(1)} % of the spawn view`);
  }
}

// --- B. EVERY PROP IS A ROOM IN THE ROOM -------------------------------------------------------
{
  const missing = boxes.map((b) => b.name).filter((n) => !seen.has(n));
  if (missing.length) {
    fail(`${missing.length} prop(s) are in PROP_TABLE and in none of the ${POSES.length} standing views: ` +
      `${missing.join(", ")}. An object no view contains is in the table and not in the room, and there is no UI ` +
      `to make up for it`);
  } else {
    ok(`all ${boxes.length} props are visible from at least one of the ${POSES.length} standing views`);
  }
}

// --- E. NO PROP IS IN THE WALK PATH ------------------------------------------------------------
//
// The centre column, below the horizon. The window is straight ahead from the spawn and the beam crosses the
// floor there; an object in this strip stands between a person and the only thing the room looks at.
{
  const spawn = views.find((v) => v.pose.name === "spawn");
  const propIds = new Set(boxes.map((b) => b.name));
  const inPath = spawn.centre.filter((id) => propIds.has(id));
  const share = inPath.length / Math.max(1, spawn.centre.length);
  if (share > 0.25) {
    fail(`${(100 * share).toFixed(1)} % of the walk path's centre column is blocked by props (limit 25 %). The ` +
      `spawn looks along this strip at the window; furniture in it stands between a person and the only sightline ` +
      `the room has`);
  } else {
    const tally = {};
    for (const id of inPath) tally[id] = (tally[id] ?? 0) + 1;
    ok(`the walk path is clear: props take ${(100 * share).toFixed(1)} % of the centre column below the horizon` +
      (inPath.length ? ` (${Object.entries(tally).map(([k, v]) => `${k} ${v}`).join(", ")})` : ""));
  }
}

// --- D. THE LIGHT STILL LANDS ON THE FLOOR -----------------------------------------------------
//
// The beam is the room's whole warmth argument: warm where the sun lands, cool where it does not. Measured as
// the ratio of the brightest floor pixels to the mean. Furniture at the edges must not have eaten the patch.
{
  const spawn = views.find((v) => v.pose.name === "spawn");
  const ratio = spawn.floorMean > 1 ? spawn.floorMax / spawn.floorMean : 0;
  if (!(ratio > 1.8)) {
    fail(`the floor's brightest patch is only ${ratio.toFixed(2)}x its mean (floor 1.8x). The window's beam is ` +
      `what makes the room warm where the sun lands and cool where it does not; if furniture has moved into the ` +
      `beam, that contrast is gone and the room is evenly lit -- which no interior is`);
  } else {
    ok(`the sun still lands on the floor: brightest patch is ${ratio.toFixed(2)}x the mean floor brightness`);
  }
}

await browser.close();

if (asJson) {
  console.log(JSON.stringify(results, null, 1));
} else {
  for (const r of results) say(r);
  const bad = results.filter((r) => !r.ok).length;
  console.log(bad ? `\nfurniture check FAILED (${bad})` : `\nfurniture check passed (${results.filter((r) => r.ok).length})`);
  process.exit(bad ? 1 : 0);
}
