// Independent synthetic check of the room benchmark's PNG/readback pipeline.
// No game state or identifying browser information is collected.
const $=id=>document.getElementById(id);
let WIDTH=320, HEIGHT=180;
const HEADER=36;
let result=null, exportedBlob=null, previewUrl=null;
function difference(a,b){
  if(a.length!==b.length)throw new Error('Mismatched pixel buffers');
  let sum=0,max=0,over=0,count=0;
  for(let i=0;i<a.length;i++){
    if(i%4===3)continue;
    const d=Math.abs(a[i]-b[i]);sum+=d;max=Math.max(max,d);over+=Number(d>1);count++;
  }
  return {mean:sum/count,max,over,count};
}
function canvas(w,h){const c=document.createElement('canvas');c.width=w;c.height=h;return c;}
function data(c,x=0,y=0,w=c.width,h=c.height){return c.getContext('2d').getImageData(x,y,w,h).data;}
async function image(src){const im=new Image();im.src=src;await im.decode();return im;}
async function decode(src){const im=await image(src), c=canvas(im.naturalWidth,im.naturalHeight);c.getContext('2d').drawImage(im,0,0);return c;}
function encode(c){return new Promise((resolve,reject)=>c.toBlob(b=>b?resolve(b):reject(new Error('PNG encoding failed')),'image/png'));}
async function run(){
  $('run').disabled=true;$('size').disabled=true;$('copy').disabled=true;$('download').disabled=true;$('status').textContent='Testing synthetic captures…';result=null;exportedBlob=null;
  try {
    [WIDTH,HEIGHT]=$('size').value==='target'?[1404,761]:$('size').value==='current'?[1280,694]:[320,180];
    const source=canvas(WIDTH,HEIGHT),sc=source.getContext('2d'),expected=sc.createImageData(WIDTH,HEIGHT);
    // Seeded spatial pattern has flat areas, edges and varied 8-bit colours.
    for(let y=0;y<HEIGHT;y++)for(let x=0;x<WIDTH;x++){
      const i=(y*WIDTH+x)*4, v=(x*13+y*29+(x*y)%251)%256;
      expected.data[i]=x<80?64:v;expected.data[i+1]=x<80?48:(v*3+37)%256;
      expected.data[i+2]=x<80?32:(v*7+71)%256;expected.data[i+3]=255;
    }
    sc.putImageData(expected,0,0);
    const rows=[];
    const check=(name,a,b)=>rows.push({name,...difference(a,b)});
    check('Known input vs source readback',expected.data,data(source));
    const captures=[];
    // Same calls and order as pixels(): drawImage, toDataURL, then getImageData.
    for(let i=0;i<3;i++){
      const c=canvas(WIDTH,HEIGHT),ctx=c.getContext('2d');ctx.drawImage(source,0,0,WIDTH,HEIGHT);
      const png=c.toDataURL('image/png'),rgb=data(c),decoded=await decode(png);
      captures.push({png,rgb,decoded});
      check(`Capture ${i+1}: known input vs readback`,expected.data,rgb);
      check(`Capture ${i+1}: readback vs decoded PNG`,rgb,data(decoded));
    }
    check('Capture 1 vs capture 2 readback',captures[0].rgb,captures[1].rgb);
    check('Capture 1 vs capture 2 decoded PNG',data(captures[0].decoded),data(captures[1].decoded));
    check('Capture 1 vs capture 3 decoded PNG',data(captures[0].decoded),data(captures[2].decoded));
    // Same composite layout, labels, drawImage and toBlob path as downloadPair().
    const [left,right,reference]=await Promise.all(captures.map(c=>image(c.png)));
    const composite=canvas(WIDTH*3,HEIGHT+HEADER),ctx=composite.getContext('2d');
    ctx.fillStyle='#111820';ctx.fillRect(0,0,composite.width,composite.height);
    ctx.fillStyle='#fff';ctx.font='16px system-ui, sans-serif';ctx.fillText('Synthetic image 1',8,24);ctx.fillText('Synthetic image 2',WIDTH+8,24);ctx.fillText('Synthetic image 3',2*WIDTH+8,24);
    ctx.drawImage(left,0,HEADER);ctx.drawImage(right,WIDTH,HEADER);ctx.drawImage(reference,2*WIDTH,HEADER);
    const leftBefore=data(composite,0,HEADER,WIDTH,HEIGHT),rightBefore=data(composite,WIDTH,HEADER,WIDTH,HEIGHT);
    check('Composite: left vs right before PNG',leftBefore,rightBefore);
    check('Composite left vs decoded capture 1',leftBefore,data(captures[0].decoded));
    exportedBlob=await encode(composite);
    const objectUrl=URL.createObjectURL(exportedBlob);let finalCanvas;
    try{finalCanvas=await decode(objectUrl);}finally{URL.revokeObjectURL(objectUrl);}
    const finalLeft=data(finalCanvas,0,HEADER,WIDTH,HEIGHT),finalRight=data(finalCanvas,WIDTH,HEADER,WIDTH,HEIGHT),finalThird=data(finalCanvas,2*WIDTH,HEADER,WIDTH,HEIGHT);
    check('Exported PNG: left vs right',finalLeft,finalRight);
    check('Exported PNG: left vs third',finalLeft,finalThird);
    check('Exported PNG left vs composite left',finalLeft,leftBefore);
    check('Exported PNG left vs known input',finalLeft,expected.data);
    const lines=['Helicity PNG export diagnostic v2',`Synthetic image: ${WIDTH} x ${HEIGHT}; composite: ${WIDTH*3} x ${HEIGHT+HEADER}`,
      'RGB absolute differences: mean/255, maximum/255, channels >1/255 / total channels. Zero means identical under browser readback.',
      ...rows.map(r=>`${r.name}: mean ${r.mean.toFixed(6)}, max ${r.max}, >1 ${r.over}/${r.count}`),
      'Browser readbacks can be modified; independently inspect the downloaded synthetic PNG. No performance measurements or room images are included.'];
    result={rows,text:lines.join('\n')};$('report').value=result.text;
    if(previewUrl)URL.revokeObjectURL(previewUrl);previewUrl=URL.createObjectURL(exportedBlob);$('preview').src=previewUrl;
    $('copy').disabled=false;$('download').disabled=false;$('status').textContent='Complete. Share the diagnostic text and synthetic PNG for independent inspection.';
  }catch(e){$('status').textContent='Diagnostic failed: '+String(e?.message||e);}
  finally{$('run').disabled=false;$('size').disabled=false;}
}
$('run').addEventListener('click',run);
$('copy').addEventListener('click',async()=>{if(!result)return;try{await navigator.clipboard.writeText(result.text);$('status').textContent='Copied. Paste the diagnostic text.';}catch{$('report').focus();$('report').select();$('status').textContent='Text selected; copy it with your usual copy command.';}});
$('download').addEventListener('click',()=>{if(!exportedBlob)return;const url=URL.createObjectURL(exportedBlob),a=document.createElement('a');a.href=url;a.download='helicity-synthetic-export-diagnostic.png';a.click();setTimeout(()=>URL.revokeObjectURL(url),30000);});
window.__roomExportDiagnostic={run,get result(){return result;}};

