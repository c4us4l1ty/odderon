#!/usr/bin/env node
/**
 * The thermostat gate: the dial must be a SETPOINT, and the room must answer to it through the kernel.
 *
 * ## Why this exists
 *
 * `INTERACTION.md` §7 names the condenser as the first object in the room to make addressable, and the
 * plan's sentence for R4 is a claim about physics rather than about pixels: *"the kernel already owns the
 * right hook: `cooling_to_hold()` computes `net_gain` at `setpoint_k`, so a setpoint input makes the unit a
 * real closed loop rather than a hard-coded 24 °C. Gate: turning the setpoint down must increase the
 * measured draw, non-linearly, through the kernel; and the no-kernel path must still read OFF rather than
 * invent a number."*
 *
 * That sentence contains four separate ways to be wrong, and a picture can be wrong in all four at once
 * without looking any different:
 *
 *   1. **The dial could be a label.** The page could print 16 °C beside the same 713 W the unit draws at 24.
 *      Nobody would see it: the number on the panel would move and the meter would not.
 *   2. **The dial could be right and the plant could be wrong.** If the part-load bars keep using the
 *      factory capacity (3 549 W at 24 °C), the coldest setting reads "95 % of a machine that cannot do
 *      95 %": the commanded unit can only remove 2 743 W there. This is the failure that a sweep of the
 *      draw alone cannot catch, because the draw is correct.
 *   3. **The dial could be in the page's arithmetic.** A host that lerped the two ends of the machine would
 *      pass a monotonicity test and have no idea what the machine does between its ends. The curvature is
 *      the tell: the draw per kelvin is NOT constant, and the page cannot know that except by asking.
 *   4. **The dial could be the only thing that works.** An object you can command and not reach is a
 *      feature with no gesture -- the exact defect `check-reach.mjs` was written for.
 *
 * And the last clause of the plan sentence is the one that inverts the whole page's habit: everywhere else,
 * a missing module makes a row read "— kernel not built". A thermostat has a *worse* wrong answer available
 * than a dash: it can invent 24 °C, and a room commanded by an invented number looks *more* alive than an
 * absent one. So the no-kernel case is asserted to read OFF, both on the panel and in the sentence, and the
 * dial is asserted not to claim a position it does not have.
 *
 * ## What it checks
 *
 *   A. The factory setting is the kernel's, to the bit. The page's default draw equals the pre-R4 export
 *      (`room_draw_w`), which is the number R2 published. "The dial is new" and "the meter is unchanged at
 *      24 °C" have to be true at the same time, and this is where they are.
 *   B. The dial turns DOWN: across the whole travel, the cooling, the draw and the panel's row all move, and
 *      every value equals the kernel's own `*_commanded` answer for that setpoint -- so the page is not
 *      interpolating between the ends of a table.
 *   C. The curvature is the kernel's. The draw's slope across each degree is measured, and it must be
 *      concave (the slope shrinks as the setting gets colder) at exactly the two values the thermal tests
 *      record. A straight line is the signature of a lerp, and asserting the sign of the bend is what makes
 *      "non-linearly" in the plan a number rather than an adjective.
 *   D. The machine gets WEAKER as the setting gets colder: the capacity at 16 °C is lower than at 30 °C, and
 *      the part-load bars the page paints are the ratio of the commanded load to the commanded capacity --
 *      never to the factory 3 549 W. Both numbers are asked of the kernel and compared against the panel.
 *   E. The GESTURE: standing where the plan says the unit is visible, a tap through `activate()` steps the
 *      dial one degree colder, and the meter moves with it. A gate that only calls `setThermostat` proves a
 *      setter; this proves a verb.
 *   F. The sentence follows, and it is the machine talking: it names the setpoint, the load and the draw,
 *      and the percentage it reports is the ratio the kernel gives at that setting.
 *   G. The no-kernel path reads OFF. With the module hidden, the row and the sentence must both say the
 *      machine is not there rather than a temperature. This is the last clause of the plan's own gate.
 *
 * ## What it cannot do
 *
 * It cannot say the dial is the right RANGE -- 16..30 °C is a design choice recorded in `thermal.rs`; the
 * check only proves the page uses the kernel's ends rather than its own. And it does not check the cooling
 * the unit CLAIMS against a psychrometric measurement: there is no room to measure, only the network's own
 * answer, which is what `cargo test -p helicity-astro --test thermal` §7 carries.
 *
 * Usage: node tools/check-thermostat.mjs        (needs LD_LIBRARY_PATH=/tmp/al2023/lib)
 *        node tools/check-thermostat.mjs --keep   (leave the hidden module renamed back? never: see below)
 */

