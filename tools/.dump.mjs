import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(),
  args:["--no-sandbox","--use-gl=swiftshader","--enable-unsafe-swiftshader"] });
const p = await b.newPage();
p.on("pageerror", e => console.log("PAGEERROR:", e.message));
p.on("console", m => { if (m.type() === "error") console.log("CONSOLE:", m.text().slice(0,300)); });
await p.setCacheEnabled(false);
await p.goto("http://127.0.0.1:8080/?bust=" + Date.now(), { waitUntil: "networkidle0" });
await new Promise(r=>setTimeout(r,1000));
await p.evaluate(() => document.getElementById("toggle").click());
await new Promise(r=>setTimeout(r,500));
const diag = await p.evaluate(() => {
  const g = window.__helicity && window.__helicity.gl;
  return { hasGl: !!g, err: g ? g.getError() : null };
});
console.log("diag", JSON.stringify(diag));
await new Promise(r=>setTimeout(r,400));
await p.screenshot({ path: ".artifacts/hideui.png" });
await b.close();
