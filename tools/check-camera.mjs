#!/usr/bin/env node
// Verify the live shader projection, its picker, and square pixels at real viewport ratios.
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
let browser, failed = false;
try {
  await new Promise(r => setTimeout(r, 500));
  browser = await puppeteer.launch({ executablePath: await chromium.executablePath(), args: ['--no-sandbox', '--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage();
  await page.setViewport({ width: 320, height: 240 });
  page.on('pageerror', e => { failed = true; console.error('page error:', e); });
  await page.goto(`http://127.0.0.1:${port}/`, { waitUntil: 'networkidle0', timeout: 60000 });
  await page.waitForFunction(() => window.__helicity?.bench?.framesDrawn > 0, { timeout: 60000 });
  const rows = await page.evaluate(() => {
    const o = __helicity;
    // Extract the actual projection statements from the linked scene shader and execute them in
    // an isolated fragment program. This catches a picker and scene shader silently diverging.
    const sceneGL = document.getElementById('gl').getContext('webgl2');
    const source = sceneGL.getAttachedShaders(o.prog).map(s => sceneGL.getShaderSource(s)).find(s => s.includes('float lensY'));
    const prefixes = ['vec2 uv =', 'float YAW =', 'float PITCH =', 'vec3 fw =', 'vec3 up =',
      'float lensY =', 'vec2 uv2 =', 'vec3 rf =', 'vec3 cu =', 'vec3 rd ='];
    const lines = prefixes.map(p => {
      const line = source.split('\n').find(s => s.trim().startsWith(p));
      if (!line) throw Error('missing shader projection statement: ' + p);
      return line.split('//')[0];
    });
    const cv = document.createElement('canvas'), gl = cv.getContext('webgl2', { preserveDrawingBuffer: true });
    const compile = (type, src) => {
      const shader = gl.createShader(type); gl.shaderSource(shader, src); gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(shader));
      return shader;
    };
    const pr = gl.createProgram();
    gl.attachShader(pr, compile(gl.VERTEX_SHADER, `#version 300 es\nvoid main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.0-1.0,0,1);}`));
    gl.attachShader(pr, compile(gl.FRAGMENT_SHADER, `#version 300 es\nprecision highp float; uniform vec2 uRes; uniform float uYaw,uPitch; out vec4 color; void main(){${lines.join('\n')} color=vec4(rd*0.5+0.5,1);}`));
    gl.linkProgram(pr); if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(pr));
    gl.useProgram(pr);
    o.walker.yaw = 0.7; o.walker.pitch = 0.23;
    gl.uniform1f(gl.getUniformLocation(pr, 'uYaw'), o.walker.yaw);
    gl.uniform1f(gl.getUniformLocation(pr, 'uPitch'), o.walker.pitch);
    const dot = (a,b) => a.reduce((v,x,i)=>v+x*b[i],0);
    const angle = (a,b) => Math.acos(Math.max(-1,Math.min(1,dot(a,b))));
    return [[1568,833],[1920,1080],[2560,1080],[390,844],[800,800],[844,390]].map(([w,h]) => {
      cv.width=w; cv.height=h; gl.viewport(0,0,w,h); gl.useProgram(pr);
      gl.uniform2f(gl.getUniformLocation(pr, 'uRes'), w,h); gl.drawArrays(gl.TRIANGLES,0,3);
      const pixel = new Uint8Array(4);
      const points = [[Math.floor(w/2),Math.floor(h/2)],[Math.floor(w*.2),Math.floor(h*.25)],[Math.floor(w*.8),Math.floor(h*.7)]];
      let maxError = 0;
      for (const [x,y] of points) {
        gl.readPixels(x,y,1,1,gl.RGBA,gl.UNSIGNED_BYTE,pixel);
        const shaderRay = [...pixel.slice(0,3)].map(v => v / 255 * 2 - 1);
        const pick = o.pickRay(x+0.5,h-y-0.5,w,h).d;
        maxError = Math.max(maxError,...pick.map((v,i)=>Math.abs(v-shaderRay[i])));
      }
      const centre = o.pickRay(w/2,h/2,w,h).d;
      const dx = o.pickRay(w/2+20,h/2,w,h).d;
      const dy = o.pickRay(w/2,h/2+20,w,h).d;
      return {w,h,ratio:angle(centre,dx)/angle(centre,dy),maxError};
    });
  });
  for (const r of rows) {
    const ok = Math.abs(r.ratio-1) < .001 && r.maxError < .006;
    console.log(`  ${ok?'ok  ':'FAIL'} ${r.w}x${r.h}: angular x/y ${r.ratio.toFixed(4)}, shader/picker max error ${r.maxError.toFixed(4)}`);
    if (!ok) failed = true;
  }
} catch (e) { failed = true; console.error(e.stack || e); }
finally { if (browser) await browser.close(); server.kill(); }
if (failed) process.exitCode = 1; else console.log('camera projection checks passed');
