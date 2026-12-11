#!/usr/bin/env node
/**
 * Can the player move, and can the pointer name what it is looking at?
 *
 * ## Why this gate exists
 *
 * `docs/INTERACTION.md` §2 records the finding that opened this work: the room was a picture with a
 * camera bolted to a tripod, `tools/check-scene.mjs` measured `picking: NONE`, and nothing was touchable.
 * Two claims replaced that, and both are measurable in a real page:
 *
 *   1. THE BODY MOVES. Holding a movement key for a known wall-clock duration moves the eye by
 *      WALK_SPEED x duration, within tolerance, and walking does not turn the head.
 *   2. THE POINTER IS CAPTURED AND ESC RELEASES IT. The platform's Pointer Lock is the only way to look
 *      past the edge of the window, and a page that captures a pointer it cannot release is a trap; both
 *      directions are measured, along with the settle window that stops the act of capturing from spinning
 *      the head, and the per-event clamp that stops a bogus delta from doing the same.
 *   3. THE POINTER NAMES THINGS. `pick()` returns a surface id the manifest already knows, for a ray aimed
 *      at the floor, at the ceiling, and at the props -- and it never returns something behind the eye.
 *
 * ## What it cannot do
 *
 * It cannot judge whether the room is *interesting*. It measures that the two mechanical claims are true,
 * which is exactly the boundary `check-scene.mjs` draws for itself: coverage and movement are provable,
 * taste is not.
 *
 * Usage:
 *   node tools/check-walk.mjs                 # starts its own server
 *   node tools/check-walk.mjs --url http://127.0.0.1:8080/
 *
 * The sandbox needs `LD_LIBRARY_PATH=/tmp/al2023/lib` and `node tools/unpack-chromium.mjs` once; see
 * tools/README.md §3. Timing here is SwiftShader, so the check measures DISTANCE, not frame rate.
 */

