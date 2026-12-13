#!/usr/bin/env node
/**
 * Does the ablation page measure the buffer the renderer actually draws?
 *
 * ## Why this gate exists
 *
 * The first hardware run of the matrix on a hidpi window (1246x662 CSS at dpr 1.5) reported the full shader
 * at **8.00 ms, 1.86 Mpx**, and its "resolution 1.00x (native)" row at the same 1.86 Mpx. Both are true
 * statements about this page's canvas. Neither is a statement about `web/index.html`, which caps its drawing
 * buffer at `MAX_PIXELS` (the 1.068 Mpx clause) and lets CSS upscale the result. So the whole table
 * described a frame the renderer never draws, and the one number the resolution decision needs -- what the
 * shader costs at the buffer that ships -- was missing from it.
 *
 * The fix is small and therefore easy to get wrong silently: a `capPixels` row that scales by
 * sqrt(clause / actual). If that arithmetic drifts, or if the clause stops being read out of the page and
 * falls back to a hard-coded 1.068, the table goes on looking plausible and describing the wrong frame
 * again. So this gate asks the page, in a real browser, on a hidpi viewport:
 *
 *   1. the clause is READ from web/index.html, not defaulted;
 *   2. the capped row allocates a buffer at or under the clause, with the window's aspect;
 *   3. the native row still mirrors the window, so the pair is a comparison;
 *   4. `?rows=quick` schedules the six rows it promises, and `?rounds=` / `?sample=` are honoured.
 *
 * No timing is read, so a CPU rasteriser is a valid host.
 *
 *   node tools/check-ablation-clause.mjs
 *   node tools/check-ablation-clause.mjs --url http://127.0.0.1:8080/ablate.html
 */

import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
import { spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { readFileSync } from "node:fs";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

const checks = [];
const ok = (m) => checks.push(["ok  ", m]);
const fail = (m) => checks.push(["FAIL", m]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const urlArg = process.argv.indexOf("--url");
const port = 8945; // unused by the rest of the suite; see check-cache.mjs on why that matters
let server = null;
const base = urlArg > -1 ? process.argv[urlArg + 1].replace(/\?.*$/, "") : `http://127.0.0.1:${port}/ablate.html`;
if (urlArg === -1) {
  server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
  await sleep(900);
}

// The clause as the page under test declares it -- parsed here from source, independently of the page's own
// regex, so the two readings have to agree for this gate to pass.
const indexHtml = readFileSync(resolve(root, "web/index.html"), "utf8");
const declared = indexHtml.match(/const CLAUSE_MPX = ([\d.]+);/);
const declaredMpx = declared ? Number(declared[1]) : NaN;

const W = 1246, H = 662, DPR = 1.5;   // the window the 2026-12-13 Firefox run used

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  protocolTimeout: 300000,
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

async function open(query) {
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e).slice(0, 220)));
  await page.setViewport({ width: W, height: H, deviceScaleFactor: DPR });
  page.setDefaultNavigationTimeout(300000);
  await page.goto(base + (query || ""), { waitUntil: "domcontentloaded" });
  await page.waitForFunction(() => !!window.__ablate, { timeout: 300000 }).catch(() => {});
  return { page, errors };
}

let full, quick, features, profile;
try {
  full = await open("");
  quick = await open("?rows=quick&rounds=3&sample=120");
  features = await open("?rows=features&sample=250");
  profile = await open("?rows=profile&sample=250");
} finally {
  // (the browser is closed below, after the assertions, so a failure still prints its evidence)
}

for (const [name, a] of [["full", full], ["quick", quick], ["features", features], ["profile", profile]]) {
  if (a.errors.length) fail(`${name} schedule raised: ${a.errors[0]}`);
}

