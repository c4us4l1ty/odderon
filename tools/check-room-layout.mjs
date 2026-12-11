#!/usr/bin/env node
// Exercise the actual picker and player verbs across the room's changing geometry.
import { spawn } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';
import chromium from '@sparticuz/chromium';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const port = 8247;
const server = spawn(process.execPath, [resolve(root, 'tools/serve.mjs'), String(port)], { stdio: 'ignore' });
let browser;
try {
  await new Promise(r => setTimeout(r, 900));
  browser = await puppeteer.launch({ executablePath: await chromium.executablePath(), args: ['--no-sandbox', '--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.setViewport({ width: 1000, height: 700 });
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`, { waitUntil: 'networkidle0' });
  await page.waitForFunction(() => window.__helicity?.bench?.framesDrawn > 0);
  const checks = await page.evaluate(() => {
    const o = window.__helicity, cv = document.getElementById('gl'), rect = cv.getBoundingClientRect();
    const out = [];
    const check = (ok, label) => out.push({ ok: !!ok, label });
    const pose = (x, z, yaw, pitch = 0) => Object.assign(o.walker, { x, z, yaw, pitch });
    const find = (id, predicate = () => true) => {
      for (let y = 0; y < cv.height; y += 3) for (let x = 0; x < cv.width; x += 3) {
        const h = o.pick(x, y, cv.width, cv.height);
        if (h?.id === id && predicate(h)) return [x, y];
      }
      return null;
    };
    const act = (id, predicate) => {
      const xy = find(id, predicate);
      if (!xy) return null;
      return o.activate({ clientX: rect.left + xy[0] * rect.width / cv.width, clientY: rect.top + xy[1] * rect.height / cv.height });
    };
    pose(0, -0.5, 0);
    check(o.roomObjects.futon === 'stored' && !o.visibleRoomProps().some(p => p.id === 41 || p.id === 42 || p.id === 67), 'futon starts stored and out of sight');
    check(act('futon-cabinet') === 'futon-cabinet' && o.roomObjects.cabinetOpen, 'slide cupboard open');
    check(act('folded-futon') === 'folded-futon' && o.roomObjects.futon === 'carried', 'take bedding from open cupboard');
    check(!document.getElementById('futon-carry').hidden, 'carry instruction is visible');
    // An invalid floor click must not consume the futon.
    pose(-0.8, 0.2, Math.PI / 2, -0.7);
    const invalid = act('floor', h => Math.abs(h.point[0]) > 1.0);
    check(invalid === 'floor' && o.roomObjects.futon === 'carried', 'reject placement against a wall');
    // Face the open centre and place on a clear patch; this uses a picked point, not a fabricated hit.
    pose(-0.9, 0.75, Math.PI / 2, -0.75);
    const placed = act('floor', h => h.point[0] > 0.15 && h.point[0] < 0.40 && h.point[2] > 0.45 && h.point[2] < 0.65);
    check(placed === 'floor' && o.roomObjects.futon === 'placed' && o.visibleRoomProps().some(p => p.id === 41), 'place on clear central tatami');
    check(act('bed') === 'bed' && o.roomObjects.futon === 'carried', 'pick up laid-out futon');
    pose(0, -0.5, 0);
    check(act('futon-cabinet') === 'futon-cabinet' && o.roomObjects.futon === 'stored', 'return futon to open cupboard');
    check(act('folded-futon') === 'folded-futon' && o.roomObjects.futon === 'carried', 'retrieve it again');
    check(act('futon-cabinet') === 'futon-cabinet' && o.roomObjects.futon === 'stored', 'return it again');
    check(act('futon-cabinet') === 'futon-cabinet' && !o.roomObjects.cabinetOpen, 'close cupboard');
    check(act('storage') === 'storage' && o.roomObjects.storageOpen, 'storage slides open');
    check(act('storage') === 'storage' && !o.roomObjects.storageOpen, 'storage slides shut');
    pose(0, 0, Math.PI, -0.3);
    check(act('low-table') === 'low-table' && o.roomObjects.tableDrawer, 'table drawer opens');
    check(act('table-drawer') === 'table-drawer' && !o.roomObjects.tableDrawer, 'table drawer closes');
    pose(0.5, 0.55, Math.PI, -0.9);
    check(act('chair') === 'chair' && o.roomObjects.chairPulled, 'chair pulls out');
    check(act('chair') === 'chair' && !o.roomObjects.chairPulled, 'chair returns');
    pose(0.3, -0.5, Math.PI, -0.2);
    check(act('trash-lid') === 'trash-lid' && o.roomObjects.trashOpen, 'wastebasket opens');
    check((act('trash-lid') || act('trash')) && !o.roomObjects.trashOpen, 'wastebasket closes');
    pose(0, 0, -Math.PI / 2, -0.2);
    check(act('room-door') === 'room-door' && o.roomObjects.doorOpen, 'room door slides open');
    check(act('room-door') === 'room-door' && !o.roomObjects.doorOpen, 'room door slides closed');
    pose(0, -0.3, Math.PI / 2, -0.3);
    check(act('tansu') === 'tansu' && o.roomObjects.tansuDrawer, 'tansu drawer opens');
    check((act('tansu-drawer') || act('tansu')) && !o.roomObjects.tansuDrawer, 'tansu drawer closes');
    pose(0, 0.7, Math.PI);
    const old = o.visibleRoomProps().find(p => p.id === 70).c[0];
    check(act('window-sash') === 'window-sash' && o.roomObjects.windowSlide === 1 && o.visibleRoomProps().find(p => p.id === 70).c[0] !== old, 'window sash moves through the physical frame');
    check(act('window-sash') === 'window-sash' && o.roomObjects.windowSlide === 0, 'window sash slides back');
    return out;
  });
  // Exercise a real proportional mouse drag on the drawn sash, not just the click verb.
  const sashPoint = await page.evaluate(() => {
    const o = window.__helicity, cv = document.getElementById('gl'), r = cv.getBoundingClientRect();
    Object.assign(o.walker, { x: 0, z: 0.7, yaw: Math.PI, pitch: 0 });
    o.invalidate(); o.requestFrame();
    for (let y = 10; y < cv.height - 10; y += 2) for (let x = 10; x < cv.width - 10; x += 2) {
      if (o.pick(x, y, cv.width, cv.height)?.id === 'window-sash') return { x: r.left + x * r.width / cv.width, y: r.top + y * r.height / cv.height };
    }
    return null;
  });
  if (sashPoint) {
    await page.mouse.move(sashPoint.x, sashPoint.y);
    await page.mouse.down();
    await page.mouse.move(sashPoint.x - 100, sashPoint.y, { steps: 5 });
    await page.mouse.up();
  }
  checks.push({ ok: sashPoint && await page.evaluate(() => __helicity.roomObjects.windowSlide > 0.1 && __helicity.roomObjects.windowSlide < 1), label: 'dragging the sash moves it proportionally' });
  for (const c of checks) console.log(`  ${c.ok ? 'ok  ' : 'FAIL'} ${c.label}`);
  for (const e of errors) console.log(`  FAIL page error: ${e}`);
  if (checks.some(c => !c.ok) || errors.length) process.exitCode = 1;
} finally {
  if (browser) await browser.close();
  server.kill();
}
