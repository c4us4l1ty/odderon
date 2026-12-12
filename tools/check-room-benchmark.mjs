#!/usr/bin/env node
// End-to-end smoke test of the actual benchmark page and downloadable report.
// Quick mode is explicitly not a device benchmark.
import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import { mkdtemp, readFile, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';
import chromium from '@sparticuz/chromium';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const full=process.argv.includes('--full'), floor=process.argv.includes('--floor'), mask=process.argv.includes('--mask'), steps=full?12:3, captures=full?12:2;
const probe=createServer();await new Promise(r=>probe.listen(0,'127.0.0.1',r));const port=probe.address().port;await new Promise(r=>probe.close(r));
const server=spawn(process.execPath,[resolve(root,'tools/serve.mjs'),String(port)],{stdio:'ignore'});
const dir=await mkdtemp(join(tmpdir(),'helicity-report-'));const errors=[];
const check=(ok,msg)=>{console.log(`  ${ok?'ok  ':'FAIL'} ${msg}`);if(!ok)errors.push(msg);};
let browser;
try {
 await new Promise(r=>setTimeout(r,500));
 browser=await puppeteer.launch({executablePath:await chromium.executablePath(),args:['--no-sandbox','--use-gl=swiftshader','--enable-unsafe-swiftshader'],protocolTimeout:full?600000:120000});
 const page=await browser.newPage();await page.setViewport({width:360,height:240});
 page.on('pageerror',e=>errors.push('page error: '+e.message));
 const cdp=await page.createCDPSession();await cdp.send('Page.setDownloadBehavior',{behavior:'allow',downloadPath:dir});
 await page.goto(`http://127.0.0.1:${port}/room-benchmark.html${full?'':'?quick=1'}`,{waitUntil:'networkidle0',timeout:60000});
 await page.waitForFunction(()=>window.__roomBenchmark && !document.querySelector('#run').disabled && document.querySelector('iframe').contentWindow.__helicity?.kernel?.module,{timeout:60000});
 check(full || (await page.$eval('#progress',e=>e.textContent)).includes('not a device benchmark'),'quick mode is clearly labelled');
 if(floor || mask) await page.select('#experiment',mask?'mask':'floor');
 await page.click('#run');
 await page.waitForFunction(()=>window.__roomBenchmark.result && !window.__roomBenchmark.running,{timeout:600000,polling:300});
 const r=await page.evaluate(()=>{const r=__roomBenchmark.result;return {complete:r.complete,error:r.error,path:r.method.experimentalPath,quick:r.method.quickMode,maskSamples:r.maskSamples,passes:r.passes.map(p=>({phase:p.phase,pass:p.pass,n:p.measurements.length,work:p.measurements.map(m=>m.floorRegionWork)})),captures:r.captures.map(c=>({phase:c.phase,mode:c.mode,png:c.png.slice(0,22)})),references:r.references.map(({png,...m})=>({...m,png:png?.slice(0,22)})),comparisons:r.imageComparisons,repeat:r.staticRepeat,staticSeries:r.staticSeries,gpu:r.gpu,canvas:r.metadata.canvas};});
 check(r.complete,`run completes (${r.error||'no error'})`);
 check(r.path===(mask?'mask':floor?'floor':'window'),'selected experimental path is recorded in report');
 check(r.quick===!full && r.passes.length===9 && r.passes.every(p=>p.n===steps),'three scenarios and repeated baseline plus experiment have real samples');
 if(floor || mask) check(r.passes.filter(p=>p.pass==='experimental').every(p=>p.work.every(w=>w && w.drawCalls>1 && w.triangles>0 && w.uploadedBytes>0)),'floor benchmark records extra draws, triangles and upload bytes');
 if(mask) check(r.passes.filter(p=>p.pass==='experimental').every(p=>p.work.every(w=>w.strategy==='mask' && w.maskNominalBytes===r.canvas.width*r.canvas.height)),'experimental frames use the mask and report its nominal R8 bytes');
 if(mask) check(r.maskSamples.length===3 && r.maskSamples.every(m=>m.interiorFloorPixels>0 && m.boundaryFloorPixels>0),'untimed mask samples count interior and boundary pixels');
 check(r.captures.length===6*captures && r.captures.every(c=>c.png==='data:image/png;base64,'),'all three scenarios capture both renderers as PNGs');
 check(r.comparisons.length===3*captures && r.comparisons.every(c=>Number.isFinite(c.meanAbsolute8bit)),'paired visual differences are recorded');
 if(floor || mask) check(r.comparisons.every(c=>c.channelsOverOne===0),'sampled standard and floor captures differ by at most 1/255');
 check(r.repeat && Number.isFinite(r.repeat.meanAbsolute8bit) && r.staticSeries.length===(full?7:1),'stationary repeatability result is recorded');
 check(r.gpu && typeof r.gpu.supported==='boolean' && Array.isArray(r.gpu.samples) && r.gpu.byPass.length===9,'GPU samples or unavailable status are recorded honestly');
 check(r.canvas.width>0 && r.canvas.height>0,'actual game resolution is recorded');
 check(r.references.length===3 && r.references.every(x=>x.png==='data:image/png;base64,' && x.renderWidth===2*r.canvas.width && x.renderHeight===2*r.canvas.height && x.targetWidth===r.canvas.width && x.targetHeight===r.canvas.height),'three actual 2x references record render and target dimensions');
 const restored=await page.evaluate(()=>{const o=document.querySelector('iframe').contentWindow.__helicity;return {w:o.cache.w,h:o.cache.h,drawW:o.gl.drawingBufferWidth,drawH:o.gl.drawingBufferHeight,active:o.roomBenchmarkGpu.active};});
 check(restored.w===r.canvas.width && restored.h===r.canvas.height && restored.drawW===r.canvas.width && restored.drawH===r.canvas.height && !restored.active,'reference restores target buffer and leaves GPU timing stopped');
 await page.$eval('#frame',(e,i)=>{e.value=String(i);e.dispatchEvent(new Event('input'));},r.references[0].index);
 check(await page.$eval('#reference-figure',e=>!e.hidden),'reference shown at matching frame');
 check(await page.$eval('#review',e=>getComputedStyle(e).display!=='none'),'side-by-side visual review is visible');
 await page.click('#download');
 let content=null;
 for(let i=0;i<100;i++){try{content=await readFile(join(dir,'helicity-room-report.json'),'utf8');break;}catch{await new Promise(r=>setTimeout(r,100));}}
 check(!!content,'report downloads locally as JSON');
 if(content){
   const saved=JSON.parse(content);check(saved.complete && saved.captures.length===6*captures && saved.method.quickMode===!full,'downloaded JSON contains captures and measurement provenance');
   check(saved.references.some(ref=>ref.png!==saved.captures.find(c=>c.phase===ref.phase&&c.mode==='standard'&&c.index===ref.index)?.png),'reference includes independently rendered image content');
   const summary=await page.$eval('#summary',e=>e.value);
   check(summary.includes('GPU timer:') && summary.includes('A/B walk:') && summary.includes('Stationary repeat:') && !summary.includes('data:image/'),'compact text contains metrics and no embedded images');
   await page.click('#copy-summary');
   check((await page.$eval('#copy-status',e=>e.textContent)).length>0,'copy control confirms copy or gives a manual fallback');
   await page.click('#download-summary');
   let compact=null;for(let i=0;i<100;i++){try{compact=await readFile(join(dir,'helicity-room-summary.json'),'utf8');break;}catch{await new Promise(r=>setTimeout(r,100));}}
   check(!!compact && !compact.includes('data:image/') && JSON.parse(compact).references.length===3 && JSON.parse(compact).captureIndex.length===6*captures && JSON.parse(compact).passes.length===9,'small JSON retains measurements and capture metadata without images');
   await page.click('#download-pair');
   let png=null;for(let i=0;i<100;i++){try{png=await readFile(join(dir,`helicity-walk-${r.references[0].index}-comparison.png`));break;}catch{await new Promise(r=>setTimeout(r,100));}}
   check(!!png && png.subarray(0,8).equals(Buffer.from([137,80,78,71,13,10,26,10])) && png.readUInt32BE(16)===r.references[0].width*3,'matching frame exports all three images as PNG');
   if(png){
     const integrity=await page.evaluate(async encoded=>{
       const r=__roomBenchmark.result,ref=r.references.find(x=>x.phase==='walk'&&x.png),i=ref.index;
       const a=r.captures.find(x=>x.phase==='walk'&&x.mode==='standard'&&x.index===i);
       const b=r.captures.find(x=>x.phase==='walk'&&x.mode==='experimental'&&x.index===i);
       const get=async src=>{const im=new Image();im.src=src;await im.decode();const c=document.createElement('canvas');c.width=im.naturalWidth;c.height=im.naturalHeight;const ctx=c.getContext('2d');ctx.drawImage(im,0,0);return ctx;};
       const [pair,ac,bc,rc]=await Promise.all([get('data:image/png;base64,'+encoded),get(a.png),get(b.png),get(ref.png)]);
       const w=a.width,h=a.height,bytes=ctx=>ctx.getImageData(0,0,w,h).data;
       const diff=(a,b)=>{let sum=0,max=0,over=0,n=0;for(let j=0;j<a.length;j++){if(j%4===3)continue;const d=Math.abs(a[j]-b[j]);sum+=d;max=Math.max(max,d);over+=Number(d>1);n++;}return {mean:sum/n,max,over,n};};
       const ap=bytes(ac),bp=bytes(bc),rp=bytes(rc);
       const panels=[ap,bp,rp].map((p,j)=>diff(p,pair.getImageData(j*w,36,w,h).data));
       const comparison=diff(ap,bp),reported=r.imageComparisons.find(x=>x.phase==='walk'&&x.index===i);
       return {panels,comparison,reported};
     },png.toString('base64'));
     check(integrity.panels.every(x=>x.max===0),'exported three-panel PNG matches the captured PNG pixels exactly');
     check(integrity.comparison.max===integrity.reported.max8bit && integrity.comparison.over===integrity.reported.channelsOverOne && Math.abs(integrity.comparison.mean-integrity.reported.meanAbsolute8bit)<1e-10,'decoded original PNG comparison matches benchmark pixel metrics');
   }
   const recent=join(dir,'recent-report.json');await writeFile(recent,content);
   const recentInput=await page.$('#load-report');await recentInput.uploadFile(recent);
   await page.waitForFunction(()=>document.querySelector('#progress').textContent.includes('Existing report loaded'),{timeout:30000});
   await page.$eval('#frame',(e,i)=>{e.value=String(i);e.dispatchEvent(new Event('input'));},r.references[0].index);
   check(await page.$eval('#reference-figure',e=>!e.hidden),'full report reload retains reference images');
   // Load a 12-frame v1 report into a quick-mode page. The previous report
   // format remains usable and the viewer must use its frame count, not ours.
   const existing={...saved,references:undefined,method:{...saved.method,quickMode:false,capturesPerPhaseAndMode:12},captures:[]};
   for(const phase of ['walk','curtain','sun'])for(const mode of ['standard','experimental'])for(let index=0;index<12;index++){
     const capture=saved.captures.find(c=>c.phase===phase&&c.mode===mode);existing.captures.push({...capture,index});
   }
   const old=join(dir,'existing-report.json');await writeFile(old,JSON.stringify(existing));
   await page.reload({waitUntil:'networkidle0'});
   await page.waitForFunction(()=>!document.querySelector('#run').disabled,{timeout:60000});
   const input=await page.$('#load-report');await input.uploadFile(old);
   await page.waitForFunction(()=>document.querySelector('#progress').textContent.includes('Existing report loaded'),{timeout:30000});
   check(await page.$eval('#frame',e=>e.max)==='11' && await page.$eval('#summary',e=>e.value.includes('captures/mode/scenario: 12')),'existing 12-frame report loads without rerunning and uses its own frame count');
 }
 // Force one cache allocation failure, and verify the original size is restored.
 const allocation=await page.evaluate(()=>{
   const o=document.querySelector('iframe').contentWindow.__helicity,gl=o.gl;
   const before={w:o.cache.w,h:o.cache.h},original=gl.checkFramebufferStatus.bind(gl);let calls=0,failed=false;
   gl.checkFramebufferStatus=function(...args){calls++;return calls===2?gl.FRAMEBUFFER_INCOMPLETE_ATTACHMENT:original(...args);};
   try{o.beginRoomReference();}catch(e){failed=true;}finally{gl.checkFramebufferStatus=original;o.endRoomReference();}
   return {failed,before,w:o.cache.w,h:o.cache.h,drawW:gl.drawingBufferWidth,drawH:gl.drawingBufferHeight,complete:gl.checkFramebufferStatus(gl.FRAMEBUFFER)};
 });
 check(allocation.failed && allocation.w===allocation.before.w && allocation.h===allocation.before.h && allocation.drawW===allocation.before.w && allocation.drawH===allocation.before.h,'failed reference allocation restores the original buffer');
 const hidden=await page.evaluate(async()=>{
   Object.defineProperty(document,'hidden',{configurable:true,get:()=>true});
   try {await __roomBenchmark.run();return {complete:__roomBenchmark.result.complete,error:__roomBenchmark.result.error,active:document.querySelector('iframe').contentWindow.__helicity.roomBenchmarkGpu.active};}
   finally {delete document.hidden;}
 });
 check(!hidden.complete && hidden.error.includes('hidden') && !hidden.active,'hidden-tab run aborts and releases GPU timing');
 if(!full) {
   const cancelled=await page.evaluate(async()=>{
     const o=document.querySelector('iframe').contentWindow.__helicity,original=o.beginRoomReference;
     const before={w:o.cache.w,h:o.cache.h};let entered=false;
     o.beginRoomReference=()=>{const size=original();entered=true;document.querySelector('#cancel').click();return size;};
     try{await __roomBenchmark.run();return {entered,complete:__roomBenchmark.result.complete,error:__roomBenchmark.result.error,before,w:o.cache.w,h:o.cache.h,drawW:o.gl.drawingBufferWidth,drawH:o.gl.drawingBufferHeight,active:o.roomBenchmarkGpu.active};}
     finally{o.beginRoomReference=original;}
   });
   check(cancelled.entered && !cancelled.complete && cancelled.error?.includes('Stopped by user') && !cancelled.active && cancelled.w===cancelled.before.w && cancelled.h===cancelled.before.h && cancelled.drawW===cancelled.before.w && cancelled.drawH===cancelled.before.h,'cancelling during reference capture restores target and aborts cleanly');
 }
 if(mask) {
   await page.waitForFunction(()=>!document.querySelector('#run').disabled && document.querySelector('iframe').contentWindow.__helicity?.kernel?.module,{timeout:60000});
   await page.select('#experiment','mask');
   const failure=await page.evaluate(async()=>{
     const o=document.querySelector('iframe').contentWindow.__helicity;
     o.floorRegions.maskFailedKey=o.cache.w+'x'+o.cache.h;
     try {await __roomBenchmark.run();return {complete:__roomBenchmark.result.complete,error:__roomBenchmark.result.error,active:o.roomBenchmarkGpu.active};}
     finally {o.floorRegions.maskFailedKey='';}
   });
   check(!failure.complete && failure.error?.includes('framebuffer unavailable') && !failure.active,'unavailable mask aborts benchmark instead of reporting fallback as a result');
 }

 // Exercise the query lifecycle even on SwiftShader, which often exposes no
 // timer extension. These are deliberately fake numbers, never a performance result.
 const mock=await browser.newPage();await mock.setViewport({width:200,height:150});
 await mock.evaluateOnNewDocument(()=>{
   const P=WebGL2RenderingContext.prototype,ext={TIME_ELAPSED_EXT:0x88bf,GPU_DISJOINT_EXT:0x8fbb};
   const original={getExtension:P.getExtension,createQuery:P.createQuery,beginQuery:P.beginQuery,endQuery:P.endQuery,getQueryParameter:P.getQueryParameter,deleteQuery:P.deleteQuery,getParameter:P.getParameter};
   window.__fakeReady=true;window.__fakeDisjoint=false;
   P.getExtension=function(n){return n==='EXT_disjoint_timer_query_webgl2'?ext:original.getExtension.call(this,n);};
   P.createQuery=function(){return {fakeTimingQuery:true};};
   P.beginQuery=function(t,q){if(t!==ext.TIME_ELAPSED_EXT)return original.beginQuery.call(this,t,q);};
   P.endQuery=function(t){if(t!==ext.TIME_ELAPSED_EXT)return original.endQuery.call(this,t);};
   P.getQueryParameter=function(q,p){if(q?.fakeTimingQuery)return p===this.QUERY_RESULT_AVAILABLE?window.__fakeReady:1250000;return original.getQueryParameter.call(this,q,p);};
   P.deleteQuery=function(q){if(!q?.fakeTimingQuery)return original.deleteQuery.call(this,q);};
   P.getParameter=function(p){if(p===ext.GPU_DISJOINT_EXT){const d=window.__fakeDisjoint;window.__fakeDisjoint=false;return d;}return original.getParameter.call(this,p);};
 });
 await mock.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`,{waitUntil:'networkidle0'});
 await mock.waitForFunction(()=>window.__helicity?.bench.framesDrawn>0,{timeout:60000});
 const timing=await mock.evaluate(async()=>{
   const o=__helicity;const advance=async()=>{const n=o.cache.fullShades;o.invalidate();o.requestFrame();for(let i=0;i<300&&o.cache.fullShades===n;i++)await new Promise(r=>setTimeout(r,20));if(o.cache.fullShades===n)throw Error('mock query frame timed out');};
   o.startRoomBenchmarkGpu();o.roomBenchmarkGpu.tag='walk/standard-a';await advance();o.pollRoomBenchmarkGpu();
   window.__fakeReady=false;o.roomBenchmarkGpu.tag='discard';await advance();window.__fakeDisjoint=true;o.pollRoomBenchmarkGpu();
   return o.stopRoomBenchmarkGpu();
 });
 check(timing.supported && timing.samples.some(s=>s.tag==='walk/standard-a' && s.ms===1.25),'mock timer queries preserve frame tags and units');
 check(timing.disjoint===1 && !timing.samples.some(s=>s.tag==='discard') && timing.unready===0,'disjoint pending query is discarded');
 await mock.close();
} catch(e){errors.push(String(e.stack||e));}
finally{if(browser)await browser.close();server.kill();await rm(dir,{recursive:true,force:true});}
if(errors.length){console.error(errors.join('\n'));process.exitCode=1;}else console.log('room benchmark end-to-end check passed (software renderer; no performance claim)');