if (full.page) {
  const c = await full.page.evaluate(() => window.__ablate.clause());
  if (Number.isFinite(declaredMpx) && Math.abs(c.mpx - declaredMpx) < 1e-9) {
    ok(`the clause is read from web/index.html: ${c.mpx.toFixed(3)} Mpx = ${c.pixels} px`);
  } else {
    fail(`the clause is ${c.mpx} Mpx but web/index.html declares ${declaredMpx}: the fallback is in use`);
  }

  // The two rows that make the comparison, asked for their buffers on this window.
  const sizes = await full.page.evaluate(() => {
    const a = window.__ablate;
    const nat = a.sizeFor({ resScale: 1 });
    const cap = a.sizeFor({ capPixels: true });
    return { nat, cap, dpr: devicePixelRatio, win: [innerWidth, innerHeight] };
  });
  const capPx = sizes.cap.w * sizes.cap.h;
  const natPx = sizes.nat.w * sizes.nat.h;
  ok(`on a ${sizes.win.join("x")} CSS window at dpr ${sizes.dpr}, native is ${sizes.nat.w}x${sizes.nat.h} (${(natPx / 1e6).toFixed(2)} Mpx)`);
  if (capPx <= c.pixels) ok(`the capped row allocates ${sizes.cap.w}x${sizes.cap.h} (${(capPx / 1e6).toFixed(3)} Mpx), at or under the ${c.mpx.toFixed(3)} Mpx clause`);
  else fail(`the capped row allocates ${(capPx / 1e6).toFixed(3)} Mpx, over the ${c.mpx.toFixed(3)} Mpx clause`);
  if (capPx > c.pixels * 0.93) ok(`and it uses the budget rather than shrinking past it (${((capPx / c.pixels) * 100).toFixed(1)} % of the clause)`);
  else fail(`the capped row wastes the budget: ${((capPx / c.pixels) * 100).toFixed(1)} % of the clause`);
  const aspectRatio = (sizes.nat.w / sizes.nat.h) / (sizes.cap.w / sizes.cap.h);
  if (Math.abs(aspectRatio - 1) < 0.01) ok(`the cap keeps the window's aspect (${aspectRatio.toFixed(4)})`);
  else fail(`the cap changed the aspect by ${((aspectRatio - 1) * 100).toFixed(1)} %`);
  if (natPx > capPx) ok(`the native row is the bigger buffer, so the pair is a real comparison (${(natPx / 1e6).toFixed(2)} vs ${(capPx / 1e6).toFixed(3)} Mpx)`);
  else fail(`native (${natPx} px) is not above the capped row (${capPx} px): the window is under the clause and this gate cannot tell the rows apart`);

  const sched = await full.page.evaluate(() => window.__ablate.schedule());
  if (sched.includes("clause") && sched.includes("baseline")) ok(`the full schedule carries the capped row and the baseline (${sched.length} rows)`);
  else fail(`the full schedule is missing the capped row: ${sched.join(", ")}`);
  if (!sched.includes("no_wall_ribs")) ok("the retired ribs row is gone from the schedule");
  else fail("the retired ribs row is still scheduled");
}

// ---- every variant must BUILD, not merely apply its text edit --------------------------------
//
// The 2026-12-13 faults were anchors that had drifted (no compile) and a template literal that compiled into
// a driver error (no build). The anchor half is checked in `check-ablation.mjs`, in Node. This is the other
// half: the page hands over each variant's source, and the same browser compiles it. A row that cannot
// build is not a measurement, and it is better to learn that here in twenty seconds than on a phone.
if (full.page) {
  const results = await full.page.evaluate(() => {
    const gl = document.createElement('canvas').getContext('webgl2');
    const out = [];
    for (const id of window.__ablate.variants()) {
      const src = window.__ablate.sourceFor(id);
      const sh = gl.createShader(gl.FRAGMENT_SHADER);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      const okc = gl.getShaderParameter(sh, gl.COMPILE_STATUS);
      out.push({ id, ok: okc, log: okc ? '' : (gl.getShaderInfoLog(sh) || '').slice(0, 160), chars: src.length });
      gl.deleteShader(sh);
    }
    return out;
  });
  const bad = results.filter((r) => !r.ok);
  if (!bad.length) ok(`all ${results.length} variants compile (${results.map((r) => r.chars).reduce((a, b) => Math.min(a, b))}-${results.map((r) => r.chars).reduce((a, b) => Math.max(a, b))} chars each)`);
  else fail(`variants that do not build: ${bad.map((r) => r.id + ': ' + r.log).join(" | ")}`);
  const ids = results.map((r) => r.id);
  if (ids.includes("material_only") && ids.includes("no_props")) ok("the two bisection rows are in the build");
  else fail("the bisection rows are missing from the page");
}

