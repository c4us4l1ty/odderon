#!/usr/bin/env node
// Integration of the room doorway, hall, toilet and stair landing.
import { spawn } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';
import chromium from '@sparticuz/chromium';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..'), port = 8249;
const server = spawn(process.execPath, [resolve(root, 'tools/serve.mjs'), String(port)], { stdio: 'ignore' });
let browser;
try {
  await new Promise(r => setTimeout(r, 900));
  browser = await puppeteer.launch({ executablePath: await chromium.executablePath(), args: ['--no-sandbox', '--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage();
  const errors = []; page.on('pageerror', e => errors.push(String(e)));
  await page.setViewport({ width: 900, height: 700 });
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`, { waitUntil: 'networkidle0' });
  await page.waitForFunction(() => window.__helicity?.bench?.framesDrawn > 0);
  const checks = await page.evaluate(() => {
    const o = __helicity, cv = document.getElementById('gl'), rect = cv.getBoundingClientRect();
    const out = [], check = (yes, label) => out.push({ yes: !!yes, label });
    const pose = (x,z,yaw,pitch=0) => Object.assign(o.walker,{x,z,yaw,pitch});
    const find = id => { for(let y=4;y<cv.height-4;y+=4) for(let x=4;x<cv.width-4;x+=4) if(o.pick(x,y,cv.width,cv.height)?.id===id) return [x,y]; return null; };
    const act = id => { const xy=find(id); return xy && o.activate({clientX:rect.left+xy[0]*rect.width/cv.width,clientY:rect.top+xy[1]*rect.height/cv.height}); };
    const walk = (x,z,dx,dz) => { pose(x,z,0); o.walker.x += dx; o.walker.z += dz; o.clampWalker(x,z); return { x:o.walker.x,z:o.walker.z }; };
    Object.assign(o.roomObjects, { futon:'placed', cabinetOpen:true, tableDrawer:true, tansuDrawer:true });
    check(o.visibleHallProps().length + o.visibleRoomProps().length <= 32, 'combined geometry fits GPU uniform capacity in active states');
    Object.assign(o.roomObjects, { futon:'stored', cabinetOpen:false, tableDrawer:false, tansuDrawer:false });
    let hit=walk(-1.08,0.15,-0.5,0); check(hit.x >= -1.10, 'closed room door blocks entry');
    pose(-0.5,0.15,-Math.PI/2); check(act('room-door')==='room-door' && o.roomObjects.doorOpen, 'room door opens from the room');
    hit=walk(-1.08,0.15,-0.5,0); check(hit.x < -1.43, 'open room door allows passage into the hall');
    hit=walk(-1.08,0.8,-0.5,0); check(hit.x >= -1.10, 'wall outside doorway blocks passage');
    hit=walk(-1.70,0.15,0.5,0); check(hit.x > -1.43, 'doorway permits return to room');
    pose(-2.07,0,Math.PI); check(!!find('toilet-door'),'toilet door is visible from hall');
    hit=walk(-2.07,-1.9,0,-0.5); check(hit.z >= -1.99,'closed toilet door blocks entry');
    pose(-2.07,-1.3,Math.PI); check(act('toilet-door')==='toilet-door' && o.roomObjects.toiletDoorOpen,'toilet door slides open');
    hit=walk(-2.07,-1.9,0,-0.5); check(hit.z < -2.2,'open toilet door permits entry');
    pose(-2.07,-2.5,Math.PI,-0.65); check(!!find('toilet'),'squat toilet can be seen inside');
    check(act('toilet')==='toilet' && o.roomObjects.toiletFlushing,'toilet triggers the visual flush');
    check(o.roomObjects.toiletFlushPhase>0 && o.roomObjects.toiletTankLitres<=6, 'flush starts the cistern cycle');
    pose(-2.2,2.25,Math.PI/2,-1.0); check(!!find('hall-stair'),'descending treads can be seen from the landing');
    pose(-2.07,0,-Math.PI/2); check(!!find('other-room-door'),'opposite room door is visible');
    hit=walk(-2.39,0.15,-0.5,0); check(hit.x >= -2.40,'closed opposite door blocks entry');
    pose(-2.07,0,-Math.PI/2); check(act('other-room-door')==='other-room-door' && o.roomObjects.otherDoorOpen,'opposite room panel slides');
    hit=walk(-2.39,0.15,-0.5,0); check(hit.x < -2.73,'open opposite door permits entry');
    pose(-4.0,0.15,Math.PI/2); check(!!find('hall-wall') || !!find('room-door'),'the hall is visible back through the other door');
    hit=walk(-2.95,0.15,0.5,0); check(hit.x > -2.73,'opposite doorway permits return to hall');
    // The view straight down the hall must end in wall and continuous floor,
    // not a gap into the sky. The stair opening is on the right at the end.
    Object.assign(o.walker,{level:'upper',x:-2.07,z:0.5,yaw:0,pitch:-0.15});
    const hallHits=[];
    for (const y of [80,180,300,450,580,650]) for (const x of [200,350,480,600,760])
      hallHits.push(o.pick(x,y,960,720)?.id);
    check(hallHits.every(id=>id && id!=='sky'), 'corridor view is enclosed with no sky or floor gap');
    check(o.pick(480,360,960,720)?.id==='hall-end-wall', 'a wall closes the end of the hall');
    Object.assign(o.walker,{level:'ground',x:0,z:0,yaw:0,pitch:0.25});
    const groundHits=[];
    for (const y of [80,180,300,450,580,650]) for (const x of [200,350,480,600,760])
      groundHits.push(o.pick(x,y,960,720)?.id);
    check(groundHits.every(id=>id && id!=='sky'), 'ground-floor ceiling and stairwell have no sky gap');
    // Doorways must be openings in what is drawn and picked, not just in collision.
    const openingClear = (level,x,z) => {
      Object.assign(o.walker, {level,x,z,yaw:0,pitch:0});
      const hit = o.pick(200,200,400,400);
      return !hit || hit.t > 0.35;
    };
    check([-2.30,-2.20,-2.10,-1.80,-1.65].every(x => openingClear('upper',x,2.05)),
      'upper stair entry is not blocked by a visible or pickable wall');
    check([0.80,0.90,1.00].every(x => openingClear('ground',x,2.05)),
      'wider lower stair entry is visibly open');
    Object.assign(o.walker,{level:'stairs',x:0.85,z:2.55,yaw:Math.PI,pitch:-0.7});
    let seesTataki = false;
    for (let y=0;y<700;y+=20) for(let x=0;x<900;x+=20)
      if (o.pick(x,y,900,700)?.id==='shop-tataki') seesTataki=true;
    check(seesTataki, 'ground floor is pickable from the bottom of the staircase');
    Object.assign(o.walker,{level:'stairs',x:0.85,z:2.55,yaw:Math.PI,pitch:0});
    check(o.pick(460,185,900,700)?.id==='walls', 'shopfront plaster blocks picks from the stairs');
    Object.assign(o.walker,{level:'stairs',x:0,z:2.56,yaw:Math.PI,pitch:0});
    const sideWall=o.pick(200,200,400,400);
    check(sideWall?.id==='stairwell-wall' && sideWall.t<0.4,'the solid middle of the stairwell remains enclosed');
    // Compare floor heights and eye continuity throughout the flight and at both landings.
    const samples=[];
    for(let x=-1.43;x<=0.75;x+=0.01) {
      Object.assign(o.walker,{level:'stairs',x,z:2.56});
      samples.push({floor:o.walkerFloorY(),eye:o.walkerEyeY()});
    }
    check(samples.every((v,i)=>i===0 || Math.abs(v.eye-samples[i-1].eye)<0.02), 'camera height changes smoothly along the flight');
    check(samples.every(v=>v.eye-v.floor>1.3 && v.eye-v.floor<1.91),'camera stays above each tread');
    for (const x of [-1.35,-1.20,-1.05,-0.75,0.05,0.45,0.85]) {
      Object.assign(o.walker,{level:'stairs',x,z:2.56,yaw:0,pitch:-Math.PI/2});
      const hit=o.pick(200,200,400,400);
      check(hit?.id==='hall-stair' && Math.abs(hit.point[1]-o.walkerFloorY())<0.01,
        `picker tread matches walking floor at x=${x.toFixed(2)}`);
    }
    Object.assign(o.walker,{level:'stairs',x:0,z:2.25});
    {const x=o.walker.x,z=o.walker.z;o.walker.z=2.10;o.clampWalker(x,z);}
    check(o.walker.level==='stairs' && o.walker.z>=2.24,'solid stairwell wall blocks sideways exit');
    Object.assign(o.walker,{level:'ground',x:0.80,z:2.10});
    {const x=o.walker.x,z=o.walker.z;o.walker.z=2.25;o.clampWalker(x,z);}
    check(o.walker.level==='stairs' && Math.abs(o.walkerFloorY()+4.21)<1e-6,'lower landing accepts a wider approach without a floor jump');
    // Traverse every tread in small physical steps, then come back up.
    pose(-2.2, 2.1, 0); o.walker.level = 'upper';
    const advance = (dx,dz) => { const x=o.walker.x,z=o.walker.z; o.walker.x+=dx;o.walker.z+=dz;o.clampWalker(x,z); };
    advance(0,0.15);
    check(o.walker.level==='stairs' && o.walkerFloorY()===0,'hall enters the top stair landing');
    const heights=[]; for(let i=0;i<34;i++){advance(0.10,0);heights.push(o.walkerFloorY());}
    check(heights.every((h,i)=>i===0 || h<=heights[i-1]) && Math.min(...heights)<-4.20,'walking down follows the rendered tread heights');
    check(Math.abs(o.pickRay(100,100,200,200).o[1]-o.walkerEyeY())<1e-9,'stair camera and picker share eye height');
    advance(0,-0.15); check(o.walker.level==='ground' && o.walkerFloorY()===-4.21,'stairs lead onto the ground-floor landing');
    advance(-0.4,-0.25); check(o.walker.level==='ground' && o.walker.z<2,'ground floor can be walked into');
    advance(0.4,0); advance(0,0.4); check(o.walker.level==='stairs','ground-floor landing leads back to stairs');
    for(let i=0;i<34;i++) advance(-0.1,0);
    advance(0,-0.15); check(o.walker.level==='upper' && o.walkerFloorY()===0,'stairs lead back up to the hall');
    Object.assign(o.walker,{level:'ground',x:-0.8,z:-1.55}); advance(0,-0.5);
    check(o.walker.level==='ground' && o.walker.z>=-1.57, 'shop wall blocks walking outside the doorway');
    Object.assign(o.walker,{level:'ground',x:0.45,z:-1.55}); advance(0,-0.5);
    check(o.walker.level==='outside' && o.walker.z<-1.91, 'shop doorway lets the player walk outside');
    check(Math.abs(o.walkerFloorY()+4.3)<1e-6, 'outside floor is at the street datum');
    advance(0,0.4); check(o.walker.level==='ground' && o.walker.z>-1.91,'shop doorway allows return indoors');
    Object.assign(o.walker,{level:'outside',x:-0.8,z:-2.30}); advance(0,0.4);
    check(o.walker.level==='outside' && o.walker.z<=-2.24, 'outside wall cannot be crossed beside the doorway');
    Object.assign(o.walker,{level:'ground',x:0.90,z:-1.85}); advance(0.3,0);
    check(o.walker.level==='ground' && o.walker.x<=0.92 && Math.abs(o.walker.z+1.85)<1e-6,
      'strafing at the inner door jamb slides without teleporting');
    Object.assign(o.walker,{level:'outside',x:0.90,z:-2.00}); advance(0.3,0);
    check(o.walker.level==='outside' && o.walker.x<=0.92 && Math.abs(o.walker.z+2.00)<1e-6,
      'strafing at the outer door jamb cannot enter the wall');
    advance(0,0.2); check(o.walker.level==='ground', 'doorway remains passable at its edge');
    return out;
  });
  // Inspect actual shaded pixels too: picker geometry alone cannot detect a sky
  // sliver accidentally painted through the hall floor or the ground ceiling.
  for (const [label, pose] of [
    ['corridor', {level:'upper',x:-2.07,z:0.5,yaw:0,pitch:-0.15}],
    ['ground floor', {level:'ground',x:0,z:0,yaw:0,pitch:0.25}],
  ]) {
    const before=await page.evaluate(pos=>{const o=__helicity;Object.assign(o.walker,pos);const n=o.bench.framesDrawn;o.invalidate();o.requestFrame();return n;},pose);
    await page.waitForFunction(n=>__helicity.bench.framesDrawn>n,{timeout:30000},before);
    const pixels=await page.evaluate(()=>{
      const o=__helicity,gl=o.gl,c=o.cache,buf=new Uint8Array(c.w*c.h*4);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER,c.fbo);gl.readPixels(0,0,c.w,c.h,gl.RGBA,gl.UNSIGNED_BYTE,buf);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);
      let blue=0;for(let i=0;i<buf.length;i+=4) if(buf[i+2]>70 && buf[i+2]>buf[i]*1.4 && buf[i+2]>buf[i+1]*1.08) blue++;
      return {blue,total:buf.length/4};
    });
    checks.push({yes:pixels.blue/pixels.total<0.0005,label:`${label} rendered without blue sky leaks (${pixels.blue} pixels)`});
  }
  // The timed cistern drains, refills and stops scheduling redraws.
  await page.waitForFunction(() => !__helicity.roomObjects.toiletFlushing, { timeout:12000 });
  const refilled = await page.evaluate(() => ({ phase:__helicity.roomObjects.toiletFlushPhase, litres:__helicity.roomObjects.toiletTankLitres }));
  checks.push({ yes:refilled.phase===0 && Math.abs(refilled.litres-6)<1e-6, label:'flush completes and cistern refills' });
  await new Promise(r => setTimeout(r, 1600));
  const idleBefore = await page.evaluate(() => __helicity.bench.framesDrawn);
  await new Promise(r => setTimeout(r, 1000));
  const idleAfter = await page.evaluate(() => __helicity.bench.framesDrawn);
  checks.push({ yes:idleBefore===idleAfter, label:'renderer returns idle after flush' });
  // Walk from just outside the room down the corridor, then turn right onto
  // the flight, using real keydown/keyup rather than placing the player on it.
  await page.evaluate(() => { const o=__helicity; Object.assign(o.walker,{x:-1.75,z:0.6,yaw:0,pitch:0,level:'upper'}); o.invalidate(); o.requestFrame(); });
  await page.keyboard.down('w');
  let landing = false;
  try { await page.waitForFunction(() => __helicity.walker.level==='stairs' && __helicity.walker.z>2.45, {timeout:20000}); landing=true; } catch {}
  await page.keyboard.up('w');
  checks.push({yes:landing, label:'keyboard walks forward from the room to the stair landing'});
  await page.evaluate(() => { __helicity.walker.yaw=Math.PI/2; });
  await page.keyboard.down('w');
  let down = false;
  try { await page.waitForFunction(() => __helicity.walker.x>0.80, {timeout:20000}); down = true; } catch {}
  await page.keyboard.up('w');
  checks.push({ yes:down && await page.evaluate(() => __helicity.walkerFloorY()<-4.2), label:'keyboard descends the full stair flight' });
  await page.evaluate(() => { __helicity.walker.yaw=Math.PI; });
  await page.keyboard.down('w');
  let enteredGround = false;
  try { await page.waitForFunction(() => __helicity.walker.level==='ground', {timeout:12000}); enteredGround=true; } catch {}
  await page.keyboard.up('w');
  checks.push({ yes:enteredGround, label:'keyboard steps from stairs onto ground floor' });
  await page.evaluate(() => { __helicity.walker.yaw=0; });
  await page.keyboard.down('w');
  let returnedToStairs = false;
  try { await page.waitForFunction(() => __helicity.walker.level==='stairs', {timeout:12000}); returnedToStairs=true; } catch {}
  await page.keyboard.up('w');
  checks.push({ yes:returnedToStairs, label:'keyboard returns from ground floor to stairs' });
  await page.evaluate(() => { __helicity.walker.yaw=-Math.PI/2; });
  await page.keyboard.down('w');
  let up = false;
  try { await page.waitForFunction(() => __helicity.walker.x < -2.05, {timeout:20000}); up = true; } catch {}
  await page.keyboard.up('w');
  checks.push({ yes:up && await page.evaluate(() => __helicity.walkerFloorY()===0), label:'keyboard ascends the full stair flight' });
  await page.evaluate(() => { __helicity.walker.yaw=Math.PI; });
  await page.keyboard.down('w');
  let enteredHall = false;
  try { await page.waitForFunction(() => __helicity.walker.level==='upper', {timeout:12000}); enteredHall=true; } catch {}
  await page.keyboard.up('w');
  checks.push({ yes:enteredHall, label:'keyboard steps from stair landing into hall' });
  // Walk through the shopfront and back with the same controls a player uses.
  await page.evaluate(() => { const o=__helicity; Object.assign(o.walker,{x:0.45,z:-1.35,yaw:Math.PI,pitch:0,level:'ground'}); o.invalidate(); o.requestFrame(); });
  await page.keyboard.down('w');
  let outside = false;
  try { await page.waitForFunction(() => __helicity.walker.level==='outside', {timeout:20000}); outside=true; } catch {}
  await page.keyboard.up('w');
  checks.push({yes:outside, label:'keyboard walks past the noren to the outside'});
  await page.evaluate(() => { __helicity.walker.yaw=0; });
  await page.keyboard.down('w');
  let backInside = false;
  try { await page.waitForFunction(() => __helicity.walker.level==='ground', {timeout:20000}); backInside=true; } catch {}
  await page.keyboard.up('w');
  checks.push({yes:backInside, label:'keyboard returns through the shop doorway'});
  // Real keyboard movement, not just the clamp arithmetic above.
  await page.evaluate(() => {
    const o = __helicity; Object.assign(o.walker, { x:-0.95, z:0.15, yaw:-Math.PI/2, pitch:0, level:'upper' });
    o.roomObjects.doorOpen = true; o.invalidate(); o.requestFrame();
  });
  await page.keyboard.down('w');
  await new Promise(r => setTimeout(r, 1800));
  await page.keyboard.up('w');
  const x = await page.evaluate(() => __helicity.walker.x);
  checks.push({ yes:x < -1.43, label:`keyboard walks through the open doorway (x=${x.toFixed(2)})` });
  // The missing-kernel fallback must still have ground under the outdoor player,
  // without substituting a simulated street for the missing kernel's dimensions.
  await page.setRequestInterception(true);
  page.on('request', req => req.url().includes('.wasm') ? req.abort() : req.continue());
  await page.goto(`http://127.0.0.1:${port}/?sun=2026-12-03T12:00:00Z`, {waitUntil:'networkidle0'});
  await page.waitForFunction(() => window.__helicity?.bench?.framesDrawn>0);
  const oldFrame=await page.evaluate(()=>{const o=__helicity;Object.assign(o.walker,{level:'outside',x:0.45,z:-3,yaw:Math.PI,pitch:-0.6});const n=o.bench.framesDrawn;o.invalidate();o.requestFrame();return n;});
  await page.waitForFunction(n=>__helicity.bench.framesDrawn>n,{timeout:30000},oldFrame);
  const fallback=await page.evaluate(()=>{
    const o=__helicity,c=o.cache,gl=o.gl,pixel=new Uint8Array(4);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER,c.fbo);gl.readPixels(Math.floor(c.w/2),Math.floor(c.h/2),1,1,gl.RGBA,gl.UNSIGNED_BYTE,pixel);gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);
    return {source:o.streetUniforms().source,hit:o.pick(c.w/2,c.h/2,c.w,c.h)?.id,pixel:[...pixel]};
  });
  checks.push({yes:fallback.source==='unavailable' && fallback.hit==='outside-ground' && fallback.pixel[0]>fallback.pixel[2],label:'missing-kernel outdoor fallback has ground instead of a fabricated street'});
  for (const c of checks) console.log(`  ${c.yes?'ok  ':'FAIL'} ${c.label}`);
  for (const e of errors) console.log(`  FAIL ${e}`);
  if (checks.some(c=>!c.yes) || errors.length) process.exitCode=1;
} finally { if(browser) await browser.close(); server.kill(); }
