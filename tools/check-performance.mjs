#!/usr/bin/env node
// Work-count and scheduling regressions, not a hardware GPU benchmark.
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
const check = (ok, msg) => { console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${msg}`); if (!ok) errors.push(msg); };
let browser;
try {
  await new Promise(r => setTimeout(r, 500));
  browser = await puppeteer.launch({ executablePath: await chromium.executablePath(), args: ['--no-sandbox', '--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage();
  await page.setViewport({ width: 200, height: 300, deviceScaleFactor: 1 });
  page.on('pageerror', e => errors.push(`page error: ${e}`));
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`, { waitUntil: 'networkidle0', timeout: 60000 });
  await page.waitForFunction(() => window.__helicity?.kernel?.module && __helicity.bench.framesDrawn > 0, { timeout: 60000 });
  const result = await page.evaluate(async () => {
    const o = __helicity, real = o.kernel.module, calls = {}, wrapped = {};
    for (const [name, fn] of Object.entries(real)) wrapped[name] = typeof fn === 'function'
      ? (...args) => { calls[name] = (calls[name] || 0) + 1; return fn(...args); } : fn;
    const count = name => calls[name] || 0;
    const frame = async (move = true) => {
      const before = o.bench.framesDrawn;
      if (move) o.walker.yaw += 0.01;
      o.requestFrame();
      for (let i = 0; i < 400 && o.bench.framesDrawn === before; i++) await new Promise(r => setTimeout(r, 10));
      if (o.bench.framesDrawn === before) throw Error('timed out waiting for frame');
    };
    try {
      o.freezeSun(true);
      o.kernel.module = wrapped;
      await frame();
      let x = count('rocket_state_x');
      await frame();
      const steady = count('rocket_state_x') - x;
      x = count('rocket_state_x');
      o.rocketParams.elevationDeg += 1;
      await frame(false);
      const changed = count('rocket_state_x') - x;
      o.ghostState.enabled = true;
      await frame();
      x = count('ghost_state_x');
      await frame();
      const ghostSteady = count('ghost_state_x') - x;
      x = count('ghost_state_x');
      o.ghostState.value += 0.1;
      await frame(false);
      const ghostChanged = count('ghost_state_x') - x;
      const r = o.rocketReadings();
      const dur = Number.isFinite(r.impactTimeS) ? r.impactTimeS : 2 * r.timeToApogeeS;
      const a = o.advanceRocket(6000), b = o.advanceRocket(6000), expected = o.rocketPosition(dur / 2);
      const clockOK = a && b && expected && a.every((v, i) => Math.abs(v - b[i]) < 1e-9 && Math.abs(v - expected[i]) < 1e-9);
      o.kernel.module = null;
      const missing = o.advanceRocket(6000) === null;
      return { steady, changed, ghostSteady, ghostChanged, clockOK, missing };
    } finally { o.kernel.module = real; }
  });
  check(result.steady <= 2, `unchanged flight: ${result.steady} rocket X propagations on another moving frame (not 29)`);
  check(result.changed >= 28, `editing launch recomputes path without camera movement (${result.changed} X propagations)`);
  check(result.ghostSteady <= 2, `unchanged ghost avoids path resampling (${result.ghostSteady} X propagations)`);
  check(result.ghostChanged >= 28, `editing ghost recomputes path (${result.ghostChanged} X propagations)`);
  check(result.clockOK, 'rocket clock depends on elapsed wall time, not number of frames');
  check(result.missing, 'missing kernel does not reuse cached flight readings');
  // A requested frame must not remain frozen if a visible tab's compositor
  // delays RAF indefinitely. The fallback should draw once and then idle.
  const fallback = await page.evaluate(async () => {
    await new Promise(r => setTimeout(r, 250));
    const o = __helicity, original = window.requestAnimationFrame;
    const before = o.bench.framesDrawn;
    window.requestAnimationFrame = () => 2147483647;
    try {
      o.requestFrame();
      await new Promise(r => setTimeout(r, 800));
      const after = o.bench.framesDrawn;
      await new Promise(r => setTimeout(r, 500));
      return { before, after, settled: o.bench.framesDrawn, pending: o.state.needsFrame };
    } finally { window.requestAnimationFrame = original; }
  });
  check(fallback.after===fallback.before+1 && fallback.settled===fallback.after && !fallback.pending,
    `stalled RAF falls back to one frame and idles (${fallback.before} -> ${fallback.after} -> ${fallback.settled})`);
  // The transition must advance, but should not spin at RAF speed when left alone.
  await page.evaluate(() => { __helicity.setCurtain(1); });
  await new Promise(r => setTimeout(r, 250));
  const first = await page.evaluate(() => ({ n: __helicity.bench.framesDrawn, elapsed: __helicity.roomState.elapsedS }));
  await new Promise(r => setTimeout(r, 1100));
  const last = await page.evaluate(() => ({ n: __helicity.bench.framesDrawn, elapsed: __helicity.roomState.elapsedS }));
  check(last.elapsed > first.elapsed && last.n > first.n && last.n - first.n <= 15,
    `thermal transition advances without RAF spin (${last.n - first.n} frames in 1.1 s)`);
} catch (e) { errors.push(String(e.stack || e)); }
finally { if (browser) await browser.close(); server.kill(); }
if (errors.length) { console.error(errors.join('\n')); process.exitCode = 1; }
else console.log('performance work-count checks passed (not a device FPS benchmark)');
