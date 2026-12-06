import puppeteer from "puppeteer-core";
import chromium from "@sparticuz/chromium";
const b = await puppeteer.launch({ executablePath: await chromium.executablePath(),
  args:["--no-sandbox","--use-gl=swiftshader","--enable-unsafe-swiftshader"] });
const p = await b.newPage(); await p.setViewport({width:1200,height:800}); await p.setCacheEnabled(false);
await p.goto("http://127.0.0.1:8080/?bust="+Date.now(), {waitUntil:"networkidle0"});
await new Promise(r=>setTimeout(r,2600));
console.log(await p.evaluate(async ()=>{
  const o=window.__helicity, c=o.cache, gl=o.gl, cv=document.getElementById("gl");
  const buf=new Uint8Array(c.w*c.h*4);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER,c.fbo); gl.readPixels(0,0,c.w,c.h,gl.RGBA,gl.UNSIGNED_BYTE,buf);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);
  const L=(P,i)=>0.2126*P[i]+0.7152*P[i+1]+0.0722*P[i+2];
  const stat=(pred)=>{let n=0,s=0,s2=0,peak=0,warm=0,lit=0;
    for(let y=Math.floor(c.h*0.72);y<c.h;y+=2)for(let x=0;x<c.w;x+=2){
      const h=o.pick(x,y,cv.width,cv.height); if(!h||h.id!=="floor") continue;
      const i=((c.h-1-y)*c.w+x)*4; const v=L(buf,i); n++; s+=v; s2+=v*v; if(v>peak)peak=v;
      if(v>60){lit++; if(buf[i]>buf[i+2]+10)warm++;}}
    return {n, mean:+(s/n).toFixed(1), sd:+Math.sqrt(s2/n-(s/n)**2).toFixed(1), peak:+peak.toFixed(1), warmFrac:+(warm/lit).toFixed(3)};};
  return JSON.stringify({rect:stat(()=>true), picked:stat(null)});
}));
await b.close();
