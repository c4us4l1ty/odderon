import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
import { readFileSync } from "node:fs";
const b64 = readFileSync(process.argv[2]).toString("base64");
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(), args: ["--no-sandbox"] });
const p = await b.newPage();
console.log(await p.evaluate(async (b64) => {
  const img = new Image(); img.src = "data:image/png;base64," + b64; await img.decode();
  const c = document.createElement("canvas"); c.width = img.width; c.height = img.height;
  const x = c.getContext("2d"); x.drawImage(img, 0, 0);
  const d = x.getImageData(0, 0, c.width, c.height).data;
  const pts = [[575,325],[600,330],[600,345],[620,340],[600,315],[570,310],[610,355],[560,318]];
  return pts.map(([px,py]) => { const i=(py*c.width+px)*4; return px+","+py+" = "+d[i]+","+d[i+1]+","+d[i+2]; }).join("\n");
}, b64));
await b.close();