if (quick.page) {
  const q = await quick.page.evaluate(() => ({ s: window.__ablate.schedule(), r: window.__ablate.rounds(), smp: window.__ablate.sample() }));
  const want = ["baseline", "floor", "floor_tex", "no_contact_ao", "clause"];
  if (JSON.stringify(q.s) === JSON.stringify(want)) ok(`?rows=quick schedules exactly ${want.join(", ")}`);
  else fail(`?rows=quick scheduled ${q.s.join(", ")}`);
  if (q.r === 3) ok("?rounds=3 is honoured");
  else fail(`?rounds=3 produced ${q.r} rounds`);
  if (q.smp === 120) ok("?sample=120 is honoured");
  else fail(`?sample=120 produced a ${q.smp} ms target`);
}

if (features.page) {
  const f = await features.page.evaluate(() => ({ s: window.__ablate.schedule(), smp: window.__ablate.sample() }));
  // In VARIANTS order, which is the order the page schedules them in: the two bisection rows sit with the
  // ablations they bisect.
  // The three 2026-12-13 material rows sit ahead of material_only: intersection_only and material_only bound
  // the ladder from both sides, and no_vnoise / no_spec price the two largest classes of arithmetic inside it.
  const want = ["baseline", "floor", "floor_tex", "no_shadow", "shadow_4tap", "no_contact_ao", "no_haze",
                "no_street", "no_wires", "geometry_only", "before_furniture", "before_curtain",
                "intersection_only",
                "no_clouds", "no_vnoise", "no_spec",
                "material_only", "no_props", "no_sphere", "no_tonemap", "no_sky_glow"];
  if (JSON.stringify(f.s) === JSON.stringify(want)) ok(`?rows=features schedules all ${want.length} rows: baseline, both floors and the ablations`);
  else fail(`?rows=features scheduled ${f.s.join(", ")}`);
  // THE 2026-12-13 FAULT: a schedule with no floor row printed "incomplete" after a quarter of an hour.
  if (f.s.includes("baseline") && f.s.includes("floor")) ok("the feature schedule anchors its own report (baseline + floor)");
  else fail("the feature schedule cannot be summarised: it is missing baseline or floor");
  if (f.smp === 250) ok("?rows=features runs a 250 ms window, which is the point of it");
  else fail(`?rows=features ran a ${f.smp} ms window`);
}

// ---- the profile is the short schedule that answers "where is the frame?" ---------------------------
if (profile.page) {
  const p = await profile.page.evaluate(() => ({ s: window.__ablate.schedule(), label: document.getElementById("run").textContent,
    hasButton: !!document.getElementById("profile") }));
  // VARIANTS order, which is where they were added; the report sorts them by `bracket`, so run order and
  // print order are allowed to differ.
  const wantProfile = ["baseline", "floor", "geometry_only", "before_furniture", "before_curtain",
                       "intersection_only", "no_clouds", "material_only"];
  if (JSON.stringify(p.s) === JSON.stringify(wantProfile)) ok(`?rows=profile schedules the ladder: ${p.s.length} rows, no ablations`);
  else fail(`?rows=profile scheduled ${p.s.join(", ")}`);
  if (p.hasButton) ok("there is a button that starts it");
  else fail("the profile schedule has no button, so nobody will find it");
  if (/the profile/.test(p.label)) ok(`and the run button says so ("${p.label}")`);
  else fail(`the run button says "${p.label}" on the profile schedule`);
}

// ---- a button press must lead to a RUN, not to another identical screen -----------------------------
//
// 2026-12-13, from a phone: `feature deltas` rewrites ?rows= and reloads, so the page came back looking
// identical -- same panel, same buttons, same ready banner -- and the report was "now what". The press now
// carries auto=1, so the schedule it selects starts on arrival, and the run button is relabelled to name the
// schedule it will actually run. Both are asserted here, plus the negative: a URL typed by hand must NOT
// start a matrix, or a reader opening the page gets a four-minute compile they did not ask for.
const handTyped = await quick.page.evaluate(() => document.getElementById("boot").textContent);
if (!handTyped.startsWith("pressed")) ok("a hand-typed ?rows=quick waits for a button instead of starting");
else fail(`a hand-typed URL started a run by itself: "${handTyped.slice(0, 80)}"`);

