import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
import { readFileSync } from "node:fs";
const b64 = readFileSync(process.argv[2]).toString("base64");
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(), args: ["--no-sandbox"] });
const p = await b.newPage();
const out = await p.evaluate(async (b64) => {
  const img = new Image();
  img.src = "data:image/png;base64," + b64;
  await img.decode();
  const c = document.createElement("canvas");
  c.width = img.width; c.height = img.height;
  const x = c.getContext("2d");
  x.drawImage(img, 0, 0);
  const d = x.getImageData(0, 0, c.width, c.height).data;
  const W = c.width, H = c.height;
  const reg = (name, x0, x1, y0, y1) => {
    let r = 0, g = 0, bl = 0, n = 0;
    for (let py = Math.floor(y0*H); py < y1*H; py += 2)
      for (let px = Math.floor(x0*W); px < x1*W; px += 2) {
        const i = (py*W+px)*4; r += d[i]; g += d[i+1]; bl += d[i+2]; n++;
      }
    const R=r/n, G=g/n, B=bl/n;
    return `${name.padEnd(22)} RGB ${R.toFixed(0)},${G.toFixed(0)},${B.toFixed(0)}  luma ${(0.2126*R+0.7152*G+0.0722*B).toFixed(1)}`;
  };
  return [
    reg("window sky top", 0.48,0.66,0.325,0.375),
    reg("window below horiz", 0.48,0.66,0.44,0.48),
    reg("wall lit", 0.72,0.88,0.34,0.45),
    reg("wall shadow L", 0.02,0.14,0.20,0.45),
    reg("far wall up", 0.30,0.45,0.10,0.16),
    reg("wall below window", 0.20,0.32,0.55,0.66),
    reg("wall right of win", 0.72,0.86,0.30,0.36),
    reg("floor lit", 0.62,0.80,0.70,0.80),
    reg("floor shadow", 0.25,0.45,0.85,0.95),
    reg("desk face", 0.70,0.80,0.58,0.63),
    reg("ceiling", 0.55,0.75,0.02,0.08),
  ];
}, b64);
console.log(out.join("\n"));
await b.close();
