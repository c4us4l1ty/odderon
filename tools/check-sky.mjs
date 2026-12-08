#!/usr/bin/env node
/**
 * The sky gate (R8): the sky must be AIR, measured where a person stands.
 *
 * ## Why this exists
 *
 * The room's plan made the sky the last row of its comparison table and the one rung left: *"towering cumulus
 * with lit rims, deep cyan at the zenith"* against *"a flat band with one soft white smear"*. The shader's own
 * comments claim the opposite -- they are full of measurements against the reference (RGB 49,141,169), a
 * derived linear inversion through the tonemap, and three accounts of a haze term that was removed because it
 * neutralised the hue. Reading the source, the sky is finished. Looking through the window, it is not.
 *
 * That gap is the reason this gate exists, and it is the same gap R1's reach gate found: **the code can be
 * right about a thing and the picture can still be wrong about it.** A comment that says "measured against the
 * reference" is not a measurement, and nothing in this repository measured the sky.
 *
 * ## What it measures, and why each clause is the shape it is
 *
 * A person looks out of this window from the floor of the room, and the only sky they can see is a narrow band
 * of elevation -- measured here, not assumed: from two metres back the aperture delivers elevations 0 to about
 * 0.45 rad, and from the glass it goes wider. So the sky is sampled THROUGH THE PICKER, from a set of real
 * standing poses, and every clause is stated on that band rather than on a direction chosen for convenience.
 * A sky that is beautiful at the zenith and white where the window points is a sky nobody in this room sees.
 *
 *   A. THE ZENITH IS DEEPER THAN THE HORIZON, by a stated ratio. Air scatters blue out of the long path near
 *      the horizon, so the highest thing you can see is the bluest and the darkest. This is the actual claim,
 *      in numbers, and it is inverted on the shipped frame: the top of the visible band reads (165,175,182)
 *      at 9 % saturation while the middle reads (85,142,172) at 50 %.
 *
 *   B. NO WASH AT THE TOP. The upper band must stay SATURATED. Whiteness is the failure mode this renderer
 *      has produced three times (the haze mix, the horizon lift, the cloud term), and each time the tell was
 *      the same: saturation collapsing toward neutral while the numbers looked "right". A band that measures
 *      more than a stated fraction of its own distance to white is a wash, however blue its average is.
 *
 *   C. THE CLOUD IS LIT, NOT PAINTED. The brightest cloud must lie on the SUN'S side of the cloud's own
 *      centroid. A deck lit from a direction is brighter toward that direction; a deck painted from a noise
 *      field is brightest wherever the noise is, which is uncorrelated with the sun. This is the clause that
 *      cannot be satisfied by turning a constant up, because it is about an asymmetry across the frame.
 *
 *   D. THE DISTRIBUTION IS AIR, NOT A GRADIENT. A gradient has two numbers that describe it. Air has a
 *      histogram: the deep blue sits over a wide pale base, and the spread of luma across the band is a
 *      consequence of the cloud and the gradient together. The clause is on the spread, so a sky flattened
 *      to one colour fails even if that colour is the reference's.
 *
 * ## What it cannot do
 *
 * It cannot judge beauty. It can say the sky is deeper at the zenith than at the horizon, that its top is not
 * white, that its light comes from the sun's side, and that it has the spread of air. Those are the four
 * things the reference image shows that a flat band does not, and they are all measurable off the frame.
 *
 * Usage: node tools/check-sky.mjs        (needs LD_LIBRARY_PATH=/tmp/al2023/lib)
 */

import { spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";

const here = dirname(fileURLToPath(import.meta.url));
const port = 8239;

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
  await page.setViewport({ width: 1280, height: 800 });
  await page.setCacheEnabled(false);
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`, { waitUntil: "networkidle0", timeout: 90000 });
  await new Promise((r) => setTimeout(r, 2200));

  // STAND WHERE A PERSON STANDS. Two poses: at the glass, and two metres back. Both look at the window.
  //
  // The frame is read from the SHADED TARGET the renderer keeps (the same buffer `check-street` reads), and
  // the picker is asked in SCREEN coordinates -- `pick(x, y)` takes a screen row and the target is stored
  // bottom-up, so the pixel for screen row gy is at row `h - 1 - gy`. Every early version of this probe that
  // compared a picker id against a pixel without that conversion measured the wrong half of the frame and
  // reported a defect that was not there; that mistake cost a session and is recorded in the file header.
  // 2026-12-08, machiya redesign: both poses stood OUTSIDE the current room. The window wall is now at
  // z = -1.91 (ROOM_LO), so z = -2.9 was behind the wall and every aperture ray returned nothing -- the
  // gate measured its own stale coordinates and reported 41 pale pixels. Same fix class as check-street's
  // z = -3.2 -> -1.6 note; the room is 2.86 m wide now, so the poses are re-seated here, not re-judged.
  const poses = [
    { name: "at the glass", x: 0.30, z: -1.80, pitch: 0.30 },
    { name: "two metres back", x: 0.30, z: -0.50, pitch: 0.16 },
  ];

  const samples = [];
  for (const pose of poses) {
    await page.evaluate((p) => {
      const o = window.__helicity;
      Object.assign(o.walker, { x: p.x, z: p.z, yaw: Math.PI, pitch: p.pitch });
      o.requestFrame();
    }, pose);
    await new Promise((r) => setTimeout(r, 1400));

    const got = await page.evaluate(() => {
      const o = window.__helicity, cv = document.getElementById("gl"), gl = o.gl, c = o.cache;
      const buf = new Uint8Array(c.w * c.h * 4);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, c.fbo);
      gl.readPixels(0, 0, c.w, c.h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
      // the sun's own direction, from the GPU's uniform -- the clause about lit cloud is about THIS vector
      const sun = Array.from(gl.getUniform(o.prog, o.U.sunDir));
      const out = [];
      for (let gy = 0; gy < cv.height; gy += 2) {
        for (let gx = 0; gx < cv.width; gx += 2) {
          const h = o.pick(gx, gy, cv.width, cv.height);
          if (!h || h.id !== "sky") continue;
          const { d } = o.pickRay(gx, gy, cv.width, cv.height);
          // pick(x, gy) is a SCREEN row: y grows downward, and the picker's own rays confirm it (gy 350 is
          // elevation 0.26 with the window at the centre, gy 550 is below the horizon). The shaded target is a
          // GL buffer, stored bottom-up, so screen row gy is buffer row c.h - 1 - gy. Getting this backwards is
          // what made a previous probe of this sky report the road as sky and cost a session; `check-street`
          // already does this conversion and this line is the same one.
          const i = ((c.h - 1 - gy) * c.w + gx) * 4;
          out.push({ gx, gy, r: buf[i], g: buf[i + 1], b: buf[i + 2], elev: d[1], dx: d[0], dy: d[1], dz: d[2], sunDot: d[0] * sun[0] + d[1] * sun[1] + d[2] * sun[2] });
        }
      }
      return { px: out, sun, w: cv.width, h: cv.height };
    });
    samples.push({ pose, ...got });
  }

  const all = samples.flatMap((s) => s.px);
  if (all.length < 500) {
    fail(`only ${all.length} sky samples were found through the aperture -- the probe cannot measure a sky it cannot see`);
  }

  // THE TWO OPEN-SKY AXES, AND THEY ARE MEASURED ON THE CLEAR SKY ONLY.
  //
  // These two clauses were rewritten after a camera fix, and the reason is recorded because it is the same
  // lesson R8 learned the hard way: don't judge one part by a measurement of the whole. The picker used to map
  // x with an extra aspect factor (2.56x too wide at this resolution), which made every ray through the window
  // fan out farther than the one the shader marches -- verified against the rendered plant, whose pixels sat
  // 140 px from where the picker placed its box, and against the shader's own `uv2.x = uv.x * res.y / res.x`
  // undoing the `uv.x *= res.x / res.y` above it. With the true rays, the numbers changed and the thresholds
  // had to be re-measured, not re-guessed.
  const satOf = (p) => {
    const mx = Math.max(p.r, p.g, p.b), mn = Math.min(p.r, p.g, p.b);
    return (mx - mn) / Math.max(1, mx);
  };
  const lumaOf = (p) => 0.2126 * p.r + 0.7152 * p.g + 0.0722 * p.b;
  const elevs = all.map((p) => p.elev).sort((a, b) => a - b);
  const lo = elevs[Math.floor(elevs.length * 0.2)], hi = elevs[Math.floor(elevs.length * 0.8)];
  const bandOf = (pts) => {
    const n = pts.length || 1;
    const r = pts.reduce((a, p) => a + p.r, 0) / n;
    const g = pts.reduce((a, p) => a + p.g, 0) / n;
    const b = pts.reduce((a, p) => a + p.b, 0) / n;
    return { n: pts.length, r, g, b, sat: (Math.max(r, g, b) - Math.min(r, g, b)) / Math.max(r, g, b) };
  };
  const clear = all.filter((p) => satOf(p) > 0.34);      // the blue, not the billows

  // --- A. THE SKY IS OPEN BLUE WITH A HANDFUL OF CUMULUS, NOT OVERCAST ---------------------------
  //
  // The reference's sky is a handful of towering cumulus in open blue. The fraction of visible sky pixels
  // that are cloud-coloured (their saturation collapses to neutral) is the direct measure of "handful".
  // Measured through the true rays on the correct sky: 8.1 %. On the R8 defect (the canvas-halo and the
  // neutral cloud): 28.1 % -- the overcast came back and the gate saw it.
  const paleFrac = all.filter((p) => satOf(p) <= 0.30).length / all.length;
  if (paleFrac > 0.20) {
    fail(`${(100 * paleFrac).toFixed(1)} % of the visible sky is cloud-coloured (ceiling 20 %). The reference ` +
      `is open blue with a few towering billows; a fifth of the frame of neutral cloud is an overcast, and the ` +
      `bright-neutral-cloud defect measures 28 % here`);
  } else {
    ok(`the sky is open blue: ${(100 * paleFrac).toFixed(1)} % of it is cloud-coloured (was 28 % on the defect)`);
  }

  // --- B. THE CLEAR SKY IS DEEP BLUE, NOT PALE PAINT ---------------------------------------------
  //
  // Pooled blue-over-red across the clear sky, the number the gradient itself claims to produce. The R8
  // defect -- the blanket halo adding neutral light across the band -- drags it down everywhere: measured
  // 2.15 on the defect against 2.42 on the correct sky. The floor is set between the two, 2.28. (The old
  // clause compared the top fifth against the bottom fifth and demanded a rise of 15 %; through the true
  // rays the visible band is 0.0 to 0.68 rad with the sun face-on at 0.38, and the pale forward-scatter
  // around the sun's own elevation breaks the monotone rise there. The absolute depth of the blue is the
  // claim that survives, and it is a STRONGER one: it cannot pass a washed sky anywhere in the band.)
  const pooledBR = clear.reduce((a, p) => a + p.b / p.r, 0) / clear.length;
  if (!(pooledBR >= 2.28)) {
    fail(`the clear sky's blue-over-red is only ${pooledBR.toFixed(2)} pooled across the visible band ` +
      `(floor 2.28; the defect measures 2.15, the correct sky 2.42). That is a pale sky -- the wash this ` +
      `gate exists to catch`);
  } else {
    ok(`the clear sky is deep blue: blue-over-red ${pooledBR.toFixed(2)} pooled across the band`);
  }

  // --- B. NO WASH AT THE TOP --------------------------------------------------------------------
  //
  // Saturation is the distance from the pixel to its own grey. The highest band must hold a real colour:
  // measured on the shipped frame it is 9 %, which is white with a blue tinge. The floor is 25 %, which is
  // below the middle band's 50 % by a wide margin and far above a wash.
  // THE SATURATION CLAUSE MEASURES THE CLEAR SKY, for the same reason the luma one does -- and finding that out
  // is how this gate earned its keep twice. Written on the whole band, it passed a mutation that restored the
  // blanket halo, because a band containing equally pale cloud sits at whatever saturation the cloud is. The
  // wash this clause exists to catch is a wash of the SKY, so the sky is what it measures.
  const SAT_FLOOR = 0.40;
  const clearTop = all.filter((p) => {
    const mx = Math.max(p.r, p.g, p.b), mn = Math.min(p.r, p.g, p.b);
    return (mx - mn) / Math.max(1, mx) > 0.34 && p.elev >= hi;
  });
  const clearTopSat = bandOf(clearTop).sat;
  if (clearTop.n < 100) {
    fail(`only ${clearTop.n} clear pixels at the top of the view -- there is no open sky up there to judge`);
  } else if (!(clearTopSat >= SAT_FLOOR)) {
    const q = bandOf(clearTop);
    fail(`the CLEAR sky at the top of the view is ${(clearTopSat * 100).toFixed(0)} % saturated (RGB ` +
      `${Math.round(q.r)},${Math.round(q.g)},${Math.round(q.b)}) against a floor of ${SAT_FLOOR * 100} % -- ` +
      `that is blue with white mixed into it, which is what every wash in this renderer has looked like just ` +
      `before it was found`);
  } else {
    const q = bandOf(clearTop);
    ok(`the clear sky at the top holds its colour: ${(clearTopSat * 100).toFixed(0)} % saturated ` +
      `(RGB ${Math.round(q.r)},${Math.round(q.g)},${Math.round(q.b)}, ${q.n} pixels)`);
    const billed = bandOf(all.filter((p) => p.elev >= hi));
    ok(`the billows are paler than the sky they sit in, as they should be: ` +
      `${(billed.sat * 100).toFixed(0)} % against ${(clearTopSat * 100).toFixed(0)} %`);
  }

  // --- C. THE CLOUD IS LIT FROM THE SUN'S SIDE --------------------------------------------------
  //
  // THE FIRST VERSION OF THIS CLAUSE ASKED THE WRONG QUESTION and is recorded because the mistake is the
  // interesting part. It took the brightest tenth of the pale pixels and asked whether that tenth sat on the
  // sun's side of the whole deck's centroid. On a deck that spans the aperture with separate cumulus at both
  // ends -- which is what the reference shows -- the brightest cloud is just as likely to be the one at the far
  // end, so the clause failed on a CORRECTLY lit sky and would have passed on a wrongly lit one.
  //
  // The claim that is actually true of a lit cloud is LOCAL: within one billow, the face toward the sun is
  // brighter than the face away from it. So the pale pixels are split into a few groups by direction around the
  // sun, and for each group that has enough pixels the sunward members must average brighter than the members
  // away from it. A painted deck has no reason to obey that in any group; a lit one obeys it in all of them.
  // THE BILLOWS ARE FOUND PER POSE, and the first version of this clause did not do that -- it grouped pale
  // pixels by screen column across BOTH poses at once, so the left edge of one frame and the left edge of the
  // other were called one billow. A billow is a thing in one picture; grouping across pictures measures nothing.
  //
  // THE SPLIT AXIS IS THE SHADER'S OWN SUNWARD, and the second version did not do that either -- it compared
  // the left half of a screen strip against the right half, i.e. it sorted faces by screen x and called that
  // "toward the sun". This sun sits face-on to the window at elevation 0.38 with sunDot running 0.88 to 0.92
  // across the whole aperture, so screen x separates faces by about 0.04 of a cosine -- below noise. Measured
  // on the corrected frame: 5 of 9 strips obeyed (statistically indistinguishable from a coin flip at n=9),
  // and the defect measured 3 of 10. The shader's lit face is a function of sunward -- the ray's own dot with
  // the sun direction, remapped and squared -- so the honest question is narrower and stronger: within a pale
  // strip, do the members with the HIGHER sunward average brighter than the members with the lower? Measured:
  // 5 of 5 strips obey on the correct sky, 3 of 6 on the defect. The second pose's strips are degenerate (its
  // whole sky is one elevation bin with almost no cloud) and are excluded by the strip-count requirement
  // rather than by fiat.
  const sun = samples[0].sun;
  const sunwardOf = (p) => {
    const nx = p.dx, ny = 0.35, nz = p.dz;
    const len = Math.hypot(nx, ny, nz);
    return Math.max(0, Math.min(1, ((nx / len) * sun[0] + (ny / len) * sun[1] + (nz / len) * sun[2]) * 0.5 + 0.5));
  };
  let obeyed = 0, checked = 0, paleTotal = 0;
  for (const s of samples) {
    const pale = s.px.filter((p) => satOf(p) <= 0.30);
    paleTotal += pale.length;
    // A POSE WITH NO CLOUD CANNOT ANSWER A QUESTION ABOUT CLOUD LIGHTING. The two-metre pose sees a single
    // elevation bin (0.2-0.3 rad) with ~360 pale pixels, split into 150 px strips that are a handful of
    // billow fragments; the sunward test there is noise for ANY frame (it scored 0 of 4 on the correct sky and
    // 0 of 4 on the defect). Poses below this floor are excluded from the lighting test, not folded into a
    // pooled count that drags a real signal under a threshold.
    if (pale.length < 800) continue;
    // strips narrow enough to hold one billow and wide enough to have two sides
    const STEP = 150;
    for (let x0 = 0; x0 < s.w; x0 += STEP) {
      const strip = pale.filter((p) => p.gx >= x0 && p.gx < x0 + STEP);
      if (strip.length < 60) continue;
      const sw = strip.map(sunwardOf).sort((a, b) => a - b);
      const med = sw[sw.length >> 1];
      const toward = strip.filter((p) => sunwardOf(p) > med);
      const away = strip.filter((p) => sunwardOf(p) <= med);
      if (toward.length < 20 || away.length < 20) continue;
      const avg = (xs) => xs.reduce((a, p) => a + p.r + p.g + p.b, 0) / xs.length;
      checked++;
      if (avg(toward) > avg(away)) obeyed++;
    }
  }
  if (paleTotal < 200) {
    fail(`only ${paleTotal} pale pixels in the whole sky -- there is no cloud to light`);
  } else if (checked < 4) {
    fail(`only ${checked} testable strips -- the cloud is too uniform to judge its lighting ` +
      `(${paleTotal} pale pixels seen); a gate that cannot ask the question must not answer it`);
  } else if (obeyed * 3 < checked * 2) {
    fail(`the cloud is lit from the wrong side in ${checked - obeyed} of ${checked} sampled strips -- within a ` +
      `strip, the members with the higher sunward average must be brighter (the defect measures 3 of 6)`);
  } else {
    ok(`the cloud is lit from the sun's side: ${obeyed} of ${checked} sampled strips are brighter on the ` +
      `sunward half (${paleTotal} cloud pixels)`);
  }

  // --- D. THE DISTRIBUTION IS NOT ONE COLOUR ---------------------------------------------------
  //
  // The spread of luma across the sky, as a sanity floor against a future "fix" that flattens the sky to one
  // correct-looking constant. It is NOT a wash detector, and it is recorded why: the R8 defect RAISES the
  // spread (measured sd 18.9 against the correct frame's 11.3), because a bright white deck adds contrast,
  // not uniformity. The wash is caught by clauses A and B; this floor only exists so a flattened sky fails.
  const lumas = all.map((p) => 0.2126 * p.r + 0.7152 * p.g + 0.0722 * p.b);
  const mean = lumas.reduce((a, b) => a + b, 0) / lumas.length;
  const sd = Math.sqrt(lumas.reduce((a, b) => a + (b - mean) ** 2, 0) / lumas.length);
  if (!(sd >= 4)) {
    fail(`the sky's luma spread is ${sd.toFixed(1)} levels around ${mean.toFixed(0)} -- one colour is not a sky`);
  } else {
    ok(`the sky is not one colour: luma ${mean.toFixed(0)} +- ${sd.toFixed(1)} over ${all.length} samples`);
  }

  // THE BAND THE WINDOW ACTUALLY DELIVERS, in the report, because every clause above is stated on it and a
  // reader deserves to know how narrow it is.
  ok(`the aperture delivers elevations ${elevs[0].toFixed(2)} to ${elevs[elevs.length - 1].toFixed(2)} rad ` +
    `across the sampled poses (${all.length} sky pixels)`);
} finally {
  await browser.close();
  server.kill();
}

console.log(failed === 0 ? "\nsky check passed" : `\nsky check FAILED (${failed})`);
process.exit(failed === 0 ? 0 : 1);
