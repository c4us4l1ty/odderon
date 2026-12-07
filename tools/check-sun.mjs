#!/usr/bin/env node
/**
 * The test-sun gate: the calendar must not move the gates.
 *
 * ## Why this exists
 *
 * Every measurement the room's gates make was tuned against whatever sun was in the sky on the day they
 * were written, and `web/index.html` recomputes `sunDirection(solarDeclination(Date.now()))` per frame. That
 * is the right thing for a player — the light is a fact about Earth, not a taste — and the wrong thing for
 * a gate runner: a June solstice shifts the beam, the 6:1 range clause reads 3.5:1 on an unmodified build,
 * and CI reddens on a healthy tree. The fix is not to weaken the clauses; it is to pin the moment the
 * ephemeris is evaluated at, `?sun=<instant>`, and to keep the live path exactly where it was for players.
 *
 * This gate is what keeps the pin honest:
 *
 *   1. THE PIN IS THE PIN. A load with `?sun=2026-12-03T12:00:00Z` reports that exact instant, a declination
 *      bitwise-comparable to a fresh reimplementation of the page's NOAA/Meeus formula, and a direction
 *      that matches it. A pin that quietly stopped being wired to the ephemeris would pass a vacuous test.
 *
 *   2. THE TWO SOLSTICES DIFFER. The June solstice pin is not the December one with a sign flipped by hand:
 *      its declination is positive, its elevation is higher, and two loads at the same pin agree to the bit.
 *
 *   3. GARBAGE DOES NOT SILENTLY PIN. `?sun=notadate` is ignored, the override is null, and the page is on
 *      the live clock. A typo in a gate URL must never put the whole suite on a fictitious date.
 *
 *   4. NO PARAMETER, LIVE CLOCK. Without `sun=`, the override is null and the declination tracks
 *      `solarDeclination(Date.now())` to within a hundredth of a radian. Players get the calendar.
 *
 *   5. THE RELOAD-FREE PATH WORKS. `__helicity.setSunOverride(ms)` moves the same sun the frame reads, and
 *      `setSunOverride(null)` gives the live clock back.
 *
 * ## What it cannot do
 *
 * It cannot say the reference's sun position is the "right" one — there is no right one; that is the point of
 * deriving it from the ephemeris. It can say that a date is a date, that the page honours it, and that the
 * players still get the real sky.
 *
 * Usage: node tools/check-sun.mjs        (needs LD_LIBRARY_PATH=/tmp/al2023/lib)
 */

import { spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";

const here = dirname(fileURLToPath(import.meta.url));
const port = 8245;
const PIN_DEC = "2026-12-03T12:00:00Z";
const PIN_JUN = "2026-06-21T12:00:00Z";

// The page's own formula, reimplemented independently (NOAA / Meeus low-precision). Agreement to 1e-9
// is agreement between two implementations of one definition; it is not a tautology.
const toRad = (d) => (d * Math.PI) / 180;
function solarDeclination(msNow) {
  const D = msNow / 86400000 + 2440587.5 - 2451545.0;
  const g = toRad(357.529 + 0.98560028 * D);
  const q = 280.459 + 0.98564736 * D;
  const L = (((q + 1.915 * Math.sin(g) + 0.020 * Math.sin(2 * g)) % 360) + 360) % 360;
  const e = toRad(23.439 - 0.00000036 * D);
  return Math.asin(Math.sin(e) * Math.sin(toRad(L)));
}
function sunDirection(declRad) {
  const el = Math.max(0.08, 0.55 + 0.42 * Math.sin(declRad));
  const az = Math.PI * 0.72;
  return [-Math.cos(az) * Math.cos(el), Math.sin(el), -Math.sin(az) * Math.cos(el)];
}

const server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
await new Promise((r) => setTimeout(r, 600));

let failed = 0;
const ok = (m) => console.log(`  ok   ${m}`);
const fail = (m) => { console.log(`  FAIL ${m}`); failed++; };

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

const load = async (bust, sun) => {
  const page = await browser.newPage();
  await page.setViewport({ width: 640, height: 400 });
  const url = `http://127.0.0.1:${port}/?bust=${bust}${sun ? `&sun=${sun}` : ""}`;
  await page.goto(url, { waitUntil: "networkidle0", timeout: 90000 });
  await page.waitForFunction(() => (window.__helicity?.bench?.framesDrawn ?? 0) > 0, { timeout: 60000 });
  const info = await page.evaluate(() => window.__helicity.sunInfo());
  await page.close();
  return info;
};

try {
  const pin = await load(1, PIN_DEC);
  const decExpected = solarDeclination(Date.parse(PIN_DEC));
  const dirExpected = sunDirection(decExpected);
  const decErr = Math.abs(pin.declinationRad - decExpected);
  const dirErr = Math.max(...pin.dir.map((v, i) => Math.abs(v - dirExpected[i])));
  if (pin.overrideMs === Date.parse(PIN_DEC) && decErr < 1e-9 && dirErr < 1e-9) {
    ok(`the pin is the pin: ${PIN_DEC} -> declination ${pin.declinationRad.toFixed(6)} rad, ` +
       `direction (${pin.dir.map((v) => v.toFixed(4)).join(", ")}) -- matches the ephemeris to 1e-9`);
  } else {
    fail(`the pin did not take: overrideMs ${pin.overrideMs} (want ${Date.parse(PIN_DEC)}), ` +
         `declination error ${decErr.toExponential(2)}, direction error ${dirErr.toExponential(2)}`);
  }

  const jun = await load(2, PIN_JUN);
  const junExpected = solarDeclination(Date.parse(PIN_JUN));
  const same = Math.abs(jun.declinationRad - junExpected) < 1e-9 &&
    jun.dir[1] > pin.dir[1] && Math.sign(jun.declinationRad) !== Math.sign(pin.declinationRad);
  if (same) {
    ok(`the June solstice is its own day: declination ${jun.declinationRad.toFixed(4)} rad (higher sun, ` +
       `el ${Math.asin(jun.dir[1]).toFixed(2)} rad vs ${Math.asin(pin.dir[1]).toFixed(2)} rad)`);
  } else {
    fail(`the solstices are not distinct: June declination ${jun.declinationRad}, December ${pin.declinationRad}`);
  }

  const pinAgain = await load(3, PIN_DEC);
  const bitEqual = pinAgain.declinationRad === pin.declinationRad &&
    pinAgain.dir.every((v, i) => v === pin.dir[i]);
  if (bitEqual) {
    ok("two loads at the same pin agree to the bit -- the frame no longer depends on when CI happens to run");
  } else {
    fail("two loads at the same pin disagree -- the sun is not fully pinned by the parameter");
  }

  const junk = await load(4, "notadate");
  const liveErr = Math.abs(junk.declinationRad - solarDeclination(Date.now()));
  if (junk.overrideMs === null && liveErr < 0.02) {
    ok(`garbage is ignored: ?sun=notadate leaves the live clock (declination off the wall clock by ${liveErr.toExponential(2)} rad)`);
  } else {
    fail(`?sun=notadate pinned something or stayed stale: overrideMs ${junk.overrideMs}, error ${liveErr}`);
  }

  const live = await load(5, null);
  const liveErr2 = Math.abs(live.declinationRad - solarDeclination(Date.now()));
  if (live.overrideMs === null && liveErr2 < 0.02) {
    ok(`no parameter, live clock: declination is the wall clock's (off by ${liveErr2.toExponential(2)} rad)`);
  } else {
    fail(`the no-parameter path is not the live clock: overrideMs ${live.overrideMs}, error ${liveErr2}`);
  }

  // And the reload-free door, on one page: pin June, read it, restore the clock.
  const page = await browser.newPage();
  await page.setViewport({ width: 640, height: 400 });
  await page.goto(`http://127.0.0.1:${port}/?bust=6`, { waitUntil: "networkidle0", timeout: 90000 });
  await page.waitForFunction(() => (window.__helicity?.bench?.framesDrawn ?? 0) > 0, { timeout: 60000 });
  const viaSetters = await page.evaluate(() => {
    const o = window.__helicity;
    const before = o.sunInfo();
    o.setSunOverride(Date.UTC(2026, 5, 21, 12, 0, 0));
    const june = o.sunInfo();
    o.setSunOverride(null);
    const restored = o.sunInfo();
    return { before, june, restored };
  });
  const setJuneErr = Math.abs(viaSetters.june.declinationRad - junExpected);
  const restoredErr = Math.abs(viaSetters.restored.declinationRad - solarDeclination(Date.now()));
  if (setJuneErr < 1e-9 && restoredErr < 0.02 && viaSetters.restored.overrideMs === null) {
    ok("setSunOverride moves the same sun the frame reads, and null gives the live clock back");
  } else {
    fail(`the reload-free path drifted: june error ${setJuneErr.toExponential(2)}, restored override ${viaSetters.restored.overrideMs}`);
  }
  await page.close();
} finally {
  await browser.close();
  server.kill();
}

if (failed) {
  console.log(`\nsun check FAILED (${failed})`);
  process.exit(1);
}
console.log("\nsun check passed (6)");
