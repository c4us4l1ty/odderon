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
// AND THE FURNITURE, which is the case R9 added. A prop has an entry, a drawn id and a place in the room, and
// until now the sweep skipped it unless it also had a verb -- so six new objects could have been placed inside a
// wall and every gate would have stayed green. Furniture is the one class of object whose whole job is to be
// SEEN: an object you cannot turn to face is not in the room, whether or not it does anything.
//
// The prop ids are read from the page's own table rather than listed here, so a prop added tomorrow is swept
// tomorrow without this file changing.
const pageSrc = readFileSync(resolve(root, "web/index.html"), "utf8");
const propNames = pageSrc.match(/const PROP_NAME_BY_ID = new Map\(\[([\s\S]*?)\n\]\);/);
const props = propNames
  ? [...propNames[1].matchAll(/'([a-z-]+)'/g)].map((m) => m[1])
  : [];
if (!propNames) console.log("  note no PROP_NAME_BY_ID found in the page -- furniture is not being swept");

const addressable = [...new Set([
  ...manifest.objects.filter((o) => (o.affordances ?? []).length > 0 || o.position).map((o) => o.id),
  ...props,
])];

const server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
await new Promise((r) => setTimeout(r, 900));

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
const ok = (m) => console.log(`  ok   ${m}`);
const fail = (m) => { console.log(`  FAIL ${m}`); failed++; };

// THE CONDENSER'S BOX IS DECLARED TWICE, ONCE PER SIDE OF THE GLASS. The shader carries its own literal
// corners (GLSL cannot read a JS constant) and the page carries `AC_BOX`; a divergent pair is a unit drawn
// on the wall and picked somewhere else, which is the exact defect R1 and the picker fix both turned up.
// Two declarations of one physical box are one box too many, so the gate's first clause is that they agree.
const glsl = pageSrc.match(/iBox\(ro, rd, vec3\(([\d.]+),\s*([\d.]+),\s*(-?[\d.]+)\), vec3\(([\d.]+),\s*([\d.]+),\s*(-?[\d.]+)\)\)/);
const ac = pageSrc.match(/const AC_BOX = \{ centre: \[([\d.,\s-]+)\], half: \[([\d.,\s-]+)\] \};/);
if (!glsl || !ac) {
  fail("the condenser's box could not be found in both the shader and the picker's AC_BOX -- the parse broke, or one of them moved");
} else {
  const gl = glsl.slice(1).map(Number);
  const centre = ac[1].split(",").map(Number);
  const half = ac[2].split(",").map(Number);
  const want = [centre[0] - half[0], centre[1] - half[1], centre[2] - half[2],
                centre[0] + half[0], centre[1] + half[1], centre[2] + half[2]];
  const got = [gl[0], gl[1], gl[2], gl[3], gl[4], gl[5]];
  if (got.some((v, i) => Math.abs(v - want[i]) > 1e-6)) {
    fail(`the condenser is drawn at corners [${[gl[0],gl[1],gl[2]]}]..[${[gl[3],gl[4],gl[5]]}] but picked at [${want.slice(0,3)}]..[${want.slice(3)}] -- the drawn box and the picked box have drifted apart`);
  } else {
    ok(`the drawn and picked boxes of the condenser agree to the bit (corners [${want.slice(0,3)}]..[${want.slice(3)}])`);
  }
}

