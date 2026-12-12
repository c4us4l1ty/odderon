// Repeatable in-game benchmark. Images are captured separately from timed work.
const $ = id => document.getElementById(id);
const wait = ms => new Promise(resolve => setTimeout(resolve, ms));
const PHASES = ['walk', 'curtain', 'sun'];
const PASSES = ['standard-a', 'experimental', 'standard-b'];
const DATE0 = Date.parse('2026-12-03T12:00:00Z');
const DATE1 = Date.parse('2026-06-21T12:00:00Z');
const BENCHMARK_VERSION = 1;
const QUICK = new URLSearchParams(location.search).get('quick') === '1';
// Quick mode is for automated smoke tests only, never a device benchmark.
const STEPS = QUICK ? 3 : 12, WARMUP = QUICK ? 1 : 3, CAPTURES = QUICK ? 2 : 12, REPEATS = QUICK ? 2 : 8;
$('frame').max = CAPTURES - 1;
let playback = null;
let result = null, stopped = false, running = false, initialViewport = null, captureWidth = 1280;
function quantile(values,q) {
  const a=values.filter(Number.isFinite).slice().sort((x,y)=>x-y);
  if (!a.length) return null;
  const p=(a.length-1)*q, i=Math.floor(p);return a[i]+(a[Math.ceil(p)]-a[i])*(p-i);
}
function stats(a) { return {count:a.length, medianMs:quantile(a,.5), p95Ms:quantile(a,.95), maxMs:a.length?Math.max(...a):null}; }
function game(){ return $('game').contentWindow.__helicity; }
function checkCancelled(){
  if(stopped)throw new Error('Stopped by user; report is incomplete.');
  if(document.hidden)throw new Error('Tab became hidden; timing run stopped to avoid invalid measurements.');
  if(initialViewport){const w=$('game').contentWindow,o=game();
    if(w.innerWidth!==initialViewport.width || w.innerHeight!==initialViewport.height ||
       window.devicePixelRatio!==initialViewport.dpr || o.cache.w!==initialViewport.bufferWidth || o.cache.h!==initialViewport.bufferHeight)
      throw new Error('Viewport, pixel ratio or drawing buffer changed during the run; retry at a fixed size.');
  }
}
async function waitForShade(o,before){
  const deadline=performance.now()+30000;
  while(o.cache.fullShades<=before){checkCancelled();if(performance.now()>deadline)throw new Error('Timed out waiting for the game to shade a frame.');await wait(8);}
}
function scenario(phase,t){
  if(phase==='walk')return {x:-.10+.42*t,z:-.65+1.20*t,yaw:-.65*t,pitch:-.30,curtain:0,date:DATE0};
  if(phase==='curtain')return {x:0,z:-.5,yaw:0,pitch:-.4,curtain:t,date:DATE0};
  return {x:0,z:-.5,yaw:0,pitch:-.4,curtain:0,date:DATE0+(DATE1-DATE0)*t};
}
// The camera is driven along fixed poses; it is not a keyboard/collision test.
// Temperature trajectory is held at the same initial condition to compare A/B.
function apply(o, phase,t){
  const p=scenario(phase,t);
  Object.assign(o.walker,{level:'upper',x:p.x,z:p.z,yaw:p.yaw,pitch:p.pitch});
  if(o.roomState.curtainFraction!==p.curtain)o.setCurtainFraction(p.curtain);
  o.roomState.fromK=NaN;
  if(o.sunInfo().overrideMs!==p.date)o.setSunOverride(p.date);
  o.invalidate();o.requestFrame();
  return p;
}
async function shade(o,phase,t){
  checkCancelled();const before=o.cache.fullShades, start=performance.now();
  const pose=apply(o,phase,t);await waitForShade(o,before);
  return {pose,waitForSubmissionMs:performance.now()-start,cpuShadeSubmissionMs:o.cache.lastFullShadeMs};
}
function pixels(o){
  const {gl,cache}=o, previous=gl.getParameter(gl.READ_FRAMEBUFFER_BINDING);
  const raw=new Uint8Array(cache.w*cache.h*4);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER,cache.fbo);
  gl.readPixels(0,0,cache.w,cache.h,gl.RGBA,gl.UNSIGNED_BYTE,raw);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER,previous);
  const error=gl.getError();if(error!==gl.NO_ERROR)throw new Error('WebGL readback error '+error);
  const source=document.createElement('canvas');source.width=cache.w;source.height=cache.h;
  const ctx=source.getContext('2d'), img=ctx.createImageData(cache.w,cache.h),row=cache.w*4;
  for(let y=0;y<cache.h;y++)img.data.set(raw.subarray((cache.h-1-y)*row,(cache.h-y)*row),y*row);
  ctx.putImageData(img,0,0);
  const output=document.createElement('canvas');const scale=Math.min(1,captureWidth/cache.w);
  output.width=Math.max(1,Math.round(cache.w*scale));output.height=Math.max(1,Math.round(cache.h*scale));
  const out=output.getContext('2d');out.drawImage(source,0,0,output.width,output.height);
  return {png:output.toDataURL('image/png'),width:output.width,height:output.height,
    rgb:out.getImageData(0,0,output.width,output.height).data};
}
function difference(a,b){
  if(a.length!==b.length)return null;let sum=0,max=0,n=0,over=0;
  for(let i=0;i<a.length;i++){if(i%4===3)continue;const d=Math.abs(a[i]-b[i]);sum+=d;max=Math.max(max,d);n++;if(d>1)over++;}
  return {meanAbsolute8bit:sum/n,max8bit:max,channelsOverOne:over,channels:n};
}
function refreshReview(){
  if(!result)return;const key=$('scenario').value,i=Number($('frame').value);
  const a=result.captures.find(x=>x.phase===key&&x.mode==='standard'&&x.index===i);
  const b=result.captures.find(x=>x.phase===key&&x.mode==='experimental'&&x.index===i);
  if(a)$('standard').src=a.png; if(b)$('experimental').src=b.png;
}
function metadata(o){
  const info=o.gl.getExtension('WEBGL_debug_renderer_info');
  return {recordedAt:new Date().toISOString(),userAgent:navigator.userAgent,
    gpuRenderer:info?o.gl.getParameter(info.UNMASKED_RENDERER_WEBGL):null,
    gpuVendor:info?o.gl.getParameter(info.UNMASKED_VENDOR_WEBGL):null,
    browserReportedDeviceMemoryGiB:navigator.deviceMemory??null,
    jsHeapUsedBytes:performance.memory?.usedJSHeapSize??null,
    canvas:{width:o.cache.w,height:o.cache.h,devicePixelRatio:window.devicePixelRatio,renderScale:o.state.scale},
    deviceNotes:$('device-notes').value.slice(0,2000),
    knownRgba8CacheAndProbeBytes:o.cache.w*o.cache.h*4*(1+Number(!!o.cache.probeTex)),
    knownAllocationNote:'Only two known RGBA8 textures; not total GPU, process or system memory.',
    kernelAvailable:!!o.kernel.module,documentVisibility:document.visibilityState,
    timerExtensionAvailable:!!o.gl.getExtension('EXT_disjoint_timer_query_webgl2')};
}
function download(){if(!result)return;const blob=new Blob([JSON.stringify(result)],{type:'application/json'}),url=URL.createObjectURL(blob),a=document.createElement('a');a.href=url;a.download='helicity-room-report.json';a.click();setTimeout(()=>URL.revokeObjectURL(url),30000);}
async function run(){
  if(running)return;running=true;stopped=false;captureWidth=Number($('capture-size').value);$('capture-size').disabled=true;$('run').disabled=true;$('cancel').disabled=false;$('download').disabled=true;$('review').style.display='none';
  const o=game();let timerStarted=false;
  const w=$('game').contentWindow;initialViewport={width:w.innerWidth,height:w.innerHeight,dpr:window.devicePixelRatio,bufferWidth:o.cache.w,bufferHeight:o.cache.h};
  result={schema:'helicity-room-benchmark',version:BENCHMARK_VERSION,complete:false,metadata:metadata(o),
    method:{quickMode:QUICK,steps:STEPS,warmup:WARMUP,capturesPerPhaseAndMode:CAPTURES,stationaryRepeats:REPEATS,captureMaxWidth:captureWidth,
      timing:'Scripted input to observed full-shade submission; includes event-loop polling and is not GPU completion or presented FPS.',
      gpu:'Optional disjoint timer queries around the actual full-shade draw only; excludes presentation, uploads and blit. Missing, disjoint, dropped and unready samples are reported.',
      capture:`Separate untimed pass; PNGs reduced to at most ${captureWidth} pixels wide. Adjacent captures are not motion-compensated stability scores.`,
      sun:'Dates sweep the game’s current declination model; azimuth is fixed and summer elevation is clamped.',
      path:'Scripted camera poses, not actual key input or collision. Thermal trajectory held at a repeatable initial condition.',
      caveat:'Experimental path compiles one window projection, not a complete radiance region renderer.'},
    passes:[],captures:[],imageComparisons:[],staticRepeat:null,staticSeries:[],gpu:null,error:null};
  try {
    if(!o.kernel.module)throw new Error('Thermal kernel unavailable. Build or fetch the WASM module before running.');
    o.setInstrument(false);o.setRadianceDebug(false);o.freezeSun(true);o.startRoomBenchmarkGpu();timerStarted=true;
    for(const phase of PHASES)for(const pass of PASSES){
      checkCancelled();o.setRadianceWindow(pass==='experimental');o.roomBenchmarkGpu.tag=`${phase}/${pass}/warmup`;
      for(let i=0;i<WARMUP;i++)await shade(o,phase,0);
      const row={phase,pass,measurements:[],waitForSubmission:null,cpuShadeSubmission:null};result.passes.push(row);
      o.roomBenchmarkGpu.tag=`${phase}/${pass}`;
      let last=performance.now();
      for(let i=0;i<STEPS;i++){
        $('progress').textContent=`Timing ${phase} · ${pass} · ${i+1}/${STEPS}`;
        const sample=await shade(o,phase,i/(STEPS-1));const now=performance.now();
        row.measurements.push({...sample,observedIntervalMs:now-last});last=now;
      }
      row.waitForSubmission=stats(row.measurements.map(x=>x.waitForSubmissionMs));
      row.cpuShadeSubmission=stats(row.measurements.map(x=>x.cpuShadeSubmissionMs));
      row.observedIntervals=stats(row.measurements.slice(1).map(x=>x.observedIntervalMs));
    }
    // Yield for outstanding queries; do not block the GPU with readPixels or finish.
    const end=performance.now()+2500;
    while(o.roomBenchmarkGpu.pending.length && performance.now()<end){o.pollRoomBenchmarkGpu();await wait(30);checkCancelled();}
    result.gpu=o.stopRoomBenchmarkGpu();timerStarted=false;
    result.gpu.byPass=PHASES.flatMap(phase=>PASSES.map(pass=>({phase,pass,
      ...stats(result.gpu.samples.filter(s=>s.tag===`${phase}/${pass}`).map(s=>s.ms))})));
    // Collect the same poses again, intentionally outside the timed section.
    const cached=new Map();
    for(const phase of PHASES)for(const mode of ['standard','experimental']){
      o.setRadianceWindow(mode==='experimental');
      for(let i=0;i<CAPTURES;i++){
        $('progress').textContent=`Capturing ${phase} · ${mode} · ${i+1}/${CAPTURES}`;
        const t=i/(CAPTURES-1),p=await shade(o,phase,t),image=pixels(o);
        result.captures.push({phase,mode,index:i,pose:p.pose,width:image.width,height:image.height,png:image.png});
        const key=`${phase}/${i}`;
        if(mode==='standard')cached.set(key,image.rgb);
        else {result.imageComparisons.push({phase,index:i,...difference(cached.get(key),image.rgb)});cached.delete(key);}
      }
    }
    // A stationary re-shade comparison can detect raw pixel instability, but
    // does not measure motion shimmer or replace human review of the sequences.
    o.setRadianceWindow(false);await shade(o,'curtain',0);let previous=pixels(o);
    for(let i=1;i<REPEATS;i++){
      $('progress').textContent=`Checking stationary repeatability ${i+1}/${REPEATS}`;
      await shade(o,'curtain',0);const current=pixels(o);
      result.staticSeries.push({index:i,...difference(previous.rgb,current.rgb)});previous=current;
    }
    result.staticRepeat=result.staticSeries[0] ?? null;
    result.complete=true;
    const gpuCount=result.gpu.samples.length;
    const lines=result.passes.map(p=>`${p.phase} / ${p.pass}: submit-wait median ${p.waitForSubmission.medianMs?.toFixed(1) ?? 'n/a'} ms, p95 ${p.waitForSubmission.p95Ms?.toFixed(1) ?? 'n/a'} ms`).join('\n');
    const gpuLines=result.gpu.byPass.map(p=>`${p.phase} / ${p.pass}: ${p.count ? p.medianMs.toFixed(2)+' ms median (n='+p.count+')' : 'unavailable'}`).join('\n');
    $('result').textContent=`${QUICK ? 'QUICK TEST ONLY — NOT A DEVICE BENCHMARK.\n' : ''}Completed. ${result.passes.length} timing passes, ${result.captures.length} images. GPU shade queries: ${gpuCount} valid; ${result.gpu.disjoint} disjoint, ${result.gpu.dropped} dropped, ${result.gpu.unready} unready.\n\nInput to observed CPU submission (not GPU completion or presented FPS):\n${lines}\n\nGPU full-shade draw only (not total frame time):\n${gpuLines}\n\nReview the captures, then download the JSON and share it. Image differences are not perceptual-quality scores.`;
    $('progress').textContent='Complete. Review the images and download the report.';$('review').style.display='block';refreshReview();
  }catch(e){result.error=String(e?.message||e);$('progress').textContent='Not complete: '+result.error;$('result').textContent='A partial report is available. Fix the issue and run again for a comparable result.';}
  finally{
    try {
      if(timerStarted)result.gpu=o.stopRoomBenchmarkGpu();
      o.setRadianceWindow(false);o.setSunOverride(null);o.freezeSun(false);
    } catch(e) { result.cleanupError=String(e?.message||e); }
    initialViewport=null;running=false;$('capture-size').disabled=false;$('run').disabled=false;$('cancel').disabled=true;$('download').disabled=false;
  }
}
$('run').addEventListener('click',run);$('cancel').addEventListener('click',()=>{stopped=true;});$('download').addEventListener('click',download);
$('hide').addEventListener('click',()=>{$('panel').style.display='none';$('show').hidden=false;});
$('show').addEventListener('click',()=>{$('panel').style.display='';$('show').hidden=true;});
$('scenario').addEventListener('change',refreshReview);$('frame').addEventListener('input',refreshReview);
$('play').addEventListener('click',()=>{
  if(playback!==null){clearInterval(playback);playback=null;$('play').textContent='Play captured sequence';return;}
  $('play').textContent='Pause';playback=setInterval(()=>{$('frame').value=(Number($('frame').value)+1)%CAPTURES;refreshReview();},125);
});
$('game').addEventListener('load',async()=>{
  const o=game();if(!o){$('progress').textContent='Room failed to load. Serve this page from the repository server.';return;}
  $('progress').textContent='Waiting for the room and thermal kernel…';
  const until=performance.now()+30000;
  while((!o.kernel.module || !o.cache.w || !o.bench.framesDrawn) && !o.kernel.lastError && performance.now()<until)await wait(100);
  if(!o.kernel.module || !o.cache.w || !o.bench.framesDrawn){$('progress').textContent='Room or thermal kernel unavailable. Build or fetch the WASM module, then reload.';return;}
  $('run').disabled=false;
  $('progress').textContent=QUICK ? 'Quick test mode: not a device benchmark.' : 'Ready. Press Run room benchmark.';
});
window.__roomBenchmark={run,get result(){return result;},get running(){return running;}};
