#!/usr/bin/env node
/**
 * The reach gate: is every object the manifest calls addressable actually REACHABLE?
 *
 * ## Why this exists
 *
 * Law 9's first clause is "nothing is drawn that has no state". The scene manifest enforces that a drawn
 * id has an entry, and `check-scene.mjs` proves an entry's affordance has a verb in the page. Neither asks
 * the only question that decides whether an object is in the room at all: **can a person standing in it
 * see the thing?**
 *
 * Measured 2026-12-03, before this file existed: the AC condenser was drawn 8.2 m beyond the window wall
 * on the sunlit yard. Sweeping every yaw and pitch from the spawn, from beside the desk and from the left
 * wall, the picker named it in **0 of 2,844** rays. It had a manifest entry, three laws, a declared
 * consequence and a drawn id -- and it was not in the picture from anywhere a player can stand. The law
 * that everything is interactive was satisfied on paper and violated in fact, which is the exact failure
 * mode `DECISIONS.md` D7 describes.
 *
 * ## What it checks
 *
 * From a grid of standing positions, and a full sweep of yaw and pitch at each, sample the frame with the
 * page's own picker. Every id in the manifest with a non-empty `affordances` array must be named at least
 * once, and the check reports what fraction of the swept views name it -- a name that appears in one ray
 * out of ten thousand is reachable and unusable, and the number is what makes that difference legible.
 *
 * ## What it cannot do
 *
 * It cannot say whether the object is EASY to see. A threshold on the fraction would be a taste value with
 * a decimal point; the report prints the fraction and the gate only demands that the object exists in the
 * picture somewhere. What it does forbid is the case that actually happened: zero.
 *
 * Usage: node tools/check-reach.mjs        (needs LD_LIBRARY_PATH=/tmp/al2023/lib)
 */

import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const port = 8231;

const manifest = JSON.parse(readFileSync(resolve(root, "src/scene.json"), "utf8"));
// WHICH OBJECTS MUST BE FINDABLE. Two kinds, and the second is the one this file was written for:
//
//   - anything with an affordance (a thing with a verb nobody can see is a verb nobody can use);
//   - anything the manifest gives a POSITION to. That is a stronger and simpler rule than "is it
//     interactive": a coordinate is a claim that the object is at a place in the room, and an object at a
//     place that no eye in the room can find is not at that place. The AC condenser is the case that
//     taught this -- it was passive, so an affordances-only sweep skipped it, and it was 8.2 m outside the
//     window in a part of the frame no standing position can see. The gate passed on the very defect it
//     had been written to catch, which is the failure mode this project keeps naming.
const addressable = manifest.objects
  .filter((o) => (o.affordances ?? []).length > 0 || o.position)
  .map((o) => o.id);

const server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
await new Promise((r) => setTimeout(r, 900));

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
const ok = (m) => console.log(`  ok   ${m}`);
const fail = (m) => { console.log(`  FAIL ${m}`); failed++; };

try {
  const page = await browser.newPage();
  await page.setViewport({ width: 900, height: 620 });
  await page.setCacheEnabled(false);
  await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 1800));

  const seen = await page.evaluate(async (ids) => {
    const o = window.__helicity, cv = document.getElementById("gl");
    // A grid of standing positions inside the walkable box, corners included: an object visible only from
    // one corner is still reachable, and the report says which.
    const spots = [];
    for (let x = -2.2; x <= 2.3; x += 1.5) for (let z = -2.4; z <= 2.1; z += 1.5) spots.push([x, z]);
    const counts = Object.fromEntries(ids.map((id) => [id, { hits: 0, from: 0 }]));
    let looks = 0;
    // BOTH CURTAIN STATES. The cloth only exists as a surface when it is down -- with the window open a
    // ray leaves through the hole and there is nothing to name, which is correct -- so a sweep in one state
    // would call the curtain unreachable for half its life.
    for (const closed of [false, true]) {
      o.setCurtain(closed);
      for (const [x, z] of spots) {
        o.walker.x = x; o.walker.z = z;
        for (let yaw = 0; yaw < 6.2832; yaw += 0.10) {
          for (let pitch = -0.45; pitch <= 0.46; pitch += 0.10) {
            o.walker.yaw = yaw; o.walker.pitch = pitch;
            looks++;
            const h = o.pick(cv.width / 2, cv.height / 2, cv.width, cv.height);
            if (!h || !counts[h.id]) continue;
            if (counts[h.id].hits === 0) counts[h.id].from = counts[h.id].hits === 0 ? 1 : counts[h.id].from;
            counts[h.id].hits++;
          }
        }
      }
    }
    o.setCurtain(false);
    return { counts, looks };
  }, addressable);

  for (const id of addressable) {
    const o = manifest.objects.find((m) => m.id === id);
    const c = seen.counts[id];
    // A DECLARED DOM DEBT IS NOT A REACH FAILURE. The rocket's verbs are `<button id="rocket-launch">` and
    // the manifest says so in `addressed_by`; its launch is real, it is just not reached by a hand. That
    // distinction is already the subject of the Law 4 report in `check-scene.mjs`, so it is reported here
    // and not failed -- failing it twice would make one debt look like two problems.
    if (o.addressed_by === "dom") {
      console.log(`  note '${id}' is addressed by a DOM control (declared debt) -- not swept for reach`);
      continue;
    }
    // A FLOOR, BECAUSE "MORE THAN ZERO" IS NOT REACHABILITY.
    //
    // This gate used to pass any object named by one ray out of 20160, and the AC condenser sat at 5 --
    // 0.02 % -- for as long as the room has had a window. It was "reachable": a hand standing in the one
    // spot that could see it, at the one yaw that aimed at it, could take hold. What 0.02 % means in a room
    // with no UI is that the object is not there. Measured now: ac-condenser 47 (0.23 %), fuse-box 28
    // (0.14 %), lamp 34 (0.17 %), curtain 551 (2.73 %) -- all small, because all four are small objects
    // seen from a fraction of the floor. The floor is 20 rays: enough that a viewer can find the thing by
    // turning their head, low enough that a genuinely marginal prop is still allowed to be marginal.
    const FLOOR = 20;
    if (c.hits >= FLOOR) {
      const pct = (100 * c.hits / seen.looks).toFixed(2);
      ok(`'${id}' is reachable: named in ${c.hits} of ${seen.looks} swept views (${pct}%)`);
    } else {
      fail(`'${id}' has an affordance and the picker named it in only ${c.hits} of ${seen.looks} swept ` +
        `views -- below the floor of ${FLOOR}. There is no UI to make up for it: an object a viewer cannot ` +
        `turn to face is in the manifest and not in the room, so no hand can reach it`);
    }
  }
} finally {
  await browser.close();
  server.kill();
}

console.log(failed === 0 ? "\nreach check passed" : `\nreach check FAILED (${failed})`);
process.exit(failed === 0 ? 0 : 1);
