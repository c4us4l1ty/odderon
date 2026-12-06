import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(),
  args:["--no-sandbox","--use-gl=swiftshader","--enable-unsafe-swiftshader"] });
const p = await b.newPage();
await p.setViewport({ width: 800, height: 600 });
await p.goto("http://127.0.0.1:8080/", { waitUntil: "networkidle0" });
await new Promise(r=>setTimeout(r,1200));
console.log(await p.evaluate(() => {
  const h = window.__helicity;
  const pts = { p1: [630, 345], p2: [650, 370], p3: [670, 345], p4: [620, 350], p5: [600, 330], p6: [660, 320], p7: [680, 360] };
  const out = {};
  for (const [k, [x, y]] of Object.entries(pts)) {
    try { out[k] = h.pick(x, y, 800, 600); } catch (e) { out[k] = "ERR " + e.message; }
  }
  return JSON.stringify(out, null, 1);
}));
await b.close();
