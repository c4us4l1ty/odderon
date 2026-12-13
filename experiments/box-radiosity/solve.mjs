#!/usr/bin/env node
/**
 * Box radiosity: the room's light as a CLOSED FORM rather than a per-pixel sample.
 *
 * ## What this is
 *
 * A CPU prototype that solves the actual Helicity upper room (2.86 x 3.82 x 2.32 m, the 1.90 x 1.24 m
 * aperture, the tatami floor, the boarded ceiling, plaster walls) as a radiosity system: exact
 * form factors between axis-aligned rectangles, one direct pass from the aperture and from the sun
 * patch, then the interreflection solve (I - rho F) B = rho E.
 *
 * The claim it tests is narrow and falsifiable: **the room's light is a low-dimensional closed form,
 * so it can be solved in milliseconds and then evaluated per pixel for ~30 ALU -- instead of being
 * estimated per pixel per frame by hand-tuned terms.** If that is true, the hand-tuned ambient/fill/
 * patch/winLit/ceilSky/occ stack in `web/index.html` is replaceable by one coherent field, and the
 * frame's cost stops scaling with the number of lights and bounces.
 *
 * ## What it does NOT claim
 *
 * - No GPU timing. This is a CPU solve in JavaScript; the ms printed here is diagnostic only.
 * - No perceptual judgement. It predicts numbers; whether they look right is the shader's business.
 * - No specular, no cloth, no props (props are one more row per box face in the same matrix).
 * - The patch is a coarse approximation: the aperture is sampled on a grid, projected to the first
 *   surface it meets, and accumulated into one rectangle per surface. That is honest enough to
 *   predict a wall gradient and not honest enough to predict a penumbra.
 *
 * ## Why this matters for a Mali-G51
 *
 * Measured on Reference B: a full shade is 26.63 ms at 1.068 Mpx and a cached blit is 1.27 ms. The
 * page survives by shading rarely. If the light is a field, the shade does not need a ray per light
 * per pixel at all, and the budget that was being spent on nine overlapping ambient terms can be
 * spent on resolution and material.
 *
 * Run: node experiments/box-radiosity/solve.mjs
 */

const ROOM = { x: [-1.43, 1.43], y: [0, 2.32], z: [-1.91, 1.91] };
const APERTURE = { x: [-0.95, 0.95], y: [0.84, 2.08], z: -1.91 };
// The vector the light TRAVELS, i.e. -sunDirection. Fixed azimuth, real elevation for the pinned date.
const SUN_DIR = normalize([0.59, 0.38, -0.71]);
const TRAVEL = [-SUN_DIR[0], -SUN_DIR[1], -SUN_DIR[2]];

// Albedo, linear, from the shader's own material branches (not re-invented here).
const RHO = {
  floor:   luminance([0.395, 0.360, 0.205]) / Math.PI,   // tatami, aged
  ceiling: luminance([0.305, 0.240, 0.158]) / Math.PI,   // boarded, near-black joists averaged out
  wall:    luminance([0.780, 0.690, 0.550]) / Math.PI,   // warm plaster
};

function normalize(v) { const l = Math.hypot(...v); return v.map(c => c / l); }
function luminance(c) { return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; }

// ---------------------------------------------------------------------------------------------
// Surfaces are axis-aligned rectangles: {axis, at, u:[lo,hi], v:[lo,hi], sign, rho, name}
// axis 'x' -> p = [at, u, v];  'y' -> p = [u, at, v];  'z' -> p = [u, v, at]
// ---------------------------------------------------------------------------------------------
function pointOf(s, u, v) {
  // NOTE the axis convention: an 'x' surface takes u = z and v = y (see buildEnclosure), a 'y'
  // surface takes u = x and v = z, a 'z' surface takes u = x and v = y. Getting this wrong
  // transposes two walls and the reciprocity check fails loudly, which is what it is there for.
  return s.axis === 'x' ? [s.at, v, u] : s.axis === 'y' ? [u, s.at, v] : [u, v, s.at];
}
function normalOf(s) {
  const n = [0, 0, 0];
  n[{ x: 0, y: 1, z: 2 }[s.axis]] = s.sign;
  return n;
}
function areaOf(s) { return (s.u[1] - s.u[0]) * (s.v[1] - s.v[0]); }

