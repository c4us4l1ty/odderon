#!/usr/bin/env node
// Compare the opt-in in-game aperture path with the existing shader, not with
// the CPU toy. This is a visual-equivalence test, not a hardware benchmark.
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';
import chromium from '@sparticuz/chromium';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const probe=createServer();await new Promise(r=>probe.listen(0,'127.0.0.1',r));const port=probe.address().port;await new Promise(r=>probe.close(r));
const server=spawn(process.execPath,[resolve(root,'tools/serve.mjs'),String(port)],{stdio:'ignore'});
let browser;const errors=[];const check=(ok,msg)=>{console.log(`  ${ok?'ok  ':'FAIL'} ${msg}`);if(!ok)errors.push(msg);};
try {
 await new Promise(r=>setTimeout(r,500));
 browser=await puppeteer.launch({executablePath:await chromium.executablePath(),args:['--no-sandbox','--use-gl=swiftshader','--enable-unsafe-swiftshader']});
 const page=await browser.newPage();await page.setViewport({width:400,height:250});
 page.on('pageerror',e=>errors.push(`page error: ${e.message}`));
 await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`,{waitUntil:'networkidle0',timeout:60000});
 await page.waitForFunction(()=>window.__helicity?.kernel?.module && __helicity.bench.framesDrawn>0,{timeout:60000});
 const checks=await page.evaluate(async()=>{
  const o=__helicity, results=[];
  // Freeze the thermal trajectory so sequential A/B captures represent the
  // same optical state instead of a room warming between screenshots.
  o.freezeSun(true);
  const capture=async(enabled)=>{
    const before=o.cache.fullShades;
    o.setRadianceWindow(enabled);
    for(let i=0;i<600 && o.cache.fullShades<=before;i++)await new Promise(r=>setTimeout(r,25));
    if(o.cache.fullShades<=before)throw Error('timed out waiting for full shade');
    const {gl,cache}=o, old=gl.getParameter(gl.READ_FRAMEBUFFER_BINDING), pixels=new Uint8Array(cache.w*cache.h*4);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER,cache.fbo);gl.readPixels(0,0,cache.w,cache.h,gl.RGBA,gl.UNSIGNED_BYTE,pixels);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,old);
    const err=gl.getError();if(err!==gl.NO_ERROR)throw Error('WebGL error '+err);
    return pixels;
  };
  const cases=[
   {name:'open, sunlit floor',sun:'2026-12-03T12:00:00Z',f:0,level:'room',x:0,z:-.5,yaw:0,pitch:-.4},
   {name:'half curtain and floor',sun:'2026-06-21T12:00:00Z',f:.5,level:'room',x:0,z:0,yaw:Math.PI,pitch:-.45},
   {name:'closed curtain and side wall',sun:'2026-03-20T12:00:00Z',f:1,level:'room',x:.2,z:.25,yaw:Math.PI/2,pitch:0},
   {name:'partial curtain and side wall',sun:'2026-12-03T12:00:00Z',f:.3,level:'room',x:0,z:.3,yaw:-Math.PI/2,pitch:0},
   {name:'ground floor fallback',sun:'2026-12-03T12:00:00Z',f:.5,level:'ground',x:0,z:0,yaw:Math.PI,pitch:0},
   {name:'stairs and exterior',sun:'2026-12-03T12:00:00Z',f:0,level:'stairs',x:.7,z:2.55,yaw:Math.PI,pitch:0},
  ];
  for(const c of cases){
    o.setSunOverride(Date.parse(c.sun));o.setCurtainFraction(c.f);o.roomState.fromK=NaN;
    Object.assign(o.walker,{level:c.level,x:c.x,z:c.z,yaw:c.yaw,pitch:c.pitch});
    const a=await capture(false),b=await capture(true);let max=0,over=0,sum=0;
    for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);max=Math.max(max,d);sum+=d;if(d>1)over++;}
    results.push({name:c.name,max,over,mean:sum/a.length});
  }
  // Same sun: camera and cloth have no effect on the compiled ray coefficients.
  o.setSunOverride(Date.parse('2026-12-03T12:00:00Z'));await capture(true);
  const first=o.radianceWindow.compilations;
  o.walker.yaw+=.2;o.setCurtainFraction(.73);o.roomState.fromK=NaN;await capture(true);
  const second=o.radianceWindow.compilations;
  o.setSunOverride(Date.parse('2026-06-21T12:00:00Z'));await capture(true);
  const third=o.radianceWindow.compilations;
  // Diagnostic must visibly render the transmission mask and be reversible.
  Object.assign(o.walker,{level:'room',x:0,z:-.5,yaw:0,pitch:-.4});
  o.setSunOverride(Date.parse('2026-12-03T12:00:00Z'));o.setCurtainFraction(0);o.roomState.fromK=NaN;
  const normal=await capture(true);
  document.querySelector('#rtr-debug').click();
  const debug=await capture(true);
  let changed=0, lit=0, shaded=0;
  for(let i=0;i<normal.length;i++)if(Math.abs(normal[i]-debug[i])>8)changed++;
  for(let i=0;i<debug.length;i+=4) {
    if(debug[i]>debug[i+2]*1.5 && debug[i]>80)lit++;
    if(debug[i+2]>debug[i]*1.5)shaded++;
  }
  const banner=document.querySelector('#rtr-banner'), exit=document.querySelector('#rtr-exit');
  const rect=banner.getBoundingClientRect(), exitRect=exit.getBoundingClientRect();
  const diagnosticOn=o.radianceWindow.debug && document.querySelector('#rtr-debug').getAttribute('aria-pressed')==='true';
  const bannerVisible=!banner.hidden && getComputedStyle(banner).display!=='none' &&
    rect.left>=0 && rect.right<=innerWidth && rect.top>=0 && rect.bottom<=innerHeight && exitRect.height>=40;
  o.setCurtainFraction(1);o.roomState.fromK=NaN;
  const closed=await capture(true);let closedLit=0;
  for(let i=0;i<closed.length;i+=4)if(closed[i]>closed[i+2]*1.5 && closed[i]>80)closedLit++;
  o.setCurtainFraction(0);o.roomState.fromK=NaN;
  exit.click();
  const bannerHidden=banner.hidden && !o.radianceWindow.debug;
  const restored=await capture(true);let restoreError=0;
  for(let i=0;i<normal.length;i++)restoreError=Math.max(restoreError,Math.abs(normal[i]-restored[i]));
  const pressed=document.querySelector('#rtr-toggle').getAttribute('aria-pressed');
  document.querySelector('#rtr-toggle').click();
  const buttonOff=!o.radianceWindow.enabled && !o.radianceWindow.debug && document.querySelector('#rtr-debug').disabled && document.querySelector('#rtr-toggle').getAttribute('aria-pressed')==='false';
  // Missing kernel still preserves equivalent upper-room shading.
  const real=o.kernel.module;o.kernel.module=null;
  let missingMax=0;
  try {const a=await capture(false),b=await capture(true);for(let i=0;i<a.length;i++)missingMax=Math.max(missingMax,Math.abs(a[i]-b[i]));}
  finally{o.kernel.module=real;}
  return {results,first,second,third,pressed,buttonOff,changed,diagnosticOn,restoreError,missingMax,lit,shaded,closedLit,bannerVisible,bannerHidden};
 });
 for(const r of checks.results)check(r.over===0,`${r.name}: max ${r.max}/255, ${r.over} channels exceed 1/255`);
 check(checks.first===checks.second,'camera and curtain reuse compiled solar transform');
 check(checks.third>checks.second,'sun change recompiles solar transform');
 check(checks.pressed==='true' && checks.buttonOff,'instrument button toggles and exposes its state');
 check(checks.diagnosticOn && checks.changed>100,`diagnostic displays a distinct transmission mask (${checks.changed} channels)`);
 check(checks.lit>10 && checks.shaded>10,`diagnostic includes lit and unlit regions (${checks.lit}, ${checks.shaded} pixels)`);
 check(checks.closedLit<checks.lit,`curtain changes the transmission region (${checks.lit} -> ${checks.closedLit} lit pixels)`);
 check(checks.bannerVisible && checks.bannerHidden,'diagnostic has a visible, in-bounds return button that dismisses it');
 check(checks.restoreError<=1,'turning diagnostic off restores the experimental image');
 check(checks.missingMax<=1,`missing-kernel fallback matches (max ${checks.missingMax}/255)`);
} catch(e){errors.push(String(e.stack||e));}
finally{if(browser)await browser.close();server.kill();}
if(errors.length){console.error(errors.join('\n'));process.exitCode=1;}else console.log('experimental in-game window checks passed');
