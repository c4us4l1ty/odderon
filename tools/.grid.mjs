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
  const rows = [];
  for (let y = 50; y < 600; y += 70) {
    let row = String(y).padStart(3) + " ";
    for (let x = 40; x < 800; x += 60) {
      const r = h.pick(x, y, 800, 600);
      row += (r ? (r.id === "wall" ? "W" : r.id === "floor" ? "f" : r.id === "ceiling" ? "c" : r.id === "desk" ? "D" : r.id === "lamp" ? "L" : r.id === "fuse-box" ? "F" : r.id === "curtain" ? "K" : "?" ) : ".");
    }
    rows.push(row);
  }
  return rows.join("\n");
}));
await b.close();
