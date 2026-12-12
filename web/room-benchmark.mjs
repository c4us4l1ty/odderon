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
let playback = null, reviewCount = CAPTURES;
let result = null, stopped = false, running = false, initialViewport = null, captureWidth = 1280, referenceBuffer = null;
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
       window.devicePixelRatio!==initialViewport.dpr || o.cache.w!==(referenceBuffer?.width ?? initialViewport.bufferWidth) || o.cache.h!==(referenceBuffer?.height ?? initialViewport.bufferHeight))
      throw new Error('Viewport, pixel ratio or drawing buffer changed during the run; retry at a fixed size.');
  }
}
async function waitForShade(o,before){
  const deadline=performance.now()+(referenceBuffer?120000:30000);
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
  if(o.floorRegions.enabled && o.floorRegions.strategy==='mask' && o.floorRegions.lastFrame?.strategy!=='mask')
    throw new Error((o.floorRegions.lastFrame?.reason || 'visibility-mask path did not run')+'; experimental result would be invalid.');
  return {pose,waitForSubmissionMs:performance.now()-start,cpuShadeSubmissionMs:o.cache.lastFullShadeMs,
    floorRegionWork:o.floorRegions.enabled && o.floorRegions.lastFrame ? {...o.floorRegions.lastFrame} : null};
}
function pixels(o, supersample=1){
  const {gl,cache}=o, previous=gl.getParameter(gl.READ_FRAMEBUFFER_BINDING);
  const raw=new Uint8Array(cache.w*cache.h*4);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER,cache.fbo);
  gl.readPixels(0,0,cache.w,cache.h,gl.RGBA,gl.UNSIGNED_BYTE,raw);
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER,previous);
  const error=gl.getError();if(error!==gl.NO_ERROR)throw new Error('WebGL readback error '+error);
  const source=document.createElement('canvas');source.width=cache.w/supersample;source.height=cache.h/supersample;
  const ctx=source.getContext('2d'), img=ctx.createImageData(source.width,source.height),row=cache.w*4;
  if(supersample===1) {
    for(let y=0;y<cache.h;y++)img.data.set(raw.subarray((cache.h-1-y)*row,(cache.h-y)*row),y*row);
  } else {
    // Exact 2x2 box average of encoded RGBA8 values, not linear-light filtering.
    for(let y=0;y<source.height;y++)for(let x=0;x<source.width;x++)for(let c=0;c<4;c++){
      const p=(cache.h-1-2*y)*row+8*x+c;
      img.data[(y*source.width+x)*4+c]=Math.round((raw[p]+raw[p+4]+raw[p-row]+raw[p-row+4])/4);
    }
  }
  ctx.putImageData(img,0,0);
  const output=document.createElement('canvas');const scale=Math.min(1,captureWidth/source.width);
  output.width=Math.max(1,Math.round(source.width*scale));output.height=Math.max(1,Math.round(source.height*scale));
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
  if(a)$('standard').src=a.png; else $('standard').removeAttribute('src');
  if(b)$('experimental').src=b.png; else $('experimental').removeAttribute('src');
  $('frame-number').textContent=String(i);
  const reference=(result.references || []).find(x=>x.phase===key);
  $('reference-note').textContent=reference ? (reference.error ? ' Reference unavailable: '+reference.error : ' Reference available at frame '+reference.index+'.') : '';
  const ref=reference?.index===i && reference.png ? reference : null;
  $('reference-figure').hidden=!ref;if(ref)$('reference-image').src=ref.png;else $('reference-image').removeAttribute('src');
}
function compactText(r){
  const m=r.metadata || {}, c=m.canvas || {}, method=r.method || {}, gpu=r.gpu || {};
  const number=(n,d=1)=>Number.isFinite(n)?n.toFixed(d):'unavailable';
  const lines=[
    `Helicity room benchmark v${r.version ?? '?'} · ${r.complete?'complete':'INCOMPLETE'}${method.quickMode?' · QUICK TEST ONLY':''}`,
    `Recorded: ${m.recordedAt ?? 'unavailable'}`,
    `GPU: ${m.gpuVendor ?? 'unavailable'} / ${m.gpuRenderer ?? 'unavailable'}`,
    `Browser: ${m.userAgent ?? 'unavailable'}`,
    `Notes: ${m.deviceNotes || '(none)'}`,
    `Canvas: ${c.width ?? '?'} x ${c.height ?? '?'} · DPR ${c.devicePixelRatio ?? '?'} · scale ${c.renderScale ?? '?'}`,
    `Reported device RAM: ${m.browserReportedDeviceMemoryGiB == null?'unavailable':m.browserReportedDeviceMemoryGiB+' GiB'} · JS heap: ${m.jsHeapUsedBytes == null?'unavailable':m.jsHeapUsedBytes+' bytes'}`,
    `Known RGBA8 cache/probe allocations: ${m.knownRgba8CacheAndProbeBytes == null?'unavailable':m.knownRgba8CacheAndProbeBytes+' bytes'} (not total GPU memory)`,
    `Experiment: ${method.experimentalPath === 'mask' ? 'floor regions (visibility mask)' : method.experimentalPath === 'floor' ? 'floor regions (retrace)' : 'compiled window lighting'}`,
    `Kernel: ${m.kernelAvailable?'available':'unavailable'} · steps/pass: ${method.steps ?? '?'} · captures/mode/scenario: ${method.capturesPerPhaseAndMode ?? '?'}`,
    `GPU timer: ${gpu.supported?'supported':'unavailable'} · valid ${gpu.samples?.length ?? 0} · disjoint ${gpu.disjoint ?? 0} · dropped ${gpu.dropped ?? 0} · unready ${gpu.unready ?? 0}`,
    '', 'Per pass: submit wait median/p95; CPU shade submission median/p95; GPU shade draw median/p95 (sample count). All in ms.',
    'Submit wait includes scheduling; CPU submission is not GPU completion or presented FPS. GPU time excludes blit and presentation; buffer uploads may contribute.'
  ];
  for(const row of r.passes || []){
    const a=row.waitForSubmission || {},b=row.cpuShadeSubmission || {};
    const g=(gpu.byPass || []).find(x=>x.phase===row.phase&&x.pass===row.pass);
    lines.push(`${row.phase} / ${row.pass} (n=${a.count ?? row.measurements?.length ?? 0}): wait ${number(a.medianMs)}/${number(a.p95Ms)}; CPU ${number(b.medianMs)}/${number(b.p95Ms)}; GPU ${g?.count?number(g.medianMs,2)+'/'+number(g.p95Ms,2)+' (n='+g.count+')':'unavailable'}`);
  }
  if(method.experimentalPath==='floor' || method.experimentalPath==='mask') {
    const work=(r.passes || []).filter(p=>p.pass==='experimental').flatMap(p=>(p.measurements || []).map(m=>m.floorRegionWork).filter(Boolean));
    if(work.length)lines.push(`Floor-region work (sampled frames): draws ${Math.min(...work.map(w=>w.drawCalls))}–${Math.max(...work.map(w=>w.drawCalls))} incl. full-screen; region triangles ${Math.min(...work.map(w=>w.triangles))}–${Math.max(...work.map(w=>w.triangles))}; uploaded bytes ${Math.min(...work.map(w=>w.uploadedBytes))}–${Math.max(...work.map(w=>w.uploadedBytes))} per frame. These are not GPU instruction or fragment counts.`);
  }
  if(method.experimentalPath==='mask') {
    const work=(r.passes || []).filter(p=>p.pass==='experimental').flatMap(p=>(p.measurements || []).map(m=>m.floorRegionWork).filter(Boolean));
    const nominal=work.find(w=>w.maskNominalBytes>0)?.maskNominalBytes;
    lines.push(`Visibility mask: ${nominal ?? 'unavailable'} nominal R8 bytes at render size (actual allocation and traffic unknown); up to 10 mask texel reads per region fragment. Occlusion-boundary pixels still retrace visibility.`);
    for(const m of r.maskSamples || []) lines.push(`${m.phase} mask sample: ${m.error ? 'unavailable ('+m.error+')' : m.interiorFloorPixels+' interior floor pixels, '+m.boundaryFloorPixels+' boundary floor pixels at '+m.width+'x'+m.height+'; unique pixels, not invocation or GPU instruction counts'}`);
  }
  for(const phase of PHASES){
    const list=(r.imageComparisons || []).filter(x=>x.phase===phase&&Number.isFinite(x.meanAbsolute8bit));
    if(list.length){const channels=list.reduce((s,x)=>s+(x.channels || 0),0);
      const sum=list.reduce((s,x)=>s+x.meanAbsolute8bit*(x.channels || 0),0);
      lines.push(`A/B ${phase}: ${list.length} paired captures · weighted mean absolute RGB difference ${channels?number(sum/channels,4):'unavailable'}/255 · max ${Math.max(...list.map(x=>x.max8bit || 0))}/255 · channels > 1: ${list.reduce((s,x)=>s+(x.channelsOverOne || 0),0)}/${channels}`);
    }
  }
  const series=(r.staticSeries || []).filter(x=>Number.isFinite(x.meanAbsolute8bit));
  if(series.length)lines.push(`Stationary repeat: ${series.length} adjacent comparisons · largest mean RGB difference ${number(Math.max(...series.map(x=>x.meanAbsolute8bit)),4)}/255 · max channel ${Math.max(...series.map(x=>x.max8bit || 0))}/255`);
  if(r.method?.referenceRequested) {
    lines.push(`Sampling references: ${(r.references || []).filter(x=>x.png).length}/3 · untimed 2x per axis, encoded RGBA8 box average to target then capture resize. Not physical ground truth; grain, derivatives and other resolution-dependent shader behavior differ.`);
    for(const ref of r.references || [])lines.push(`Reference ${ref.phase} frame ${ref.index}: ${ref.error ? 'unavailable: '+ref.error : `${ref.renderWidth}x${ref.renderHeight} to ${ref.targetWidth}x${ref.targetHeight}, exported ${ref.width}x${ref.height}`}`);
  }
  if(r.error)lines.push(`Error: ${r.error}`);
  lines.push('Pixel differences are not perceptual quality or motion-shimmer scores. No tested experiment is a complete region renderer.');
  return lines.join('\n');
}
function showReport(){
  if(!result)return;
  $('experimental-label').textContent=result.method?.experimentalPath==='mask' ? 'Floor regions · visibility mask' : result.method?.experimentalPath==='floor' ? 'Floor regions · retrace' : 'Experimental window';
  $('summary').value=compactText(result);$('summary-section').hidden=false;$('download').disabled=false;
  const captures=Array.isArray(result.captures)?result.captures:[];
  const maxIndex=captures.reduce((n,c)=>Number.isInteger(c.index)?Math.max(n,c.index):n,-1);
  reviewCount=Math.max(1,maxIndex+1);$('frame').max=reviewCount-1;$('frame').value=0;
  $('review').style.display=captures.length?'block':'none';
  if(captures.length)refreshReview();
}
function saveBlob(blob,name){const url=URL.createObjectURL(blob),a=document.createElement('a');a.href=url;a.download=name;a.click();setTimeout(()=>URL.revokeObjectURL(url),30000);}
function downloadSummary(){
  if(!result)return;
  const {captures,references,...rest}=result;
  // Preserve every measurement and pose but do not embed large base64 images.
  const captureIndex=(captures || []).map(({png,...meta})=>meta);
  saveBlob(new Blob([JSON.stringify({...rest,captureIndex,references:(references || []).map(({png,...meta})=>meta)},null,2)],{type:'application/json'}),'helicity-room-summary.json');
}
async function downloadPair(){
  if(!result)return;const phase=$('scenario').value,index=Number($('frame').value);
  const a=result.captures.find(x=>x.phase===phase&&x.mode==='standard'&&x.index===index);
  const b=result.captures.find(x=>x.phase===phase&&x.mode==='experimental'&&x.index===index);
  if(!a||!b){$('copy-status').textContent='Both images are not available for this frame.';return;}
  const load=async src=>{const img=new Image();img.src=src;await img.decode();return img;};
  try {
    const ref=(result.references || []).find(x=>x.phase===phase&&x.index===index&&x.png);
    const [left,right,reference]=await Promise.all([load(a.png),load(b.png),ref?load(ref.png):null]);
    const width=Math.max(left.naturalWidth,right.naturalWidth),height=Math.max(left.naturalHeight,right.naturalHeight);
    const canvas=document.createElement('canvas');canvas.width=width*(reference?3:2);canvas.height=height+36;
    const ctx=canvas.getContext('2d');ctx.fillStyle='#111820';ctx.fillRect(0,0,canvas.width,canvas.height);
    ctx.fillStyle='#fff';ctx.font='16px system-ui, sans-serif';ctx.fillText('Standard · '+phase+' · frame '+index,8,24);
    ctx.fillText((result.method?.experimentalPath==='mask'?'Floor visibility mask':result.method?.experimentalPath==='floor'?'Floor regions':'Experimental window')+' · '+phase+' · frame '+index,width+8,24);
    ctx.drawImage(left,0,36);ctx.drawImage(right,width,36);
    if(reference){ctx.fillText('2× sampling reference (not ground truth)',width*2+8,24);ctx.drawImage(reference,width*2,36);}
    const blob=await new Promise(resolve=>canvas.toBlob(resolve,'image/png'));
    if(!blob)throw new Error('PNG encoding failed');
    saveBlob(blob,`helicity-${phase}-${index}-comparison.png`);
  }catch(e){$('copy-status').textContent='Could not export pair: '+String(e?.message||e);}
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
function download(){if(result)saveBlob(new Blob([JSON.stringify(result)],{type:'application/json'}),'helicity-room-report.json');}
async function run(){
  if(running)return;running=true;stopped=false;const experiment=$('experiment').value;captureWidth=Number($('capture-size').value);$('experiment').disabled=true;$('capture-size').disabled=true;$('run').disabled=true;$('cancel').disabled=false;$('download').disabled=true;$('load-report').disabled=true;$('summary-section').hidden=true;$('review').style.display='none';
  const o=game();let timerStarted=false;const referenceRequested=$('reference').checked;$('reference').disabled=true;
  const w=$('game').contentWindow;initialViewport={width:w.innerWidth,height:w.innerHeight,dpr:window.devicePixelRatio,bufferWidth:o.cache.w,bufferHeight:o.cache.h};
  result={schema:'helicity-room-benchmark',version:BENCHMARK_VERSION,complete:false,metadata:metadata(o),
    method:{experimentalPath:experiment,referenceRequested,quickMode:QUICK,steps:STEPS,warmup:WARMUP,capturesPerPhaseAndMode:CAPTURES,stationaryRepeats:REPEATS,captureMaxWidth:captureWidth,
      timing:'Scripted input to observed full-shade submission; includes event-loop polling and is not GPU completion or presented FPS.',
      gpu:'Optional disjoint timer queries around full-shade work, including region draws when selected; excludes presentation and blit. The GPU interval can include buffer uploads and scheduling gaps. Missing, disjoint, dropped and unready samples are reported.',
      capture:`Separate untimed pass; PNGs reduced to at most ${captureWidth} pixels wide. Adjacent captures are not motion-compensated stability scores.`,
      sun:'Dates sweep the game’s current declination model; azimuth is fixed and summer elevation is clamped.',
      path:'Scripted camera poses, not actual key input or collision. Thermal trajectory held at a repeatable initial condition.',
      caveat:experiment==='mask'?'Interior reuses a visibility mask; boundary pixels retrace. Extra mask traffic, checks and draws can cost more. Not a complete region renderer.':experiment==='floor'?'Floor polygons still retrace visibility; clear, uploads and extra draws can cost more. Not a complete region renderer.':'Experimental path compiles one window projection, not a complete radiance region renderer.'},
    passes:[],captures:[],references:[],imageComparisons:[],maskSamples:[],staticRepeat:null,staticSeries:[],gpu:null,error:null};
  try {
    if(!o.kernel.module)throw new Error('Thermal kernel unavailable. Build or fetch the WASM module before running.');
    const selectPath=experimental=>{o.setRadianceWindow(experimental && experiment==='window');o.setFloorMask(experimental && experiment==='mask');o.setFloorRegions(experimental && (experiment==='floor'||experiment==='mask'));};
    o.setInstrument(false);o.setRadianceDebug(false);o.setFloorDebug(false);selectPath(false);o.freezeSun(true);o.startRoomBenchmarkGpu();timerStarted=true;
    for(const phase of PHASES)for(const pass of PASSES){
      checkCancelled();selectPath(pass==='experimental');o.roomBenchmarkGpu.tag=`${phase}/${pass}/warmup`;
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
      selectPath(mode==='experimental');
      for(let i=0;i<CAPTURES;i++){
        $('progress').textContent=`Capturing ${phase} · ${mode} · ${i+1}/${CAPTURES}`;
        const t=i/(CAPTURES-1),p=await shade(o,phase,t),image=pixels(o);
        result.captures.push({phase,mode,index:i,pose:p.pose,width:image.width,height:image.height,png:image.png});
        if(experiment==='mask' && mode==='experimental' && i===0) {
          try { const m=o.inspectFloorMask(); result.maskSamples.push(m ? {phase,index:i,...m} : {phase,index:i,error:'mask unavailable'}); }
          catch(e) {result.maskSamples.push({phase,index:i,error:String(e?.message||e)});}
        }
        const key=`${phase}/${i}`;
        if(mode==='standard')cached.set(key,image.rgb);
        else {result.imageComparisons.push({phase,index:i,...difference(cached.get(key),image.rgb)});cached.delete(key);}
      }
    }
    // A stationary re-shade comparison can detect raw pixel instability, but
    // does not measure motion shimmer or replace human review of the sequences.
    selectPath(false);await shade(o,'curtain',0);let previous=pixels(o);
    for(let i=1;i<REPEATS;i++){
      $('progress').textContent=`Checking stationary repeatability ${i+1}/${REPEATS}`;
      await shade(o,'curtain',0);const current=pixels(o);
      result.staticSeries.push({index:i,...difference(previous.rgb,current.rgb)});previous=current;
    }
    result.staticRepeat=result.staticSeries[0] ?? null;
    if(referenceRequested){
      const index=Math.floor((CAPTURES-1)/2), t=index/(CAPTURES-1);
      try {
        checkCancelled();selectPath(false);
        referenceBuffer=o.beginRoomReference();
        for(const phase of PHASES){
          $('progress').textContent=`Untimed 2× sampling reference · ${phase} (may be slow)`;
          const p=await shade(o,phase,t);checkCancelled();
          if(o.gl.drawingBufferWidth!==referenceBuffer.width || o.gl.drawingBufferHeight!==referenceBuffer.height)
            throw new Error('Actual 2x drawing buffer changed.');
          const image=pixels(o,2);
          result.references.push({phase,index,pose:p.pose,renderWidth:referenceBuffer.width,renderHeight:referenceBuffer.height,
            targetWidth:referenceBuffer.targetWidth,targetHeight:referenceBuffer.targetHeight,width:image.width,height:image.height,png:image.png});
        }
      } catch(e) {
        if(stopped || document.hidden)throw e;
        const message=String(e?.message||e);
        // Partial references are retained; every missing scenario is explicitly unavailable.
        for(const phase of PHASES)if(!result.references.some(x=>x.phase===phase))result.references.push({phase,index,error:message});
      } finally { o.endRoomReference();referenceBuffer=null; }
      checkCancelled();
    }
    result.complete=true;
    const gpuCount=result.gpu.samples.length;
    const lines=result.passes.map(p=>`${p.phase} / ${p.pass}: submit-wait median ${p.waitForSubmission.medianMs?.toFixed(1) ?? 'n/a'} ms, p95 ${p.waitForSubmission.p95Ms?.toFixed(1) ?? 'n/a'} ms`).join('\n');
    const gpuLines=result.gpu.byPass.map(p=>`${p.phase} / ${p.pass}: ${p.count ? p.medianMs.toFixed(2)+' ms median (n='+p.count+')' : 'unavailable'}`).join('\n');
    $('result').textContent=`${QUICK ? 'QUICK TEST ONLY — NOT A DEVICE BENCHMARK.\n' : ''}Completed. ${result.passes.length} timing passes, ${result.captures.length} images. GPU shade queries: ${gpuCount} valid; ${result.gpu.disjoint} disjoint, ${result.gpu.dropped} dropped, ${result.gpu.unready} unready.\n\nInput to observed CPU submission (not GPU completion or presented FPS):\n${lines}\n\nGPU full-shade work (not total frame time):\n${gpuLines}\n\nReview the captures, then copy the compact report or export individual image pairs. Image differences are not perceptual-quality scores.`;
    const missingReferences=result.references.filter(x=>x.error).length;
    $('progress').textContent=missingReferences ? `Timing complete; ${missingReferences} sampling reference(s) unavailable. See compact report.` : 'Complete. Copy the compact report or review the images.';showReport();
  }catch(e){result.error=String(e?.message||e);$('progress').textContent='Not complete: '+result.error;$('result').textContent='A partial report is available. Fix the issue and run again for a comparable result.';}
  finally{
    try {
      if(timerStarted)result.gpu=o.stopRoomBenchmarkGpu();
      o.endRoomReference();referenceBuffer=null;
      o.setRadianceWindow(false);o.setFloorRegions(false);o.setFloorMask(false);o.setSunOverride(null);o.freezeSun(false);
    } catch(e) { result.cleanupError=String(e?.message||e); }
    initialViewport=null;running=false;$('experiment').disabled=false;$('capture-size').disabled=false;$('reference').disabled=false;$('load-report').disabled=false;$('run').disabled=false;$('cancel').disabled=true;showReport();
  }
}
$('run').addEventListener('click',run);$('cancel').addEventListener('click',()=>{stopped=true;});$('download').addEventListener('click',download);
$('hide').addEventListener('click',()=>{$('panel').style.display='none';$('show').hidden=false;});
$('show').addEventListener('click',()=>{$('panel').style.display='';$('show').hidden=true;});
$('scenario').addEventListener('change',refreshReview);$('frame').addEventListener('input',refreshReview);
$('play').addEventListener('click',()=>{
  if(playback!==null){clearInterval(playback);playback=null;$('play').textContent='Play captured sequence';return;}
  $('play').textContent='Pause';playback=setInterval(()=>{$('frame').value=(Number($('frame').value)+1)%reviewCount;refreshReview();},125);
});
$('copy-summary').addEventListener('click',async()=>{
  const text=$('summary');text.focus();text.select();
  try {
    if(!navigator.clipboard?.writeText)throw new Error('clipboard unavailable');
    await navigator.clipboard.writeText(text.value);$('copy-status').textContent='Copied. Paste it into the conversation.';
  }catch { $('copy-status').textContent='Text selected. Copy it using Ctrl+C or your device’s copy command.'; }
});
$('download-summary').addEventListener('click',downloadSummary);
$('download-pair').addEventListener('click',downloadPair);
$('load-report').addEventListener('change',async event=>{
  const file=event.target.files?.[0];if(!file)return;
  try {
    const loaded=JSON.parse(await file.text());
    if(loaded?.schema!=='helicity-room-benchmark' || !Array.isArray(loaded.passes) || !Array.isArray(loaded.captures) ||
       loaded.captures.some(c=>!PHASES.includes(c.phase) || !['standard','experimental'].includes(c.mode) ||
         !Number.isInteger(c.index) || c.index<0 || c.index>999 || typeof c.png!=='string' || !c.png.startsWith('data:image/png;base64,')))
      throw new Error('This is not a valid full Helicity room report with local PNG captures.');
    if(loaded.references && (!Array.isArray(loaded.references) || loaded.references.some(c=>!PHASES.includes(c.phase) || !Number.isInteger(c.index) || (c.png!=null && (typeof c.png!=='string' || !c.png.startsWith('data:image/png;base64,'))))))throw new Error('Invalid reference captures.');
    if(playback!==null){clearInterval(playback);playback=null;$('play').textContent='Play captured sequence';}
    result=loaded;showReport();$('result').textContent='Existing report loaded locally. Copy the compact report below; export individual image pairs if useful.';
    $('progress').textContent=loaded.complete?'Existing report loaded. No rerun needed.':'Incomplete report loaded.';
  }catch(e){$('progress').textContent='Could not load report: '+String(e?.message||e);}
  finally{event.target.value='';}
});
$('game').addEventListener('load',async()=>{
  const o=game();if(!o){$('progress').textContent='Room failed to load. Serve this page from the repository server.';return;}
  if(!result)$('progress').textContent='Waiting for the room and thermal kernel…';
  const until=performance.now()+30000;
  while((!o.kernel.module || !o.cache.w || !o.bench.framesDrawn) && !o.kernel.lastError && performance.now()<until)await wait(100);
  if(!o.kernel.module || !o.cache.w || !o.bench.framesDrawn){if(!result)$('progress').textContent='Room or thermal kernel unavailable. Build or fetch the WASM module, then reload.';return;}
  $('run').disabled=false;
  if(!result)$('progress').textContent=QUICK ? 'Quick test mode: not a device benchmark.' : 'Ready. Press Run room benchmark.';
});
window.__roomBenchmark={run,get result(){return result;},get running(){return running;}};
