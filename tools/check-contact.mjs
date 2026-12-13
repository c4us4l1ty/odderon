#!/usr/bin/env node
/**
 * Does the furniture leave a mark where it meets the room?
 *
 * ## Why this gate exists
 *
 * Contact occlusion is the cheapest realism term this renderer has and the easiest to get wrong invisibly.
 * A box that darkens nothing looks like a box that a shadowless light lit; a box that darkens everything
 * looks like a decal; and a term that is applied to the ALBEDO instead of the LIGHT looks right on the floor
 * and wrong on the wall above it, because it has darkened the matting itself rather than the light arriving
 * at it. None of those failures throw. All of them survive a screenshot.
 *
 * So this gate does not look at a picture. It names three points in the room in metres, asks the page where
 * each of them lands on the glass (`screenOf`, the exact inverse of `pickRay`), and reads the pixel:
 *
 *   * `open`     -- clear tatami between the low table and the right wall,
 *   * `contact`  -- the same tatami, eight centimetres from the table's east face,
 *   * `ceiling`  -- the ceiling above the room, which no floor-standing box can reach.
 *
 * and it does it in three arms: the page as shipped, `?ao=0` (the term's own off switch, which uploads zero
 * occluders), and `?ao=props` (the furniture's term alone, without the room's corner proxy). The control arm
 * is the whole point: `contact < open` proves nothing on its own, because the table also sits nearer the
 * window than the open point does. `contact < open` in one arm and `contact == open` in the other is the
 * difference.
 *
 * ## What it cannot do
 *
 * It cannot say the term is beautiful, and it cannot say what it costs on a phone: SwiftShader's frame time
 * is fiction (tools/README.md §3). It does check the thing a phone would feel, which is that the term adds
 * NO PASS -- the shading loop is the same loop, eight box tests longer.
 *
 *   node tools/check-contact.mjs
 *   node tools/check-contact.mjs --url http://127.0.0.1:8080/?sun=...
 */

