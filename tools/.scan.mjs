import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
import { readFileSync } from "node:fs";
const [src, x0, y0, y1] = process.argv.slice(2);
const b64 = readFileSync(src).toString("base64");
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(), args: ["--no-sandbox"] });
const p = await b.newPage();
console.log(await p.evaluate(async (b64, x0, y0, y1) => {
  const img = new Image(); img.src = "data:image/png;base64," + b64; await img.decode();
  const c = document.createElement("canvas"); c.width = img.width; c.height = img.height;
  const x = c.getContext("2d"); x.drawImage(img, 0, 0);
  const d = x.getImageData(0, 0, c.width, c.height).data;
  const out = [];
  for (let py = +y0; py < +y1; py += 4) {
    const i = (py * c.width + +x0) * 4;
    out.push(py + ": " + d[i] + "," + d[i+1] + "," + d[i+2]);
  }
  return out.join("\n");
}, b64, +x0, +y0, +y1));
await b.close();
