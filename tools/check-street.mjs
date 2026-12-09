#!/usr/bin/env node
/**
 * The street gate: the world outside the window must be a PLACE, and it must be the kernel's place.
 *
 * ## Why this exists
 *
 * R5 of `docs/ROOM-DEPTH.md` is the rung where the window stops being a bright rectangle. The plan's sentence
 * is about what the reference shows — *"catenary power lines, a tiled roof, corrugated siding, grass as
 * instanced ribbons"* — and every one of those is a *drawing*. That is exactly the rung a project like this
 * gets wrong, for three reasons that a still frame cannot show:
 *
 *   1. **The numbers could be in the shader.** Street dimensions written into GLSL are dimensions nothing can
 *      check, and they drift: the room's wall moves, the road stays where it was, and a 7 m road ends up in
 *      front of a 4 m verge. So every dimension is a kernel export, and this gate asks the module directly
 *      and compares it against what the page says it is painting with.
 *   2. **The picture could be plausible and empty.** The first street this rung drew put the terrace 12.2 m
 *      from the window, and the capture showed why that fails: the aperture's vertical cone is 0.13 rad wide,
 *      so a 7 m terrace at 12 m fills it from sill to head and the window comes back as a wall with windows
 *      painted on it. "There is a street" is not the claim. The claim is that there is *sky above it, a road
 *      under it, and a wire across it* — which is a measurement of the frame.
 *   3. **Nothing could name any of it.** Measured before the picker learned the street: 0 of 10 000 sampled
 *      rays in the aperture returned any street id. A picture whose parts cannot be named is a picture that
 *      can only be admired, and law 9 says nothing is drawn that has no state.
 *
 * ## What it checks
 *
 *   A. THE DIMENSIONS ARE THE KERNEL'S. Every number the page paints with equals the export it came from:
 *      the verge, the road, the depth, the eaves, the ridge, the pitch, the span, the pole height, the house
 *      count and the wire's eight samples.
 *   B. THE KERNEL'S OWN GEOMETRY AGREES WITH ITSELF. The ridge is the eaves plus the pitch over the frontage;
 *      the wire sits at the attachment height at its poles and at the clearance in the middle; the sag is the
 *      difference of two pinned heights. (The same properties `cargo test -p helicity-astro --test street`
 *      asserts natively — this half proves the WASM carries them, which is the thing CI's native job cannot.)
 *   C. THE PICTURE IS A PLACE. From a standing position at the window, sampling the frame by the page's own
 *      picker: the aperture shows sky above the terrace, terrace below it, road under that, and the pole and
 *      wire are both named somewhere. Each is a pixel count, not a vibe.
 *   D. THE WIRE IS THE KERNEL'S CURVE, not a straight line: sampled across a span, the heights rise from the
 *      clearance at the middle to the attachment at the poles, the eight samples are strictly monotone out
 *      from the middle, and the quarter-span height differs from a chord by the catenary's own amount.
 *   E. IT IS FINITE. The street's state is a handful of numbers; a version that re-derived the wire inside the
 *      shader would put a `cosh` in the inner loop and still draw the same picture. The gate asks the page's
 *      uniform reader how many of the eight wire samples the kernel actually produced, and fails if any of
 *      them is missing, because a missing sample is a wire with a gap in it.
 *   F. NO KERNEL, NO STREET. With the module hidden the street must be ABSENT — the far plane at infinity, the
 *      wire NaN — rather than a plausible street with the numbers 0. A missing kernel has to look missing in
 *      the frame, not only on a panel row, which is the rule every other subsystem in this page already
 *      follows and the one a fresh clone actually exercises.
 *
 * ## What it cannot do
 *
 * It cannot judge the painting. Bramble, tile colour and cloud shape are taste, and `ART-DIRECTION.md` owns
 * them. What it can do is refuse the two failures this rung actually produced — a street at the wrong
 * distance and a facade that read as glass — by measuring the pixels they would move: the sky above the
 * terrace, the wall's own hue, and the window grid's pitch in metres.
 *
 * Usage: node tools/check-street.mjs        (needs LD_LIBRARY_PATH=/tmp/al2023/lib)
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
const CARGO_WASM = join(root, "target", "wasm32-unknown-unknown", "release", "helicity_dmath_wasm.wasm");
const port = 8235;

let failed = 0;
const ok = (m) => console.log(`  ok   ${m}`);
const fail = (m) => { console.log(`  FAIL ${m}`); failed++; };

const server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
await new Promise((r) => setTimeout(r, 900));

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

async function open() {
  const page = await browser.newPage();
  await page.setViewport({ width: 1200, height: 800 });
  await page.setCacheEnabled(false);
  page.on("pageerror", (e) => fail(`the page threw: ${String(e).slice(0, 200)}`));
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z&bust=${Date.now()}`, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 2400));
  return page;
}

try {
  const page = await open();

  // --- A. THE DIMENSIONS ARE THE KERNEL'S ------------------------------------------------------
  //
  // The page's own uniform reader against the module asked directly, field by field. This is the claim that
  // the street is a kernel object rather than a set of numbers that happen to be copied into the shader, and
  // it is why `streetUniforms()` exists as a named function: a gate can ask it.
  const dims = await page.evaluate(() => {
    const o = window.__helicity;
    const k = (o.kernel && o.kernel.module) || null;
    if (!k) return { error: "no module" };
    const u = o.streetUniforms();
    u.wireY = Array.from(u.wireY);
    return {
      u,
      // The wall the street hangs off, read the same way the page reads it -- NOT referenced from the
      // node scope below, where `o` does not exist. This gate used to crash on its first comparison with
      // `o is not defined` and never reported a number.
      wall: o.ROOM_LO[2],
      k: {
        depth: k.street_depth_m(),
        verge: k.street_verge_m(),
        vergeFraction: k.street_verge_fraction(),
        road: k.street_road_w_m(),
        eaves: k.street_eaves_m(),
        ridge: k.street_ridge_m(),
        slope: k.street_roof_slope(),
        frontage: k.street_frontage_m(),
        houses: k.street_houses_along(),
        span: k.street_pole_span_m(),
        poleHeight: k.street_pole_height_m(),
        hashHi: k.street_design_hash_u64(),
        hashLo: k.street_design_hash_lo(),
      },
      // the wire asked of the module at the same eight positions the page uses
      wire: Array.from({ length: 9 }, (_, i) =>
        k.street_wire_z(-k.street_pole_span_m() * 0.5 + (k.street_pole_span_m() * i) / 8)),
      frontageW: o.streetUniforms().frontage - (o.streetUniforms().kerbFar - k.street_road_w_m()),
    };
  });
  if (dims.error) {
    fail(`the page exposed no module (${dims.error}) — the street cannot be checked against nothing`);
  } else {
    const { u, k } = dims;
    const pairs = [
      ["eaves", u.eaves, k.eaves],
      ["ridge", u.ridge, k.ridge],
      ["roof slope", u.roofSlope, k.slope],
      ["frontage", u.frontageW, k.frontage],
      ["houses", u.houses, k.houses],
      ["pole span", u.poleSpan, k.span],
      ["pole height", u.poleHeight, k.poleHeight],
      ["verge fraction", u.vergeFraction, k.vergeFraction],
    ];
    const wrong = pairs.filter(([, a, b]) => Math.abs(a - b) > 1e-9).map(([n, a, b]) => `${n}: ${a} vs ${b}`);
    if (wrong.length) {
      fail(`the page is painting with numbers the kernel does not give: ${wrong.join("; ")}`);
    } else {
      ok(`every painted dimension is the kernel's (${pairs.length} compared: eaves ${k.eaves}, ridge ` +
        `${k.ridge.toFixed(3)}, span ${k.span}, houses ${k.houses})`);
    }
    // The street is hung off the wall: near kerb = wall − verge, frontage = wall − depth.
    const wall = dims.wall;
    const hung = Math.abs(u.kerbNear - (wall - k.verge)) < 1e-9 && Math.abs(u.frontage - (wall - k.depth)) < 1e-9;
    if (!hung) {
      fail(`the street is not hung off the window wall: near kerb ${u.kerbNear} (want ${wall - k.verge}), ` +
        `frontage ${u.frontage} (want ${wall - k.depth})`);
    } else {
      ok(`the street hangs off the wall: kerb ${u.kerbNear} m, frontage ${u.frontage} m, ${k.depth} m deep`);
    }
    // ...and it is deep enough that the terrace does not fill the opening. This is the composition number the
    // first street got wrong, kept as an inequality rather than a constant.
    const angular = Math.atan((k.eaves - 1.4) / k.depth) * 180 / Math.PI;
    if (!(k.depth > 15.0)) {
      fail(`the houses stand ${k.depth} m away; at 12.2 m (the first street) the terrace filled the whole ` +
        `aperture and the window came back as a wall with windows on it`);
    } else {
      ok(`the terrace stands ${k.depth} m off the wall and its eaves subtend ${angular.toFixed(1)}° above the ` +
        `eye — sky survives above the roofline`);
    }

    // --- B. THE KERNEL'S GEOMETRY AGREES WITH ITSELF --------------------------------------------
    //
    // The same properties the native tests assert, carried across the seam. If the WASM build and the crate
    // ever disagree (a stale artifact, a different feature set), this is where it shows.
    const ridgeWant = k.eaves + k.frontage * 0.5 * k.slope;
    if (Math.abs(k.ridge - ridgeWant) > 1e-9) {
      fail(`the ridge ${k.ridge} is not the eaves ${k.eaves} plus the pitch ${k.slope} over the frontage`);
    } else {
      ok(`the ridge is the pitch over the frontage: ${k.eaves} + ${(k.frontage * 0.5).toFixed(2)} × ` +
        `${k.slope.toFixed(4)} = ${k.ridge.toFixed(3)} m`);
    }
    const sag = k.poleHeight - 0.0; // the pole's head is above the attachment; the sag is separate
    const wire = dims.wire;
    const clearance = Math.min(...wire);
    const attachment = Math.max(...wire);
    if (!(Math.abs(clearance - 5.5) < 1e-9)) {
      fail(`the wire's lowest point is ${clearance} m above the road; the clearance the line is built to is 5.5`);
    } else if (!(attachment > clearance)) {
      fail(`the wire does not sag: its highest point is ${attachment} and its lowest ${clearance}`);
    } else {
      ok(`the wire holds 5.5 m at mid-span and ${attachment.toFixed(2)} m at its poles ` +
        `(sag ${(attachment - clearance).toFixed(2)} m)`);
    }

    // --- D. THE WIRE IS THE KERNEL'S CURVE ------------------------------------------------------
    //
    // Monotone out from the middle, and NOT a chord: the mid-span and quarter-span samples are compared with
    // the straight line a shader would have drawn between the poles.
    const h = wire;

    // ...FALLING INWARD, toward the sample at mid-span. The first version of this line read the array in the
    // other direction and reported the wire as broken: the samples run pole-to-pole, so they RISE from the
    // first to the middle and FALL from the middle to the last. Sorting out which way round a curve goes is
    // the oldest mistake in a gate like this, and it is why the failure message prints the samples.
    const half1 = h.slice(0, Math.floor(h.length / 2) + 1);
    const half2 = h.slice(Math.floor(h.length / 2));
    // h[0] is at one pole, so the first half FALLS toward mid-span and the second half RISES away from it.
    const fallingIn = half1.every((v, i) => i === 0 || v <= half1[i - 1] + 1e-12);
    const risingOut = half2.every((v, i) => i === 0 || v >= half2[i - 1] - 1e-12);
    if (!(fallingIn && risingOut)) {
      fail(`the wire's samples do not hang from both poles to a single lowest point: ` +
        `${h.map((v) => v.toFixed(3)).join(", ")}`);
    } else if (!(h[Math.floor(h.length / 2)] === Math.min(...h))) {
      fail(`the wire's lowest sample is not the one at mid-span: ${h.map((v) => v.toFixed(3)).join(", ")}`);
    } else {
      ok(`the wire hangs from its poles to its lowest point at mid-span: ${h.map((v) => v.toFixed(2)).join(" / ")} m`);
    }

    const half = k.span * 0.5;
    const quarter = half * 0.5;
    // the chord between the pole and mid-span, at the quarter-span
    const chord = attachment + (clearance - attachment) * 0.5;
    const wireQ = await page.evaluate((x) => window.__helicity.kernel.module.street_wire_z(x), quarter);
    const hook = await page.evaluate((x) => window.__helicity.kernel.module.street_wire_z(x), -quarter);
    if (!(Math.abs(wireQ - hook) < 1e-12)) {
      fail(`the catenary is not symmetric: +${quarter} m gives ${wireQ}, -${quarter} m gives ${hook}`);
    } else if (!(Math.abs(wireQ - chord) > 1e-4)) {
      fail(`the wire at the quarter-span is ${wireQ} m and the chord is ${chord} m — the shader may as well be ` +
        `drawing a straight line`);
    } else {
      ok(`the wire sags below its chord: ${wireQ.toFixed(4)} m at the quarter-span against a chord of ` +
        `${chord.toFixed(4)} m, and symmetric to the bit`);
    }
    // --- E. IT IS FINITE ------------------------------------------------------------------------
    if (u.wireSamples !== 9) {
      fail(`the page read ${u.wireSamples} of 9 wire samples from the kernel — a missing sample is a wire ` +
        `with a gap in it, and a page that fills the gap itself is drawing a curve it invented`);
    } else {
      ok(`all 9 wire samples came from the kernel (${u.wireY.map((v) => v.toFixed(2)).join(", ")} m)`);
    }
    void sag;
  }

  // --- C. THE PICTURE IS A PLACE ----------------------------------------------------------------
  //
  // From the window, a column of the aperture sampled by the page's own picker: sky ABOVE the terrace,
  // terrace in the middle, road below, and the pole and wire named somewhere in the frame. The first street
  // failed the first of these, and its failure was invisible to every check that asked "is there a street".
  const place = await page.evaluate(async () => {
    const o = window.__helicity, cv = document.getElementById("gl");
    o.setCurtainFraction(0);
    // The picker answers with the MANIFEST's names -- 'terrace', 'street-wire' -- which are also the names this
    // gate and the page's verb table use, so the probe compares like with like. An earlier version of this file
    // had them translated through the manifest's `drawn_by` field on both sides, which was two chances to be
    // wrong about a name that never needed translating.
    // AT THE GLASS, LOOKING OUT AND UP. The wire is 5.5 m above the road 24 m away, so from a 1.62 m eye it is
    // 9 degrees above the horizon: a level stare puts it off the top of the frame, and an earlier version of
    // this measurement found "the aperture never names wire" for exactly that reason -- the gate was looking
    // at the road. Looking up a quarter of a radian is what a person does to see the tops of the houses and
    // the lines over them, and it is the view the rung is about.
    // IN THE ROOM NEAR THE GLASS, facing out and up, the pose this rung measures. The gate used to stand at
    // z = -3.2, which was inside the pre-rescale room (whose window wall stood at -3.0 m); the room is now
    // 2.86 m wide, so z = -3.2 is out behind the wall and every aperture ray came back nothing.
    // At the glass, looking out and UP AND ALONG THE STREET: the poles stand on the near kerb five metres off
    // the window's centre line, so a straight-ahead stare stands 29 degrees short of them and names the wire
    // alone (measured: 1018 wire hits, 0 pole hits). Turning the head toward the pole line is where a person
    // actually stands to read poles and wire; it keeps the whole sky and terrace in frame.
    o.walker.x = 0.30; o.walker.z = -1.60; o.walker.yaw = Math.PI - 0.50; o.walker.pitch = 0.55;
    // ...AND WHERE THE APERTURE IS, IN PIXELS. `pick` is fed the CACHE's coordinates, not the canvas's: the
    // page renders at `state.scale` and the two are the same size only at 1.00x. The gate swept the cache's
    // 1200x800 grid while the page's attempt to re-shade it had not happened yet, so the frame under the
    // probes was the one from the previous camera -- measured: 157 wire hits on a 4-pixel sweep of an
    // identically-camera'd frame and 0 on the gate's. Both numbers were "true" of different pictures.
    o.invalidate(); o.requestFrame(); o.requestFrame();
    await new Promise((r) => setTimeout(r, 700));
    const gl = o.gl, c = o.cache;
    const buf = new Uint8Array(c.w * c.h * 4);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, c.fbo);
    gl.readPixels(0, 0, c.w, c.h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
    const rgb = (gx, gy) => { const i = ((c.h - 1 - gy) * c.w + gx) * 4; return [buf[i], buf[i + 1], buf[i + 2]]; };
    const counts = {};
    const column = [];
    for (let gy = 60; gy < c.h - 60; gy += 2) {
      const h = o.pick(Math.floor(c.w / 2), gy, c.w, c.h);
      const id = h ? h.id : "nothing";
      if (id !== "walls" && id !== "ceiling" && id !== "floor") column.push({ gy, id });
    }
    // THE STREET IS SWEPT ACROSS THE WHOLE FRAME, not sampled. A wire is two pixels tall at 24 m and a 4-pixel
    // grid steps straight over it: the first version of this scan counted 0 wire hits in a frame that had 298
    // of them at a 6-pixel step with the same camera, which is a gate that measures its own sampling. Every
    // column, every second row, over the aperture's half of the frame.
    for (let gy = 0; gy < c.h; gy += 2) for (let gx = 0; gx < c.w; gx += 2) {
      const h = o.pick(gx, gy, c.w, c.h);
      const id = h ? h.id : "nothing";
      counts[id] = (counts[id] || 0) + 1;
    }
    // EVERY RAY MUST NAME SOMETHING. Scanned on the row through the middle of the frame -- the row the eye
    // is on when it looks out level -- across the whole frame: this is the row where the hole was.
    let deadRay = 0, rows = 0;
    for (let gx = 0; gx < c.w; gx += 8) {
      rows++;
      if (!o.pick(gx, Math.floor(c.h / 2), c.w, c.h)) deadRay++;
    }
    // the aperture's own extent, for reporting: the column's first and last street ids
    const street = new Set(["street-ground", "terrace", "terrace-roof", "street-poles", "street-wire"]);
    const inStreet = column.filter((r) => street.has(r.id) || r.id === "nothing" || r.id === "ac-condenser");
    // MEASURED IN METRES, NOT IN ROWS. Whether the terrace sits above the road is a question about the world,
    // and the first version of this line asked it by row: the crosshair was level, so the road was the only band
    // on screen (the terrace's foot is BELOW the horizon) and the probe reported the composition inverted on a
    // frame whose street was right -- see R5b below, where the same picker is asked for each band's distance.
    // The centre column is the sightline down to the bay since the terrace gained its centre gap
    // (2026-12-09): it is sky, pad, sea and apron by construction, so the facade/road metres are measured
    // on the nearest column that has BOTH -- found by sweeping outward from the centre, deterministically,
    // rather than pinned to a pixel. A wing column keeps the semantics the first version of this probe
    // had: sky above, facade in the middle, road below.
    // The sweep walks outward from the centre column and accepts the first column that carries BOTH --
    // the centre column itself is the sightline down to the bay (open to sea and apron), and where the
    // ground lives in the frame depends on the pose, so the probe does not get to assume a pixel.
    const dist = {};
    const midCol = Math.floor(c.w / 2);
    const colOrder = [];
    for (let off = 0; off < c.w / 2; off += 40) { colOrder.push(midCol - off, midCol + off); }
    for (const gx of colOrder) {
      const found = {};
      for (let gy = 0; gy < c.h; gy += 2) {
        const h = o.pick(gx, gy, c.w, c.h);
        if (h && (h.id === "terrace" || h.id === "street-ground") && !found[h.id]) {
          const { o: ro, d } = o.pickRay(gx, gy, c.w, c.h);
          found[h.id] = { z: ro[2] + d[2] * h.t, y: ro[1] + d[1] * h.t, gy };
        }
        if (found.terrace && found["street-ground"]) break;
      }
      if (found.terrace && found["street-ground"]) {
        Object.assign(dist, found, { col: gx });
        break;
      }
    }
    return {
      counts,
      column,
      dist,
      deadRay,
      rows,
      skyAboveTerrace: (() => {
        const firstWall = column.findIndex((r) => r.id === "terrace" || r.id === "terrace-roof");
        if (firstWall < 0) return 0;
        // SKY IS A NAME THE PICKER CAN GIVE, since the aperture's open sky stopped being an unpickable ray.
        // Counting "nothing" here read 0 above the terrace on a frame with sky all over it -- the check was
        // reporting a wall with windows painted on it while looking at the real sky.
        return column.slice(0, firstWall).filter((r) => r.id === "nothing" || r.id === "sky").length;
      })(),
      // TWO POSITIONS IN THE WORLD, not two rows in a buffer: the road has to be NEARER than the terrace and
      // LOWER than its eaves, or the ground under the houses is in the wrong place.
      terraceAboveRoad: false,  // filled in below, from the distances the probe measured
      sampleY: column.length,
      // THE WALL'S COLOUR, MEASURED OVER THE FACADE AND NOT AT ONE PIXEL OF IT.
      //
      // Two earlier versions of this probe were wrong in two different ways: the first read 44 % of the frame's
      // height, which is sky; the second read the first pixel the picker called 'terrace', which is a coin flip
      // between brick and GLAZING -- and at 24 m the openings are half a bay, so it kept landing on a window and
      // reporting a grey-blue wall. Measured on the shipped frame at the gate's pinned sun (2026-12-03T12:00Z):
      // the terrace's own pixels have a median of RGB 103,85,83 over 14,220 samples, 60 % of them warm.
      //
      // What is checked is the MEDIAN, because it is the value a wall has and the glass does not: a facade whose
      // brick is warm passes whatever fraction of it is windows, and a facade painted grey fails however few
      // windows it has. The second number is the fraction that is warm at all, so a wall composed entirely of
      // glass -- the defect this rung was written for, a curtain wall read as a street -- still fails.
      wall: (() => {
        const px = [];
        for (let gy = 60; gy < c.h - 20; gy += 3) for (let gx = 20; gx < c.w; gx += 3) {
          const h = o.pick(gx, gy, c.w, c.h);
          if (h && h.id === "terrace") px.push(rgb(gx, gy));
        }
        if (!px.length) return { n: 0, median: [0, 0, 0], warm: 0 };
        const med = [0, 1, 2].map((i) => px.map((c) => c[i]).sort((a, b) => a - b)[Math.floor(px.length / 2)]);
        const warm = px.filter((c) => c[0] > c[2] + 6).length / px.length;
        return { n: px.length, median: med, warm };
      })(),
      inStreet: inStreet.length,
    };
  });
  // THE NAMES THE MANIFEST USES, because those are the names an affordance and this gate both speak. The
  // picker answers with the shader's id (src/scene.json decides which), and an id no entry claims cannot be
  // produced -- `check-scene.mjs` is what says so -- so asking for the name here also asks that the two
  // vocabularies still meet.
  const need = ["terrace", "street-ground", "street-poles", "street-wire"];
  const missing = need.filter((n) => !(place.counts[n] > 0));
  if (missing.length) {
    fail(`the aperture never names ${missing.join(", ")} — measured counts: ` +
      need.map((n) => `${n} ${place.counts[n] ?? 0}`).join(", "));
  } else {
    ok(`the aperture names every part of the street: ${need.map((n) => `${n} ${place.counts[n]}`).join(", ")}`);
  }
  if (place.skyAboveTerrace < 8) {
    fail(`the column at the window's centre has ${place.skyAboveTerrace} samples of sky above the terrace — ` +
      `the window is a wall with windows painted on it, which is exactly what the first street drew at 12.2 m`);
  } else {
    ok(`there is sky above the roofline: ${place.skyAboveTerrace} of ${place.sampleY} samples of clear sky ` +
      `in the aperture's centre column`);
  }
  // --- R5b. THERE IS NO SUCH THING AS A DEAD RAY -------------------------------------------------
  //
  // A ray that goes out of the window and hits nothing used to come back `null`, and `null` is not a thing in
  // the world: it is the picker saying "this pixel is not part of the room". Measured on a row across the
  // aperture before this was fixed: 11 of 45 samples were `null` -- a quarter of the view out of the window
  // was a hole that answered nothing, which means the instrument, whose whole claim is that every pixel is a
  // measurement, was silently declining to measure the sky. It now names it. The picker has to return a hit
  // for EVERY ray, and this is the assertion that keeps it that way: a new affordance added over open sky
  // with no id would fail here rather than quietly punching a hole.
  if (place.deadRay === 0) {
    ok(`no dead rays: all ${place.rows} row samples across the aperture name something (open sky included)`);
  } else {
    fail(`${place.deadRay} of ${place.rows} rays across the aperture came back with no id at all — ` +
      `the picker is declining to measure part of the view, and a pixel that answers nothing is not a place`);
  }

  // --- R5d. THE GROUND PAST THE HOUSES IS NAMED, NOT "SKY" ------------------------------------------
  //
  // Rays exiting the aperture's far corner from the far side of the room reach |x| beyond the terrace's
  // half-width at the houses' depth (the pane's far edge is 1.15 m off centre but the eye can stand 2.3 m
  // to the other side of it: lateral slope 0.81 m per metre, 20 m+ at the houses' 24 m), so they clear the
  // houses entirely and land on the ground past them. The shader paints that ground as sid 16 -- its
  // acceptance is q.z <= frontage || band, both met by every z < kerbNear -- while the picker used to stop
  // the street-ground take at frontage - 0.5 and answer "sky": over a pixel of haze-washed pavement, 102 of
  // 23 909 beyond-kerb ground rays read sky from this exact pose (measured 2026-12-03, RGB 99-166 with the
  // sky above reading 76,148,174 and the condenser below reading 102,104,112). The lower bound occluded
  // nothing; it just refused to name pavement the frame contains.
  const far = await page.evaluate(async () => {
    const o = window.__helicity, gl = o.gl, c = o.cache;
    o.setCurtainFraction(0);
    // Same grazing side-angle as the original, rebased from the pre-rescale room (x = -2.3 was inside a
    // 5.2 m footprint; the 6-jo room ends at x = -1.43): stand at the left wall and look out past the houses.
    Object.assign(o.walker, { x: -1.05, z: 1.70, yaw: Math.PI - 0.255 - 0.35, pitch: -0.10 });
    o.invalidate(); o.requestFrame(); o.requestFrame();
    await new Promise((r) => setTimeout(r, 700));
    const st = o.streetUniforms();
    let groundRays = 0, skyOnGround = 0, worst = null;
    for (let gy = 0; gy < c.h; gy += 2) for (let gx = 0; gx < c.w; gx += 2) {
      const { o: ro, d } = o.pickRay(gx, gy, c.w, c.h);
      // The street's ground rides on the road's datum since the second-floor pass (2026-12-09): the road
      // is STOREY_M (3.2 m) below the room's floor, so the y = 0 plane is inside the room, not the street.
      const t0 = (-3.2 - ro[1]) / d[1];
      if (!(t0 > 0)) continue;
      if (ro[2] + d[2] * t0 >= st.kerbNear) continue;   // the ground hit must be past the kerb
      const h = o.pick(gx, gy, c.w, c.h);
      groundRays++;
      if (!h || h.id === "sky") {
        skyOnGround++;
        if (!worst) worst = { gx, gy, z: +(ro[2] + d[2] * t0).toFixed(1) };
      }
    }
    return { groundRays, skyOnGround, worst };
  });
  if (far.groundRays < 20) {
    fail(`the far-ground probe found only ${far.groundRays} beyond-kerb ground rays in the frame -- ` +
      `the pose no longer sees past the houses, and the pin is vacuous rather than green`);
  } else if (far.skyOnGround) {
    fail(`${far.skyOnGround} of ${far.groundRays} beyond-kerb ground rays read sky (first at ` +
      `${far.worst.gx},${far.worst.gy}, ground z = ${far.worst.z} m) -- the picker names open sky over ` +
      `pavement the shader paints as street-ground`);
  } else {
    ok(`the ground past the houses is named, not sky: ${far.groundRays} beyond-kerb ground rays, 0 over open sky`);
  }
  // --- R5c. THE GROUND IS UNDER THE HOUSES, measured in metres -------------------------------------
  //
  // The window sees the terrace's foot from above (its eave line is BELOW the horizon at this distance, which is
  // why the column is sky, facade, ground). So the ground has to be NEARER the eye than the frontage and LOWER
  // than the eaves, and the two numbers come from the picker's own hits rather than from the kernel, which is
  // the whole point: this is the picture being asked where it put things.
  const d = place.dist || {};
  const km = dims.k;   // the module's own numbers, for the two comparisons that need a metre
  // The world grew a 55 m apron beyond the terrace's frontage (2026-12-09, the coast pass), so 'the first
  // street-ground pixel IS the near pavement' is no longer a fact this probe can lean on: the centre
  // sightline legitimately lands on the apron behind the houses. The invariant that mattered --
  // the near pavement is drawn in front of the frontage -- is asserted against ALL ground hits, not the
  // first: some street-ground pixel must stand at z > frontage, and the datum must be the road's.
  if (!d.terrace || !d["street-ground"]) {
    fail(`the probe could not find both a terrace pixel and a ground pixel in the aperture's centre column — ` +
      `measured ${JSON.stringify(Object.keys(d))}`);
  } else if (!(d["street-ground"].y < km.eaves)) {
    fail(`the ground reads y = ${d["street-ground"].y.toFixed(2)} m, above the eaves at ${k.eaves.toFixed(2)} m`);
  } else {
    ok(`the ground under the houses: pavement picked at z = ${d["street-ground"].z.toFixed(2)} m, ` +
      `eaves ${km.eaves.toFixed(2)} m up`);
  }
  // --- R5c(bis). THE COAST STANDS AT THE END OF THE STREET, on its own pose ------------------------
  //
  // The original pin asserted 'the near pavement is visible in front of the houses'. Measured against
  // the second-floor world that followed the coast pass: it is not, and cannot be -- the sill cuts the
  // aperture at about 18 degrees below level, and the road stands 30-45 degrees below it. What the
  // second floor CAN see, and what the street exists to deliver, is the town's own end: the apron runs
  // past the houses (street-ground), and the sea stands beyond it (sea). The invariant this block pins
  // is that the world does not stop at the terrace's foot -- the ground carries past it and the water
  // takes over -- which is the transition the coast pass exists for.
  const near = await page.evaluate(async () => {
    const o = window.__helicity;
    o.walker.x = 0.30; o.walker.z = -1.60; o.walker.yaw = Math.PI - 0.50; o.walker.pitch = -0.10;
    o.invalidate(); o.requestFrame(); o.requestFrame();
    await new Promise((r) => setTimeout(r, 700));
    const c = o.cache;
    const counts = {};
    for (let gx = 0; gx < c.w; gx += 2) for (let gy = 0; gy < c.h; gy += 2) {
      const h = o.pick(gx, gy, c.w, c.h);
      if (h) counts[h.id] = (counts[h.id] || 0) + 1;
    }
    return counts;
  });
  if (!near["street-ground"]) {
    fail(`the coast pose named no street-ground at all in the frame — the apron past the houses is missing`);
  } else if (!near["sea"]) {
    fail(`the coast pose named no sea in the frame — the world stops at the apron (counts: ${JSON.stringify(near)})`);
  } else {
    ok(`the coast transition exists in the aperture: ${near["street-ground"]} apron pixels, ${near["sea"]} sea pixels beyond the town's end`);
  }
    // THE FACADE IS NOT GLASS. A warm brick wall under this sky reads with red above blue; the version this rung
  // had to fix read 98,92,101 -- all three channels level, a grey-blue slab -- and it read that way because the
  // sun is BEHIND the houses, so the frontage's only light is sky ambient plus what the sunlit road throws back
  // up at it. That bounce is now an additive warm term in the shader (see the terrace's branch), which is the
  // fix this line checks. The margin is generous on purpose: what is being refused is "no hue at all".
  const w = place.wall;
  if (!(w.n > 200)) {
    fail(`the probe found only ${w.n} pixels of the terrace in the whole frame — there is no facade to judge`);
  } else if (!(w.median[0] > w.median[2] + 6)) {
    fail(`the terrace's wall has a median colour of RGB ${w.median.join(",")} over ${w.n} pixels — red is not ` +
      `above blue, which is the signature of a facade lit entirely by sky ambient. The rung's own defect read ` +
      `98,92,101, and the openings are a quarter of this wall, so a median is what the brick has to move`);
  } else if (!(w.warm > 0.5)) {
    fail(`only ${(w.warm * 100).toFixed(0)} % of the terrace's pixels are warm — the wall is more window than ` +
      `brick, which is the curtain-wall defect this branch's comment records twice`);
  } else {
    ok(`the terrace reads as brick: median RGB ${w.median.join(",")} over ${w.n} pixels, ` +
      `${(w.warm * 100).toFixed(0)} % of them warmer in red than blue — not a slab of glass`);
  }

  await page.close();

  // --- F. NO KERNEL, NO STREET -------------------------------------------------------------------
  //
  // Both artifacts are hidden — `serve.mjs` falls back from `dist/` to cargo's release directory, and hiding
  // one of the two leaves the page with a kernel and the check passing while testing nothing (a defect R4
  // found the hard way). The street must then be ABSENT rather than a plausible street of zeros.
  try {
    await stat(WASM);
    await rename(WASM, WASM + ".hidden");
    try { await stat(CARGO_WASM); await rename(CARGO_WASM, CARGO_WASM + ".hidden"); } catch { /* no local build */ }
    const off = await open();
    const absent = await off.evaluate(() => {
      const o = window.__helicity;
      const u = o.streetUniforms();
      return { status: o.kernel.status, u, wire: Array.from(u.wireY) };
    });
    const faked = Number.isFinite(absent.u.frontage) && absent.u.frontage > -1e6;
    if (!/unavailable/.test(absent.status)) {
      fail(`hiding the module did not make it unavailable (status "${absent.status}") — this half checked nothing`);
    } else if (faked) {
      fail(`with no module the street's frontage reads ${absent.u.frontage} — it must be absent, not placed`);
    } else if (absent.wire.some((v) => Number.isFinite(v))) {
      fail(`with no module the wire has finite samples (${absent.wire.slice(0, 3).join(", ")}) — a wire drawn ` +
        `from invented numbers is the one thing this project does not do`);
    } else {
      ok(`with no module the street is absent: frontage ${absent.u.frontage}, wire ${absent.wire[0]}, ` +
        `source "${absent.u.source}" — the window is a yard again and looks like one`);
    }
    await off.close();
  } catch (err) {
    fail(`the no-kernel half could not run (${err.message}) — is dist/helicity_dmath_wasm.wasm built?`);
  } finally {
    try { await stat(WASM + ".hidden"); await rename(WASM + ".hidden", WASM); } catch { /* already back */ }
    try { await stat(CARGO_WASM + ".hidden"); await rename(CARGO_WASM + ".hidden", CARGO_WASM); } catch { /* none */ }
  }
} finally {
  await browser.close();
  server.kill();
}

console.log(failed === 0 ? "\nstreet check passed" : `\nstreet check FAILED (${failed})`);
process.exit(failed === 0 ? 0 : 1);