import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
import { spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { readFileSync, unlinkSync } from "node:fs";
import { decode, stats } from "./png-decode.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

const checks = [];
const ok = (m) => checks.push(["ok  ", m]);
const fail = (m) => checks.push(["FAIL", m]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const urlArg = process.argv.indexOf("--url");
const SUN = "sun=2026-12-03T12:00:00Z";
const port = 8943; // nobody else in the suite uses this one; see check-cache.mjs on why that matters
let server = null;
const base = urlArg > -1 ? process.argv[urlArg + 1].replace(/\?.*$/, "") : `http://127.0.0.1:${port}/`;
if (urlArg === -1) {
  server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
  await sleep(900);
}

// The three points, in the room's own coordinates. `PICTURE_POSE` is a standing view from the back of the
// room that holds all three in frame at once -- the ceiling at the top, the table and the clear tatami
// below it -- so one screenshot per arm answers every question.
const PICTURE_POSE = { x: 0.25, z: 1.0, yaw: Math.PI, pitch: -0.15 };
// WHERE TO SAMPLE, AND WHY IT IS NOT ONE FIXED POINT.
//
// The first version of this gate measured the tatami eight centimetres from the low table's east face and
// found the term had moved the ratio by 0.9 % -- while the same term, alone, moved it 24 %. The term was
// fine; the POINT WAS IN THE SUN PATCH. Deep contact occlusion multiplies INDIRECT light, and a square
// metre of tatami standing in direct sun is lit by a shadow ray, not by the ambient stack, so a physically
// correct term has almost nothing to say about it. The room's shaded tatami is where it speaks.
//
// So the gate asks the page which of a handful of candidate points are outside the sun patch (`inSunPatch`,
// the same arithmetic the shader runs) and on the glass, and measures the first of each. The comparison is
// still a difference in differences against `?ao=0`, so any residual difference in illumination between the
// two points cancels.
const CONTACT_CANDIDATES = [
  [0.44, 0.015, -1.33],   // 8 cm off the table's east face
  [0.44, 0.015, -1.15],
  [0.44, 0.015, -1.55],
  [0.00, 0.015, -1.02],   // 5 cm off its south face
  [0.00, 0.015, -1.68],   // 5 cm off its north face, toward the window wall
  [-0.44, 0.015, -1.33],
];
const OPEN_CANDIDATES = [
  [0.95, 0.015, -1.35],
  [0.95, 0.015, -0.95],
  [-0.95, 0.015, -1.35],
  [-0.95, 0.015, -0.95],
  [0.95, 0.015, 0.10],
  [-0.95, 0.015, 0.10],
];
const CEILING_INSET = 0.01;

const W = 1280;
const H = 800;

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  protocolTimeout: 400000,
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

/** Load one arm, pose the camera, draw, and read the pixels the three points land on. */
async function arm(query) {
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e).slice(0, 200)));
  await page.setViewport({ width: W, height: H });
  page.setDefaultNavigationTimeout(300000);
  await page.goto(`${base}?${SUN}${query}`, { waitUntil: "domcontentloaded" });
  await page.waitForFunction(() => window.__helicity?.bench?.framesDrawn > 0, { timeout: 300000 }).catch(() => {});
  const diag = await page.evaluate(() => window.__helicity.occluderDiag());
  const room = await page.evaluate(() => ({
    lo: window.__helicity.ROOM_LO,
    hi: window.__helicity.ROOM_HI,
    buffer: window.__helicity.settle().buffer,
  }));
  const ceiling = [0.10, room.hi[1] - CEILING_INSET, -0.60];

  await page.evaluate((p) => {
    Object.assign(window.__helicity.walker, p);
    window.__helicity.requestFrame();
  }, PICTURE_POSE);
  await sleep(4000);
  const shadesBefore = await page.evaluate(() => window.__helicity.render().fullShades);

  const picked = await page.evaluate(({ contact, open, ceiling, W, H }) => {
    const h = window.__helicity;
    const onScreen = (p) => {
      const s = h.screenOf(p);
      return s && s[0] > 4 && s[1] > 4 && s[0] < W - 4 && s[1] < H - 4 ? s : null;
    };
    const choose = (list) => {
      for (const p of list) {
        const s = onScreen(p);
        if (s && !h.inSunPatch(p)) return { world: p, screen: s, sun: false };
      }
      // Nothing shaded was on the glass: fall back to the first visible point and say so, because a gate
      // that silently measures a sunlit pixel is the bug this comment block exists to prevent.
      for (const p of list) {
        const s = onScreen(p);
        if (s) return { world: p, screen: s, sun: true };
      }
      return null;
    };
    return { contact: choose(contact), open: choose(open), ceiling: { world: ceiling, screen: onScreen(ceiling) } };
  }, { contact: CONTACT_CANDIDATES, open: OPEN_CANDIDATES, ceiling, W, H });
  const proj = {};
  for (const [k, v] of Object.entries(picked)) proj[k] = v ? v.screen : null;

  const shot = resolve(root, `.artifacts/contact-${query.replace(/[^a-z0-9]/gi, "") || "on"}.png`);
  await page.screenshot({ path: shot });
  const hist = stats(shot);

  // ONE MORE POSE, AND COUNT THE PASSES IT COSTS. The term lives inside the existing shade, so a camera
  // move has to cost exactly one shade with it and one without it. A repeat request is no good for this:
  // the cache is still valid, so it blits and the count stays at zero in both arms, which proves nothing.
  await page.evaluate((p) => {
    Object.assign(window.__helicity.walker, p);
    window.__helicity.requestFrame();
  }, { x: PICTURE_POSE.x + 0.05 });
  await sleep(2500);
  const shadesAfter = await page.evaluate(() => window.__helicity.render().fullShades);

  await page.close();
  const im = decode(shot);
  unlinkSync(shot);
  const luma = (px) => {
    if (!px) return null;
    const x = Math.round(px[0]), y = Math.round(px[1]);
    if (x < 0 || y < 0 || x >= im.w || y >= im.h) return null;
    const i = (y * im.w + x) * im.ch;
    return 0.2126 * im.data[i] + 0.7152 * im.data[i + 1] + 0.0722 * im.data[i + 2];
  };
  const out = { diag, room, proj, picked, hist, shades: shadesAfter - shadesBefore, errors, luma: {} };
  for (const k of Object.keys(proj)) out.luma[k] = luma(proj[k]);
  let sum = 0;
  for (let i = 0; i < im.w * im.h; i++) {
    const b = i * im.ch;
    sum += 0.2126 * im.data[b] + 0.7152 * im.data[b + 1] + 0.0722 * im.data[b + 2];
  }
  out.mean = sum / (im.w * im.h);
  return out;
}

let on, off, propsOnly;
try {
  on = await arm("");
  propsOnly = await arm("&ao=props");
  off = await arm("&ao=0");
} finally {
  await browser.close();
  if (server) server.kill();
}

for (const [name, a] of [["", on], ["?ao=props", propsOnly], ["?ao=0", off]]) {
  if (a.errors.length) fail(`${name || "shipped"} raised: ${a.errors[0]}`);
  for (const k of Object.keys(a.luma)) if (a.luma[k] === null) fail(`${name || "shipped"}: ${k} is off screen`);
}

// ---- 1. the eight slots hold the eight boxes the page meant to hold -------------------------------
const d = on.diag;
if (d.n === 8 && d.slots === 8) ok(`eight occluder slots, all eight filled (${d.list.map((p) => p.id).join(", ")})`);
else fail(`occluder slots: ${d.n} filled of ${d.slots}`);
const bottoms = d.list.map((p) => p.c[1] - p.h[1]);
if (Math.max(...bottoms) < 0.20) ok(`every occluder stands at the floor (highest base ${Math.max(...bottoms).toFixed(2)} m)`);
else fail(`an occluder floats: base at ${Math.max(...bottoms).toFixed(2)} m`);
const scs = d.list.map((p) => p.sc);
if (scs.every((s, i) => i === 0 || scs[i - 1] >= s - 1e-6)) ok(`the slots are the biggest footprints first (${scs.map((s) => s.toFixed(2)).join(" > ")})`);
else fail(`the footprint ranking is not monotone: ${scs.map((s) => s.toFixed(2)).join(", ")}`);
if (off.diag.n === 0) ok("?ao=0 uploads zero occluders, so the loop's first iteration breaks");
else fail(`?ao=0 still uploaded ${off.diag.n} occluders`);

