#!/usr/bin/env node
/** Touch controls and scheduling smoke test. SwiftShader timings are not phone GPU timings. */
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';
import chromium from '@sparticuz/chromium';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const probe = createServer();
await new Promise(r => probe.listen(0, '127.0.0.1', r));
const port = probe.address().port;
await new Promise(r => probe.close(r));
const server = spawn(process.execPath, [resolve(root, 'tools/serve.mjs'), String(port)], { stdio: 'ignore' });
const errors = [];
const check = (ok, message) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${message}`); if (!ok) errors.push(message); };
const wait = ms => new Promise(r => setTimeout(r, ms));
let browser;
try {
  await wait(500);
  browser = await puppeteer.launch({ executablePath: await chromium.executablePath(),
    args: ['--no-sandbox', '--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage();
  await page.setViewport({ width: 390, height: 844, deviceScaleFactor: 3, isMobile: true, hasTouch: true });
  page.on('pageerror', e => errors.push(`page error: ${e}`));
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`, { waitUntil: 'networkidle0', timeout: 60000 });
  await page.waitForFunction(() => window.__helicity?.bench?.framesDrawn > 0, { timeout: 60000 });
  const initial = await page.evaluate(() => ({
    coarse: matchMedia('(pointer: coarse)').matches,
    scale: __helicity.state.scale, taps: __helicity.state.shadowTaps,
    w: gl.width, h: gl.height, controls: getComputedStyle(document.querySelector('#touch-controls')).display,
    menu: getComputedStyle(document.querySelector('#toggle')).pointerEvents,
  }));
  check(initial.coarse && initial.controls !== 'none' && initial.menu !== 'none', 'touch movement, use and instrument controls are visible');
  check(initial.scale === 0.5 && initial.taps === 4 && initial.w === 390 && initial.h === 844,
    `touch quality defaults to 0.5x / 4 taps, ${initial.w}x${initial.h} pixels`);

  // In portrait the shader and picker use the same aspect correction: one pixel in x and y
  // subtends the same angle near the centre rather than squeezing the whole room sideways.
  const aspect = await page.evaluate(() => {
    const { pickRay } = __helicity, w = gl.width, h = gl.height;
    const dot = (a, b) => a.reduce((n, v, i) => n + v * b[i], 0);
    const c = pickRay(w / 2, h / 2, w, h).d;
    const x = pickRay(w / 2 + 20, h / 2, w, h).d;
    const y = pickRay(w / 2, h / 2 + 20, w, h).d;
    return Math.acos(Math.min(1, dot(c, x))) / Math.acos(Math.min(1, dot(c, y)));
  });
  check(Math.abs(aspect - 1) < 0.02, `portrait view has square-pixel angular scale (${aspect.toFixed(3)})`);

  // A burst of independent requests must arm only one animation callback, not one per input.
  const scheduled = await page.evaluate(() => {
    const original = window.requestAnimationFrame;
    let count = 0;
    window.requestAnimationFrame = cb => { count++; return original(cb); };
    for (let i = 0; i < 30; i++) __helicity.requestFrame();
    window.requestAnimationFrame = original;
    return count;
  });
  check(scheduled <= 1, `30 frame requests coalesce into ${scheduled} new animation callback(s)`);

  const cdp = await page.createCDPSession();
  const center = async selector => page.$eval(selector, el => {
    const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  });
  const forward = await center('#touch-forward');
  const start = await page.evaluate(() => ({ x: __helicity.walker.x, z: __helicity.walker.z, yaw: __helicity.walker.yaw }));
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ ...forward, id: 1 }] });
  await wait(200);
  // Keep the movement finger down while a second finger looks around on the canvas.
  const finger = { x: 290, y: 300, id: 2 };
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ ...forward, id: 1 }, finger] });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ ...forward, id: 1 }, { ...finger, x: 340 }] });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [{ ...forward, id: 1 }] });
  await wait(150);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] });
  await wait(150);
  const stopped = await page.evaluate(() => ({ x: __helicity.walker.x, z: __helicity.walker.z, yaw: __helicity.walker.yaw, walking: __helicity.walker.walking }));
  await wait(250);
  const later = await page.evaluate(() => ({ x: __helicity.walker.x, z: __helicity.walker.z }));
  check(Math.hypot(stopped.x - start.x, stopped.z - start.z) > 0.05, 'holding the forward control moves the player');
  check(Math.abs(stopped.yaw - start.yaw) > 0.02, 'a second finger turns the camera while moving');
  check(!stopped.walking && Math.hypot(stopped.x - later.x, stopped.z - later.z) < 1e-6, 'touch cancellation stops movement');

  // Aim at the lamp using the same picker the USE button calls.
  const aim = await page.evaluate(() => {
    const o = __helicity, w = o.walker;
    w.x = 0; w.z = 1.0; w.yaw = Math.PI;
    for (let pitch = -0.6; pitch <= 0.6; pitch += 0.02) {
      w.pitch = pitch;
      if (o.pick(gl.width / 2, gl.height / 2, gl.width, gl.height)?.id === 'lamp') return pitch;
    }
    return null;
  });
  check(aim !== null, 'the lamp can be aimed at on the portrait viewport');
  if (aim !== null) {
    const before = await page.evaluate(() => __helicity.roomState.lampOn);
    await page.touchscreen.tap(...Object.values(await center('#touch-act')));
    const after = await page.evaluate(() => ({ lamp: __helicity.roomState.lampOn, text: document.querySelector('#game-message').textContent,
      visible: document.querySelector('#game-message').classList.contains('on') }));
    check(after.lamp !== before && after.visible && /bulb/.test(after.text), 'USE activates the aimed object and displays feedback');
    await page.touchscreen.tap(195, 422);
    check(await page.evaluate(() => __helicity.roomState.lampOn) === before,
      'tapping the object on the scene also activates it');
  }

  await page.touchscreen.tap(...Object.values(await center('#toggle')));
  const hud = await page.evaluate(() => ({ open: !document.querySelector('#hud').classList.contains('hidden'),
    controls: getComputedStyle(document.querySelector('#touch-controls')).display }));
  check(hud.open && hud.controls === 'none', 'instrument opens without touch controls covering it');
  // The cheaper preset is a default, not a locked setting.
  await page.$eval('#scales [data-scale="1"]', el => el.click());
  check(await page.evaluate(() => __helicity.state.scale === 1), 'the player can raise render quality in the instrument');
  await page.$eval('#scales [data-scale="0.35"]', el => el.click());
  const lower = await page.evaluate(() => ({ scale: __helicity.state.scale, w: gl.width, h: gl.height }));
  check(lower.scale === 0.35 && lower.w === 273 && lower.h === 591,
    `lower GPU-load setting resizes the drawing buffer (${lower.w}x${lower.h})`);
  await page.$eval('#scales [data-scale="0.5"]', el => el.click());
  // Keyboard movement must not steal letters or arrow keys from instrument inputs.
  const inputCheck = await page.evaluate(() => {
    const input = document.createElement('input'); document.querySelector('#hud').appendChild(input); input.focus();
    const e = new KeyboardEvent('keydown', { code: 'KeyW', key: 'w', bubbles: true, cancelable: true });
    input.dispatchEvent(e);
    __helicity.walker.x = 0.5;
    input.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyR', key: 'R', shiftKey: true, bubbles: true }));
    const result = { prevented: e.defaultPrevented, moving: __helicity.walker.keys.has('KeyW'), x: __helicity.walker.x };
    input.remove(); return result;
  });
  check(!inputCheck.prevented && !inputCheck.moving && inputCheck.x === 0.5,
    'typing into an instrument field neither walks nor resets the player');
  check(await page.$eval('#hud-close', el => { const r = el.getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight; }),
    'the instrument close control stays visible after scrolling');
  await page.touchscreen.tap(...Object.values(await center('#hud-close')));
  check(await page.$eval('#touch-controls', el => getComputedStyle(el).display !== 'none'), 'closing the instrument restores the controls');
  await page.touchscreen.tap(...Object.values(await center('#touch-reset')));
  check(await page.evaluate(() => __helicity.walker.x === 0.25 && __helicity.walker.z === 1.0 && !__helicity.walker.walking),
    'RESET returns the player to spawn and stops movement');

  await page.setViewport({ width: 844, height: 390, deviceScaleFactor: 3, isMobile: true, hasTouch: true });
  const landscape = await page.evaluate(() => [...document.querySelectorAll('#touch-controls button')].every(el => {
    const r = el.getBoundingClientRect();
    return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight;
  }));
  check(landscape, 'all touch controls fit in landscape orientation');

  const desktop = await browser.newPage();
  await desktop.setViewport({ width: 1000, height: 700, deviceScaleFactor: 1 });
  desktop.on('pageerror', e => errors.push(`desktop page error: ${e}`));
  await desktop.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`, { waitUntil: 'networkidle0', timeout: 60000 });
  await desktop.waitForFunction(() => window.__helicity?.bench?.framesDrawn > 0, { timeout: 60000 });
  check(await desktop.evaluate(() => __helicity.state.scale === 1 && __helicity.state.shadowTaps === 8 &&
    getComputedStyle(document.querySelector('#touch-controls')).display === 'none'),
    'desktop keeps its original quality and does not show touch controls');
  await desktop.close();
  if (errors.length) { console.error(`\nmobile check FAILED (${errors.length}): ${errors.join('; ')}`); process.exitCode = 1; }
  else console.log('\nmobile check passed');
} catch (e) {
  console.error(e); process.exitCode = 1;
} finally {
  if (browser) await browser.close();
  server.kill();
}