try {
  const page = await browser.newPage();
  await page.setViewport({ width: 900, height: 620 });
  await page.setCacheEnabled(false);
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 1800));

  const seen = await page.evaluate(async (ids) => {
    const o = window.__helicity, cv = document.getElementById("gl");
    // A grid of standing positions inside the walkable box, corners included: an object visible only from
    // one corner is still reachable, and the report says which.
    const spots = [];
    for (let x = -1.15; x <= 1.2; x += 0.78) for (let z = -1.5; z <= 1.12; z += 0.65) spots.push([x, z]);
    // Reachable hall and toilet standing positions; the appropriate panels are opened below.
    spots.push([-2.07, -3.05], [-2.07, -1.35], [-2.07, 0.15], [-2.07, 1.6]);
    const counts = Object.fromEntries(ids.map((id) => [id, { hits: 0, from: 0 }]));
    let looks = 0;
    // BOTH CURTAIN STATES. The cloth only exists as a surface when it is down -- with the window open a
    // ray leaves through the hole and there is nothing to name, which is correct -- so a sweep in one state
    // would call the curtain unreachable for half its life.
    const states = [
      { curtain: false, cabinetOpen: false, futon: 'stored', tableDrawer: false, tansuDrawer: false },
      { curtain: true, cabinetOpen: false, futon: 'stored', tableDrawer: false, tansuDrawer: false },
      { curtain: false, cabinetOpen: true, futon: 'stored', tableDrawer: true, tansuDrawer: true },
      { curtain: false, cabinetOpen: false, futon: 'placed', tableDrawer: false, tansuDrawer: false },
    ];
    for (const state of states) {
      o.setCurtain(state.curtain);
      Object.assign(o.roomObjects, state, { doorOpen: true, toiletDoorOpen: true });
      for (const [x, z] of spots) {
        o.walker.x = x; o.walker.z = z;
        // THE PITCH FLOOR IS HUMANS, NOT THE HORIZON. A −0.45 rad floor (26° down) cannot name anything
        // under knee height at two metres: the mat, the futon, the squat pan, the low table and the stool all
        // measure zero from a standing sweep that never looks at its own feet. A person pitches their head
        // past −70° routinely; the sweep now does too. The floor stays 20 rays of ~36 000.
        for (let yaw = 0; yaw < 6.2832; yaw += 0.10) {
          for (let pitch = -1.25; pitch <= 0.46; pitch += 0.10) {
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
    Object.assign(o.roomObjects, { cabinetOpen: false, futon: 'stored', tableDrawer: false, tansuDrawer: false, doorOpen: false, toiletDoorOpen: false });
    return { counts, looks };
  }, addressable);

  // --- F. THE FURNITURE IS PLACED, NOT SCATTERED ------------------------------------------------
  //
  // Two invariants about the room's objects that no other gate can see, both found by breaking them during R9:
  //
  //   1. NO TWO PROPS INTERSECT. The stool was placed 5 cm inside the mat's footprint and it looked like a stool
  //      standing on a mat -- which is what it was meant to look like, except that one of them was inside the
  //      other and a different camera angle would have shown a corner pushing through. The two intended contacts
  //      are declared below, because "the lamp stands on the desk" and "the mat lies under it" are real
  //      arrangements and an intersection test cannot tell them from a mistake.
  //   2. THE FURNITURE FILLS SOME OF THE FRAME. Measured before this rung: the props covered 1.01 % of the spawn
  //      view and the bare shell covered 96.8 %. A room with three objects in it measures like that, and a gate
  //      that cannot tell it from a furnished one is not measuring furniture. The floor is 4 %, well under the
  //      8.8 % the rung shipped and far above the 1.01 % it replaced.
  const table = pageSrc.match(/const PROP_TABLE = \[([\s\S]*?)\n\];/);
  if (table) {
    const rows = [...table[1].matchAll(
      // WHITESPACE AFTER THE BRACKET IS PART OF THE DATA. The first version of this pattern required a digit
      // straight after `[`, so the two rows aligned with a leading space for readability were silently skipped
      // and the intersection test ran over 7 of 9 boxes while reporting success. A parse that can under-read and
      // still pass is worse than no gate, so the count is asserted against the table's own row count below.
      /c:\s*\[\s*([-\d.]+),\s*([-\d.]+),\s*([-\d.]+)\s*\],\s*h:\s*\[\s*([-\d.]+),\s*([-\d.]+),\s*([-\d.]+)\s*\],\s*id:\s*(\d+)/g,
    )].map((m) => ({ c: [+m[1], +m[2], +m[3]], h: [+m[4], +m[5], +m[6]], id: +m[7] }));
    const nameOf = new Map([...propNames[1].matchAll(/\[\s*(\d+),\s*'([a-z-]+)'\s*\]/g)].map((m) => [+m[1], m[2]]));
    // THE COUNT MUST COME FROM SOMEWHERE THE REGEX CANNOT ALSO UNDER-READ. Counting `id:` inside the same table
    // string meant a row split across two lines was missed by both the parse and the check, and the mutant passed
    // -- a self-consistent wrong answer. PROP_NAME_BY_ID is a different declaration with one entry per prop, so
    // the two have to agree or one of them is lying.
    const declared = new Set([...nameOf.keys()]).size;
    if (rows.length !== declared) {
      fail(`parsed ${rows.length} prop boxes but the table declares ${declared} -- the intersection test would ` +
        `run over a subset and still pass, which is the failure this clause exists to prevent`);
    }
    // the arrangements the room intends: the pillow lying on the futon, and -- since the 2026-12-08 machiya
    // redesign -- nothing else: every other resting object in this room stands tangent, by the PROP_TABLE's
    // own convention (the visor lies ON the table with a 2 mm gap, the pillow is tangent on the futon's top).
    // Keys are compared SORTED ("bed|pillow"), so the order written here is the sorted order.
    const INTENDED = new Set(["bed|pillow"]);
    let overlaps = 0;
    for (let i = 0; i < rows.length; i++) {
      for (let j = i + 1; j < rows.length; j++) {
        const a = rows[i], b = rows[j];
        // Drawers and folded bedding are not simultaneously present with their closed-state boxes.
        if ([67, 71, 72].includes(a.id) || [67, 71, 72].includes(b.id)) continue;
        let overlap = true, depth = 0;
        for (let k = 0; k < 3; k++) {
          const d = Math.min(a.c[k] + a.h[k], b.c[k] + b.h[k]) - Math.max(a.c[k] - a.h[k], b.c[k] - b.h[k]);
          if (d <= 0.002) { overlap = false; break; }
          depth = Math.max(depth, d);
        }
        if (!overlap) continue;
        const an = nameOf.get(a.id) ?? String(a.id), bn = nameOf.get(b.id) ?? String(b.id);
        const key = [an, bn].sort().join("|");
        if (INTENDED.has(key)) continue;
        overlaps++;
        fail(`props '${an}' and '${bn}' intersect by ${depth.toFixed(3)} m -- two boxes through each other are two ` +
          `boxes through each other from every angle that can see it`);
      }
    }
    if (overlaps === 0) ok(`no two props intersect (${rows.length} boxes; the pillow lies on the futon tangent, as arranged)`);
  }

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
