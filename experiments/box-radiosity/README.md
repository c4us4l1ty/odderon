# Box radiosity: the room's light as a closed form

**Status: CPU prototype. One measured claim, one falsifiable comparison, no GPU timing, no image.**

## The question

`docs/GRAPHICS.md` sets R2 at 1.5 ms for a frame, and the shipped shader on Reference B (Mali-G51,
2017) takes **26.63 ms** to shade one at 1.068 Mpx. The response so far has been to shade rarely (a
cached blit costs 1.27 ms) and to clamp the drawing buffer to the budget — which is why a 1600×1000
display is served 1307×817.

Nine separate hand-calibrated terms in `web/index.html` estimate the same physical quantity: how much
light arrives at a point in this room (`ambWarm`, `ambFull`, `occ`, `skyFillRoom`, `fillCol`,
`patchLit`, `winLit`, `ceilSky`, `beamLit`, plus an 8-step shaft and a 32-prop AO loop). Each was
fitted against a photograph, a reference frame, or a gate.

This experiment asks the question underneath them: **is the room's light a low-dimensional closed
form?** If it is, it can be *solved* rather than *estimated*, and the per-pixel cost stops depending
on how many lights, bounces or props the room has.

## What it computes

The actual upper room, from the shipped constants: 2.86 × 3.82 × 2.32 m, the 1.90 × 1.24 m aperture
with its 0.84 m sill, warm plaster walls, tatami floor, boarded ceiling. The enclosure is split into
9 axis-aligned rectangles (the window wall becomes four panels around the hole), and the aperture is
a radiator of unit radiance.

1. **Exact differential-area form factor** from a point and normal to a planar rectangle, by
   Lambert's contour form — four edge terms, no sampling, no rays. This is the function a fragment
   shader would evaluate.
2. **Area-averaged form factors** by subdividing the receiver (`rectToRect`). Subdivision is not
   optional: a single Gauss panel under-samples the singular derivative at a shared edge by tens of
   percent — a first version summed the enclosure to 0.57 for the back wall and 1.14 for the sill.
3. **Direct irradiance**: sky through the aperture, plus the sun patch. The patch is found by
   carrying the aperture's samples along the sun's travel vector to the first surface they meet
   (here: 3.68 m² of the left wall and 0.94 m² of the floor). The patch is coplanar with its host,
   so its form factor to that host is zero and the sun's own irradiance is added separately —
   without that term the sunlit wall came out at *half* the shaded one.
4. **Interreflection**: `(I − ρF) B = ρE`, a 9×9 solve.

## What it measured

```
reciprocity  max |AiFij − AjFji| / mean = 2.85 %     (receiver subdiv. 8×8; falls with nsub)
closure      max |sum F − 1|            = 0.00 %     (a convex enclosure must sum to exactly 1)
solve        42 ms for 9 surfaces in JavaScript, once per geometry
```

The closure check is the one that caught two real bugs (a transposed axis convention, then the
quadrature failure above). It is the reason to trust the rest.

**Finding 1 — the field is steeper than the room is painted.**

| distance along the wall | 0.8 m | 1.6 m | 2.4 m | 3.2 m |
| --- | --- | --- | --- | --- |
| sky only | 0.0302 | 0.0170 | 0.0098 | 0.0064 |
| sky + sun patch | 0.0348 | 0.0218 | 0.0148 | 0.0116 |

That is **3.00 : 1** over 2.4 m of wall. `check-light` measures the shipped room at **1.77 : 1**
(86.3 → 48.8). The room is **41 % flatter** than the light that would produce it. The nine terms are
not wrong about *average* brightness; they are wrong about *contrast*, and contrast is what makes a
room read.

**Finding 2 — the wall's brightest band is not at the window.** At 5 cm from the window wall a point
sits in the corner and sees a sliver of the room; the profile peaks around 0.8–1.0 m and falls to
the back. The shader paints a monotone falloff from the window, which is why the corner beside the
aperture reads dead.

**Finding 3 — the field is cheap, but not in the obvious basis.** Evaluated exactly, a
point-to-polygon form factor is ~40 ALU per emitter. Fitted instead:

| basis | max relative error | coefficients |
| --- | --- | --- |
| cubic in depth `z` | 104 % | 4 |
| quartic in depth `z` | 49 % | 5 |
| quartic in **reciprocal** depth | **4.05 %** | 5 (5 mul + 4 add) |

The natural variable is reciprocal depth, because a finite emitter subtends an angle that goes as
1/(d + a). In that basis the entire depth dependence of a wall costs 9 ALU.

**Finding 4 — physics agrees with a correction the project made by measurement.** Ceiling exitance
0.054 against the walls' 0.117: the ceiling is the dimmest plane in a daylit room. R7 arrived at that
by measuring a wrong ceiling and fixing it; the form factors say it was right.

## What this is not

- No props. 63 objects would be ~380 surfaces; the dense solve is O(N³) and would take seconds. The
  shipping path is the room at ~9–40 surfaces plus props as a local perturbation (contact occlusion
  as today), or an iterative solve (Gauss–Seidel converges in a handful of passes because ρ < 1).
- No specular, no cloth, no volumetrics, no antialiasing. Those stay in the shader.
- No GPU time, no image, no perceptual claim. The 26.63 ms is Reference B's measurement from
  `docs/REFERENCE-B.md`; the ALU figures here are counted by hand.
- The patch model is coarse: one rectangle per surface, no penumbra. It is honest enough to predict a
  wall gradient and not honest enough to predict a shadow edge.

## How it would land

- **When the sun changes** — a query, not a frame — the CPU rebuilds the patch rows, solves the small
  system, and fits each surface's field to a low-order basis in reciprocal coordinates. Tens of
  milliseconds, off the frame path, once per sun.
- **Per pixel** the shader evaluates two or three fitted fields instead of nine estimated terms plus
  the AO loop, and the cost no longer grows with the number of props or bounces.
- **Every gate that measures a ratio keeps its meaning**, because the ratios are now outputs of the
  model rather than inputs to a tuning loop. `check-light`'s 1.4 : 1 floor would be re-baselined
  against 3.0 : 1, and the room would be *more* graded, not less.

Reproduce: `node experiments/box-radiosity/solve.mjs`