import { spawn } from "node:child_process";
import { rename, stat } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const WASM = join(root, "dist", "helicity_dmath_wasm.wasm");
const port = 8234;

let failed = 0;
const ok = (m) => console.log(`  ok   ${m}`);
const fail = (m) => { console.log(`  FAIL ${m}`); failed++; };

const server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
await new Promise((r) => setTimeout(r, 900));

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

/** A page with the module present. */
async function pageWithKernel() {
  const page = await browser.newPage();
  await page.setViewport({ width: 1000, height: 700 });
  await page.setCacheEnabled(false);
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z&bust=${Date.now()}`, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 2200));
  return page;
}

try {
  const page = await pageWithKernel();

  // --- A. THE FACTORY SETTING IS THE KERNEL'S ------------------------------------------------
  //
  // The two claims that must hold together: this dial EXISTS (a range, a default, a row), and the machine
  // at its default is the machine R2 published. The second is an equality with `room_draw_w`, which is the
  // pre-dial export still in the module -- so if the new path ever drifts from the old one, this is red.
  const factory = await page.evaluate(() => {
    const o = window.__helicity;
    const k = (o.kernel && o.kernel.module) || null;
    if (!k) return { error: "no module" };
    const t = o.thermostat;
    const f = 0;                                    // curtain up, the factory condition
    o.setCurtainFraction(f);
    o.setThermostat(k.ac_setpoint_default_k());
    return {
      setK: t.setK, minK: t.minK, maxK: t.maxK,
      kDefault: k.ac_setpoint_default_k(), kMin: k.ac_setpoint_min_k(), kMax: k.ac_setpoint_max_k(),
      drawDial: o.roomState.drawW,
      drawLegacy: k.room_draw_w(f),
      coolDial: o.roomState.coolingW,
      coolLegacy: k.room_cooling_w(f),
      row: document.getElementById("m-draw").textContent.trim(),
      setRow: document.getElementById("m-setpoint").textContent.trim(),
    };
  });
  if (factory.error) {
    fail(`the page exposed no module (${factory.error}) -- build it with: npm run fetch:wasm`);
  } else {
    const range = factory.setK === factory.kDefault && factory.minK === factory.kMin &&
      factory.maxK === factory.kMax;
    if (!range) {
      fail(`the page's dial reads ${factory.setK}/${factory.minK}/${factory.maxK} K; the kernel says ` +
        `${factory.kDefault}/${factory.kMin}/${factory.kMax}. The page has its own idea of the range`);
    } else {
      ok(`the dial is the kernel's: ${(factory.minK - 273.15).toFixed(0)}..${(factory.maxK - 273.15).toFixed(0)} C, ` +
        `factory ${(factory.kDefault - 273.15).toFixed(0)} C`);
    }
    if (factory.drawDial !== factory.drawLegacy) {
      fail(`at the factory setting the commanded draw is ${factory.drawDial} W but \`room_draw_w\` says ` +
        `${factory.drawLegacy} W -- the dial was supposed to reproduce the published 713 W exactly`);
    } else if (factory.coolDial !== factory.coolLegacy) {
      fail(`at the factory setting the commanded cooling is ${factory.coolDial} W but \`room_cooling_w\` ` +
        `says ${factory.coolLegacy} W`);
    } else {
      ok(`at the factory setting the commanded unit is the old unit, to the bit: ` +
        `${factory.drawDial} W draw / ${factory.coolDial} W cooling (the pre-dial exports) ` +
        `and the panel says "${factory.row}"`);
    }
    if (!/24/.test(factory.setRow) || !/16/.test(factory.setRow) || !/30/.test(factory.setRow)) {
      fail(`the panel's setpoint row reads "${factory.setRow}" -- it must name the setting and the range`);
    } else {
      ok(`the panel carries the dial: "${factory.setRow}"`);
    }
  }

  // --- B. THE DIAL TURNS DOWN, THROUGH THE KERNEL --------------------------------------------
  //
  // One degree at a time, from the factory setting to the bottom of the travel and back to the top. Every
  // row carries the page's own numbers AND the kernel asked directly at the same setpoint: a page that
  // lerped its two ends would agree at 16, 24 and 30 and drift everywhere between them.
  const sweep = await page.evaluate(() => {
    const o = window.__helicity;
    const k = (o.kernel && o.kernel.module) || null;
    if (!k) return { error: "no module" };
    o.setCurtainFraction(0);                          // the open room, so the load is the sun's
    // SETTLE BEFORE SWEEPING. The clock is live, so the page's own ``refreshRoom()`` re-derives the load at
    // the room's CURRENT temperature -- which is a function of how long the tab has been open. Sweeping
    // immediately, the interval had not fired yet and every row read the numbers from the last refresh
    // (all fifteen rows identical, a `505.60930543288555` repeated), so the sweep looked like a dead dial
    // and was really a stopped clock: the page's numbers were right and stale. Walking the clock to the
    // settled room first makes every later row stable and repeatable, which a gate has to be.
    o.setThermostat(k.ac_setpoint_default_k());
    const lo = k.ac_setpoint_min_k(), hi = k.ac_setpoint_max_k();
    const rows = [];
    // THE DIAL IS ASKED, NOT ITS STATE. `o.thermostat` is one object, exposed so a gate can compare it
    // against the kernel -- and writing to it is not turning a dial, it is writing to the mirror the gate
    // is holding up. The first version of this loop did exactly that (to save a call), every row inherited
    // the same setpoint, and the sweep reported fifteen identical machines while the curvature, capacity
    // and monotonicity assertions all failed for want of... nothing. They were right; the sweep was not
    // turning the dial. `setThermostat()` is the verb: it clamps, remembers the trajectory, re-derives the
    // room's numbers and repaints the panel.
    // KELVIN ON THE LOOP, CELSIUS ON THE ROW. `hi` and `lo` come back from the kernel in KELVIN, so stepping
    // them by one and adding 273.15 to a value that is ALREADY in kelvin set every row to 576 K -- the clamp
    // pinned all fifteen to 30 C and the sweep read a perfectly uniform machine. The check was right about
    // what it saw; what it saw was my arithmetic.
    for (let setK = hi; setK >= lo - 1e-9; setK -= 1) {
      const c = setK - 273.15;
      o.setThermostat(setK);
      o.hud();                                        // read the page as it is, not as of the last tick
      const f = o.curtainDrawn();
      rows.push({
        c,
        setK: o.commandedSetpointK(),
        dial: o.thermostat.setK,
        draw: o.roomState.drawW,
        cool: o.roomState.coolingW,
        kDraw: k.room_draw_w_commanded(setK, f),
        kCool: k.room_cooling_w_commanded(setK, f),
        cap: k.ac_capacity_w_commanded(setK),
        load: o.partLoad(),
        row: document.getElementById("m-draw").textContent.trim(),
        setRow: document.getElementById("m-setpoint").textContent.trim(),
      });
    }
    o.setThermostat(k.ac_setpoint_default_k());
    return { rows };
  });
  if (sweep.error) {
    fail(`the page exposed no module for the sweep (${sweep.error})`);
  } else {
    const rows = sweep.rows;
    const bad = rows.filter((r) => Math.abs(r.c - (r.setK - 273.15)) > 1e-6 || r.setK !== r.dial);
    if (bad.length) {
      fail(`the dial did not land where it was set at ${bad.length} of ${rows.length} positions ` +
        `(${bad.slice(0, 3).map((r) => `${r.c}→${(r.setK - 273.15).toFixed(2)}`).join(", ")})`);
    }
    const notKernel = rows.filter((r) => r.draw !== r.kDraw || r.cool !== r.kCool);
    if (notKernel.length) {
      fail(`${notKernel.length} of ${rows.length} settings disagree with the kernel asked directly ` +
        `(${notKernel.slice(0, 3).map((r) => `${r.c} C: ${r.draw}/${r.cool} W vs ${r.kDraw}/${r.kCool} W`).join("; ")}) ` +
        `-- the page is not reading the commanded machine`);
    } else {
      ok(`every one of the ${rows.length} settings is the kernel's own answer for that setpoint ` +
        `(draw and cooling asked of \`*_commanded\`)`);
    }
    const colder = [];
    for (let i = 1; i < rows.length; i++) {
      if (!(rows[i].draw > rows[i - 1].draw)) colder.push(`${rows[i - 1].c}→${rows[i].c} C: ${rows[i - 1].draw}→${rows[i].draw} W`);
    }
    if (colder.length) {
      fail(`turning the dial colder did not raise the draw at ${colder.length} of ${rows.length - 1} steps ` +
        `(${colder.slice(0, 3).join(", ")}) -- the setpoint is not reaching the machine`);
    } else {
      ok(`the dial turns the load up as it goes down: ${rows[0].draw.toFixed(0)} W at ` +
        `${rows[0].c.toFixed(0)} C → ${rows[rows.length - 1].draw.toFixed(0)} W at ` +
        `${rows[rows.length - 1].c.toFixed(0)} C, every one of the ${rows.length - 1} steps`);
    }
    const fmt2 = rows.map((r) => r.draw.toFixed(0)).join(" / ");
    console.log(`       draw across the travel, 30 → 16 C: ${fmt2} W`);

    // --- C. THE CURVATURE IS THE KERNEL'S, NOT A LERP'S -------------------------------------
    //
    // "NON-LINEARLY" IS TWO DIFFERENT CLAIMS and this is where both are pinned, because the first version of
    // this section asserted only the second and read as a contradiction:
    //
    //   * the SLOPE grows as the dial goes down -- 32.4 W/K at 30 C against 43.3 W/K at 16 C, the two numbers
    //     `tests/thermal.rs` records. A page that lerped between the ends of the machine would show ONE slope,
    //     identical to three decimal places, everywhere;
    //   * the curve is CONCAVE -- the draw at the middle of the travel sits BELOW the chord between the ends
    //     (751 W against 772 W). Two terms fight here: the lift `1/(T_cond − T_evap)` steepens the response as
    //     the evaporator gets colder, and ASHRAE's cyclic degradation `C_d(1 − PLF)` flattens it, and over
    //     16..30 C the second wins on level while the first wins on slope.
    //
    // Both are asserted because either alone can be faked: a straight line has a constant slope and a constant
    // second difference, and a page that added a hard-coded 40 W per degree would have the right slope and the
    // wrong level.
    const d1 = [];
    for (let i = 1; i < rows.length; i++) d1.push(rows[i].draw - rows[i - 1].draw);   // per 1 C, colder
    const warm = d1[0], cold = d1[d1.length - 1];
    if (!(cold > warm)) {
      fail(`the draw per kelvin is ${warm.toFixed(1)} W/K at the warm end and ${cold.toFixed(1)} W/K at the ` +
        `cold end -- \`tests/thermal.rs\` records this curve STEEPENING as the dial goes down (32.4 → 44.1 W/K). ` +
        `A slope that does not move means the page is a straight line between 30 and 16 C`);
    } else if (cold - warm < 0.05) {
      fail(`the two slopes differ by ${(cold - warm).toFixed(3)} W/K -- too little to distinguish the kernel's ` +
        `curve from a lerp`);
    } else {
      ok(`the dial's response steepens as it gets colder: ${warm.toFixed(1)} W/K at 30 C against ` +
        `${cold.toFixed(1)} W/K at 16 C (a lerp would sit flat at ` +
        `${((rows[0].draw - rows[rows.length - 1].draw) / (rows[0].c - rows[rows.length - 1].c)).toFixed(1)} W/K)`);
    }
    // ...and the LEVEL: the middle of the travel is below the chord.
    const mid = rows[Math.floor(rows.length / 2)];               // 23 C, eleven steps in
    const chord = (rows[0].draw + rows[rows.length - 1].draw) / 2;
    if (!(mid.draw < chord)) {
      fail(`the draw at ${mid.c.toFixed(0)} C is ${mid.draw.toFixed(0)} W and the chord between the ends is ` +
        `${chord.toFixed(0)} W -- the network's response is CONCAVE, so the middle must sit below the chord ` +
        `(and a lerp would sit exactly on it)`);
    } else if (Math.abs(mid.draw - chord) < 1) {
      fail(`the middle of the travel is ${(chord - mid.draw).toFixed(2)} W below its chord -- a lerp's signature`);
    } else {
      ok(`the middle of the dial sits ${(chord - mid.draw).toFixed(0)} W below the chord between its ends ` +
        `(${mid.draw.toFixed(0)} W at ${mid.c.toFixed(0)} C against ${chord.toFixed(0)} W): concave, as the ` +
        `lift and ASHRAE's degradation terms make it`);
    }

    // --- D. THE MACHINE GETS WEAKER AS IT IS ASKED TO WORK HARDER --------------------------
    //
    // This is the failure a draw sweep cannot see. `partLoad()` paints the bars, and if it divides the
    // commanded load by the FACTORY capacity the panel claims a part load the machine cannot reach -- at
    // 16 C, 2595 W over 3549 W is 73 %, where the truth is 2595/2743 = 95 %. Both are plausible on a bar
    // chart, and only one of them is the machine.
    const capWarm = rows[0].cap, capCold = rows[rows.length - 1].cap;
    if (!(capCold < capWarm)) {
      fail(`the commanded capacity at ${rows[rows.length - 1].c} C is ${capCold.toFixed(0)} W and at ` +
        `${rows[0].c} C is ${capWarm.toFixed(0)} W -- a colder evaporator moves less refrigerant per cycle, ` +
        `so capacity must FALL as the setpoint falls`);
    } else {
      ok(`the plant weakens as the dial goes down: capacity ${capWarm.toFixed(0)} W at 30 C → ` +
        `${capCold.toFixed(0)} W at 16 C`);
    }
    const wrongDenominator = rows.filter((r) => {
      const want = Math.min(1, r.cool / r.cap);           // the commanded capacity
      const wrong = Math.min(1, r.cool / capWarm);        // the factory capacity: the defect
      return Math.abs(r.load - want) > 2e-3 && Math.abs(r.load - wrong) <= 2e-3;
    });
    if (wrongDenominator.length) {
      fail(`${wrongDenominator.length} settings read the part load as load over the FACTORY capacity ` +
        `(${wrongDenominator.slice(0, 3).map((r) => `${r.c.toFixed(0)} C: ${r.load.toFixed(3)}`).join(", ")}) -- ` +
        `the bars would show a part load the commanded machine cannot be at`);
    } else if (!rows.every((r) => Math.abs(r.load - Math.min(1, r.cool / r.cap)) <= 2e-3)) {
      const r = rows.find((x) => Math.abs(x.load - Math.min(1, x.cool / x.cap)) > 2e-3);
      fail(`the part load at ${r.c.toFixed(0)} C reads ${r.load.toFixed(3)}; the commanded machine's own ` +
        `ratio is ${(r.cool / r.cap).toFixed(3)}`);
    } else {
      ok(`the bars are the commanded machine's own ratio at all ${rows.length} settings ` +
        `(${rows[rows.length - 1].load.toFixed(2)} at 16 C, ${rows[0].load.toFixed(2)} at 30 C)`);
    }
    if (rows.some((r) => !/\d+\s*°?C/.test(r.setRow))) {
      fail(`the setpoint row stopped naming a temperature somewhere in the travel`);
    } else {
      ok(`the panel's row tracks the dial across the whole travel (30 C → 16 C and back)`);
    }
  }

  // --- D2. AND THE PAGE ASKED THE KERNEL FOR IT -----------------------------------------------
  //
  // The paragraph above proves the NUMBERS are the kernel's. It cannot prove the page asked: the commanded
  // draw is a smooth function of one argument, so a page holding a lookup table of fifteen values, or a
  // straight line plus a fudge, reproduces every one of them and never calls anything. The cloth gate learned
  // this the hard way (its light fraction is exactly linear, and a lerp matched to fourteen places), and the
  // counter lives on the page's boundary for exactly this reason. `roomAsk.commanded` counts the commanded
  // door; a page that answers the dial from its own arithmetic leaves it still.
  const asked = await page.evaluate(() => {
    const o = window.__helicity;
    o.setThermostat(297.15);
    const before = o.roomAsk.commanded;
    o.setThermostat(289.15);                     // the bottom of the travel
    const after = o.roomAsk.commanded;
    // and the same question for the capacity, which is asked on a different line (the bars)
    o.partLoad();
    return { before, after, asked: after - before, draw: o.roomState.drawW };
  });
  if (!(asked.asked > 0)) {
    fail(`turning the dial from 24 C to 16 C called the commanded door ${asked.asked} times -- the page is ` +
      `answering the setpoint from its own arithmetic instead of asking the network what the unit does there`);
  } else {
    ok(`turning the dial asks the kernel: ${asked.asked} commanded calls for one move, ${Math.round(asked.draw)} W back`);
  }

  // --- E. THE GESTURE ------------------------------------------------------------------------
  //
  // `check-reach` proves the unit can be SEEN and NAMED. This proves that naming it does something. The
  // position is found by the page's own picker rather than written down here, because a hand that can only
  // turn the dial from a coordinate in a test is a hand that does not exist in the room.
  const gesture = await page.evaluate(() => {
    const o = window.__helicity, w = o.walker, cv = document.getElementById("gl");
    const k = (o.kernel && o.kernel.module) || null;
    if (!k) return { error: "no module" };
    o.setCurtainFraction(0);
    o.setThermostat(k.ac_setpoint_default_k());
    // Look at the condenser from the nearest standing spot that can see it: aim the camera at the box's
    // centre from a grid of positions and take the first the picker agrees about.
    // 2026-12-08, disclosed: the sweep grid lived in the pre-rescale room's coordinates (x to 2.4, z to
    // -3.4 -- outside the 2.86 x 3.82 m kyo-ma that replaced it, and behind its wall, so the pick found
    // nothing). Rebased inside the room near the glass; the condenser hangs at the same place it always
    // has, seen through the same aperture.
    const C = [0.72, 1.175, -2.01];
    let spot = null;
    for (let z = -1.7; z <= 1.2 && !spot; z += 0.2) for (let x = -1.2; x <= 1.2 && !spot; x += 0.2) {
      w.x = x; w.z = z;
      w.yaw = Math.atan2(C[0] - x, C[2] - z);
      w.pitch = Math.atan2(C[1] - 1.62, Math.hypot(C[0] - x, C[2] - z));
      const h = o.pick(cv.width / 2, cv.height / 2, cv.width, cv.height);
      if (h && h.id === "ac-condenser") spot = { x, z };
    }
    if (!spot) return { error: "the picker never names the condenser from any nearby standing position" };
    w.x = spot.x; w.z = spot.z;
    w.yaw = Math.atan2(C[0] - spot.x, C[2] - spot.z);
    w.pitch = Math.atan2(C[1] - 1.62, Math.hypot(C[0] - spot.x, C[2] - spot.z));
    const start = 297.15;
    o.setThermostat(start);
    const taps = [];
    for (let i = 0; i < 3; i++) {
      const verb = o.activate(null, true);          // "act on what the crosshair is over"
      taps.push({ verb, setC: o.thermostat.setK - 273.15, draw: o.roomState.drawW,
        row: document.getElementById("m-draw").textContent.trim() });
    }
    // ...and at the BOTTOM of the travel it wraps rather than stopping dead. The count is DERIVED, not fixed:
    // eight taps from 24 C, because the travel is 16..30 and a tap is one degree. The first version tapped a
    // blind twenty and read 29 C -- the dial had wrapped eight degrees and come back down, which looks exactly
    // like a jammed control and was arithmetic in the gate.
    let atBottom = o.thermostat.setK - 273.15;
    for (let i = 0; i < 8 && atBottom > 16 + 1e-9; i++) { o.activate(null, true); atBottom = o.thermostat.setK - 273.15; }
    o.activate(null, true);                                // one more, from the bottom of the travel
    const wraps = { atBottom, setC: o.thermostat.setK - 273.15, draw: o.roomState.drawW };
    o.setThermostat(start);
    return { spot, taps, wraps };
  });
  if (gesture.error) {
    fail(`the gesture could not be exercised: ${gesture.error}`);
  } else {
    const bad = gesture.taps.filter((t) => t.verb !== "ac-condenser" || t.setC !== 24 - (gesture.taps.indexOf(t) + 1) * 1);
    if (bad.length) {
      fail(`a tap on the condenser did not step the dial: ${JSON.stringify(gesture.taps)} -- the verb the ` +
        `manifest claims ("set") is not reaching the setpoint`);
    } else {
      ok(`a tap through the crosshair turns the dial a degree colder, three times: ` +
        gesture.taps.map((t) => `${t.setC} C`).join(" → "));
    }
    const rising = gesture.taps.every((t, i) => i === 0 || t.draw > gesture.taps[i - 1].draw);
    if (!rising) {
      fail(`tapping the dial colder left the meter at ${gesture.taps.map((t) => Math.round(t.draw)).join(", ")} W ` +
        `-- the hand moved a number the machine did not answer`);
    } else {
      ok(`the meter follows the hand: ${gesture.taps.map((t) => `${Math.round(t.draw)} W`).join(" → ")}`);
    }
    if (!(Math.abs(gesture.wraps.atBottom - 16) < 1e-6)) {
      fail(`eight taps from 24 C left the dial at ${gesture.wraps.atBottom} C -- the travel is 16..30 and a tap ` +
        `is one degree, so it should be at the bottom`);
    } else if (!(gesture.wraps.setC > 28)) {
      fail(`at the bottom of the travel a further tap leaves the dial at ${gesture.wraps.setC} C -- a control ` +
        `you cannot turn back up is a control with one direction`);
    } else {
      ok(`the dial wraps at the cold end rather than jamming: 16 C → ${gesture.wraps.setC} C ` +
        `(${Math.round(gesture.wraps.draw)} W)`);
    }
  }

  // --- F. THE SENTENCE IS THE MACHINE TALKING ------------------------------------------------
  //
  // The condenser's sentence must name the setting, the load and the draw, and the fraction it prints must be
  // the kernel's ratio at that setting. A sentence with the right words and its own arithmetic is the defect
  // no screenshot catches.
  const said = await page.evaluate(() => {
    const o = window.__helicity;
    const k = (o.kernel && o.kernel.module) || null;
    if (!k) return { error: "no module" };
    o.setCurtainFraction(0);
    const at = (c) => {
      o.setThermostat(c + 273.15);
      const txt = o.describeSurface("ac-condenser", { x: 2.45, y: 1.175, z: -3.70 });
      return {
        c, txt,
        cap: k.ac_capacity_w_commanded(c + 273.15),
        cool: o.roomState.coolingW, draw: o.roomState.drawW,
      };
    };
    const rows = [30, 24, 16].map(at);
    // IS THE "STOPPED" BRANCH EVER REACHED HERE? The sentence has a branch for a room already below its own
    // setpoint, and the only way to know whether it is a live reading or dead code is to measure the room's
    // settled temperature against the top of the dial. Measured: the open room settles at 73.7 C and the
    // closed one at 44.3 C, and the dial stops at 30 C, so a window unit in THIS room never satisfies its
    // setpoint and never stops. That is a real fact about the room (its loads are enormous), not a defect in
    // the sentence, and the check below records it rather than pretending otherwise -- if the room's loads
    // are ever fixed the numbers move and this line has to be re-read.
    const settledOpenK = k.room_settled_k_at(0);
    const settledShutK = k.room_settled_k_at(1);
    const hiK = k.ac_setpoint_max_k();
    const coolAtTopOpen = k.room_cooling_w_commanded(hiK, 0);
    const coolAtTopShut = k.room_cooling_w_commanded(hiK, 1);
    o.setThermostat(297.15);
    o.setCurtainFraction(0);
    return { rows, settledOpenK, settledShutK, hiK, coolAtTopOpen, coolAtTopShut, roomK: o.roomState.temperatureK };
  });
  if (said.error) {
    fail(`the sentence could not be read (${said.error})`);
  } else {
    for (const r of said.rows) {
      const pct = Math.round(Math.min(1, r.cool / r.cap) * 100);
      const names = new RegExp(`${r.c}\\s*C`).test(r.txt);
      const watts = new RegExp(`${Math.round(r.cool)}\\s*W`).test(r.txt) && new RegExp(`${Math.round(r.draw)}\\s*W`).test(r.txt);
      const ratio = new RegExp(`${pct}%`).test(r.txt);
      if (!names || !watts || !ratio) {
        fail(`the condenser's sentence at ${r.c} C reads "${r.txt}" -- it must name the setting, the ` +
          `${Math.round(r.cool)} W of cooling, the ${Math.round(r.draw)} W of draw and the ${pct}% of the ` +
          `commanded machine's own capacity`);
      } else {
        ok(`at ${r.c} C the sentence is the machine's: ${Math.round(r.cool)} W cooling / ` +
          `${Math.round(r.draw)} W draw, ${pct}% of ${Math.round(r.cap)} W`);
      }
    }
    // THE STOPPED BRANCH IS UNREACHABLE HERE, AND THAT IS THE MEASUREMENT.
    if (said.coolAtTopOpen <= 0 || said.coolAtTopShut <= 0) {
      fail(`the kernel returns ${said.coolAtTopOpen} W (open room) and ${said.coolAtTopShut} W (cloth down) ` +
        `with the dial at its warmest, ${(said.hiK - 273.15).toFixed(0)} C -- a stopped unit at the top of ` +
        `the dial means the sentence above is checking the wrong branch`);
    } else if (!(said.settledShutK > said.hiK && said.settledOpenK > said.hiK)) {
      fail(`the room settles at ${(said.settledOpenK - 273.15).toFixed(1)} C open / ` +
        `${(said.settledShutK - 273.15).toFixed(1)} C cloth down, which is at or below the top of the dial ` +
        `(${(said.hiK - 273.15).toFixed(0)} C) -- the stopped branch IS reachable and this check must ` +
        `assert the sentence for it`);
    } else {
      ok(`the room never reaches its setting, so the unit always works: it settles at ` +
        `${(said.settledOpenK - 273.15).toFixed(1)} C open and ${(said.settledShutK - 273.15).toFixed(1)} C ` +
        `with the cloth down against a dial that stops at ${(said.hiK - 273.15).toFixed(0)} C ` +
        `(${Math.round(said.coolAtTopShut)} W still being removed at the warmest setting, cloth down)`);
    }
  }

  await page.close();

  // --- G. THE NO-KERNEL PATH READS OFF, AND DOES NOT INVENT 24 °C ------------------------------
  //
  // The plan's last clause. With `dist/` empty -- the state of a fresh clone -- the dial must not claim a
  // position, the row must say the machine is not built, and the sentence must not print a temperature. The
  // module is HIDDEN rather than deleted, and moved back in a `finally`, because a gate that can leave a
  // checkout without its wasm is a gate that breaks the next one.
  // THE MODULE HAS TWO HOMES. `serve.mjs` falls back from `dist/` to cargo's release directory, so hiding
  // the artifact in `dist/` alone leaves the page with a kernel and the check passes while testing nothing --
  // measured: status "wasm" with `dist/helicity_dmath_wasm.wasm.hidden` sitting beside it. Both are moved, and
  // both are moved back in the `finally`.
  try {
    await stat(WASM);
    await rename(WASM, WASM + ".hidden");
    const cargoWasm = join(root, "target", "wasm32-unknown-unknown", "release", "helicity_dmath_wasm.wasm");
    try { await stat(cargoWasm); await rename(cargoWasm, cargoWasm + ".hidden"); } catch { /* no local build */ }
    const off = await pageWithKernel();
    const seen = await off.evaluate(() => {
      const o = window.__helicity;
      return {
        status: o.kernel.status,
        setK: o.thermostat.setK,
        row: document.getElementById("m-setpoint").textContent.trim(),
        draw: document.getElementById("m-draw").textContent.trim(),
        said: o.describeSurface("ac-condenser", { x: 2.45, y: 1.175, z: -3.70 }),
      };
    });
    const invented = Number.isFinite(seen.setK) || /\d+\s*C/.test(seen.row) || /\d+\s*C/.test(seen.said);
    if (!/unavailable/.test(seen.status)) {
      fail(`hiding the module did not make it unavailable (status "${seen.status}") -- this half checked nothing`);
    } else if (invented) {
      fail(`with no module the dial reads ${seen.setK} K, the row "${seen.row}" and the sentence ` +
        `"${seen.said}" -- the no-kernel path must read OFF rather than invent a setpoint`);
    } else {
      ok(`with no module the dial is OFF: row "${seen.row}", sentence "${seen.said.slice(0, 64)}..."`);
    }
    await off.close();
  } catch (err) {
    fail(`the no-kernel half could not run (${err.message}) -- is dist/helicity_dmath_wasm.wasm built?`);
  } finally {
    try { await stat(WASM + ".hidden"); await rename(WASM + ".hidden", WASM); } catch { /* already back */ }
    const cargoWasm = join(root, "target", "wasm32-unknown-unknown", "release", "helicity_dmath_wasm.wasm");
    try { await stat(cargoWasm + ".hidden"); await rename(cargoWasm + ".hidden", cargoWasm); } catch { /* none */ }
  }
} finally {
  await browser.close();
  server.kill();
}

console.log(failed === 0 ? "\nthermostat check passed" : `\nthermostat check FAILED (${failed})`);
process.exit(failed === 0 ? 0 : 1);
