// A conservative partition of the actual horizontal room floor by the window's
// projected solar penumbra. Coordinates and optical parameters are supplied by
// the renderer; no scene geometry is duplicated here. Each convex polygon is
// drawn separately. A dark polygon guarantees apertureVis == 0; candidate
// polygons must still evaluate the complete aperture, cloth and blind shader.
// This deliberately ignores furniture occlusion, which the scene shader resolves.
const EPS = 0.002; // extra metres around the penumbra for float/raster safety

function clip(poly, plane, inside) {
  if (!poly.length) return [];
  const result = [];
  let a = poly[poly.length - 1], da = plane(a);
  for (const b of poly) {
    const db = plane(b);
    const ia = inside ? da >= 0 : da <= 0;
    const ib = inside ? db >= 0 : db <= 0;
    if (ia !== ib) {
      const t = da / (da - db);
      result.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
    if (ib) result.push(b);
    a = b; da = db;
  }
  return result;
}

export function compileFloorRegions({roomLo, roomHi, winC, winHalf, sun, sunHalfAngle}) {
  const rectangle = [[roomLo[0],roomLo[2]], [roomHi[0],roomLo[2]],
    [roomHi[0],roomHi[2]], [roomLo[0],roomHi[2]]];
  if (![...roomLo,...roomHi,...winC,...winHalf,...sun,sunHalfAngle].every(Number.isFinite) ||
      roomHi[0] <= roomLo[0] || roomHi[2] <= roomLo[2] || sunHalfAngle < 0 || sunHalfAngle >= 1.5) {
    // Caller falls back to the ordinary full-screen pass for malformed inputs.
    return null;
  }
  if (sun[2] >= -1e-4) return [{kind:'dark', points:rectangle}];
  const wallZ = roomLo[2], rx = sun[0] / sun[2], ry = sun[1] / sun[2];
  const pen = Math.max((roomHi[2] - wallZ) / -sun[2] * Math.tan(sunHalfAngle), 1e-4) + EPS;
  const qx = ([x,z]) => x + (wallZ-z)*rx;
  const qy = ([,z]) => roomLo[1] + (wallZ-z)*ry;
  const planes = [p => qx(p) - (winC[0]-winHalf[0]-pen),
    p => (winC[0]+winHalf[0]+pen) - qx(p),
    p => qy(p) - (winC[1]-winHalf[1]-pen),
    p => (winC[1]+winHalf[1]+pen) - qy(p)];
  let remaining = rectangle;
  const result = [];
  for (const plane of planes) {
    const dark = clip(remaining, plane, false);
    if (dark.length >= 3) result.push({kind:'dark', points:dark});
    remaining = clip(remaining, plane, true);
    if (remaining.length < 3) break;
  }
  if (remaining.length >= 3) result.push({kind:'candidate', points:remaining});
  return result;
}

// Offset convex regions slightly to cover rasterisation cracks at shared edges.
// Candidate polygons are expanded *more* and drawn last: any dark overshoot
// into a potentially lit area is overwritten by the complete lighting shader.
// The scene fragment still rejects anything that is not the actual floor.
export function floorRegionTriangles(region, y) {
  const original = region.points;
  let area = 0;
  for (let i=0;i<original.length;i++) {
    const a=original[i], b=original[(i+1)%original.length];
    area += a[0]*b[1]-b[0]*a[1];
  }
  if (Math.abs(area) < 1e-10) return new Float32Array();
  const m = region.kind === 'candidate' ? 0.006 : 0.003;
  const xs=original.map(p=>p[0]), zs=original.map(p=>p[1]);
  const lx=Math.min(...xs)-m*4,hx=Math.max(...xs)+m*4;
  const lz=Math.min(...zs)-m*4,hz=Math.max(...zs)+m*4;
  let points=[[lx,lz],[hx,lz],[hx,hz],[lx,hz]];
  const sign=area>0 ? 1 : -1;
  for (let i=0;i<original.length;i++) {
    const a=original[i],b=original[(i+1)%original.length];
    const dx=b[0]-a[0],dz=b[1]-a[1],len=Math.hypot(dx,dz);
    if(len < 1e-10) continue;
    points=clip(points, p=>sign*(dx*(p[1]-a[1])-dz*(p[0]-a[0]))+m*len, true);
  }
  const out=[];
  for (let i=1; i+1<points.length; i++) {
    for (const p of [points[0], points[i], points[i+1]]) out.push(p[0], y, p[1]);
  }
  return new Float32Array(out);
}