{
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e).slice(0, 220)));
  await page.setViewport({ width: W, height: H, deviceScaleFactor: DPR });
  page.setDefaultNavigationTimeout(300000);
  await page.goto(base + "?rows=quick&rounds=1&sample=120&auto=1", { waitUntil: "domcontentloaded" });
  // Poll for the pressed state: run() blocks the main thread while it compiles, so this may take a gap.
  const started = await page.waitForFunction(
    () => document.getElementById("boot") && document.getElementById("boot").textContent.startsWith("pressed"),
    { timeout: 120000, polling: 100 }).then(() => true).catch(() => false);
  const label = await page.evaluate(() => document.getElementById("run").textContent).catch(() => "");
  if (started) ok("the quick button's own URL starts the run on arrival, with no second press");
  else fail("?auto=1 never reached the pressed state: the page looks identical after the press, again");
  if (/quick schedule/.test(label)) ok(`the run button names the schedule it will run ("${label}")`);
  else fail(`the run button still says "${label}" while it is wired to a schedule`);
  if (!errors.length) ok("and the auto-start raised no page error on the way");
  else fail(`the auto-start raised: ${errors[0]}`);
  await page.close();
}

// ---- the page must SAY when it cannot start ---------------------------------------------------------
//
// A phone opened this page and every button was dead. The module's first statement is
// `await fetch('./index.html')`, blocked on file://, so the module never reached the line that attaches a
// handler -- and the page looked perfectly alive. The buttons now report their own state, and the banner
// names the cause. Both halves are checked here, on the exact failure: opened from a file URL.
{
  const fileArm = await browser.newPage();
  const errs = [];
  fileArm.on("pageerror", (e) => errs.push(String(e).slice(0, 160)));
  await fileArm.setViewport({ width: 420, height: 760 });
  await fileArm.goto("file://" + resolve(root, "web/ablate.html"), { waitUntil: "domcontentloaded" });
  await sleep(5500);
  const st = await fileArm.evaluate(() => ({
    t: document.getElementById("boot")?.textContent ?? "",
    cls: document.getElementById("boot")?.className ?? "",
  }));
  if (st.cls.includes("bad") && /file:\/\//.test(st.t) && /serve/.test(st.t)) {
    ok("opened from file:// the page names the cause (fetch cannot read index.html) and the fix (serve the folder)");
  } else {
    fail(`the dead-page state is silent: "${st.t.slice(0, 120)}" (${st.cls})`);
  }
  await fileArm.click("#run").catch(() => {});
  await sleep(300);
  const after = await fileArm.evaluate(() => document.getElementById("boot")?.textContent ?? "");
  if (/not initialised/.test(after)) ok("and a click on a dead button says so instead of doing nothing");
  else fail("a click on a dead button is still silent");
  // The first version of that banner threw in its own error handler, which made the failure silent again.
  if (errs.filter((e) => /Cannot set properties of null/.test(e)).length === 0) ok("the banner itself does not throw while reporting");
  else fail(`the banner threw while reporting: ${errs[0]}`);

  if (full.page) {
    const httpBoot = await full.page.evaluate(() => ({
      t: document.getElementById("boot")?.textContent ?? "",
      cls: document.getElementById("boot")?.className ?? "",
      pe: getComputedStyle(document.getElementById("wrap")).pointerEvents,
    }));
    if (httpBoot.cls.includes("ready") && /characters of shader/.test(httpBoot.t)) ok(`served over http the banner reports readiness ("${httpBoot.t.slice(0, 48)}…")`);
    else fail(`the http banner is not ready: "${httpBoot.t.slice(0, 80)}" (${httpBoot.cls})`);
    if (httpBoot.pe === "none") ok("the canvas cannot take a tap: #wrap has pointer-events: none");
    else fail(`#wrap still takes pointer events (${httpBoot.pe}): on some mobile hit-testers every button dies`);
  }
}

await browser.close();
if (server) server.kill();

for (const [s, m] of checks) console.log(`  ${s} ${m}`);
const failed = checks.filter((c) => c[0] === "FAIL").length;
console.log(failed ? `\nclause check FAILED (${failed} of ${checks.length})` : `\nclause check passed (${checks.length})`);
process.exit(failed ? 1 : 0);
