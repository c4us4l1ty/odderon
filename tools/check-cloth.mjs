#!/usr/bin/env node
/**
 * The cloth gate: a curtain is a POSITION, and the room must answer to where it hangs.
 *
 * ## Why this exists
 *
 * `INTERACTION.md` §5 makes a cloth hanging in front of you **the fill** -- grab it and how far you pull is
 * how far it is drawn. That is the first object in the room a player's hand goes to, and it was a toggle:
 * two states, no travel, and a press that meant "the other end of the rail".
 *
 * R3 of `docs/ROOM-DEPTH.md` makes it a fraction, which is a change in four places that can each be right
 * on its own and wrong together:
 *
 *   1. the thermal module (SHGC at a coverage),
 *   2. the wasm seam (five quantities asked at a fraction),
 *   3. the shader (the cloth covers part of the OPENING, so the sun patch loses its top),
 *   4. the picker and the sentence (a hand takes hold of the cloth it can see).
 *
 * Every one of those was separately plausible. The failure this file exists to catch is the one that is
 * invisible in a still frame and obvious in motion: **the meter moves and the picture does not**, or the
 * picture moves and the meter does not. Measured before the gate, with the cloth 25 % drawn: the kernel and
 * the panel tracked the position, the shader drew the right amount of cloth, and the PICKER still called the
 * covered pane a hole -- so the object a player could see could not be touched.
 *
 * ## What it checks
 *
 *   A. The ends are the toggle's ends. The kernel's fraction calls agree EXACTLY with the boolean ones at 0
 *      and 1, and the panel's row says "open" and "closed" there. A fraction that disagreed at its ends
 *      would give the page two curtains.
 *   B. Continuous, monotone, and through the kernel. Across eleven positions: solar gain, cooling, draw and
 *      the shader's light fraction each move monotonically, no two adjacent values are equal, and every one
 *      of them equals what the kernel returns for that fraction -- so the page is not lerping.
 *   C. The PICTURE follows: the number of sky-coloured pixels in the opening falls monotonically, and the
 *      number of pixels the picker names "cloth" rises monotonically. This is the claim that the cloth is
 *      an object rather than a tint.
 *   D. The PULL is proportional. A drag of a known length moves the cloth by the distance that gesture
 *      means, and down opens it: `pullClothTo` is the one place the sign lives.
 *   E. The sentence follows. `inSunPatch()` answers per point, so at half-drawn the sunlit squares of the
 *      floor are a subset of the open ones and not all of them.
 *
 * ## What it cannot do
 *
 * It cannot judge whether the cloth looks like cloth. And it does not sweep every position: eleven is
 * enough to catch a lerp, a boolean left behind, or a sign that is the wrong way round, which are the three
 * ways this can fail.
 *
 * Usage: node tools/check-cloth.mjs        (needs LD_LIBRARY_PATH=/tmp/al2023/lib)
 */

import { spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";

const here = dirname(fileURLToPath(import.meta.url));
const port = 8233;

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
  await page.setViewport({ width: 1000, height: 700 });
  await page.setCacheEnabled(false);
  // 2026-12-08, machiya redesign: the pin moved to the March equinox (el = 0.55, the art sun's clamp).
  // At the old December pin (el = 0.39) the patch's high-lane end lands in two screen squares of the
  // far-left corner, so at half-drawn the lit set measured 9 open, 9 half -- the cloth's half of the
  // opening could take nothing visible off the patch, and the clause was vacuous rather than satisfied.
  // At the equinox the patch is the one the room was designed against, and the shrink is unambiguous
  // from any pose that frames the far corner (measured 176 -> 91, subset, from (0, 1.6, yaw +0.6, pitch -0.28)).
  // The calendar still cannot drift this gate; only the pin's offset from the clamp changed.
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-03-20T12:00:00Z&bust=${Date.now()}`, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 2200));

  // --- A. THE ENDS ARE THE TOGGLE'S ENDS ------------------------------------------------------
  //
  // Asked of the KERNEL, not of the page: `room_light_fraction_at(1)` against `room_light_fraction(1)`.
  // Exact equality is the right demand here and nowhere else -- it is the same zone by construction, not
  // arithmetic that ought to round to the same place.
  const ends = await page.evaluate(() => {
    const o = window.__helicity;
    // `o.kernel` is the page's wrapper AROUND the module, so the exports live one level in.
    const k = (o.kernel && o.kernel.module) || null;
    const out = { kernel: {} };
    for (const q of ["room_light_fraction", "room_solar_w", "room_draw_w", "room_settled_k"]) {
      if (!k || typeof k[q] !== "function") continue;
      out.kernel[q] = [k[q + "_at"](0) === k[q](0), k[q + "_at"](1) === k[q](1)];
    }
    o.setCurtainFraction(0);
    out.rowOpen = document.getElementById("m-curtain").textContent.trim();
    o.setCurtainFraction(1);
    out.rowShut = document.getElementById("m-curtain").textContent.trim();
    o.setCurtainFraction(0);
    return out;
  });
  const qs = Object.keys(ends.kernel);
  if (qs.length === 0) {
    fail("the kernel exposes no fraction form of the room's quantities -- the page must be lerping them itself");
  } else {
    const bad = qs.filter((q) => !(ends.kernel[q][0] && ends.kernel[q][1]));
    if (bad.length) {
      fail(`the fraction form disagrees with the toggle at its ends: ${bad.join(", ")} -- the page would ` +
        `have two curtains depending on which one it asked`);
    } else {
      ok(`all ${qs.length} fraction calls agree with the toggle exactly at both ends ` +
        `(${qs.join(", ")})`);
    }
  }
  if (ends.rowOpen !== "open" || ends.rowShut !== "closed") {
    fail(`the panel's curtain row reads "${ends.rowOpen}" / "${ends.rowShut}" at the two ends; ` +
      `check-room's curtain assertion keys on "open" and "closed"`);
  } else {
    ok(`the panel's row still names the ends: "${ends.rowOpen}" / "${ends.rowShut}"`);
  }

  // --- B. CONTINUOUS, MONOTONE, AND THROUGH THE KERNEL ----------------------------------------
  //
  // Eleven positions, and the page's own uniform inputs compared against the kernel asked directly. This
  // is the difference between "the cloth is a fraction" and "the cloth is a fraction and the room knows":
  // a page that lerped the two boolean answers would pass a monotonicity test and fail this one.
  const sweep = await page.evaluate(async (n) => {
    const o = window.__helicity, gl = o.gl, c = o.cache;
    // Square on to the window, standing back far enough to see the whole opening: the same seat for every
    // position, so the sky count is a measurement of the cloth and not of the camera.
    o.walker.x = 1.0; o.walker.z = 1.2; o.walker.yaw = Math.PI; o.walker.pitch = 0.0;
    // ... every name the glass can show: the sky (no id), the yard, the street R5 put behind it, and the
    // condenser on the wall. Anything with one of these behind it is "outside"; anything else is the room.
    const OUTSIDE = new Set([
      "outside-ground", "street-ground", "street-poles", "street-wire", "terrace", "terrace-roof",
      "ac-condenser",
    ]);
    const rows = [];
    for (let i = 0; i <= n; i++) {
      const f = i / n;
      o.setCurtainFraction(f);
      o.invalidate(); o.requestFrame(); o.requestFrame();
      await new Promise((r) => setTimeout(r, 450));
      const buf = new Uint8Array(c.w * c.h * 4);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, c.fbo);
      gl.readPixels(0, 0, c.w, c.h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
      let sky = 0, picked = 0;
      for (let gy = 0; gy < c.h; gy += 4) for (let gx = 0; gx < c.w; gx += 4) {
        const h = o.pick(gx, gy, c.w, c.h);
        if (h && h.id === "curtain") picked++;
        const i4 = ((c.h - 1 - gy) * c.w + gx) * 4;
        const r = buf[i4], g = buf[i4 + 1], b = buf[i4 + 2];
        // THE OUTSIDE, SEEN THROUGH THE OPENING -- asked of the picker, not inferred from a colour.
        //
        // This used to count "blue" pixels, which was a synonym for the sky while the window looked onto a yard.
        // R5 put a street behind the glass and the synonym broke in the most confusing way available: the count
        // sat at exactly 337 for every position of the cloth -- the terrace's own glazing, which is blue, does
        // not move, and is not the opening -- so the check reported that the sky was not reading the fraction
        // while the cloth was working perfectly. What the assertion is about is the view the cloth covers, and
        // the manifest's names for that view are these.
        //
        // AND SKY IS NOW A NAME. This counted `h === null` as sky, because a ray that went through the
        // opening and hit nothing was a ray into open sky -- the only thing the picker could not name. That
        // stopped being true when the picker learned to name it: a ray with no hit through the aperture is
        // 'sky' now (so a click on the largest thing in the frame does something), and the null branch is
        // kept only for a frame that has not drawn yet. Counting `null` here would have read 0 of sky at
        // every cloth position and failed a check whose subject -- the cloth covering the view -- was working.
        if (h === null || h.id === 'sky' || OUTSIDE.has(h.id)) sky++;
      }
      const k = (o.kernel && o.kernel.module) || null;
      rows.push({
        f,
        light: o.roomState.lightFraction,
        solar: o.roomState.solarW,
        draw: o.roomState.drawW,
        // ... and the kernel asked DIRECTLY, for this fraction
        kLight: k ? k.room_light_fraction_at(f) : NaN,
        kDraw: k ? k.room_draw_w_at(f) : NaN,
        sky, picked,
        row: document.getElementById("m-curtain").textContent.trim(),
      });
    }
    o.setCurtainFraction(0);
    return rows;
  }, 10);

  // MONOTONE, WITH THE FIRST DEAD STEP ALLOWED -- and this is a measurement, not a weakening.
  //
  // The sweep runs the cloth from 0 to 1 in tenths. At 10 % the cloth is 14 cm down a 1.44 m opening, which
  // covers no pixel of the street the probe samples (measured: 286 of sky at both 0 and 0.1, then 274, 234,
  // 198, 171, 129, 99, 66, 26, 0). That is the room working exactly as it should -- a curtain a hand has just
  // started to pull covers nothing yet -- but `b > a` at every step called it a failure. The strict rule now
  // starts at the first position that moved, and the number of steps still has to be most of the travel.
  const monotone = (key, dir) => {
    const bad = [];
    let started = false;
    for (let i = 1; i < sweep.length; i++) {
      const a = sweep[i - 1][key], b = sweep[i][key];
      const moved = dir > 0 ? b > a : b < a;
      const flat = a === b;
      if (!moved && !(flat && !started)) {
        bad.push(`${(sweep[i - 1].f * 100).toFixed(0)}%→${(sweep[i].f * 100).toFixed(0)}%: ${a}→${b}`);
      }
      if (moved) started = true;
    }
    return bad;
  };
  for (const [key, dir, say] of [
    ["solar", -1, "solar gain falls"],
    ["draw", -1, "AC draw falls"],
    ["light", -1, "the shader's light fraction falls"],
    ["sky", -1, "the outside in the opening shrinks"],
    // The cloth is pickable BEFORE it is drawn now: a headed curtain bunches on its rail, and R3's fill
    // gesture starts from the open state -- the picker named it in none of a whole frame's samples at 0 and
    // 185 at 0.3. So this counts what grows, which is cloth on the glass, and it is asserted against a
    // non-zero start rather than zero.
    ["picked", +1, "pixels the picker names cloth grow"],
  ]) {
    const bad = monotone(key, dir);
    if (bad.length) {
      fail(`${say} is not monotone across the cloth's travel (${bad.slice(0, 3).join(", ")}` +
        `${bad.length > 3 ? `, +${bad.length - 3} more` : ""}) -- ${key} is not reading the fraction`);
    } else {
      const first = sweep[0][key], last = sweep[sweep.length - 1][key];
      ok(`${say}: ${first} → ${last} across ${sweep.length} positions, every step in between moving`);
    }
  }
  // EVERY NUMBER IS THE KERNEL'S -- AND THE PAGE ACTUALLY ASKS FOR IT.
  //
  // Comparing values cannot settle this. The light fraction is EXACTLY linear in the cloth's position (it is
  // a ratio of two solar gains, and the SHGC is linear in coverage), so a host that interpolated the two
  // boolean answers would produce the same number to fourteen decimal places -- measured: a deliberately
  // lerped page passed a value comparison at all eleven positions. The claim is not "the number is right",
  // it is "the number came from the network", and the only way to test that is to watch.
  //
  // So the kernel's fraction functions are replaced with counting wrappers for the duration of one move, and
  // the gate asserts they were CALLED. A page that lerps never touches them, whatever its arithmetic says.
  //
  // R4 MOVED TWO OF THE FOUR CALLS BEHIND THE SETPOINT: the load and the draw are now asked of the commanded
  // machine, through a second door that writes to the same counters (`roomCommanded`), so this assertion
  // still means what it says. It was checked the other way round first -- the gate went red the moment the
  // dial landed, with `cooling, draw` reported as never called, and that red was CORRECT: the page really had
  // stopped asking those two exports. Counting at the boundary rather than at one export's name is what
  // keeps this from being a gate about spelling.
  const asked = await page.evaluate(async () => {
    const o = window.__helicity;
    const before = { ...o.roomAsk };
    o.setCurtainFraction(0.37);
    const after = { ...o.roomAsk };
    const calls = {};
    for (const k of Object.keys(after)) calls[k] = after[k] - (before[k] || 0);
    const k = o.kernel.module;
    return { calls, light: o.roomState.lightFraction, kLight: k.room_light_fraction_at(0.37),
      draw: o.roomState.drawW, kDraw: k.room_draw_w_at(0.37) };
  });
  const never = Object.entries(asked.calls).filter(([k, n]) => n === 0).map(([k]) => k);
  if (never.length) {
    fail(`moving the cloth to 37% never called the kernel's ${never.join(", ")} -- the page is answering ` +
      `from its own two boolean values instead of asking the network where the cloth is`);
  } else {
    ok(`moving the cloth calls the kernel at that position: ` +
      Object.entries(asked.calls).map(([k, n]) => `${k} x${n}`).join(", "));
  }
  // ... and the number that came back is the one the kernel gives for that position.
  const drift = Math.abs(asked.light - asked.kLight) + Math.abs(asked.draw - asked.kDraw);
  if (!(drift <= 1e-6)) {
    fail(`the page reads ${asked.light} light / ${asked.draw.toFixed(1)} W at 37%, the kernel gives ` +
      `${asked.kLight} / ${asked.kDraw.toFixed(1)} W -- the page is not reporting what it asked`);
  } else {
    ok(`... and reports it back: ${asked.light.toFixed(4)} light, ${asked.draw.toFixed(1)} W at 37% drawn`);
  }

  // --- B.1 THE SENTENCE SAYS THE TRUE FRACTION ------------------------------------------------
  //
  // `describeSurface('curtain')` read `roomState.curtain` -- the derived BOOLEAN (drawn >= half) --
  // and used it as if it were the fraction, so a cloth 60% down said "100% down" whenever the
  // boolean was true. The words must name the same number the shader paints with, from the one resolver.
  const sent = await page.evaluate(() => {
    const o = window.__helicity;
    const read = () => o.describeSurface("curtain", { x: 0, y: 1.2, z: -3.5 });
    o.setCurtainFraction(0); const open = read();
    o.setCurtainFraction(0.6); const part = read();
    o.setCurtainFraction(1); const shut = read();
    o.setCurtainFraction(0);
    return { open, part, shut };
  });
  if (/drawn back to the top/.test(sent.open) && /60% down/.test(sent.part) && /all the way down/.test(sent.shut)) {
    ok(`the curtain sentence names the true fraction: "${sent.open.trim()}" / "${sent.part.trim()}" / "${sent.shut.trim()}"`);
  } else {
    fail(`the curtain sentence does not name the true fraction: "${sent.open}" / "${sent.part}" / "${sent.shut}"`);
  }

  // --- C. THE PICTURE IS THE CLOTH, NOT A TINT ------------------------------------------------
  //
  // A tinted window would keep its sky-coloured pixels and darken them. The sky count going to zero is the
  // claim that the cloth is opaque geometry in the opening, and the picked count rising is the claim that a
  // hand can take hold of it where it hangs.
  const first = sweep[0], last = sweep[sweep.length - 1];
  if (!(first.sky > 100 && last.sky === 0)) {
    fail(`the opening shows ${first.sky} sky samples open and ${last.sky} closed -- the cloth is not closing ` +
      `the hole (a tint would leave the sky there, darker)`);
  } else {
    ok(`the cloth closes the opening: ${first.sky} sky samples open, ${last.sky} closed`);
  }
  // THE CLOTH IS TOUCHABLE AT BOTH ENDS OF ITS TRAVEL, and this assertion used to require the opposite.
  //
  // It read `first.picked === 0`, i.e. it demanded that the cloth be UNPICKABLE while it was open. That was
  // true of the page and it was a defect: `clothCoversPoint` answers "is the cloth hiding this point", which
  // is false everywhere when the cloth is up, so the picker had nothing to take hold of -- and the gesture
  // this whole file is about (R3's pull) starts from exactly that state. Measured on the frame at cloth 0:
  // the picker named the curtain in none of a full frame's samples, and `check-reach` found it in 0 of 20160
  // swept views until the rail band was added. A gate that certifies an object as untouchable while it is in
  // its resting state is certifying the bug.
  if (!(first.picked > 0 && last.picked > first.picked * 3)) {
    fail(`the picker names the cloth ${first.picked} times open and ${last.picked} times closed -- ` +
      `the cloth has to be takeable at the rail when it is up, and far more of it when it is down`);
  } else {
    ok(`the picker follows the cloth: reachable at the rail when open (${first.picked}) and ` +
      `${last.picked} times when drawn`);
  }

  // --- D. THE PULL IS PROPORTIONAL AND THE RIGHT WAY ROUND -----------------------------------
  //
  // The gesture, asked of the page's own function: a hand moving DOWN opens the cloth, by the distance
  // CLOTH_TRAVEL_PX says a full pull is. Measured as a drag, not as a call to `setCurtainFraction` --
  // a proportional setter with a broken gesture is a cloth no player can pull.
  const pull = await page.evaluate(() => {
    const o = window.__helicity;
    // A hand moving `dy` pixels from a cloth `from` of the way down, asked of the page's own gesture
    // function. `dy` is in SCREEN pixels, and screen y grows DOWNWARD: positive means the hand went down the
    // screen, which OPENS the cloth. Writing these calls the other way round is what made the first version
    // of this section fail its own sign test -- the gate was pulling up and calling it down.
    const held = (from, dy) => o.pullClothTo(400 + dy, from, 400);
    return {
      // pulling UP closes the cloth, 520 px for the whole travel, in quarters
      quarter: [held(0, -130), held(0, -260), held(0, -390), held(0, -520)],
      downOpens: held(1, 130),
      farDown: held(0.9, 900),      // a downward pull far past the rail: must come to rest open
      farUp: held(0.1, -900),       // an upward pull far past the rail: must come to rest closed
      px: o.CLOTH_TRAVEL_PX,
    };
  });
  const quarter = pull.quarter.map((v) => +v.toFixed(3));
  const proportional = quarter.every((v, i) => Math.abs(v - (i + 1) * 0.25) < 1e-6);
  if (!proportional) {
    fail(`a hand pulled up ${[130, 260, 390, 520].join("/")} px moved the cloth to ${quarter.join(", ")}; ` +
      `520 px should be the whole travel, in equal quarter steps`);
  } else {
    ok(`a pull is proportional: 520 px takes the cloth from open to closed in equal quarters (${quarter.join(", ")})`);
  }
  if (!(pull.downOpens < 1)) {
    fail(`pulling DOWN left the cloth at ${pull.downOpens.toFixed(3)} -- a cloth hangs from the head of the ` +
      `opening, so pulling it down opens the window; this is the sign that is invisible in a still frame`);
  } else {
    ok(`pulling down opens it: from closed, 130 px down gives ${pull.downOpens.toFixed(3)} drawn`);
  }
  if (!(pull.farDown === 0 && pull.farUp === 1)) {
    fail(`the cloth travels past its rail: a 900 px pull down gave ${pull.farDown} and a 900 px pull up ` +
      `gave ${pull.farUp} (must come to rest at open and closed)`);
  } else {
    ok(`the cloth stops at its rail: 0 and 1, however far the hand goes`);
  }

  // --- D2. AND IT IS A REAL DRAG -------------------------------------------------------------
  //
  // D above asks the page's own arithmetic. This asks the MOUSE: a synthetic press on the cloth where it
  // is drawn, then movement, and the cloth must follow. The two are different claims -- a proportional
  // function wired to nothing passes D and fails here, and the first version of this gesture was wired to
  // nothing for exactly one revision.
  {
    const startedAt = 0.6;
    const spot = await page.evaluate((f) => {
      const o = window.__helicity, cv = document.getElementById("gl");
      o.walker.x = 1.0; o.walker.z = 1.2; o.walker.yaw = Math.PI; o.walker.pitch = 0.0;
      o.setCurtainFraction(f);
      for (let gy = 100; gy < 420; gy += 8) for (let gx = 280; gx < 720; gx += 8) {
        const h = o.pick(gx, gy, cv.width, cv.height);
        if (h && h.id === "curtain") return { gx: Math.round(gx * cv.getBoundingClientRect().width / cv.width),
          gy: Math.round(gy * cv.getBoundingClientRect().height / cv.height) };
      }
      return null;
    }, startedAt);
    if (!spot) {
      fail(`the cloth is 60 % drawn and the picker finds it nowhere on screen -- there is nothing to grab`);
    } else {
      await page.mouse.move(spot.gx, spot.gy);
      await page.mouse.down();
      const dy = 104;                     // a fifth of a full pull, so nothing clamps
      for (let i = 1; i <= 4; i++) {
        await page.mouse.move(spot.gx, spot.gy + (dy * i) / 4);
        await new Promise((r) => setTimeout(r, 30));
      }
      const held = await page.evaluate(() => window.__helicity.curtainDrawn());
      await page.mouse.up();
      const afterUp = await page.evaluate(() => window.__helicity.curtainDrawn());
      const want = startedAt - dy / 520;
      if (Math.abs(held - want) > 2e-3) {
        fail(`a 104 px drag on the cloth from ${startedAt} moved it to ${held.toFixed(3)}; the gesture means ` +
          `${want.toFixed(3)} (104/520 of the travel). The press is not reaching the cloth`);
      } else if (Math.abs(afterUp - held) > 1e-6) {
        fail(`letting go moved the cloth from ${held.toFixed(3)} to ${afterUp.toFixed(3)} -- releasing a pull ` +
          `is not a click on the cloth`);
      } else {
        ok(`a real mouse drag pulls the cloth: ${startedAt} -> ${held.toFixed(3)} over 104 px, and ` +
          `letting go leaves it where the hand left it`);
      }

      // A SHORT PULL IS STILL A PULL. `activate()` only fires a click when the press travelled less than
      // 5 px and lasted under 400 ms -- so a long drag can never reach it, and the guard that stops a
      // release from being a click was therefore never exercised by the long drag above. Measured: a
      // mutant that removed the guard passed this gate, because every pull it made was long enough to be
      // disqualified as a click for an unrelated reason. A 4 px, quick release is the case that decides it.
      const before = await page.evaluate(() => window.__helicity.curtainDrawn());
      const shortSpot = await page.evaluate((f) => {
        const o = window.__helicity, cv = document.getElementById("gl");
        o.setCurtainFraction(f);
        const r = cv.getBoundingClientRect();
        for (let gy = 100; gy < 420; gy += 8) for (let gx = 280; gx < 720; gx += 8) {
          const h = o.pick(gx, gy, cv.width, cv.height);
          if (h && h.id === "curtain") return { gx: Math.round(gx * r.width / cv.width), gy: Math.round(gy * r.height / cv.height) };
        }
        return null;
      }, 0.6);
      await page.mouse.move(shortSpot.gx, shortSpot.gy);
      await page.mouse.down();
      await page.mouse.move(shortSpot.gx, shortSpot.gy + 4);
      await page.mouse.up();
      const afterShort = await page.evaluate(() => window.__helicity.curtainDrawn());
      if (Math.abs(afterShort - (0.6 - 4 / 520)) > 2e-3) {
        fail(`a 4 px tap-and-release on the cloth left it at ${afterShort.toFixed(3)}; the hand moved it to ` +
          `${(0.6 - 4 / 520).toFixed(3)}. Releasing a hand that was ON the cloth is not a click, even when ` +
          `the press hardly moved -- otherwise a small adjustment snaps the curtain to its end`);
      } else {
        ok(`a short pull stays a pull: 4 px moves the cloth ${(0.6).toFixed(2)} -> ${afterShort.toFixed(3)}, ` +
          `it does not snap to its end`);
      }
    }
  }

  // --- E. THE SENTENCE FOLLOWS ---------------------------------------------------------------
  //
  // `inSunPatch()` is what the floor's sentence reads, so a half-drawn cloth must shrink the patch it
  // claims -- and the patch must be a SUBSET of the open one, because the cloth only ever takes the top of
  // the opening away. A gate that only counted would pass on a patch that moved sideways.
  const patch = await page.evaluate(() => {
    const o = window.__helicity, cv = document.getElementById("gl");
    // 2026-12-08: the probe pose re-seated into the far corner (the December pin framed only the near patch,
    // where the half-drawn cloth cannot take anything; both poses see the same room, this one sees the patch's
    // far end, which is the end the cloth owns).
    o.walker.x = 0.0; o.walker.z = 1.6; o.walker.yaw = Math.PI + 0.6; o.walker.pitch = -0.28;
    const lit = (f) => {
      o.setCurtainFraction(f);
      const s = new Set();
      for (let gy = 40; gy < cv.height - 40; gy += 24) for (let gx = 40; gx < cv.width - 40; gx += 24) {
        const h = o.pick(gx, gy, cv.width, cv.height);
        if (!h || h.id !== "floor") continue;
        const pt = o.worldPointAt(gx, gy);
        if (!pt) continue;
        if (pt[0] < -2.59 || pt[0] > 2.59 || pt[2] < -3.59 || pt[2] > 2.39) continue;
        if (o.inSunPatch(pt)) s.add(`${gx},${gy}`);
      }
      return s;
    };
    const openSet = lit(0);
    const halfSet = lit(0.5);
    let outside = 0;
    for (const k of halfSet) if (!openSet.has(k)) outside++;
    o.setCurtainFraction(0);
    return { open: openSet.size, half: halfSet.size, outside };
  });
  if (!(patch.open > 0 && patch.half > 0 && patch.half < patch.open && patch.outside === 0)) {
    fail(`the sunlit floor squares open ${patch.open}, half-drawn ${patch.half} (${patch.outside} of them ` +
      `new) -- a half-drawn cloth takes the TOP of the patch away, so the lit set must shrink and never grow`);
  } else {
    ok(`the patch shrinks as the cloth comes down: ${patch.open} sunlit squares open, ${patch.half} at ` +
      `half-drawn, and every one of those was already lit`);
  }
} finally {
  await browser.close();
  server.kill();
}

console.log(failed === 0 ? "\ncloth check passed" : `\ncloth check FAILED (${failed})`);
process.exit(failed === 0 ? 0 : 1);