// Inspect previously saved room captures without uploading the potentially large report.
let inspection=null;
async function inspectRoom(){
  $('inspect').disabled=true;$('copy-inspection').disabled=true;$('inspect-status').textContent='Reading selected files locally…';inspection=null;
  try {
    const reportFile=$('room-report').files?.[0],comparisonFile=$('room-comparison').files?.[0];
    if(!reportFile || !comparisonFile)throw new Error('Select both the full report JSON and the comparison PNG.');
    const phase=$('room-scenario').value,index=Number($('room-frame').value);
    if(!['walk','curtain','sun'].includes(phase) || !Number.isInteger(index) || index<0 || index>999)throw new Error('Invalid scenario or frame.');
    const r=JSON.parse(await reportFile.text());
    if(r?.schema!=='helicity-room-benchmark' || !Array.isArray(r.captures))throw new Error('Select a full room benchmark report, not the small summary.');
    const a=r.captures.find(x=>x.phase===phase&&x.mode==='standard'&&x.index===index);
    const b=r.captures.find(x=>x.phase===phase&&x.mode==='experimental'&&x.index===index);
    const reference=(r.references || []).find(x=>x.phase===phase&&x.index===index&&x.png);
    const reported=(r.imageComparisons || []).find(x=>x.phase===phase&&x.index===index);
    if(!a?.png || !b?.png)throw new Error('The full report does not contain both images at that scenario and frame.');
    if(!reported)throw new Error('The full report has no recorded comparison for that scenario and frame.');
    const objectUrl=URL.createObjectURL(comparisonFile);let comparison;
    try{comparison=await decode(objectUrl);}finally{URL.revokeObjectURL(objectUrl);}
    const [left,right,ref]=await Promise.all([decode(a.png),decode(b.png),reference?decode(reference.png):null]);
    const w=left.width,h=left.height;
    if(right.width!==w || right.height!==h || comparison.width!==(ref?3:2)*w || comparison.height!==h+HEADER || (ref && (ref.width!==w || ref.height!==h)))
      throw new Error('Image dimensions do not match this report and frame. Select its original comparison PNG.');
    const rows=[];
    const check=(name,x,y)=>rows.push({name,...difference(x,y)});
    const leftPixels=data(left),rightPixels=data(right),pairLeft=data(comparison,0,HEADER,w,h),pairRight=data(comparison,w,HEADER,w,h);
    check('Original capture PNGs: standard vs experiment',leftPixels,rightPixels);
    check('Saved comparison left vs original standard PNG',pairLeft,leftPixels);
    check('Saved comparison middle vs original experiment PNG',pairRight,rightPixels);
    if(ref)check('Saved comparison right vs original reference PNG',data(comparison,w*2,HEADER,w,h),data(ref));
    check('Saved comparison: left vs middle',pairLeft,pairRight);
    // Recreate the export from the report's actual PNG captures, in this browser.
    const [leftIm,rightIm,refIm]=await Promise.all([image(a.png),image(b.png),reference?image(reference.png):null]);
    const c=canvas((ref?3:2)*w,h+HEADER),ctx=c.getContext('2d');
    ctx.fillStyle='#111820';ctx.fillRect(0,0,c.width,c.height);ctx.fillStyle='#fff';ctx.font='16px system-ui, sans-serif';
    ctx.fillText('Standard · '+phase+' · frame '+index,8,24);
    ctx.fillText((r.method?.experimentalPath==='mask'?'Floor visibility mask':r.method?.experimentalPath==='floor'?'Floor regions':'Experimental window')+' · '+phase+' · frame '+index,w+8,24);
    ctx.drawImage(leftIm,0,HEADER);ctx.drawImage(rightIm,w,HEADER);
    if(refIm){ctx.fillText('2× sampling reference (not ground truth)',2*w+8,24);ctx.drawImage(refIm,2*w,HEADER);}
    const freshLeft=data(c,0,HEADER,w,h),freshRight=data(c,w,HEADER,w,h);
    check('Recreated composite: left vs original standard PNG',freshLeft,leftPixels);
    check('Recreated composite: middle vs original experiment PNG',freshRight,rightPixels);
    const freshBlob=await encode(c),freshUrl=URL.createObjectURL(freshBlob);let fresh;
    try{fresh=await decode(freshUrl);}finally{URL.revokeObjectURL(freshUrl);}
    check('Recreated exported PNG: left vs original standard PNG',data(fresh,0,HEADER,w,h),leftPixels);
    check('Recreated exported PNG: middle vs original experiment PNG',data(fresh,w,HEADER,w,h),rightPixels);
    check('Saved comparison left vs recreated exported PNG left',pairLeft,data(fresh,0,HEADER,w,h));
    const format=r=>`mean ${r.mean.toFixed(6)}/255, max ${r.max}/255, >1 ${r.over}/${r.count}`;
    const lines=['Helicity room capture inspection v1',`Scenario ${phase}, frame ${index}; panel ${w} x ${h}; ${ref?'three':'two'} panels.`,
      `Benchmark-reported standard vs experiment: mean ${Number(reported.meanAbsolute8bit).toFixed(6)}/255, max ${reported.max8bit}/255, >1 ${reported.channelsOverOne}/${reported.channels}`,
      ...rows.map(r=>`${r.name}: ${format(r)}`),
      'Only local file readback was used. Browser or extension modifications may affect the measurements; no report or images were uploaded.'];
    inspection={rows,text:lines.join('\n')};$('inspection').value=inspection.text;$('copy-inspection').disabled=false;
    $('inspect-status').textContent='Complete. Copy the inspection text; the selected files remain on this device.';
  }catch(e){$('inspect-status').textContent='Inspection failed: '+String(e?.message||e);}
  finally{$('inspect').disabled=false;}
}
$('inspect').addEventListener('click',inspectRoom);
$('copy-inspection').addEventListener('click',async()=>{if(!inspection)return;try{await navigator.clipboard.writeText(inspection.text);$('inspect-status').textContent='Copied. Paste the inspection text.';}catch{$('inspection').focus();$('inspection').select();$('inspect-status').textContent='Text selected; copy it with your usual copy command.';}});
window.__roomExportDiagnostic.inspectRoom=inspectRoom;
Object.defineProperty(window.__roomExportDiagnostic,'inspection',{get:()=>inspection});