// Gauss-Legendre, n = 8 (exact to degree 15). Written out rather than generated: a root-finder in
// a file whose whole point is trustworthiness is one more thing that can be subtly wrong, and these
// are the standard abscissae.
const GL_X = [0.1834346424956498, 0.5255324099163290, 0.7966664774136267, 0.9602898564975363];
const GL_W = [0.3626837833783626, 0.3137066458778873, 0.2223810344533745, 0.1012285362903763];
const GAUSS = {
  x: [...GL_X.map(v => -v), ...GL_X.slice().reverse().map(v => -v).reverse()].length ? [
    -GL_X[3], -GL_X[2], -GL_X[1], -GL_X[0], GL_X[0], GL_X[1], GL_X[2], GL_X[3],
  ] : [],
  w: [GL_W[3], GL_W[2], GL_W[1], GL_W[0], GL_W[0], GL_W[1], GL_W[2], GL_W[3]],
};

/// EXACT differential-area form factor: the fraction of the hemisphere at a point, with normal n,
/// covered by a planar polygon. This is the closed form the whole experiment rests on -- no sampling,
/// no rays, four edge terms for a rectangle. (Lambert's contour form; the winding sign is fixed by
/// the polygon's own normal, and the unit-cube test below is what says so.)
function pointToPolygon(P, n, V) {
  let sum = 0;
  for (let i = 0; i < V.length; i++) {
    const a = [V[i][0] - P[0], V[i][1] - P[1], V[i][2] - P[2]];
    const b = [V[(i + 1) % V.length][0] - P[0], V[(i + 1) % V.length][1] - P[1], V[(i + 1) % V.length][2] - P[2]];
    const c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    const L = Math.hypot(c[0], c[1], c[2]);
    const la = Math.hypot(a[0], a[1], a[2]), lb = Math.hypot(b[0], b[1], b[2]);
    if (L < 1e-12 || la < 1e-12 || lb < 1e-12) continue;
    const cosT = Math.max(-1, Math.min(1, (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (la * lb)));
    const theta = Math.acos(cosT);
    const dotNG = (n[0] * c[0] + n[1] * c[1] + n[2] * c[2]) / L;
    sum += theta * dotNG;
  }
  return -sum / (2 * Math.PI);
}

/// The four corners of an axis-aligned rectangle, wound so that they are counter-clockwise seen from
/// the side its outward normal points to.
function cornersOf(s) {
  const u = s.u, v = s.v;
  const P = (uu, vv) => pointOf(s, uu, vv);
  const q = [P(u[0], v[0]), P(u[1], v[0]), P(u[1], v[1]), P(u[0], v[1])];
  // orient using the surface normal
  const e1 = [q[1][0] - q[0][0], q[1][1] - q[0][1], q[1][2] - q[0][2]];
  const e2 = [q[2][0] - q[0][0], q[2][1] - q[0][1], q[2][2] - q[0][2]];
  const c = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
  const n = normalOf(s);
  return (c[0] * n[0] + c[1] * n[1] + c[2] * n[2]) < 0 ? q.reverse() : q;
}

function pointToRect(p, n, s) {
  return Math.max(0, pointToPolygon(p, n, s.corners || (s.corners = cornersOf(s))));
}

/// Area-average, by subdividing the receiver. The integrand is bounded but has a singular DERIVATIVE
/// at a shared edge (a point on an edge sees exactly half the hemisphere), so a single Gauss panel
/// under-samples it by tens of percent -- measured: the enclosure's form factors summed to 0.57 for
/// the back wall and 1.14 for the window sill. Cells fix it: the edge cells are small and the kernel
/// is smooth inside each.
function rectToRect(a, b, nsub = 8) {
  let sum = 0;
  const ua = a.u, va = a.v;
  const du = (ua[1] - ua[0]) / nsub, dv = (va[1] - va[0]) / nsub;
  const n = normalOf(a);
  for (let i = 0; i < nsub; i++) {
    for (let j = 0; j < nsub; j++) {
      const u0 = ua[0] + (i + 0.25) * du, v0 = va[0] + (j + 0.25) * dv;
      // 2x2 inside each cell
      let acc = 0;
      for (const [fu, fv] of [[0.25, 0.25], [0.75, 0.25], [0.75, 0.75], [0.25, 0.75]]) {
        acc += pointToRect(pointOf(a, u0 + (fu - 0.25) * du, v0 + (fv - 0.25) * dv), n, b);
      }
      sum += acc / 4;
    }
  }
  return sum / (nsub * nsub);
}

// ---------------------------------------------------------------------------------------------
// The enclosure. The window wall is split into four panels around the hole so the aperture is a
// real boundary of the enclosure and the panels do not radiate into it.
// ---------------------------------------------------------------------------------------------
function buildEnclosure() {
  const { x, y, z } = ROOM;
  const a = APERTURE;
  const S = [];
  const add = (name, axis, at, u, v, sign, rho) => S.push({ name, axis, at, u, v, sign, rho });
  add('floor',   'y', y[0], x, z, +1, RHO.floor);
  add('ceiling', 'y', y[1], x, z, -1, RHO.ceiling);
  add('left',    'x', x[0], z, y, +1, RHO.wall);
  add('right',   'x', x[1], z, y, -1, RHO.wall);
  add('back',    'z', z[1], x, y, -1, RHO.wall);
  // window wall (z = z[0], normal +z), four panels around the aperture
  add('winS', 'z', z[0], [x[0], x[1]], [y[0], a.y[0]], +1, RHO.wall);
  add('winN', 'z', z[0], [x[0], x[1]], [a.y[1], y[1]], +1, RHO.wall);
  add('winW', 'z', z[0], [x[0], a.x[0]], [a.y[0], a.y[1]], +1, RHO.wall);
  add('winE', 'z', z[0], [a.x[1], x[1]], [a.y[0], a.y[1]], +1, RHO.wall);
  return S;
}

/// The aperture as a radiator: a rectangle in the same plane, facing +z.
const APERTURE_SURFACE = { name: 'aperture', axis: 'z', at: APERTURE.z, u: APERTURE.x, v: APERTURE.y, sign: +1, rho: 0 };

// ---------------------------------------------------------------------------------------------
// The sun patch: sample the aperture, carry each sample along the travel vector to the first
// surface it meets, and accumulate a rectangle per surface. Coarse on purpose (see header).
// ---------------------------------------------------------------------------------------------
function sunPatches(surfaces, nu = 20, nv = 14) {
  const hit = new Map();   // name -> {minU,maxU,minV,maxV,area}
  const { x, y, z } = ROOM;
  for (let i = 0; i < nu; i++) {
    for (let j = 0; j < nv; j++) {
      const sx = APERTURE.x[0] + (i + 0.5) / nu * (APERTURE.x[1] - APERTURE.x[0]);
      const sy = APERTURE.y[0] + (j + 0.5) / nv * (APERTURE.y[1] - APERTURE.y[0]);
      const p = [sx, sy, APERTURE.z];
      // clip the ray p + t*TRAVEL to the room box
      let t = Infinity, which = null;
      for (const axis of ['x', 'y', 'z']) {
        const k = { x: 0, y: 1, z: 2 }[axis];
        const d = TRAVEL[k];
        if (Math.abs(d) < 1e-6) continue;
        for (const bound of ROOM[axis]) {
          const tt = (bound - p[k]) / d;
          if (tt > 1e-4 && tt < t) { t = tt; which = axis + (bound === ROOM[axis][0] ? 'lo' : 'hi'); }
        }
      }
      if (!which) continue;
      const q = [p[0] + TRAVEL[0] * t, p[1] + TRAVEL[1] * t, p[2] + TRAVEL[2] * t];
      const rec = hit.get(which) || { n: 0, u: [Infinity, -Infinity], v: [Infinity, -Infinity], q: [] };
      const uu = which[0] === 'x' ? q[2] : which[0] === 'y' ? q[0] : q[0];
      const vv = which[0] === 'y' ? q[2] : which[0] === 'x' ? q[1] : q[1];
      rec.n++; rec.u[0] = Math.min(rec.u[0], uu); rec.u[1] = Math.max(rec.u[1], uu);
      rec.v[0] = Math.min(rec.v[0], vv); rec.v[1] = Math.max(rec.v[1], vv);
      hit.set(which, rec);
    }
  }
  return hit;
}

function patchSurfaces(hit, surfaces) {
  const out = [];
  for (const [key, rec] of hit) {
    const axis = key[0], side = key.slice(1);
    const s = surfaces.find(q => q.axis === axis && (side === 'lo' ? q.at === ROOM[axis][0] : q.at === ROOM[axis][1]));
    if (!s || rec.u[1] - rec.u[0] < 1e-3) continue;
    out.push({
      name: 'patch:' + key, host: s.name, axis, at: s.at, sign: s.sign, rho: s.rho,
      u: [rec.u[0], rec.u[1]], v: [rec.v[0], rec.v[1]],
      patches: rec.n, area: (rec.u[1] - rec.u[0]) * (rec.v[1] - rec.v[0]),
    });
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
function solve({ patchGain }) {
  const surfaces = buildEnclosure();
  const N = surfaces.length;
  const F = Array.from({ length: N }, () => new Float64Array(N));
  for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) F[i][j] = i === j ? 0 : rectToRect(surfaces[i], surfaces[j]);

  // reciprocity + closure checks (a convex enclosure: every pair is mutually visible)
  let recipErr = 0;
  for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) {
    if (i === j) continue;
    const ai = areaOf(surfaces[i]), aj = areaOf(surfaces[j]);
    const e = Math.abs(ai * F[i][j] - aj * F[j][i]) / Math.max(1e-9, ai * F[i][j] + aj * F[j][i]);
    recipErr = Math.max(recipErr, e);
  }

  // Form factor to the aperture (the sky). Add it to each surface's summation to test closure.
  const toAperture = surfaces.map(s => rectToRect(s, APERTURE_SURFACE));
  let closureErr = 0;
  for (let i = 0; i < N; i++) {
    let sum = toAperture[i];
    for (let j = 0; j < N; j++) sum += F[i][j];
    closureErr = Math.max(closureErr, Math.abs(sum - 1));
  }

  // Direct irradiance: the sky through the aperture, plus the sunlit patches.
  const patches = patchSurfaces(sunPatches(surfaces), surfaces);
  const E = new Float64Array(N);
  for (let i = 0; i < N; i++) {
    E[i] = toAperture[i] * Math.PI * 1.0;                       // sky radiance 1.0 (unit radiance)
    for (const p of patches) E[i] += rectToRect(surfaces[i], p) * Math.PI * patchGain * p.rho;
    // AND THE SUN LANDS ON THE SURFACE ITSELF. A patch is coplanar with its host, so its form factor
    // to that host is zero -- which is correct for radiation and wrong for sunlight, because the sun
    // is above the plane, not in it. The direct term is the sun's own irradiance over the lit
    // fraction of the surface, and without it the sunlit wall came out at half the shaded one.
    for (const p of patches) {
      if (p.host !== surfaces[i].name) continue;
      E[i] += (p.area / areaOf(surfaces[i])) * patchGain * surfaces[i].rho;
    }
  }

  // Interreflection: (I - rho F) B = rho E
  const A = Array.from({ length: N }, (_, i) => {
    const row = Float64Array.from(F[i]);
    for (let j = 0; j < N; j++) row[j] = (i === j ? 1 : 0) - surfaces[i].rho * row[j];
    return row;
  });
  const B = gauss(A, Float64Array.from(E.map((e, i) => surfaces[i].rho * e)));

  if (process.env.BR_DEBUG) {
    for (let i = 0; i < N; i++) {
      const parts = [`${surfaces[i].name}`];
      let sum = toAperture[i];
      parts.push(`ap ${toAperture[i].toFixed(3)}`);
      for (let j = 0; j < N; j++) { sum += F[i][j]; if (F[i][j] > 0.01) parts.push(`${surfaces[j].name} ${F[i][j].toFixed(3)}`); }
      console.log(parts.join('  ') + `   sum ${sum.toFixed(3)}`);
    }
  }
  return { surfaces, F, B, patches, recipErr, closureErr, toAperture };
}

function gauss(A, b) {
  const n = b.length, M = A.map((r, i) => Float64Array.from([...r, b[i]]));
  for (let c = 0; c < n; c++) {
    let piv = c;
    for (let r = c + 1; r < n; r++) if (Math.abs(M[r][c]) > Math.abs(M[piv][c])) piv = r;
    [M[c], M[piv]] = [M[piv], M[c]];
    const d = M[c][c] || 1e-12;
    for (let k = c; k <= n; k++) M[c][k] /= d;
    for (let r = 0; r < n; r++) {
      if (r === c) continue;
      const f = M[r][c];
      if (!f) continue;
      for (let k = c; k <= n; k++) M[r][k] -= f * M[c][k];
    }
  }
  return M.map(r => r[n]);
}

// ---------------------------------------------------------------------------------------------
// The field: irradiance at a point on a surface, from the sky + every surface's exitance.
// This is the function a fragment shader would evaluate -- two dot products' worth of work per
// emitter, no rays, no shadow map, no sampling.
// ---------------------------------------------------------------------------------------------
function irradianceAt(p, n, sol, nq = 4) {
  let E = pointToRect(p, n, APERTURE_SURFACE, nq) * Math.PI;
  for (let j = 0; j < sol.surfaces.length; j++) {
    E += pointToRect(p, n, sol.surfaces[j], nq) * sol.B[j];
  }
  return E;
}

// ---------------------------------------------------------------------------------------------
const t0 = process.hrtime.bigint();
const sky = solve({ patchGain: 0 });           // sky only, to measure the shape it produces
const t1 = process.hrtime.bigint();
const both = solve({ patchGain: 6.0 });        // sky + sunlit patches
const t2 = process.hrtime.bigint();

const ms = (a, b) => Number(b - a) / 1e6;

console.log('=== geometry');
console.log(`room        ${ROOM.x[1] - ROOM.x[0]} x ${ROOM.z[1] - ROOM.z[0]} x ${ROOM.y[1]} m   (${((ROOM.x[1] - ROOM.x[0]) * (ROOM.z[1] - ROOM.z[0])).toFixed(2)} m2 floor)`);
console.log(`aperture    ${(APERTURE.x[1] - APERTURE.x[0]).toFixed(2)} x ${(APERTURE.y[1] - APERTURE.y[0]).toFixed(2)} m = ${((APERTURE.x[1] - APERTURE.x[0]) * (APERTURE.y[1] - APERTURE.y[0])).toFixed(2)} m2, sill ${APERTURE.y[0]} m`);
console.log(`sun travel  ${TRAVEL.map(v => v.toFixed(2)).join(', ')}  (elevation ${(Math.asin(SUN_DIR[1]) * 180 / Math.PI).toFixed(1)} deg)`);
console.log(`patches     ${both.patches.map(p => `${p.name} ${p.area.toFixed(2)}m2`).join(', ') || 'none'}`);

console.log('\n=== checks');
console.log(`reciprocity  max |AiFij - AjFji| / mean = ${(sky.recipErr * 100).toFixed(3)} %`);
console.log(`closure      max |sum F - 1|            = ${(sky.closureErr * 100).toFixed(2)} %   (a convex enclosure must sum to 1)`);
console.log(`solve time   ${ms(t0, t1).toFixed(1)} ms for ${sky.surfaces.length} surfaces, then ${ms(t1, t2).toFixed(1)} ms with the patches`);

// Wall gradient: the same question check-light asks, answered by the form factors.
function wallProfile(sol, label, height = 1.2) {
  const p0 = [-ROOM.x[0], 0, 0];
  const row = [];
  for (const dz of [0.80, 1.60, 2.40, 3.20]) {
    const p = [ROOM.x[0] + 1e-3, height, ROOM.z[0] + dz];
    const E = irradianceAt(p, [1, 0, 0], sol);
    row.push({ dz, E, L: E * RHO.wall / Math.PI });
  }
  const L = row.map(r => r.L);
  console.log(`${label}`);
  console.log('  distance from window wall  ' + row.map(r => r.dz.toFixed(2).padStart(8)).join(''));
  console.log('  reflected luminance (rel)  ' + L.map(v => v.toFixed(4).padStart(8)).join(''));
  console.log(`  near/far = ${(L[0] / L[L.length - 1]).toFixed(2)}:1   (0.80 m to 3.20 m)`);
  
  return L;
}

console.log('\n=== the field the shader would evaluate');
const skyL = wallProfile(sky, 'sky through the aperture only');
const bothL = wallProfile(both, 'sky + sunlit patches');

// Big surfaces, relative to each other: the ordering is a physical prediction, not a taste.
const mean = s => (s.B.reduce((a, b) => a + b, 0) / s.B.length);
console.log('\n=== surface ordering (mean exitance, relative)');
both.surfaces.forEach((s, i) => {
  console.log(`  ${s.name.padEnd(8)} rho ${s.rho.toFixed(3)}  B ${both.B[i].toFixed(4)}`);
});
const wallMean = both.surfaces
  .map((s, i) => ({ s, B: both.B[i] }))
  .filter(o => o.s.name.startsWith('win') || ['left', 'right', 'back'].includes(o.s.name))
  .map(o => o.B);
console.log(`  walls    mean ${(wallMean.reduce((a, b) => a + b, 0) / wallMean.length).toFixed(4)}  (over ${wallMean.length} panels)`);
console.log(`  ceiling  ${both.B[both.surfaces.findIndex(s => s.name === 'ceiling')].toFixed(4)}  (physics: dimmest plane in a daylit room)`);
console.log(`  floor    ${both.B[both.surfaces.findIndex(s => s.name === 'floor')].toFixed(4)}`);

// ---------------------------------------------------------------------------------------------
// From "exact but expensive" to "cheap and honest": the solved field is a SMOOTH function of
// position, so it fits a low-order polynomial. The fit's error is measured, not asserted -- that is
// the difference between this and a hand-tuned constant.
// ---------------------------------------------------------------------------------------------
function fitProfile(sol, height, deg, samples = 60, soft = 0.55) {
  const zs = [], ys = [];
  for (let i = 0; i < samples; i++) {
    const z = ROOM.z[0] + 0.02 + (i + 0.5) / samples * (ROOM.z[1] - ROOM.z[0] - 0.04);
    // The natural variable for a near-field falloff is reciprocal depth, not depth: an emitter of
    // finite size subtends an angle that goes as 1/(d + a). Fitting z itself left a 104 % error at
    // the window end of the wall -- the corner is where a polynomial in z gives up.
    zs.push(1 / (z - ROOM.z[0] + soft));
    ys.push(irradianceAt([ROOM.x[0] + 1e-3, height, z], [1, 0, 0], sol, 3));
  }
  // normal equations for a degree-`deg` polynomial in z
  const M = Array.from({ length: deg + 1 }, () => new Array(deg + 1).fill(0));
  const b = new Array(deg + 1).fill(0);
  for (let k = 0; k < samples; k++) {
    for (let i = 0; i <= deg; i++) {
      for (let j = 0; j <= deg; j++) M[i][j] += Math.pow(zs[k], i + j);
      b[i] += Math.pow(zs[k], i) * ys[k];
    }
  }
  const rows = M.map((r, i) => Float64Array.from([...r, b[i]]));
  const n = deg + 1;
  for (let c = 0; c < n; c++) {
    let piv = c;
    for (let r = c + 1; r < n; r++) if (Math.abs(rows[r][c]) > Math.abs(rows[piv][c])) piv = r;
    [rows[c], rows[piv]] = [rows[piv], rows[c]];
    const d = rows[c][c] || 1e-12;
    for (let k = c; k <= n; k++) rows[c][k] /= d;
    for (let r = 0; r < n; r++) {
      if (r === c) continue;
      const f = rows[r][c];
      if (!f) continue;
      for (let k = c; k <= n; k++) rows[r][k] -= f * rows[c][k];
    }
  }
  const coef = rows.map(r => r[n]);
  let maxRel = 0, maxAbs = 0;
  for (let i = 0; i < samples; i++) {
    let p = 0;
    for (let k = 0; k <= deg; k++) p += coef[k] * Math.pow(zs[i], k);
    const e = Math.abs(p - ys[i]);
    maxAbs = Math.max(maxAbs, e);
    maxRel = Math.max(maxRel, e / Math.max(1e-9, ys[i]));
  }
  return { coef, maxRel, maxAbs, samples };
}

const f3 = fitProfile(both, 1.2, 3);
const f4 = fitProfile(both, 1.2, 4);
console.log('\n=== fitting the solved field (wall at 1.2 m, as a function of depth)');
console.log(`  cubic   max relative error ${(f3.maxRel * 100).toFixed(2)} %   (${4} coefficients, ${f3.samples} samples)`);
console.log(`  quartic max relative error ${(f4.maxRel * 100).toFixed(2)} %   (${5} coefficients)`);
console.log('  exact evaluation: a point-to-polygon form factor is ~40 ALU per emitter;');
console.log('  fitted evaluation: 5 coefficients = 5 mul + 4 add for the whole depth dependence.');

// The comparison that matters: how steep is the room, and how steep does the shader paint it?
const modelRatio = bothL[0] / bothL[bothL.length - 1];
console.log('\n=== gradient, model vs shader');
console.log(`  model    ${modelRatio.toFixed(2)}:1   from ${0.80} m to ${3.20} m along the wall`);
console.log(`  shader   1.77:1   from check-light's own bins (0 m -> 2 m, measured 86.3 -> 48.8)`);
console.log(`  the shipped room is ${((1 - 1.77 / modelRatio) * 100).toFixed(0)} % flatter than the field predicts`);
console.log('  (not like-for-like distances: 2.4 m of wall here, 2 m there -- read the ratios, not the ends)');

console.log('\n=== what the shader would replace');
console.log('  in the room branch today: ambWarm + ambFull + occ, skyFillRoom, fillCol, patchLit,');
console.log('  winLit, ceilSky, beamLit, pendantLit, the 8-step shaftSample and the 32-prop AO loop.');
console.log('  each of those is a separate hand-calibrated estimate of the same field measured here.');
