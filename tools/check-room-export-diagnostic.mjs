#!/usr/bin/env node
// Exercise the actual synthetic diagnostic, including two controlled corruptions.
import {spawn} from 'node:child_process';
import {createServer} from 'node:net';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import puppeteer from 'puppeteer-core';
import chromium from '@sparticuz/chromium';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const probe=createServer();await new Promise(r=>probe.listen(0,'127.0.0.1',r));const port=probe.address().port;await new Promise(r=>probe.close(r));
const server=spawn(process.execPath,[resolve(root,'tools/serve.mjs'),String(port)],{stdio:'ignore'});
const failures=[];let browser;
function check(ok,name){console.log(`  ${ok?'ok  ':'FAIL'} ${name}`);if(!ok)failures.push(name);}
try {
 await new Promise(r=>setTimeout(r,500));
 browser=await puppeteer.launch({executablePath:await chromium.executablePath(),args:['--no-sandbox','--use-gl=swiftshader','--enable-unsafe-swiftshader'],protocolTimeout:120000});
 for(const variant of ['clean','large','capture','export']){
   const page=await browser.newPage();
   if(variant==='capture')await page.evaluateOnNewDocument(()=>{
     const original=HTMLCanvasElement.prototype.toDataURL;let calls=0;
     HTMLCanvasElement.prototype.toDataURL=function(...args){
       if(++calls!==2)return original.apply(this,args);
       const ctx=this.getContext('2d'),pixel=ctx.getImageData(0,0,1,1),modified=ctx.createImageData(1,1);modified.data.set(pixel.data);modified.data[0]+=6;
       ctx.putImageData(modified,0,0);try{return original.apply(this,args);}finally{ctx.putImageData(pixel,0,0);}
     };
   });
   if(variant==='export')await page.evaluateOnNewDocument(()=>{
     const original=HTMLCanvasElement.prototype.toBlob;
     HTMLCanvasElement.prototype.toBlob=function(callback,...args){
       const ctx=this.getContext('2d'),pixel=ctx.getImageData(0,36,1,1),modified=ctx.createImageData(1,1);modified.data.set(pixel.data);modified.data[0]+=6;
       ctx.putImageData(modified,0,36);return original.call(this,blob=>{ctx.putImageData(pixel,0,36);callback(blob);},...args);
     };
   });
   await page.goto(`http://127.0.0.1:${port}/room-export-diagnostic.html`,{waitUntil:'networkidle0',timeout:30000});
   await page.select('#size',variant==='large'?'target':'small');
   const run=await page.evaluate(async()=>{await __roomExportDiagnostic.run();return {result:__roomExportDiagnostic.result,status:document.querySelector('#status').textContent,downloadDisabled:document.querySelector('#download').disabled};});
   check(!!run.result && !run.downloadDisabled,`${variant}: diagnostic completes and permits synthetic PNG download (${run.status})`);
   if(run.result){
     const get=name=>run.result.rows.find(r=>r.name===name);
     if(variant==='clean' || variant==='large')check(run.result.rows.every(r=>r.max===0 && r.over===0),`${variant}: unchanged synthetic images remain identical throughout the pipeline`);
     if(variant==='capture')check(get('Capture 2: readback vs decoded PNG').max>=6 && get('Exported PNG: left vs right').max>=6,'detects corruption introduced during capture PNG encoding');
     if(variant==='export')check(get('Composite: left vs right before PNG').max===0 && get('Exported PNG left vs composite left').max>=6,'detects corruption introduced during composite PNG export');
     if(variant==='clean'){
       const inspected=await page.evaluate(async()=>{
         const c=document.createElement('canvas');c.width=8;c.height=6;const ctx=c.getContext('2d');ctx.fillStyle='#403020';ctx.fillRect(0,0,8,6);
         const png=c.toDataURL('image/png');
         const report={schema:'helicity-room-benchmark',method:{experimentalPath:'mask'},captures:['standard','experimental'].map(mode=>({phase:'sun',mode,index:5,png})),references:[{phase:'sun',index:5,png}],imageComparisons:[{phase:'sun',index:5,meanAbsolute8bit:0,max8bit:0,channelsOverOne:0,channels:8*6*3}]};
         const pair=document.createElement('canvas');pair.width=24;pair.height=42;const p=pair.getContext('2d');p.fillStyle='#111820';p.fillRect(0,0,24,42);for(let i=0;i<3;i++)p.drawImage(c,i*8,36);
         const file=(id,value)=>{const transfer=new DataTransfer();transfer.items.add(value);document.getElementById(id).files=transfer.files;};
         file('room-report',new File([JSON.stringify(report)],'report.json',{type:'application/json'}));
         const blob=()=>new Promise(resolve=>pair.toBlob(resolve,'image/png'));
         file('room-comparison',new File([await blob()],'comparison.png',{type:'image/png'}));await __roomExportDiagnostic.inspectRoom();
         const clean=__roomExportDiagnostic.inspection;
         p.fillStyle='#4a3020';p.fillRect(0,36,1,1);file('room-comparison',new File([await blob()],'modified.png',{type:'image/png'}));
         await __roomExportDiagnostic.inspectRoom();return {clean,modified:__roomExportDiagnostic.inspection};
       });
       check(!!inspected.clean && inspected.clean.rows.every(x=>x.max===0),'local report inspection matches identical stored captures and exported panels');
       check(inspected.modified?.rows.find(x=>x.name==='Saved comparison left vs original standard PNG')?.max===10,'local report inspection identifies a changed exported panel');
     }
   }
   await page.close();
 }
} catch(e){failures.push(String(e.stack||e));}
finally{if(browser)await browser.close();server.kill();}
if(failures.length){console.error(failures.join('\n'));process.exitCode=1;}else console.log('room PNG export diagnostic passed');
