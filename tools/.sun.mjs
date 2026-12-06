import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(),
  args:["--no-sandbox","--use-gl=swiftshader","--enable-unsafe-swiftshader"] });
const p = await b.newPage();
await p.goto('http://127.0.0.1:8080/', { waitUntil: 'networkidle2' });
await new Promise(r=>setTimeout(r,2500));
console.log(await p.evaluate(() => {
  const h = window.__helicity || {};
  const g = h.gl;
  const prog = h.renderer && h.renderer.prog ? h.renderer.prog : null;
  let sun = null;
  if (g && prog) { const U = h.renderer.U || h.renderer.uniforms; sun = g.getUniform(prog, U.sunDir); }
  return JSON.stringify({ sun, room: h.roomState && { light: h.roomState.lightFraction, temp: h.roomState.tempK } });
}));
await b.close();
