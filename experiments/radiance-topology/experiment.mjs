// An intentionally small, CPU-side falsification experiment, not the game renderer.
// Geometry is a room proxy; all three paths use exactly the same opaque materials.
import { performance } from 'node:perf_hooks';

const W = 160, H = 100, NEAR = 0.05;
const materials = {
  wall: [0.38, 0.35, 0.32], sun: [0.82, 0.72, 0.55],
  floor: [0.32, 0.36, 0.29], ceiling: [0.34, 0.31, 0.28],
  cabinet: [0.36, 0.23, 0.13], side: [0.27, 0.25, 0.23],
};
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const sub = (a,b) => a.map((v,i)=>v-b[i]);
const cross = (a,b) => [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
const dot = (a,b) => a.reduce((s,v,i)=>s+v*b[i],0);
const color = name => materials[name];
const quad = (a,b,c,d,mat) => [{v:[a,b,c],mat},{v:[a,c,d],mat}];
function backRect(x0,y0,x1,y1,mat) {
  if (x1-x0 < 1e-8 || y1-y0 < 1e-8) return [];
  return quad([x0,y0,-4],[x1,y0,-4],[x1,y1,-4],[x0,y1,-4],mat);
}
function box(x0,y0,z0,x1,y1,z1,mat) {
  const a=[x0,y0,z0], b=[x1,y0,z0], c=[x1,y1,z0], d=[x0,y1,z0];
  const e=[x0,y0,z1], f=[x1,y0,z1], g=[x1,y1,z1], h=[x0,y1,z1];
  return [...quad(a,b,c,d,mat),...quad(e,f,g,h,mat),...quad(a,e,h,d,mat),
    ...quad(b,f,g,c,mat),...quad(d,c,g,h,mat),...quad(a,b,f,e,mat)];
}
// Parallel rays project a rectangular aperture at z=0 onto the rear wall
// at z=-4. The direction is [sun/4, 0, -1], so sun shifts the patch by sun
// metres. The curtain covers from the top. This deliberately excludes all
// other occluders, solar elevation and penumbrae; it is not the shipped room.
function patch(s) {
  const left=clamp(-1.7+s.sun,-3,3), right=clamp(0.6+s.sun,-3,3);
  const bottom=0.45, top=2.35;
  return {x0:left,x1:right,y0:bottom,y1:bottom+(top-bottom)*(1-clamp(s.curtain,0,1))};
}
function rearSurface(s, split) {
  const p=patch(s);
  let rear;
  if (split) rear=[...backRect(-3,0,p.x0,3,'wall'),...backRect(p.x1,0,3,3,'wall'),
    ...backRect(p.x0,0,p.x1,p.y0,'wall'),...backRect(p.x0,p.y1,p.x1,3,'wall'),
    ...backRect(p.x0,p.y0,p.x1,p.y1,'sun')];
  else rear=backRect(-3,0,3,3,'wall');
  return rear;
}
function staticSurfaces() {
  return [
    ...quad([-3,0,0],[3,0,0],[3,0,-4],[-3,0,-4],'floor'),
    ...quad([-3,3,0],[3,3,0],[3,3,-4],[-3,3,-4],'ceiling'),
    ...quad([-3,0,0],[-3,0,-4],[-3,3,-4],[-3,3,0],'side'),
    ...quad([3,0,0],[3,0,-4],[3,3,-4],[3,3,0],'side'),
    ...box(1.05,0,-3.65,2.55,2.5,-3.05,'cabinet')];
}
function surfaces(s, split) { return {rear:rearSurface(s, split), staticParts:staticSurfaces()}; }
function pixelColor(mat,point,s,split) {
  if (!split && mat==='wall') {
    const p=patch(s);
    if(point[0]>=p.x0 && point[0]<=p.x1 && point[1]>=p.y0 && point[1]<=p.y1) return color('sun');
  }
  return color(mat);
}
function basis(s) {
  const sn=Math.sin(s.yaw), cs=Math.cos(s.yaw);
  return {origin:[s.x,1.5,1.0],right:[cs,0,sn],up:[0,1,0],forward:[sn,0,-cs]};
}
// Project to camera space and clip triangles to near plane before projection.
function projected(tris,s) {
  const b=basis(s), out=[];
  for(const tri of tris) {
    let poly=tri.v.map(v=>{const p=sub(v,b.origin);return {x:dot(p,b.right),y:dot(p,b.up),z:dot(p,b.forward),world:v};});
    let clipped=[];
    for(let i=0;i<poly.length;i++) {
      const a=poly[i],c=poly[(i+1)%poly.length], ain=a.z>=NEAR, cin=c.z>=NEAR;
      if(ain) clipped.push(a);
      if(ain!==cin) { const t=(NEAR-a.z)/(c.z-a.z);clipped.push({x:a.x+t*(c.x-a.x),y:a.y+t*(c.y-a.y),z:NEAR,world:a.world.map((v,k)=>v+t*(c.world[k]-v))}); }
    }
    for(let i=1;i+1<clipped.length;i++) {
      let v=[clipped[0],clipped[i],clipped[i+1]].map(p=>({...p,sx:W/2+(p.x/p.z)*W/2,sy:H/2-(p.y/p.z)*W/2}));
      out.push({v,mat:tri.mat});
    }
  }
  return out;
}
function createImage(){return new Float32Array(W*H*3);}
function put(img,i,c){img[i*3]=c[0];img[i*3+1]=c[1];img[i*3+2]=c[2];}
function edge(a,b,x,y){return (x-a.sx)*(b.sy-a.sy)-(y-a.sy)*(b.sx-a.sx);}
function raster(tris,s,split) {
  let img=createImage(), depth=new Float64Array(W*H); depth.fill(Infinity);
  let shade=0, covered=0;
  for(const tri of tris){
    const [a,b,c]=tri.v, area=edge(a,b,c.sx,c.sy);if(Math.abs(area)<1e-9)continue;
    const x0=clamp(Math.floor(Math.min(a.sx,b.sx,c.sx)),0,W-1),x1=clamp(Math.ceil(Math.max(a.sx,b.sx,c.sx)),0,W-1);
    const y0=clamp(Math.floor(Math.min(a.sy,b.sy,c.sy)),0,H-1),y1=clamp(Math.ceil(Math.max(a.sy,b.sy,c.sy)),0,H-1);
    for(let y=y0;y<=y1;y++)for(let x=x0;x<=x1;x++){
      const px=x+.5,py=y+.5,wa=edge(b,c,px,py)/area,wb=edge(c,a,px,py)/area,wc=1-wa-wb;
      if(wa < -1e-10 || wb < -1e-10 || wc < -1e-10)continue;
      const inv=wa/a.z+wb/b.z+wc/c.z, z=1/inv, idx=y*W+x; covered++;
      if(z>=depth[idx]-1e-9)continue;
      depth[idx]=z;
      if(split) put(img,idx,color(tri.mat));
      else {
        const p=[0,1,2].map(k=>(wa*a.world[k]/a.z+wb*b.world[k]/b.z+wc*c.world[k]/c.z)*z);
        put(img,idx,pixelColor(tri.mat,p,s,false));shade++;
      }
    }
  }
  return {img,shade,covered};
}
function reference(tris,s) {
  const b=basis(s),img=createImage();let tests=0;
  for(let y=0;y<H;y++)for(let x=0;x<W;x++) {
    const u=(x+.5-W/2)/(W/2),v=(H/2-y-.5)/(W/2);
    const d=b.forward.map((n,i)=>n+u*b.right[i]+v*b.up[i]);let best=Infinity,hit=null;
    for(const tri of tris){
      tests++;const [a,bb,c]=tri.v,e1=sub(bb,a),e2=sub(c,a),h=cross(d,e2),det=dot(e1,h);
      if(Math.abs(det)<1e-10)continue;const inv=1/det,tvec=sub(b.origin,a),uu=dot(tvec,h)*inv;
      if(uu<0||uu>1)continue;const q=cross(tvec,e1),vv=dot(d,q)*inv;if(vv<0||uu+vv>1)continue;
      const t=dot(e2,q)*inv;if(t>=NEAR && t<best-1e-9){best=t;hit=tri;}
    }
    if(hit) put(img,y*W+x,pixelColor(hit.mat,b.origin.map((v,i)=>v+best*d[i]),s,false));
  }
  return {img,tests};
}
function compare(a,b){let sum=0,max=0,n=0;for(let i=0;i<a.length;i++){let d=Math.abs(a[i]-b[i]);sum+=d*d;max=Math.max(max,d);if(d>1/255)n++;}return {rmse:Math.sqrt(sum/a.length),max,channelsOver1Lsb:n};}
class RegionCompiler {
  constructor(){this.old=null;this.staticProjected=null;this.rearProjected=null;this.compileCount=0;}
  run(s){
    const camera=!this.old || s.x!==this.old.x || s.yaw!==this.old.yaw;
    const light=!this.old || s.curtain!==this.old.curtain || s.sun!==this.old.sun;
    let staticRebuilt=false,rearRebuilt=false;
    if(camera){this.staticProjected=projected(staticSurfaces(),s);staticRebuilt=true;}
    if(camera||light){this.rearProjected=projected(rearSurface(s,true),s);rearRebuilt=true;}
    this.compileCount+=Number(staticRebuilt)+Number(rearRebuilt);this.old={...s};
    return {triangles:[...this.rearProjected,...this.staticProjected],staticRebuilt,rearRebuilt};
  }
}
const now=()=>performance.now();
function sample(s,compiler){
  let t=now(), scene=surfaces(s,false), ref=reference([...scene.rear,...scene.staticParts],s), rayMs=now()-t;
  t=now();let conventionalProjection=projected([...scene.rear,...scene.staticParts],s), conventional=raster(conventionalProjection,s,false), conventionalMs=now()-t;
  t=now();let regions=compiler.run(s),compileMs=now()-t;t=now();let result=raster(regions.triangles,s,true),fillMs=now()-t;
  return {s,rayMs,conventionalMs,compileMs,fillMs,rayTests:ref.tests,conventionalShadeEvaluations:conventional.shade,
    conventionalCoveredFragments:conventional.covered, regionCoveredFragments:result.covered,regionTriangles:regions.triangles.length,
    staticRebuilt:regions.staticRebuilt,rearRebuilt:regions.rearRebuilt,
    rasterError:compare(ref.img,conventional.img),regionError:compare(ref.img,result.img),reference:ref.img,region:result.img};
}
function run(){
 const compiler=new RegionCompiler(), states=[
  {name:'initial',x:0,yaw:0,curtain:0,sun:0},
  {name:'unchanged',x:0,yaw:0,curtain:0,sun:0},
  {name:'curtain',x:0,yaw:0,curtain:.47,sun:0},
  {name:'sun',x:0,yaw:0,curtain:.47,sun:.35},
  {name:'camera',x:.3,yaw:.12,curtain:.47,sun:.35},
  {name:'closed curtain',x:.3,yaw:.12,curtain:1,sun:.35},
 ];
 // Warm the JS engine before timing. These numbers are CPU timings, not GPU timings.
 for(let i=0;i<3;i++) sample(states[0],new RegionCompiler());
 const results=states.map(s=>sample(s,compiler));
 for(let i=1;i<results.length;i++){
   // Compare actual image changes between adjacent frames, not just static output.
   let rd=results[i].reference.map((v,j)=>v-results[i-1].reference[j]);
   let ed=results[i].region.map((v,j)=>v-results[i-1].region[j]);
   results[i].temporalDeltaError=compare(rd,ed);
 }
 return results.map(({reference,region,...rest})=>rest);
}
export {run, compare, patch, surfaces, projected, raster, reference, RegionCompiler, W, H};
if (import.meta.url===new URL(process.argv[1], 'file://').href) console.log(JSON.stringify({note:'CPU-only room proxy; timings are not GPU performance or a DLSS comparison',width:W,height:H,results:run()},null,2));
