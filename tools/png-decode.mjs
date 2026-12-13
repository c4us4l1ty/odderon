#!/usr/bin/env node
/**
 * Minimal PNG reading for the gates: 8-bit RGB/RGBA, non-interlaced.
 *
 * This exists because a check that has to READ PIXELS cannot take a screenshot it cannot decode, and the
 * alternative -- shelling out to an image library -- is a dependency a browser gate should not need. It was
 * scratch code (`.stats.mjs`) first, which is fine until a gate depends on it: a gate may not import a file
 * that is gitignored, or a clean checkout fails at an import.
 *
 * `decode(file)` -> { w, h, ch, data } and `stats(file, region)` -> luma histogram, percentiles, saturation.
 */
import { readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';

export function decode(file) {
  const b = readFileSync(file);
  let o = 8, w = 0, h = 0, ct = 0, bd = 0;
  const chunks = [];
  while (o < b.length) {
    const len = b.readUInt32BE(o), type = b.toString('ascii', o + 4, o + 8);
    const data = b.subarray(o + 8, o + 8 + len);
    if (type === 'IHDR') { w = data.readUInt32BE(0); h = data.readUInt32BE(4); bd = data[8]; ct = data[9]; }
    else if (type === 'IDAT') chunks.push(data);
    else if (type === 'IEND') break;
    o += 12 + len;
  }
  if (bd !== 8) throw new Error('bit depth ' + bd);
  const ch = ct === 6 ? 4 : ct === 2 ? 3 : (() => { throw new Error('colour type ' + ct); })();
  const raw = inflateSync(Buffer.concat(chunks));
  const stride = w * ch;
  const out = Buffer.alloc(w * h * ch);
  let prev = Buffer.alloc(stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)];
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    const cur = Buffer.alloc(stride);
    for (let x = 0; x < stride; x++) {
      const a = x >= ch ? cur[x - ch] : 0, up = prev[x], c = x >= ch ? prev[x - ch] : 0, v = line[x];
      let r;
      if (f === 0) r = v; else if (f === 1) r = v + a; else if (f === 2) r = v + up;
      else if (f === 3) r = v + ((a + up) >> 1);
      else { const p = a + up - c, pa = Math.abs(p - a), pb = Math.abs(p - up), pc = Math.abs(p - c);
        r = v + (pa <= pb && pa <= pc ? a : pb <= pc ? up : c); }
      cur[x] = r & 255;
    }
    cur.copy(out, y * stride); prev = cur;
  }
  return { w, h, ch, data: out };
}

export function stats(file, region) {
  const { w, h, ch, data } = decode(file);
  const [x0, y0, x1, y1] = region ?? [0, 0, w, h];
  const hist = new Array(256).fill(0);
  let n = 0, sSum = 0, satSum = 0, warm = 0;
  for (let y = Math.max(0, y0 | 0); y < Math.min(h, y1 | 0); y++) {
    for (let x = Math.max(0, x0 | 0); x < Math.min(w, x1 | 0); x++) {
      const i = (y * w + x) * ch;
      const r = data[i], g = data[i + 1], bl = data[i + 2];
      const l = Math.round(0.2126 * r + 0.7152 * g + 0.0722 * bl);
      hist[l]++; n++;
      sSum += l;
      const mx = Math.max(r, g, bl), mn = Math.min(r, g, bl);
      satSum += mx === 0 ? 0 : (mx - mn) / mx;
      if (r > bl + 6) warm++;
    }
  }
  const pct = p => { let acc = 0; for (let i = 0; i < 256; i++) { acc += hist[i]; if (acc >= p * n) return i; } return 255; };
  return {
    file: file.split('/').pop(), n,
    mean: +(sSum / n).toFixed(1),
    p1: pct(0.01), p5: pct(0.05), p25: pct(0.25), p50: pct(0.5), p75: pct(0.75), p95: pct(0.95), p99: pct(0.99),
    range: pct(0.95) - pct(0.05),
    sat: +(satSum / n).toFixed(3),
    warmFrac: +(warm / n).toFixed(2),
  };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  for (const f of process.argv.slice(2)) console.log(JSON.stringify(stats(f)));
}
