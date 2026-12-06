import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
import { readFileSync, writeFileSync } from "node:fs";
const [src, out, sx, sy, sw, sh, sc] = process.argv.slice(2);
const b64 = readFileSync(src).toString("base64");
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(), args: ["--no-sandbox"] });
const p = await b.newPage();
const d = await p.evaluate(async (b64, sx, sy, sw, sh, sc) => {
  const img = new Image(); img.src = "data:image/png;base64," + b64; await img.decode();
  const c = document.createElement("canvas"); c.width = sw*sc; c.height = sh*sc;
  const x = c.getContext("2d"); x.imageSmoothingEnabled = false;
  x.drawImage(img, sx, sy, sw, sh, 0, 0, sw*sc, sh*sc);
  return c.toDataURL("image/png").split(",")[1];
}, b64, +sx, +sy, +sw, +sh, +sc);
writeFileSync(out, Buffer.from(d, "base64"));
await b.close();
