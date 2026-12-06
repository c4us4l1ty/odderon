import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(),
  args:["--no-sandbox","--use-gl=swiftshader","--enable-unsafe-swiftshader"] });
const p = await b.newPage();
await p.setViewport({ width: 800, height: 600 });
await p.goto("http://127.0.0.1:8080/", { waitUntil: "networkidle0" });
await new Promise(r=>setTimeout(r,1500));
// count actual shades over 2 s of holding W, and sample the eye
const res = await p.evaluate(async () => {
  const h = window.__helicity;
  const t0 = performance.now();
  const base = h.cache.fullShades ?? 0;
  window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyW" }));
  const samples = [];
  const eyeAt = () => ({ x: +h.walker.x.toFixed(3), z: +h.walker.z.toFixed(3) });
  const start = eyeAt();
  for (let i = 0; i < 12; i++) {
    await new Promise(r => setTimeout(r, 200));
    samples.push({ ms: Math.round(performance.now() - t0), ...eyeAt(), shades: (h.cache.fullShades ?? 0) - base });
  }
  window.dispatchEvent(new KeyboardEvent("keyup", { code: "KeyW" }));
  const end = eyeAt();
  const dist = Math.hypot(end.x - start.x, end.z - start.z);
  const secs = (performance.now() - t0) / 1000;
  return { start, end, dist: +dist.toFixed(3), secs: +secs.toFixed(2), mps: +(dist/secs).toFixed(2), samples };
});
console.log(JSON.stringify(res, null, 1));
await b.close();
