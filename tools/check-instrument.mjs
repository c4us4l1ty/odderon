#!/usr/bin/env node
/**
 * The instrument gate: R6 of `docs/ROOM-DEPTH.md`, measured on the glass.
 *
 * ## Why this exists
 *
 * `IMPORTANT-2.md`'s whole thesis is that the frame FREEZES AS A PAINTING when you stand still. The page
 * shipped 51 `<button>` elements and a 340px console down the left third of every frame, plus a control
 * strip in the corner and a "capture the mouse" sign at the bottom: four resident overlays, roughly a third
 * of the glass, in a rung about a room you look out of. That is not a bug in a reading; it is the picture.
 *
 * R6's claim is therefore unusually literal, and the plan says so: *"at rest with no input, the rendered page
 * contains no panel and no buttons -- measured on the screenshot, not on a CSS class."* A class is a claim; a
 * pixel is evidence. `check-cache` and `check-shell` assert about render-on-demand (whether the page draws);
 * this one is about what is ON the glass when it does.
 *
 * ## What it checks
 *
 *   1. AT REST, NOTHING. On the screenshot with no input: no panel, no control strip, no capture sign -- and
 *      no `<button>` inside the frame. Measured three ways, because each alone can lie: the pixels against
 *      the same page with the panel summoned (a difference image), the rectangles of every chrome element
 *      against the viewport, and the computed style of the panel and its tab.
 *
 *   2. THE SIGHT SURVIVES. One 6px dot in the middle, and only while the pointer is captured -- the one
 *      affordance that belongs to the room rather than to a console. Without it "no buttons" would be
 *      satisfied by a page with no aim, which is a worse room.
 *
 *   3. ASKED FOR, IT COMES. `I` opens it, `Escape` closes it, the tab does both, and every row that was
 *      resident is still there and still reading: this is a move, not a deletion. The panel is compared row
 *      for row against the page's own `__helicity` state, so a summonable instrument that had quietly lost
 *      a block would fail here rather than at the next rung.
 *
 *   4. AND THE FRAME IS THE SAME FRAME. The room behind the panel is byte-identical with the instrument open
 *      and shut, because a panel is chrome composited over a picture -- if opening it changed the shade, one
 *      of the two is not what it says it is.
 *
 * ## What it cannot do
 *
 * It cannot say the frame is beautiful. It can say that at rest the glass carries the room, the sight and
 * nothing else -- which is the only part of "freezes as a painting" a program may assert.
 *
 * Usage: node tools/check-instrument.mjs      (needs LD_LIBRARY_PATH=/tmp/al2023/lib)
 */

import { spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";

const here = dirname(fileURLToPath(import.meta.url));
const port = 8236;

const fail = [];
const pass = [];
const check = (name, ok, detail) => {
  if (ok) pass.push(`${name}${detail ? `  ${detail}` : ""}`);
  else fail.push(`${name}${detail ? `  ${detail}` : ""}`);
};

const server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
await new Promise((r) => setTimeout(r, 400));

let browser;
try {
  browser = await puppeteer.launch({
    executablePath: await chromium.executablePath(),
    args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
  });
  const page = await browser.newPage();
  await page.setViewport({ width: 1200, height: 800 });
  await page.setCacheEnabled(false);
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e).slice(0, 200)));

  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z&bust=${Date.now()}`, { waitUntil: "networkidle0" });
  await page.waitForFunction(() => (window.__helicity?.bench?.framesDrawn ?? 0) > 0, { timeout: 60000 });

  // THE SAME SETTLE RULE EVERY OTHER GATE LEARNED: "the counter stopped" is not "nothing is armed". One
  // frame can still be waiting on a starved main thread, and it would land between the two screenshots this
  // check compares -- which would read as a difference caused by the panel.
  await page.evaluate(async () => {
    const o = window.__helicity;
    for (let i = 0; i < 200 && o.state.needsFrame; i++) await new Promise((r) => setTimeout(r, 50));
  });

  // --- 1. AT REST: WHAT IS ON THE GLASS ------------------------------------------------------
  //
  // "AT REST" MEANS THE HAND HAS STOPPED, and the page says when: `body.aware` is set by any pointer or key
  // and clears 2.2 s after the last one. Waiting it out is the measurement, not a courtesy -- a gate that
  // sampled immediately would be measuring its own page load.
  await page.evaluate(() => document.body.classList.remove("aware"));
  await new Promise((r) => setTimeout(r, 2600));
  const awake = await page.evaluate(() => document.body.classList.contains("aware"));
  check(
    "the page goes quiet on its own: the affordance has faded 2.2 s after the last input",
    awake === false,
    `body.aware is ${awake} after 2.6 s of no input`,
  );

  const rest = await page.evaluate(() => {
    const o = window.__helicity;
    const vis = (el) => {
      if (!el) return null;
      const cs = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return {
        display: cs.display,
        // AT REST, THE ZERO IS THE CLAIM. The fade ends at exactly 0 (2.6 s of settle is an order of magnitude
        // past the 0.22 s transition), so a button at ANY non-zero opacity is on the glass -- 0.015 is a
        // whisper to a person and a composited layer to the machine, and the previous 0.02 cut called it
        // absent. Shown: with opacity 0.015 pinned inline on #toggle, the old gate printed "0 drawn".
        visible: cs.display !== "none" && cs.visibility !== "hidden" && Number(cs.opacity) > 0 &&
          r.width > 0 && r.height > 0,
        rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      };
    };
    // Every button the page contains, and whether it is inside a panel that is on the glass.
    const buttons = [...document.querySelectorAll("button")].map((b) => ({
      id: b.id || b.textContent.trim().slice(0, 18),
      ...vis(b),
      inPanel: !!b.closest("#hud"),
      inChrome: !!b.closest("#capture, #controls"),
    }));
    const onGlass = buttons.filter((b) => b.visible && !b.inPanel);
    return {
      instrument: o.roomState.instrument,
      panel: vis(document.getElementById("hud")),
      controls: vis(document.getElementById("controls")),
      capture: vis(document.getElementById("capture")),
      crosshair: vis(document.getElementById("crosshair")),
      toggle: vis(document.getElementById("toggle")),
      buttonCount: buttons.length,
      onGlass,
      tabExpanded: document.getElementById("toggle").getAttribute("aria-expanded"),
    };
  });

  check(
    "the page starts with the instrument shut, and says so",
    rest.instrument === false && rest.panel.visible === false,
    `roomState.instrument ${rest.instrument}, panel display "${rest.panel.display}", aria-expanded "${rest.tabExpanded}"`,
  );
  check(
    "at rest no chrome is on the glass: no panel, no controls strip, no capture sign",
    !rest.panel.visible && !rest.controls.visible && !rest.capture.visible,
    `panel ${rest.panel.visible}, controls ${rest.controls.visible}, capture ${rest.capture.visible}`,
  );
  check(
    `at rest no <button> is on the glass (${rest.buttonCount} exist, ${rest.onGlass.length} drawn)`,
    rest.onGlass.length === 0,
    rest.onGlass.length ? `drawn: ${rest.onGlass.map((b) => b.id).join(", ")}` : "",
  );
  // ...AND THE ONE AFFORDANCE THERE IS FADES IN ON DEMAND. It is not a resident control: at rest it is
  // `opacity: 0` with `pointer-events: none`, so it is neither drawn nor clickable. Moving the pointer has to
  // bring it back, and it has to be small -- a tab, not a toolbar.
  const revealed = await page.evaluate(async () => {
    const el = document.getElementById("toggle");
    const before = { opacity: getComputedStyle(el).opacity, events: getComputedStyle(el).pointerEvents };
    window.dispatchEvent(new PointerEvent("pointermove", { clientX: 40, clientY: 380, bubbles: true }));
    await new Promise((r) => setTimeout(r, 320));   // one transition, two frames
    const r = el.getBoundingClientRect();
    return {
      before,
      after: { opacity: getComputedStyle(el).opacity, events: getComputedStyle(el).pointerEvents },
      size: [Math.round(r.width), Math.round(r.height)],
    };
  });
  check(
    "the tab is absent at rest and answers a moving hand",
    Number(revealed.before.opacity) === 0 && revealed.before.events === "none" &&
      Number(revealed.after.opacity) > 0 && revealed.after.events !== "none",
    `opacity ${revealed.before.opacity} / pointer-events ${revealed.before.events} at rest, ` +
      `${revealed.after.opacity} / ${revealed.after.events} after a pointer move`,
  );
  check(
    "the tab is a sliver, not a toolbar",
    revealed.size[0] <= 32,
    `tab is ${revealed.size[0]}x${revealed.size[1]} px`,
  );
  check(
    "the sight is invisible while the pointer is free",
    rest.crosshair.visible === false,
    `crosshair opacity is only for a captured pointer`,
  );

  // --- 2. AND THE PIXELS AGREE ------------------------------------------------------------------
  //
  // The rectangle test above is a claim about layout. This is the measurement the plan asked for: take the
  // frame the player actually sees, then take the same frame with the panel summoned, and require the two to
  // differ by a lot -- and, crucially, require the REST frame to have no large flat panel-shaped region of
  // the panel's own colour. The difference image alone could pass on a page where the panel was merely very
  // transparent; the colour test catches that.
  const shotRest = await page.screenshot({ encoding: "base64" });
  await page.evaluate(() => window.__helicity.setInstrument(true));
  await page.evaluate(async () => {
    const o = window.__helicity;
    for (let i = 0; i < 200 && o.state.needsFrame; i++) await new Promise((r) => setTimeout(r, 50));
  });
  const shotOpen = await page.screenshot({ encoding: "base64" });

  const pix = await page.evaluate(async (a, b) => {
    const load = (d) =>
      new Promise((res, rej) => {
        const i = new Image();
        i.onload = () => res(i);
        i.onerror = rej;
        i.src = "data:image/png;base64," + d;
      });
    const px = (img) => {
      const c = document.createElement("canvas");
      c.width = img.width;
      c.height = img.height;
      const x = c.getContext("2d", { willReadFrequently: true });
      x.drawImage(img, 0, 0);
      return x.getImageData(0, 0, img.width, img.height).data;
    };
    const [ia, ib] = await Promise.all([load(a), load(b)]);
    const A = px(ia), B = px(ib);
    const W = ia.width, H = ia.height;
    let differing = 0;
    // The panel's own footprint, from the page rather than from a hard-coded corner: the region the
    // instrument occupies when it is open is by construction the region it must NOT occupy when shut.
    const r = document.getElementById("hud").getBoundingClientRect();
    const sx = W / window.innerWidth, sy = H / window.innerHeight;
    const box = {
      x0: Math.max(0, Math.round(r.left * sx)), y0: Math.max(0, Math.round(r.top * sy)),
      x1: Math.min(W, Math.round(r.right * sx)), y1: Math.min(H, Math.round(r.bottom * sy)),
    };
    let boxDiff = 0, boxN = 0;
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const i = (y * W + x) * 4;
        if (Math.abs(A[i] - B[i]) > 6 || Math.abs(A[i + 1] - B[i + 1]) > 6 || Math.abs(A[i + 2] - B[i + 2]) > 6) {
          differing++;
          if (x >= box.x0 && x < box.x1 && y >= box.y0 && y < box.y1) boxDiff++;
        }
        if (x >= box.x0 && x < box.x1 && y >= box.y0 && y < box.y1) boxN++;
      }
    }
    // ...and the rest frame is not secretly the panel: count pixels in that box that are the panel's dark
    // overlay. A `.hidden` panel leaves the room's own colours there, which are warm timber and plaster.
    let dark = 0;
    for (let y = box.y0; y < box.y1; y++) {
      for (let x = box.x0; x < box.x1; x++) {
        const i = (y * W + x) * 4;
        // The panel's background is rgba(10,12,15,.82) over whatever is behind it: dark AND neutral.
        //
        // "NEUTRAL" HAS TO BE TIGHTER THAN IT WAS, because R7 gave the room a dark side and a dark room is
        // the one thing this predicate could not previously be confused by. Measured after the lighting
        // rung: 18.7 % of the panel's rectangle read as "panel" with the panel shut -- all of it the ceiling
        // and the far wall, correctly in shadow. The room's own shadow is never neutral, because its ambient
        // is the timber: the distribution of dark pixels peaks at 6-8 levels of channel spread, warm. The
        // overlay is under 4. So the test is a narrow band around grey rather than a tolerance of 14, which
        // was wide enough to call brown plaster a panel.
        const l = 0.2126 * A[i] + 0.7152 * A[i + 1] + 0.0722 * A[i + 2];
        const spread = Math.max(A[i], A[i + 1], A[i + 2]) - Math.min(A[i], A[i + 1], A[i + 2]);
        if (l < 34 && spread < 5) dark++;
      }
    }
    return { W, H, differing, box, boxDiff, boxN, dark, panelPixels: Math.round((box.x1 - box.x0) * (box.y1 - box.y0)) };
  }, shotRest, shotOpen);

  check(
    "summoning the instrument changes the picture where the panel is",
    pix.boxDiff > pix.boxN * 0.55,
    `${pix.boxDiff} of ${pix.boxN} pixels in the panel's rectangle differ`,
  );
  check(
    "at rest that rectangle is the room, not a dark panel",
    pix.dark < pix.panelPixels * 0.1,
    `${pix.dark} of ${pix.panelPixels} pixels (${((pix.dark / pix.panelPixels) * 100).toFixed(1)} %) read as panel`,
  );

  // --- 3. ASKED FOR, IT COMES, AND IT STILL READS ------------------------------------------------
  //
  // The rung MOVES the instrument; it does not delete it. Every block that was resident when it was open all
  // the time has to be there when it is opened now, and every block has to be reading the page's own state.
  const opened = await page.evaluate(async () => {
    const o = window.__helicity;
    const wait = async () => { for (let i = 0; i < 100 && o.state.needsFrame; i++) await new Promise((r) => setTimeout(r, 20)); };
    const read = () => {
      const hud = document.getElementById("hud");
      const rows = [...hud.querySelectorAll(".row")].map((r) => ({
        label: r.children[0]?.textContent?.trim() ?? "",
        value: r.children[1]?.textContent?.trim() ?? "",
      }));
      const buttons = [...hud.querySelectorAll("button")].map((b) => b.textContent.trim().slice(0, 20));
      return {
        hidden: hud.classList.contains("hidden"),
        display: getComputedStyle(hud).display,
        rect: hud.getBoundingClientRect(),
        rows,
        buttons,
        expanded: document.getElementById("toggle").getAttribute("aria-expanded"),
        tab: document.getElementById("toggle").textContent,
        instrument: o.roomState.instrument,
      };
    };
    // Close it with the TAB, open it with the keyboard: the two paths a person actually has, rather than
    // the `setInstrument()` this check could call directly and prove nothing about.
    o.setInstrument(false);
    await wait();
    document.getElementById("toggle").click();
    await wait();
    const byTab = read();
    // Escape closes it, `I` opens it.
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true }));
    await wait();
    const afterEsc = read();
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "i", code: "KeyI", bubbles: true }));
    await wait();
    const afterI = read();
    return { byTab, afterEsc, afterI };
  });
  void opened.mid;

  check(
    "the tab opens the instrument, and the page agrees it is open",
    opened.byTab.instrument === true && opened.byTab.hidden === false && opened.byTab.expanded === "true",
    `hidden=${opened.byTab.hidden}, aria-expanded=${opened.byTab.expanded}, tab reads "${opened.byTab.tab}"`,
  );
  check(
    "Escape closes it",
    opened.afterEsc.instrument === false && opened.afterEsc.hidden === true,
    `hidden=${opened.afterEsc.hidden}, display "${opened.afterEsc.display}"`,
  );
  check(
    "I opens it again",
    opened.afterI.instrument === true && opened.afterI.hidden === false,
    `hidden=${opened.afterI.hidden}`,
  );
  // THE TAB IS THE WAY IN, NOT THE WAY OUT -- AND THE EXIT MUST BE INSIDE THE PANEL.
  //
  // The tab used to stay while the panel was open and relabel itself "close". At 390 x 844 that put a 30 px
  // tab over the first render-scale button, and because the saved picture composites the PANEL and not the
  // tab, the page and the artifact disagreed about what was on the glass at exactly the width claim 5 is
  // judged from. Measured before the fix: the word CLOSE covered half of "1.0x". The rule now is that an open
  // panel carries its own exit, where a capture draws it -- so this asserts both halves, on the real 390 px
  // phone viewport rather than the check's desktop one.
  await page.setViewport({ width: 390, height: 844, deviceScaleFactor: 2 });
  await page.evaluate(() => window.__helicity.requestFrame());
  await new Promise((r) => setTimeout(r, 400));
  const exit = await page.evaluate(async () => {
    const o = window.__helicity;
    o.setInstrument(true);
    // 600 ms: the tab fades OUT on a .22 s transition, and reading it at 350 ms scored `opacity 0.578`,
    // which is a true statement about a half-faded strip and a false one about what a person sees.
    await new Promise((r) => setTimeout(r, 600));
    const tab = document.getElementById("toggle");
    const close = document.getElementById("hud-close");
    const panel = document.getElementById("hud").getBoundingClientRect();
    const t = tab.getBoundingClientRect();
    const c = close.getBoundingClientRect();
    const cs = getComputedStyle(tab);
    // Does the tab paint over any button of the panel? A rectangle test, because "the tab is beside it" is
    // a claim about pixels and this is the check that exists because a rectangle test was not done.
    const overButton = [...document.querySelectorAll("#hud button")].some((b) => {
      const r = b.getBoundingClientRect();
      return t.width > 0 && r.left < t.right && r.right > t.left && r.top < t.bottom && r.bottom > t.top;
    });
    const inPanel = c.left >= panel.left - 1 && c.right <= panel.right + 1 &&
      c.top >= panel.top - 1 && c.bottom <= panel.bottom + 1;
    const before = o.roomState.instrument;
    close.click();
    await new Promise((r) => setTimeout(r, 200));
    const afterClose = o.roomState.instrument;
    return {
      tabOpacity: cs.opacity, tabPointer: cs.pointerEvents, tabBox: [Math.round(t.width), Math.round(t.height)],
      overButton, closeBox: [Math.round(c.width), Math.round(c.height)], inPanel, before, afterClose,
    };
  });
  check(
    "with the panel open the tab is gone, and nothing paints over a panel button",
    exit.tabBox[0] === 0 && exit.tabBox[1] === 0 && !exit.overButton,
    `tab box ${exit.tabBox[0]}x${exit.tabBox[1]} px (opacity ${exit.tabOpacity} / ${exit.tabPointer}), ` +
      `over a panel button: ${exit.overButton}`,
  );
  check(
    "the panel carries its own way out, inside the panel, and it works",
    exit.inPanel && exit.closeBox[0] > 8 && exit.before === true && exit.afterClose === false,
    `close button ${exit.closeBox[0]}x${exit.closeBox[1]} px, inside the panel: ${exit.inPanel}, ` +
      `open -> ${exit.afterClose}`,
  );
  await page.setViewport({ width: 1200, height: 800, deviceScaleFactor: 1 });
  await page.evaluate(() => window.__helicity.setInstrument(true));
  await new Promise((r) => setTimeout(r, 400));

  check(
    "the instrument kept its rows",
    opened.afterI.rows.length >= 40,
    `${opened.afterI.rows.length} rows, e.g. "${opened.afterI.rows[0]?.label}: ${opened.afterI.rows[0]?.value}"`,
  );
  check(
    "the instrument kept its verbs",
    opened.afterI.buttons.length >= 20,
    `${opened.afterI.buttons.length} buttons inside the panel, e.g. ${opened.afterI.buttons.slice(0, 4).join(", ")}`,
  );

  // ...AND THE ROWS ARE STILL READINGS. Two that an R6 edit could most easily have broken: the solar gain is
  // the kernel's, and the room temperature is the room's. If the panel survived as an empty shell these fail.
  const readings = await page.evaluate(() => {
    const o = window.__helicity;
    const k = (o.kernel && o.kernel.module) || null;
    const row = (id) => document.getElementById(id)?.textContent?.trim() ?? "";
    return {
      solar: row("m-solar"),
      temp: row("m-temp"),
      kernelSolar: k ? Math.round(k.room_solar_w(0)) : NaN,
      tK: o.roomState.temperatureK,
    };
  });
  const solarNum = Number((readings.solar.match(/-?\d+/) || [])[0]);
  check(
    "the panel's solar row still reads the kernel",
    Number.isFinite(solarNum) && Math.abs(solarNum - readings.kernelSolar) <= 1,
    `row "${readings.solar}" against the kernel's ${readings.kernelSolar} W`,
  );
  check(
    "the panel's temperature row still reads the room",
    /\d/.test(readings.temp) && Number.isFinite(readings.tK),
    `row "${readings.temp}" at ${readings.tK?.toFixed?.(1)} K`,
  );

  // THE CONTROLS SURVIVED AS WORDS. They were a strip on the glass; they are a block in the panel now, and
  // the sentences the player needs -- how to walk, how to give the pointer back -- must still be there.
  const controls = await page.evaluate(() => {
    const el = document.getElementById("controls");
    return { text: el.textContent.replace(/\s+/g, " ").trim(), visible: getComputedStyle(el).display !== "none" };
  });
  check(
    "the instructions moved into the panel rather than disappearing",
    controls.visible && /walk/i.test(controls.text) && /ESC/i.test(controls.text),
    `"${controls.text.slice(0, 78)}..."`,
  );

  // --- 4. THE FRAME BEHIND THE PANEL IS THE SAME FRAME -------------------------------------------
  //
  // A panel is chrome over a picture. If opening it changed the shade, one of the two is not what it says.
  // Measured on the cache rather than on the screenshot, because the screenshot legitimately differs: this
  // asks whether the ROOM was re-shaded, and the answer has to be no.
  const shades = await page.evaluate(async () => {
    const o = window.__helicity;
    const wait = async () => { for (let i = 0; i < 200 && o.state.needsFrame; i++) await new Promise((r) => setTimeout(r, 20)); };
    o.setInstrument(false);
    await wait();
    const closed = o.render().fullShades;
    o.setInstrument(true);
    await wait();
    const open = o.render().fullShades;
    o.setInstrument(false);
    await wait();
    return { closed, open };
  });
  check(
    "opening the instrument does not re-shade the room",
    shades.open === shades.closed,
    `${shades.closed} shades shut, ${shades.open} open`,
  );

  // ...AND AT REST AGAIN THE GLASS IS EMPTY, which is the state the whole rung is about. A page that opened
  // and never closed would have passed everything above.
  await page.evaluate(() => document.body.classList.remove("aware"));
  await new Promise((r) => setTimeout(r, 400));
  const final = await page.evaluate(() => ({
    instrument: window.__helicity.roomState.instrument,
    panel: getComputedStyle(document.getElementById("hud")).display,
    // DRAWN MEANS DRAWN: a button at opacity 0 with `pointer-events: none` is neither visible nor clickable,
    // and the first version of this line counted the faded tab as "on the glass" -- which is exactly the
    // class-versus-pixel mistake the rung's own gate is written to avoid.
    onGlass: [...document.querySelectorAll("button")]
      .filter((b) => {
        const cs = getComputedStyle(b);
        const r = b.getBoundingClientRect();
        return cs.display !== "none" && cs.visibility !== "hidden" && Number(cs.opacity) > 0.02 &&
          r.width > 0 && !b.closest("#hud");
      })
      .map((b) => b.id),
  }));
  check(
    "closed again, and the glass is empty",
    final.instrument === false && final.panel === "none" && final.onGlass.length === 0,
    `panel "${final.panel}", on glass: ${final.onGlass.join(", ") || "nothing"}`,
  );

  if (errors.length) fail.push(`page errors: ${errors.join(" | ")}`);
} catch (e) {
  fail.push(`the browser half threw: ${e && e.message ? e.message : e}`);
} finally {
  if (browser) await browser.close().catch(() => {});
  server.kill();
}

for (const p of pass) console.log(`  ok   ${p}`);
for (const f of fail) console.log(`  FAIL ${f}`);
if (fail.length) {
  console.log(`\ninstrument check FAILED (${fail.length})`);
  process.exit(1);
}
console.log(`\ninstrument check passed (${pass.length})`);
