import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(),
  args:["--no-sandbox","--use-gl=swiftshader","--enable-unsafe-swiftshader"] });
const p = await b.newPage(); await p.setViewport({width:1200,height:800}); await p.setCacheEnabled(false);
await p.goto("http://127.0.0.1:8080/?bust="+Date.now(), {waitUntil:"networkidle0"});
await new Promise(r=>setTimeout(r,3000));
await p.screenshot({path:"/tmp/rest.png"});
console.log(await p.evaluate(()=>{
  const o=window.__helicity, c=o.cache, gl=o.gl;
  const buf=new Uint8Array(c.w*c.h*4);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER,c.fbo); gl.readPixels(0,0,c.w,c.h,gl.RGBA,gl.UNSIGNED_BYTE,buf);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);
  const L=(P,i)=>0.2126*P[i]+0.7152*P[i+1]+0.0722*P[i+2];
  // floor region as check-room samples: bottom 28 %, whole width
  let n=0,s=0; for(let y=Math.floor(c.h*0.72);y<c.h;y+=2)for(let x=0;x<c.w;x+=2){const i=((c.h-1-y)*c.w+x)*4;n++;s+=L(buf,i);}
  return JSON.stringify({cache:[c.w,c.h], floorMean:(s/n).toFixed(1)});
}));
await b.close();
