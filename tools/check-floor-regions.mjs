#!/usr/bin/env node
// Real renderer comparison. Region draws still trace scene visibility, and the
// test is not a GPU speed, antialiasing, or art-quality measurement.
import {spawn} from 'node:child_process';
import {createServer} from 'node:net';
import {resolve} from 'node:path';
import puppeteer from 'puppeteer-core';
import chromium from '@sparticuz/chromium';
import {compileFloorRegions} from '../web/floor-regions.mjs';
const lo=[-1.43,0,-1.91], hi=[1.43,2.4,1.91], wc=[0,1.46,-1.91], wh=[.95,.62];
function inside(poly, p) {
 let pos=false, neg=false;
 for(let i=0;i<poly.length;i++){const a=poly[i],b=poly[(i+1)%poly.length];const c=(b[0]-a[0])*(p[1]-a[1])-(b[1]-a[1])*(p[0]-a[0]); if(c>1e-8)pos=true;if(c< -1e-8)neg=true;}
 return !(pos&&neg);
}
let count=0;
for(const sun of [[.58,.39,-.71],[-.7,.45,-.4],[.01,.01,-.0002],[0,1,0],[0,-.5,-.8]]) {
 const opt={roomLo:lo,roomHi:hi,winC:wc,winHalf:wh,sun,sunHalfAngle:.00465};
 const regions=compileFloorRegions(opt); if(!regions?.length)throw Error('missing floor partition');
 for(let x=0;x<61;x++)for(let z=0;z<71;z++){
  const p=[lo[0]+(hi[0]-lo[0])*(x+.371)/61,lo[2]+(hi[2]-lo[2])*(z+.639)/71];
  const hits=regions.filter(r=>inside(r.points,p)); if(hits.length!==1)throw Error(`partition coverage ${hits.length}: ${p}`);
  if(hits[0].kind==='dark' && sun[2]<-1e-4){const k=(lo[2]-p[1])/sun[2], qx=p[0]+sun[0]*k,qy=lo[1]+sun[1]*k,pen=Math.max(k*Math.tan(opt.sunHalfAngle),1e-4);
   if(k>0 && Math.abs(qx-wc[0])-wh[0]<pen && Math.abs(qy-wc[1])-wh[1]<pen)throw Error('lit point classified dark');}
  count++;
 }
}
console.log(`  ok   ${count} floor samples partitioned; no potentially lit sample marked dark`);
if(compileFloorRegions({roomLo:lo,roomHi:hi,winC:wc,winHalf:wh,sun:[NaN,0,0],sunHalfAngle:.00465})!==null)throw Error('invalid input fallback');
const probe=createServer();await new Promise(r=>probe.listen(0,'127.0.0.1',r));const port=probe.address().port;await new Promise(r=>probe.close(r));
const server=spawn(process.execPath,[resolve('tools/serve.mjs'),String(port)],{stdio:'ignore'});let browser;let failed=false;
try {
 await new Promise(r=>setTimeout(r,500));
 browser=await puppeteer.launch({executablePath:await chromium.executablePath(),args:['--no-sandbox','--use-gl=swiftshader','--enable-unsafe-swiftshader'],protocolTimeout:600000});
 const page=await browser.newPage();await page.setViewport({width:400,height:250});
 page.on('pageerror',e=>{console.error('page error',e);failed=true});
 await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`,{waitUntil:'networkidle0',timeout:60000});
 await page.waitForFunction(()=>window.__helicity?.kernel?.module && __helicity.bench.framesDrawn>0,{timeout:60000});
 const r=await page.evaluate(async()=>{
  const o=__helicity; o.freezeSun(true); o.setRadianceWindow(false);
  const capture=async flag=>{const prev=o.cache.fullShades;o.setFloorRegions(flag);for(let i=0;i<900&&o.cache.fullShades<=prev;i++)await new Promise(r=>setTimeout(r,25));if(o.cache.fullShades<=prev)throw Error('shade timeout');const {gl,cache}=o, old=gl.getParameter(gl.READ_FRAMEBUFFER_BINDING),p=new Uint8Array(cache.w*cache.h*4);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,cache.fbo);gl.readPixels(0,0,cache.w,cache.h,gl.RGBA,gl.UNSIGNED_BYTE,p);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,old);if(gl.getError()!==gl.NO_ERROR)throw Error('WebGL error');return p;};
  const cases=[
   ['floor', '2026-12-03',0,'room',0,-.5,0,-.4],
   ['floor opposite', '2026-06-21',.5,'room',0,0,Math.PI,-.45],
   ['close and grazing','2026-03-20',1,'room',1,1,-2,-1],
   ['side wall','2026-12-03',.3,'room',0,.3,-Math.PI/2,0],
   ['ground floor','2026-12-03',.5,'ground',0,0,Math.PI,0],
   ['stairs','2026-12-03',0,'stairs',.7,2.55,Math.PI,0],
  ];
  for (let i=0;i<12;i++) { const t=i/11; cases.push(['walk '+i,'2026-12-03',0,'room',-.10+.42*t,-.65+1.20*t,-.65*t,-.30]); }
  const result=[];
  for(const [name,date,f,level,x,z,yaw,pitch] of cases){o.setSunOverride(Date.parse(date+'T12:00:00Z'));o.setCurtainFraction(f);o.roomState.fromK=NaN;Object.assign(o.walker,{level,x,z,yaw,pitch});const a=await capture(false),b=await capture(true);let max=0,over=0,sum=0,sample=[],bounds=[1e9,1e9,-1,-1];for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);max=Math.max(max,d);sum+=d;if(d>1){over++;const px=Math.floor(i/4)%o.cache.w,py=Math.floor(i/4/o.cache.w);bounds=[Math.min(bounds[0],px),Math.min(bounds[1],py),Math.max(bounds[2],px),Math.max(bounds[3],py)];if(sample.length<10) sample.push([Math.floor(i/4)%o.cache.w,Math.floor(i/4/o.cache.w),a[i],b[i]]);}}result.push({name,max,over,mean:sum/a.length,sample,bounds});}
  const before=o.floorRegions.compilations;o.walker.yaw+=.1;o.setCurtainFraction(.4);o.roomState.fromK=NaN;await capture(true);const after=o.floorRegions.compilations;
  o.setSunOverride(Date.parse('2026-06-21T12:00:00Z'));await capture(true);const changed=o.floorRegions.compilations;
  Object.assign(o.walker,{level:'room',x:0,z:-.5,yaw:0,pitch:-.4});o.setSunOverride(Date.parse('2026-12-03T12:00:00Z'));o.setCurtainFraction(0);o.roomState.fromK=NaN;
  o.setFloorDebug(true);const debug=await capture(true);let blue=0,orange=0;
  for(let i=0;i<debug.length;i+=4){if(debug[i]===0 && debug[i+1]===20 && debug[i+2]===245)blue++;if(debug[i]===255 && debug[i+1]===96 && debug[i+2]===0)orange++;}
  const banner=document.querySelector('#floor-banner'), btn=document.querySelector('#floor-exit');
  const visible=!banner.hidden && btn.getBoundingClientRect().height>=40;btn.click();const hidden=banner.hidden&&!o.floorRegions.debug;
  const restored=await capture(true), normal=await capture(false);let restoreMax=0;for(let i=0;i<normal.length;i++)restoreMax=Math.max(restoreMax,Math.abs(normal[i]-restored[i]));
  o.setRadianceWindow(true);const wa=await capture(false),wb=await capture(true);let combinedMax=0;for(let i=0;i<wa.length;i++)combinedMax=Math.max(combinedMax,Math.abs(wa[i]-wb[i]));o.setRadianceWindow(false);
  const kernel=o.kernel.module;o.kernel.module=null;let missingMax=0;
  try {const a=await capture(false),b=await capture(true);for(let i=0;i<a.length;i++)missingMax=Math.max(missingMax,Math.abs(a[i]-b[i]));} finally {o.kernel.module=kernel;o.setFloorRegions(false);}
  return {result,before,after,changed,blue,orange,visible,hidden,restoreMax,combinedMax,missingMax,draws:o.floorRegions.draws};
 });
 for(const c of r.result){console.log(`  ${c.over===0?'ok  ':'FAIL'} ${c.name}: max ${c.max}/255, ${c.over} channels >1, mean ${c.mean}`);if(c.over){console.log(c.bounds,c.sample);failed=true;}}
 console.log(`  ${r.before===r.after?'ok  ':'FAIL'} camera/curtain reuse floor partition; ${r.draws} region draw calls issued`);if(r.before!==r.after||!r.draws)failed=true;
 console.log(`  ${r.changed>r.after?'ok  ':'FAIL'} sun recompiles floor partition`);if(r.changed<=r.after)failed=true;
 console.log(`  ${r.blue>10&&r.orange>10?'ok  ':'FAIL'} diagnostic has blue ${r.blue} and orange ${r.orange} pixels`);if(r.blue<=10||r.orange<=10)failed=true;
 console.log(`  ${r.visible&&r.hidden&&r.restoreMax<=1?'ok  ':'FAIL'} diagnostic exit restores normal image (max ${r.restoreMax})`);if(!r.visible||!r.hidden||r.restoreMax>1)failed=true;
 console.log(`  ${r.combinedMax<=1&&r.missingMax<=1?'ok  ':'FAIL'} combined window path and missing-kernel fallback (max ${r.combinedMax}, ${r.missingMax})`);if(r.combinedMax>1||r.missingMax>1)failed=true;
} finally {if(browser)await browser.close();server.kill();}
if(failed)process.exitCode=1;