// ---- 2. the term, alone, at the table's foot -----------------------------------------------------
if (on.picked.contact && on.picked.contact.sun) fail("the closest visible contact point is inside the sun patch: this measurement cannot see the term");
else ok(`measuring shaded tatami at (${on.picked.contact.world.map((v) => v.toFixed(2)).join(", ")}) against (${on.picked.open.world.map((v) => v.toFixed(2)).join(", ")})`);
const val = (a, k) => a.luma[k];
const ratio = (a) => val(a, "contact") / val(a, "open");
if (val(propsOnly, "open") < val(propsOnly, "contact")) {
  ok(`?ao=props: open tatami reads ${val(propsOnly, "open").toFixed(1)}, the table's foot reads ${val(propsOnly, "contact").toFixed(1)}`);
}
// A DIFFERENCE IN DIFFERENCES, because the two points are not lit alike and must not be required to be.
// In the control arm the table's foot reads BRIGHTER than the open floor (it is nearer the window and the
// sun patch), so the claim is not "contact is dark" but "the term moved the contact point down relative to
// the point it is compared with". Anything else is measuring which side of the table the sun is on.
const did = ratio(propsOnly) / ratio(off);
if (did < 0.85) ok(`?ao=props moves the foot/open ratio by ${((1 - did) * 100).toFixed(0)} % against the ?ao=0 control (${ratio(off).toFixed(3)} -> ${ratio(propsOnly).toFixed(3)})`);
else fail(`the term only moved the foot/open ratio by ${((1 - did) * 100).toFixed(1)} %: it is not reaching the glass`);

// ---- 3. the ceiling is not occluded by a cupboard -----------------------------------------------
const ceilRatio = val(propsOnly, "ceiling") / val(propsOnly, "open");
if (ceilRatio > 0.95) ok(`the ceiling keeps ${(ceilRatio * 100).toFixed(1)} % of open-floor occlusion -- no box reaches it`);
else fail(`the ceiling lost ${((1 - ceilRatio) * 100).toFixed(1)} % to floor-standing boxes`);

// ---- 4. the frame actually got darker, in the shipped page --------------------------------------
// THE SHADOW SIDE OF THE HISTOGRAM IS WHERE AN INDIRECT TERM CAN SHOW, and the sun patch is where it
// must NOT. This is the assertion that the earlier version of this gate lacked: it compared two floor
// points and demanded the contact one be darker, and it failed against a CORRECT term because that patch
// of tatami was standing in direct sun -- where contact occlusion has nothing to say, by design. A
// percentile pair says the same thing about the whole frame and cannot pick a sunlit pixel by accident.
if (on.hist.p25 < off.hist.p25 * 0.95) ok(`the shadow side darkens: p25 ${off.hist.p25} -> ${on.hist.p25} (${((1 - on.hist.p25 / off.hist.p25) * 100).toFixed(0)} %)`);
else fail(`the shadow side barely moved: p25 ${off.hist.p25} -> ${on.hist.p25}`);
if (Math.abs(on.hist.p95 - off.hist.p95) <= 2) ok(`and the sun patch does not: p95 ${off.hist.p95} -> ${on.hist.p95} -- direct light is untouched, as it must be`);
else fail(`the term moved the sunlit end of the histogram by ${on.hist.p95 - off.hist.p95}: it is attenuating direct light`);
if (on.mean < off.mean * 0.995) ok(`the frame's mean is ${((1 - on.mean / off.mean) * 100).toFixed(1)} % darker at the same pose (${off.mean.toFixed(1)} -> ${on.mean.toFixed(1)})`);
else fail(`the frame's own mean barely moved: ${off.mean.toFixed(1)} -> ${on.mean.toFixed(1)}`);

// ---- 5. and it cost no pass ---------------------------------------------------------------------
const buf = (a) => a.room.buffer.join("x");
if (buf(on) === buf(off) && buf(on) === buf(propsOnly)) ok(`the drawing buffer is ${buf(on)} in all three arms`);
else fail(`the arms disagree on buffer size: ${buf(on)} / ${buf(propsOnly)} / ${buf(off)}`);
if (on.shades === 1 && off.shades === 1) ok(`one request, one full shade, in both arms (${on.shades} / ${off.shades})`);
else fail(`a request cost ${on.shades} shades with the term and ${off.shades} without: the term added a pass`);

for (const [s, m] of checks) console.log(`  ${s} ${m}`);
const failed = checks.filter((c) => c[0] === "FAIL").length;
console.log(failed ? `\ncontact check FAILED (${failed} of ${checks.length})` : `\ncontact check passed (${checks.length})`);
process.exit(failed ? 1 : 0);