import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
import { spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");

const checks = [];
const ok = (m) => checks.push(["ok  ", m]);
const fail = (m) => checks.push(["FAIL", m]);

const urlArg = process.argv.indexOf("--url");
let server = null;
let baseUrl = urlArg > -1 ? process.argv[urlArg + 1] : null;

if (!baseUrl) {
  const port = 8099;
  baseUrl = `http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`;
  server = spawn(process.execPath, [resolve(here, "serve.mjs"), String(port)], { stdio: "ignore" });
  await new Promise((r) => setTimeout(r, 900));
}

const browser = await puppeteer.launch({
  executablePath: await chromium.executablePath(),
  args: ["--no-sandbox", "--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
});

try {
  const page = await browser.newPage();
  await page.setViewport({ width: 1000, height: 700 });
  await page.goto(baseUrl, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 1200));

  // --- 1. the body moves, by the distance the page claims ---
  const spawn0 = await page.evaluate(() => ({
    x: window.__helicity.walker.x,
    z: window.__helicity.walker.z,
    yaw: window.__helicity.walker.yaw,
  }));
  // the accrual clock AND the staleness source are reset together, so the hold's accrued seconds are
  // exactly what this test drove. Resetting accrued without lastApply would let the first moveBody after
  // the reset import the ENTIRE pre-hold gap (clamped to MAX_STEP_S = 1 s) as phantom accrued time while
  // the body does not move -- measured as a 2.0 s accrual against a ~1.3 s receipt window.
  await page.evaluate(() => {
    const w = window.__helicity.walker;
    w.accrued = 0;
    delete w.lastApply;
  });
  const HOLD_MS = 1000;
  await page.keyboard.down("KeyW");
  await new Promise((r) => setTimeout(r, HOLD_MS));
  await page.keyboard.up("KeyW");
  // THE DIVISOR IS THE PAGE'S, NOT THE HARNESS'S. This check used to divide by the wall-clock time
  // between keyboard.down and keyboard.up on the Node side -- which includes the CDP round trips, and on a
  // loaded machine (SwiftShader included) those add hundreds of milliseconds to the window that the BODY
  // never experiences. Measured on this tree: the body moved 1.57 m in a 1300 ms wall window because the
  // dispatch latency was charged against the walk speed, and the gate called a correct 1.55 m/s a failure.
  // The page stamps its own key receipts (walker.holdT0/holdT1); the window between them is exactly the
  // hold as the game saw it. The claim, the tolerance and the assertion are unchanged.
  const pageWindow = await page.evaluate(() => {
    const w = window.__helicity.walker;
    return (w.holdT0 && w.holdT1 && w.holdT1 > w.holdT0) ? (w.holdT1 - w.holdT0) : null;
  });
  const accrued = await page.evaluate(() => window.__helicity.walker.accrued ?? null);
  const HOLD_WALL_MS = pageWindow ?? 0;
  const ACCRUED_S = accrued;
  // The keyup handler settles the last stretch, and it runs inside the page: wait for it to be applied
  // before reading the eye, or the measurement races the fix it is measuring.
  await new Promise((r) => setTimeout(r, 250));
  const spawn1 = await page.evaluate(() => ({
    x: window.__helicity.walker.x,
    z: window.__helicity.walker.z,
    yaw: window.__helicity.walker.yaw,
  }));

  const walked = Math.hypot(spawn1.x - spawn0.x, spawn1.z - spawn0.z);
  // DISTANCE ALONE IS NOT SPEED. This check first compared the distance against a window -- 1.1 to 1.9 m
  // for a one-second hold -- and passed at 1.15 m, which is 1.15 m/s against a claim of 1.55. The window
  // was wide enough to hide a 26 % shortfall, because a wall-clock hold is not exactly one second and the
  // tolerance was sized for that uncertainty rather than for the claim. The fix is to divide by the time
  // that actually elapsed instead of assuming it: speed is the thing that was promised, so speed is what
  // gets measured.
  // A MISSING RECEIPT WINDOW IS A FAILURE WITH A NAME, NOT A SKIP. Dividing by 0 or by a guessed
  // wall time would be worse than the bug this fix replaced: it would quietly measure nothing.
  // THE DIVISOR IS THE ACCRUAL, NOT THE RECEIPT WINDOW. The receipt window counts the time between the
  // page's key handlers running -- including the SECONDS A STALLED FRAME EATS to the MAX_STEP_S clamp,
  // which is time the game deliberately does not integrate (a tab asleep must not teleport the player).
  // On this tree a >1 s shade mid-hold charged the walk with ~0.44 s it never got, and the gate failed a
  // correctly wired input. The accrual is the seconds the game actually integrated over the hold; the
  // receipt window is printed beside it so a stall is impossible to hide in the log.
  const mps = ACCRUED_S != null && ACCRUED_S > 0.05 ? walked / ACCRUED_S : NaN;
  const stallNote = pageWindow != null && ACCRUED_S != null
    ? `; page accrued ${ACCRUED_S.toFixed(2)} s of a ${(HOLD_WALL_MS / 1000).toFixed(2)} s receipt window` : "";
  if (ACCRUED_S == null) {
    fail("the page did not accrue integrated movement time (walker.accrued) -- this gate is measuring nothing; the page and the harness have drifted apart");
  } else if (mps > 1.30 && mps < 1.75) {
    ok(`holding W for ~1 s moved the body ${walked.toFixed(2)} m at ${mps.toFixed(2)} m/s in the ${ACCRUED_S.toFixed(2)} s the page integrated${stallNote} (claim 1.55)`);
  } else {
    fail(`holding W for 1 s moved the body ${walked.toFixed(2)} m at ${mps.toFixed(2)} m/s in the ${ACCRUED_S.toFixed(2)} s the page integrated${stallNote}; claim 1.55`);
  }
  if (Math.abs(spawn1.yaw - spawn0.yaw) < 1e-9) {
    ok("walking did not turn the head");
  } else {
    fail("walking changed the yaw -- moving and looking are wired to the same value");
  }

  // --- 1b. THE PICTURE MOVES, not just the body ---
  //
  // This is the check that was missing, and its absence is why a player could report "I still can't move"
  // while every test passed. `requestFrame()` re-blits the CACHED texture; the body changes uniforms, so
  // unless the cache is invalidated the picture is frozen while `walker.x` advances. Measuring `walker` is
  // therefore not measuring movement -- measuring the FRAME is.
  const shot = async () => Buffer.from(await page.screenshot({ encoding: "binary" }));
  const shotA = await shot();
  const shadesA = await page.evaluate(() => window.__helicity.render().fullShades);
  await page.keyboard.down("KeyW");
  await new Promise((r) => setTimeout(r, 700));
  await page.keyboard.up("KeyW");
  await new Promise((r) => setTimeout(r, 700));
  const shotB = await shot();
  const shadesB = await page.evaluate(() => window.__helicity.render().fullShades);

  const identical = shotA.length === shotB.length && shotA.equals(shotB);
  if (!identical) {
    ok(`walking changed the frame (${shotA.length} vs ${shotB.length} bytes)`);
  } else {
    fail("the body moved and the FRAME DID NOT -- the cache is re-blitting a stale image");
  }
  if (shadesB > shadesA) {
    ok(`walking re-shaded: fullShades ${shadesA} -> ${shadesB}`);
  } else {
    fail(`walking did not re-shade the cache (fullShades stayed ${shadesA})`);
  }

  // --- 2. the body is bounded by the room ---
  await page.evaluate(() => {
    window.__helicity.walker.x = 99;
    window.__helicity.walker.z = 99;
  });
  // nudge with a key so clampWalker runs through the normal path
  await page.keyboard.down("KeyD");
  await new Promise((r) => setTimeout(r, 120));
  await page.keyboard.up("KeyD");
  const bounded = await page.evaluate(() => ({
    x: window.__helicity.walker.x,
    z: window.__helicity.walker.z,
  }));
  if (bounded.x <= 1.43 && bounded.z <= 1.91) {
    ok(`a body pushed out of the room is clamped back inside (x ${bounded.x.toFixed(2)}, z ${bounded.z.toFixed(2)})`);
  } else {
    fail(`the body escaped the room: x ${bounded.x}, z ${bounded.z}`);
  }

  // --- 3. the pointer names surfaces, and only ones in front of it ---
  const aims = await page.evaluate(() => {
    const c = document.getElementById("gl");
    const W = c.width, H = c.height;
    const w = window.__helicity.walker;
    const out = {};
    const look = (yaw, pitch, x = 0.0, z = 1.45) => {
      w.yaw = yaw;
      w.pitch = pitch;
      w.x = x;
      w.z = z;
      return window.__helicity.pick(W / 2, H / 2, W, H);
    };
    out.floor = (look(Math.PI, -1.0) || { id: null }).id;
    out.ceiling = (look(Math.PI, 0.9) || { id: null }).id;
    // 2026-12-08, machiya redesign: the desk is gone; the LEFT wall of the 2nd-floor room carries the
    // breaker panel at switch height (0.71..1.19 m in z, 1.34..1.66 m in y, proud of the wall by 5 cm).
    // From mid-room a near-level ray lands on it and nowhere else; pitch -0.02 keeps the crosshair on the
    // box face whatever the exact eye height, and yaw PI + 1.45 walks the ray off the -z drift that used
    // to overshoot it. The old comment's pitch was a steep look down at the desk and cannot aim at a
    // panel at shoulder height.
    out.desk = (look(Math.PI + 1.45, -0.02, -0.35, 0.95) || { id: null }).id;
    // Retain the distance as well as the name: a named hit must actually be in front of the eye.
    out.throughWindow = look(Math.PI - 0.24, 0.06);
    return out;
  });

  if (aims.floor === "floor") ok("aiming down names the floor");
  else fail(`aiming down named ${JSON.stringify(aims.floor)}, not the floor`);

  if (aims.ceiling === "ceiling") ok("aiming up names the ceiling");
  else fail(`aiming up named ${JSON.stringify(aims.ceiling)}, not the ceiling`);

  if (aims.desk === "fuse-box") ok("aiming at the breaker panel names it");
  else fail(`aiming at the breaker panel named ${JSON.stringify(aims.desk)}`);

  // The one that matters: nothing behind the eye. The ceiling plane used to return t = -7.7 for a
  // downward ray, so the nearest hit under a floor-facing crosshair was a ceiling over the player's head.
  //
  // Sky and the condenser mounted on the outside of the window wall are valid forward hits too.
  const OUTSIDE = ["outside-ground", "street-ground", "terrace", "terrace-roof", "street-poles", "street-wire", "sky", "ac-condenser"];
  const hit = aims.throughWindow;
  if (hit === null || (OUTSIDE.includes(hit.id) && Number.isFinite(hit.t) && hit.t > 0)) {
    ok(`a ray leaving through the window names ${JSON.stringify(hit?.id ?? null)} with positive distance`);
  } else {
    fail(`a ray leaving through the window returned ${JSON.stringify(hit)} instead of a forward exterior hit`);
  }

  // --- 4. the picker agrees with the shader about where the curtain is ---
  const curtain = await page.evaluate(() => {
    const c = document.getElementById("gl");
    const W = c.width, H = c.height;
    const w = window.__helicity.walker;
    w.x = 0.9; w.z = 1.4;
    w.yaw = Math.PI; w.pitch = 0.0;          // straight at the window wall
    const open = window.__helicity.pick(W / 2, H / 2, W, H);
    window.__helicity.setCurtain(true);
    const closed = window.__helicity.pick(W / 2, H / 2, W, H);
    window.__helicity.setCurtain(false);
    return { open: open && open.id, closed: closed && closed.id };
  });
  if (curtain.open === null || OUTSIDE.includes(curtain.open) || curtain.open === "walls") {
    ok(`with the curtain open the window is a hole (picked ${JSON.stringify(curtain.open)})`);
  } else {
    fail(`with the curtain open the picker found ${JSON.stringify(curtain.open)} in the opening`);
  }
  if (curtain.closed === "curtain") {
    ok("with the curtain closed the picker finds the curtain in the opening -- the cloth is real");
  } else {
    fail(`with the curtain closed the picker found ${JSON.stringify(curtain.closed)}, not the curtain`);
  }
  // --- 5. THE POINTER IS CAPTURED, AND ESC GIVES THE CURSOR BACK ---
  //
  // A drag has three defects a player feels and cannot name: the turn stops at the window edge, you cannot
  // turn further than one screen width without lifting, and the cursor sits over the picture pointing at
  // nothing. This section measures that the platform's answer is actually in place, and -- the part that
  // matters more -- that getting INTO it and OUT of it both work, because a page that captures a pointer and
  // cannot release it is a page the player cannot leave.
  const lock = await page.evaluate(async () => {
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const gl = document.getElementById("gl");
    const w = window.__helicity.walker;
    const yaw0 = w.yaw, pitch0 = w.pitch;
    // the press that captures must not itself turn the head
    gl.dispatchEvent(new PointerEvent("pointerdown", { clientX: 500, clientY: 350, bubbles: true, pointerId: 1 }));
    await sleep(400);
    // THE PRESS IS A CLICK UNLESS THE CURSOR MOVES, and this harness presses and then goes straight to
    // captured motion. Now that the drag is armed by the PRESS rather than by a refused lock, a vertical
    // drag is armed here too -- so the mouse-up has to be in the same place as the mouse-down, or the page
    // reads the release as a drag and calls `turnBy` with the distance travelled. That produced a junk
    // -0.156 rad pitch inside a check that is not about dragging, and then a second reading of 0.000.
    // (0.400 s after the press, so it is a click, not a long press.)
    const justCaptured = { yaw: w.yaw, pitch: w.pitch, locked: document.pointerLockElement === gl };
    gl.dispatchEvent(new PointerEvent("pointerup", { clientX: 500, clientY: 350, bubbles: true, pointerId: 1 }));
    await sleep(60);
    await sleep(50);
    // a captured motion event is a delta, not a position. The lock engages asynchronously, and its own
    // settle window swallows captured motion for 90 ms after it does -- a single fixed-timing mousemove
    // lands inside that window whenever the platform is slower than the harness expects, which read as
    // "60 px of captured motion turned the head 0.000 rad" on a WORKING capture. Send the same 60 px
    // gesture again until the head has turned or the attempts run out; the reading is still one gesture.
    let turned = { yaw: w.yaw, pitch: w.pitch };
    for (let attempt = 0; attempt < 12 && Math.abs(turned.yaw - yaw0) < 1e-6; attempt++) {
      window.dispatchEvent(new MouseEvent("mousemove", { movementX: 60, movementY: 0, bubbles: true }));
      await sleep(150);
      turned = { yaw: w.yaw, pitch: w.pitch };
    }
    // an absurd synthetic delta must not be able to spin the head (a transition artefact is not a person)
    window.dispatchEvent(new MouseEvent("mousemove", { movementX: 100000, movementY: 100000, bubbles: true }));
    await sleep(80);
    const afterSpike = { yaw: w.yaw, pitch: w.pitch };
    // and Escape must release, whichever side of the boundary implements it
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true }));
    await sleep(400);
    return {
      yaw0, pitch0, justCaptured, turned, afterSpike,
      released: document.pointerLockElement !== gl,
      crosshair: getComputedStyle(document.getElementById("crosshair")).opacity,
    };
  });

  if (lock.justCaptured.locked) ok("the first press captures the pointer (Pointer Lock)");
  else fail("the first press did not capture the pointer");

  if (Math.abs(lock.justCaptured.yaw - lock.yaw0) < 1e-6 && Math.abs(lock.justCaptured.pitch - lock.pitch0) < 1e-6) {
    ok("capturing the pointer does not move the head -- no transition jump");
  } else {
    fail(`capturing the pointer turned the head by ${(lock.justCaptured.yaw - lock.yaw0).toFixed(3)} rad`);
  }

  const dyaw = lock.turned.yaw - lock.yaw0;
  if (Math.abs(dyaw) > 0.10 && Math.abs(dyaw) < 0.25) {
    ok(`captured motion turns the head: 60 px of movement = ${dyaw.toFixed(3)} rad (sensitivity 0.0026)`);
  } else {
    fail(`60 px of captured motion turned the head ${dyaw.toFixed(3)} rad; expected about -0.156`);
  }

  const spikeYaw = Math.abs(lock.afterSpike.yaw - lock.turned.yaw);
  if (spikeYaw < 0.18 && lock.afterSpike.pitch <= 0.62 + 1e-6) {
    ok(`a bogus 100,000 px delta is clamped to ${spikeYaw.toFixed(3)} rad, not obeyed`);
  } else {
    fail(`a bogus 100,000 px delta turned the head ${spikeYaw.toFixed(3)} rad -- no per-event clamp`);
  }

  if (lock.released) ok("Escape gives the cursor back");
  else fail("Escape left the pointer captured -- the player cannot leave the view");

  // --- 5b. THE DRAG FALLBACK, WHEN THE LOCK IS REFUSED RATHER THAN ABSENT ---
  //
  // `capturePointer()` returns true if the METHOD EXISTS; whether the browser granted it is only known from
  // the `pointerlockchange` event, which arrives later, or never. The page armed its drag only when that
  // call returned false, so in a frame that has the API and refuses it -- an iframe without `allow`, a
  // click without user activation, the cooldown after Escape -- the drag was never armed and the mouse did
  // NOTHING. Measured with `requestPointerLock` stubbed to a silent no-op, which is exactly what a refusal
  // looks like from the page: a 60 px drag changed the pitch by 0.000 in both directions, with no message.
  //
  // A second page, because the stub has to be installed before the page's own listeners.
  const dragPage = await browser.newPage();
  await dragPage.setViewport({ width: 760, height: 520 });
  await dragPage.setCacheEnabled(false);
  await dragPage.evaluateOnNewDocument(() => {
    Element.prototype.requestPointerLock = function () { return undefined; };   // present, and silently refused
  });
  await dragPage.goto(baseUrl, { waitUntil: "networkidle0" });
  await new Promise((r) => setTimeout(r, 1600));
  // The lock element may change before pointerlockchange is delivered, particularly when the
  // renderer stalls. Locked client coordinates must not be mistaken for a fallback drag.
  const pendingLockJump = await dragPage.evaluate(() => {
    const cv = document.getElementById("gl"), w = window.__helicity.walker;
    const before = { yaw: w.yaw, pitch: w.pitch };
    const options = { bubbles: true, pointerId: 1, pointerType: "mouse", isPrimary: true };
    cv.dispatchEvent(new PointerEvent("pointerdown", { ...options, clientX: 500, clientY: 350 }));
    // A zero-delta warp can also precede the element becoming observable.
    cv.dispatchEvent(new PointerEvent("pointermove", { ...options, clientX: 0, clientY: 0 }));
    Object.defineProperty(document, "pointerLockElement", { configurable: true, value: cv });
    try {
      cv.dispatchEvent(new PointerEvent("pointermove", { ...options, clientX: 0, clientY: 0 }));
      return Math.hypot(w.yaw - before.yaw, w.pitch - before.pitch);
    } finally {
      delete document.pointerLockElement;
      cv.dispatchEvent(new PointerEvent("pointerup", { ...options, clientX: 500, clientY: 350 }));
    }
  });
  if (pendingLockJump < 1e-9) ok("zero-delta warp and locked coordinates before pointerlockchange do not turn the head");
  else fail(`pending pointer lock caused a ${pendingLockJump.toFixed(3)} rad jump`);
  const dragLook = await dragPage.evaluate(async () => {
    const o = window.__helicity, cv = document.getElementById("gl");
    const out = { locked: !!document.pointerLockElement };
    const run = async (dy) => {
      o.walker.yaw = 2.487; o.walker.pitch = 0; o.invalidate(); o.requestFrame();
      await new Promise((r) => setTimeout(r, 500));
      const before = o.walker.pitch;
      const r = cv.getBoundingClientRect();
      const x = r.left + r.width / 2, y = r.top + r.height / 2;
      const opts = (cy) => ({ bubbles: true, clientX: x, clientY: cy, pointerId: 1, pointerType: "mouse", isPrimary: true });
      cv.dispatchEvent(new PointerEvent("pointerdown", opts(y)));
      for (let i = 1; i <= 8; i++) cv.dispatchEvent(new PointerEvent("pointermove", opts(y + dy * i / 8)));
      cv.dispatchEvent(new PointerEvent("pointerup", opts(y + dy)));
      await new Promise((r2) => setTimeout(r2, 400));
      return +(o.walker.pitch - before).toFixed(3);
    };
    out.up = await run(-60);
    out.down = await run(60);
    return out;
  });
  if (dragLook.locked) {
    fail("the stub did not prevent the pointer lock, so the fallback was not exercised");
  } else if (dragLook.up > 0.05 && dragLook.down < -0.05) {
    ok(`a refused pointer lock falls back to the drag: up ${dragLook.up} rad, down ${dragLook.down} rad`);
  } else {
    fail(`with the pointer lock refused, a 60 px drag moved the pitch by ${dragLook.up} up and ` +
      `${dragLook.down} down -- the drag fallback is not armed`);
  }
  await dragPage.close();

  // --- 6. THE FRAME TURNS WITH THE HEAD; IT DOES NOT SHEAR ---
  //
  // Reported as "when I drag the mouse vertically the whole camera moves, and it feels like a bug". It was
  // one: the view's vertical axis was the WORLD's up rather than the camera's, so the field of view deformed
  // as the head tilted instead of rotating. Measured, in degrees above and below the direction the camera is
  // actually pointing, with the bug present:
  //
  //   pitch   0 deg:  39.4 above  39.4 below
  //   pitch  17 deg:  32.2 above  46.0 below
  //   pitch  34 deg:  24.8 above  51.6 below
  //
  // A camera looking through a symmetric frustum must report the SAME angle above and below at every tilt.
  // That is the invariant this asserts, and it is a property of the projection rather than a number copied
  // from one run, which is what makes it survive a deliberate change of field of view.
  const frustum = await page.evaluate(() => {
    const o = window.__helicity, c = o.cache;
    const elev = (d) => Math.atan2(d[1], Math.hypot(d[0], d[2])) * 180 / Math.PI;
    const rows = [];
    for (const pitch of [0, 0.3, 0.6]) {
      o.walker.x = 0.3; o.walker.z = 1.9; o.walker.yaw = Math.PI; o.walker.pitch = pitch;
      const top = elev(o.pickRay(c.w / 2, 0, c.w, c.h).d);
      const mid = elev(o.pickRay(c.w / 2, c.h / 2, c.w, c.h).d);
      const bot = elev(o.pickRay(c.w / 2, c.h, c.w, c.h).d);
      rows.push({ pitch, up: top - mid, down: mid - bot });
    }
    return rows;
  });
  const worstAsym = frustum.reduce((m, r) => Math.max(m, Math.abs(r.up - r.down)), 0);
  if (worstAsym < 1.0) {
    ok(`the frustum stays symmetric as the head tilts: ${frustum.map((r) => `${r.up.toFixed(1)}/${r.down.toFixed(1)}`).join(", ")} deg above/below`);
  } else {
    fail(`the frustum SHEARS with pitch: ${frustum.map((r) => `${r.up.toFixed(1)}/${r.down.toFixed(1)}`).join(", ")} deg above/below -- ` +
      `worst asymmetry ${worstAsym.toFixed(1)} deg. The vertical axis is following something other than the head`);
  }

  // --- 6. THE LOOK IS NOT INVERTED, MEASURED ON THE PICTURE ---
  //
  // "The camera is inverted" is a report about FEEL, and the honest way to test it is not to re-read the
  // sign conventions -- that is how the bug survived. It is to turn the head by one known amount and see
  // which way the world slid. The window is the marker: it is a bright, unmistakable rectangle roughly
  // ahead of the spawn, so its centroid on the rendered frame is a direct measurement of the look.
  //
  // Two conventions cost real time here and are written down so they cannot cost it again:
  //   - `gl.readPixels` returns rows BOTTOM-UP, so the harness converts to screen coordinates before
  //     comparing. The first version did not, and reported the vertical axis as correct while it was
  //     inverted.
  //   - the harness must call the page's own `turnBy`, not re-implement its sign. The first version
  //     hard-coded `yaw -= dx * k` and went on passing after the sign had been fixed.
  const lookCheck = await page.evaluate(async () => {
    const o = window.__helicity, w = o.walker, c = o.cache, gl = o.gl;
    // THE MARKER IS THE STREET, found by the picker, not by a colour test. The first marker anchored on
    // the sky sliver between the window and the roofline, and it passed for the wrong reason: the blue
    // pixels it counted were the SLATE ROOF, which rendered blue-grey -- the marker was the defect the
    // street gate exists to refuse. When the machiya rebuild rendered the roof honestly dark the marker
    // had nothing left to name (measured 2026-12-07: 3,393 blue pixels at the spawn pose before, 0 after,
    // the roof's b-r going from +82 to -13), and the look check failed for want of a colour, not because
    // the camera was wrong. The picker does not care what the palette did: it names the terrace, the
    // ground and the far plane in every build this check runs on. Every second pixel is enough for a
    // centroid this coarse.
    const isStreet = (id) => id === "terrace" || id === "terrace-roof" || id === "street-ground" ||
      id === "street-poles" || id === "street-wire" || id === "outside-ground";
    const centroid = () => {
      let n = 0, sx = 0, sy = 0;
      for (let y = 0; y < c.h; y += 2) for (let x = 0; x < c.w; x += 2) {
        const hit = o.pick(x, y, c.w, c.h);
        const id = hit ? (hit.id === undefined ? hit : hit.id) : null;
        if (isStreet(id)) { n++; sx += x; sy += c.h - y; }
      }
      return n ? { x: sx / n, y: sy / n, n } : null;
    };
    // SET THE POSE, THEN TURN. They are separate steps and the order is load-bearing.
    //
    // The window's bright-band centroid is a poor vertical marker -- the band is clipped by the top of the
    // frame at every pose near the horizon, so its centroid barely moves in y, and a horizontal pan changes
    // which part of the band is in shot and moves it in y anyway. Two attempts to build the vertical half
    // of this check on that marker produced "0 px", then "57 px the wrong way", both of them the check's
    // fault and not the camera's. It is kept for the HORIZONTAL axis, where it is unambiguous, and the
    // vertical axis is measured by what the camera is aimed at (below), which has no convention in it.
    const pose = async (yaw, pitch) => {
      w.x = 0.30; w.z = 1.90; w.yaw = yaw; w.pitch = pitch;
      o.invalidate();
      o.requestFrame();
      o.requestFrame();
      await new Promise((r) => setTimeout(r, 600));
      return centroid();
    };
    const Y0 = Math.PI - 0.255, P0 = -0.13;
    const base = await pose(Y0, P0);
    // mouse right, exactly as the pointer handler would deliver it
    o.turnBy(60, 0); o.invalidate();
    o.requestFrame(); o.requestFrame();
    await new Promise((r) => setTimeout(r, 600));
    const right = centroid();
    // mouse up -- from the pose `base` was measured at, so the two centroids differ only by the look
    await pose(Y0, P0);
    const pitchBeforeUp = w.pitch;
    o.turnBy(0, -50);
    // A FRAME IN FLIGHT, THEN THE READBACK. `requestFrame()` is asynchronous; reading the buffer in the
    // same tick returns the PREVIOUS frame, so the previous pose's pixels were being compared against this
    // pose's and the difference measured 0 px. Waiting a fixed 600 ms after `turnBy` is not enough either:
    // it let `turnBy` run a second time on the already-clamped pitch, so the pitch read back as 0.000 --
    // which is arithmetically right (-0.130 + 0.130) and looked exactly like a broken input.
    o.requestFrame(); o.requestFrame();
    await new Promise((r) => setTimeout(r, 700));
    const up = centroid();
    const pitchAfterUp = w.pitch;
    const pitchDelta = pitchAfterUp - pitchBeforeUp;
    // WHERE THE CAMERA IS ACTUALLY AIMED, at three pitches and no input at all. This is the measurement the
    // earlier version of this check did not make, and its absence is why the vertical axis could be inverted
    // with every gate green: the centroid test above reads the WINDOW's motion, and the window's vertical
    // motion is driven by the same sign error on both sides -- the marker moved the way the check expected
    // because the check's expectation was written from the same wrong reading. Asking the picker which object
    // is at the centre of the picture cannot agree with a convention, only with the picture.
    // NOTE `c.w`, NOT `c.width`. `cache` has no `width`; passing undefined made `pick()` return null, and
    // the three aim samples all came back "wall" -- a gate reporting a camera fault that was its own.
    const aim = async (pitch) => {
      w.x = 0.30; w.z = 1.90; w.yaw = Y0; w.pitch = pitch;
      o.invalidate(); o.requestFrame(); o.requestFrame();
      await new Promise((r) => setTimeout(r, 550));
      const hit = o.pick(c.w / 2, c.h / 2, c.w, c.h);
      return hit ? hit.id : null;
    };
    const aimedUp = await aim(0.5);
    const aimedLevel = await aim(0.0);
    const aimedDown = await aim(-0.5);
    return { base, right, up, pitchAfterUp, pitchDelta, aimedUp, aimedLevel, aimedDown };
  });

  if (!lookCheck.base || !lookCheck.right || !lookCheck.up) {
    fail("the window marker was not found -- the look check cannot measure anything");
  } else {
    const dx = lookCheck.right.x - lookCheck.base.x;
    // A head turning right makes the world slide LEFT across the view. Anything else is the mirror.
    if (dx < -8) {
      ok(`mouse right turns the head right: the view slid ${Math.abs(dx).toFixed(0)} px left`);
    } else {
      fail(`mouse right moved the view ${dx.toFixed(0)} px ${dx > 0 ? "right" : "barely"} -- the horizontal look is inverted`);
    }
    const dy = lookCheck.up.y - lookCheck.base.y;
    // (kept for the record as a horizontal-only marker; see the note where `pose` is defined)
    // THE EXPECTATION WAS BACKWARDS HERE, and it certified an inverted camera for as long as it stood.
    //
    // `centroid()` reports `c.h - y`, which is a SCREEN coordinate: larger means further UP the picture.
    // Looking up raises the horizon or pushes the world DOWN the screen, so the marker's screen y must
    // FALL: a negative dy is what "looking up" looks like. This line used to call that the wrong answer and
    // require a POSITIVE dy, which is looking down -- and the page, at the time, did exactly that. A gate
    // written from a misread coordinate convention does not catch a sign error, it demands one.
    if (lookCheck.pitchDelta > 0.05) {
      ok(`mouse up raises the pitch by ${lookCheck.pitchDelta.toFixed(3)} rad: the head looks up`);
    } else {
      fail(`mouse up changed the pitch by ${lookCheck.pitchDelta.toFixed(3)} rad -- the vertical input ` +
           `is inverted`);
    }

    // THE SECOND, CONVENTION-FREE ASSERTION: what the centre of the picture is aimed at.
    const a = lookCheck;
    // THE -0.5 SAMPLE LANDS ON THE BENCH, and the measurement is the room, not the assertion: from this
    // spawn the centre ray at -0.5 rad clips the bench's front-top corner at y = 0.05, eleven centimetres
    // above the floor (measured: t = 3.27, point (1.02, 0.05, -0.88)). What this check exists to prove is the
    // sign of the pitch axis -- + must look up, - must look down -- so aimedDown is refused only the values
    // that mean "looking up", not the furniture the downward ray happens to meet first.
    if (a.aimedUp === "ceiling" && a.aimedDown !== "ceiling" && a.aimedDown !== "sky" && a.aimedDown !== null && a.aimedLevel !== "ceiling" && a.aimedLevel !== "floor") {
      ok(`pitch aims where it says: +0.5 shows the ${a.aimedUp}, 0 shows the ${a.aimedLevel}, -0.5 the ${a.aimedDown}`);
    } else {
      fail(`pitch +0.5 shows "${a.aimedUp}", 0 shows "${a.aimedLevel}", -0.5 shows "${a.aimedDown}" -- ` +
           `a positive pitch must look UP at the ceiling`);
    }
    // (the hand-to-pitch direction is asserted above, as `pitchDelta`: ABSOLUTE pitch is not the right
    // quantity, because turning 0.130 rad up from a spawn pitch of -0.133 lands on exactly zero.)
  }
} finally {
  await browser.close();
  if (server) server.kill();
}

let failed = 0;
for (const [tag, m] of checks) {
  console.log(`  ${tag} ${m}`);
  if (tag === "FAIL") failed++;
}
console.log(failed === 0 ? "\nwalk check passed" : `\nwalk check FAILED (${failed})`);
process.exit(failed === 0 ? 0 : 1);
