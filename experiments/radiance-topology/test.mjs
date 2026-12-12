import assert from 'node:assert/strict';
import { run, surfaces, projected, raster, reference, RegionCompiler, compare } from './experiment.mjs';
const results=run();
for(const r of results){
  assert.equal(r.regionError.channelsOver1Lsb,0,`region mismatch: ${r.s.name}`);
  assert.equal(r.rasterError.channelsOver1Lsb,0,`raster mismatch: ${r.s.name}`);
  if(r.temporalDeltaError) assert.equal(r.temporalDeltaError.channelsOver1Lsb,0,`temporal mismatch: ${r.s.name}`);
}
assert.deepEqual(results.map(r=>[r.staticRebuilt,r.rearRebuilt]),
  [[true,true],[false,false],[false,true],[false,true],[true,true],[false,true]]);
// Seeded sweep covers different projection, sun position, curtain extremes,
// occlusion and near-edge alignments; no randomized test flakiness.
let seed=7817;const random=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/4294967296);
const compiler=new RegionCompiler();
for(let i=0;i<30;i++){
 const s={x:(random()-.5)*1.2,yaw:(random()-.5)*.5,curtain:i%10===0?1:random(),sun:(random()-.5)*3};
 const scene=surfaces(s,false), ref=reference([...scene.rear,...scene.staticParts],s).img;
 const conventional=raster(projected([...scene.rear,...scene.staticParts],s),s,false).img;
 const reconstructed=raster(compiler.run(s).triangles,s,true).img;
 assert.equal(compare(ref,conventional).channelsOver1Lsb,0,`conventional sweep ${i}`);
 assert.equal(compare(ref,reconstructed).channelsOver1Lsb,0,`region sweep ${i}`);
}
// Changing only a light cause must not invalidate unrelated static projection.
const s={x:0,yaw:0,curtain:.2,sun:0};compiler.run(s);
const moved=compiler.run({...s,curtain:.8});assert.equal(moved.staticRebuilt,false);assert.equal(moved.rearRebuilt,true);
console.log('radiance-topology prototype: six transitions and 30 deterministic views pass');
