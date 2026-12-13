# Art direction — how the summer-noon street is actually built

> **The renderer this document describes was deleted on 2026-12-13** — the room, its materials, its
> windows, and the 17,711-line page that carried them. This file is kept as judgement, not as a
> description of the codebase. What replaces it is [`PHYSICS.md`](PHYSICS.md): one state, many readings.

> **Status: doctrine, not measurement.** This file records the *model* for the look — light ratios,
> value structure, palette, geometry. Any number quoted below as a measurement came from a **previous
> build that has been abandoned**: it is kept because it encodes hard-won judgement cheaply, but it is
> not evidence about the current renderer. The pixel pipeline is specified in [`GRAPHICS.md`](GRAPHICS.md).

The target is the two "Shadows of a Summer Noon" frames linked in
[`IMPORTANT-2.md`](../IMPORTANT-2.md) (Hachimi): a sunlit Japanese machiya street, raking warm sun,
deep cyan sky with towering cumulus, muted timber and stucco, saturated grass,
dappled shade, depth haze.

The doctrine ([`VISION.md`](VISION.md) §3 and §5.4, [`GRAPHICS.md`](GRAPHICS.md),
[`IMPORTANT-2.md`](../IMPORTANT-2.md)) rules
out the usual tools: no textures, no models, no shadow maps, no extra draw
calls, no per-frame allocation, and everything must hold the frame budget
[`GRAPHICS.md`](GRAPHICS.md) sets on integrated silicon. So the look has to come from **light ratios, value structure, palette and
geometry** — in that order. This file records the model so nobody re-derives it from scratch.

## 0. The design philosophy (this is crucial)

Two standing instructions govern every graphics decision in this project.
They are recorded verbatim, because they are the first thing to forget:

> **Don't limit to conventional thinking.**
>
> **Don't ask what game graphics can do — ask what new capability becomes
> possible when you combine unconventional innovations, existing hardware,
> computations, and new architectures.** — *this is crucial.*

Read them literally. The conventional game-graphics vocabulary — texture
atlases, normal maps, shadow maps, post chains, mesh assets — is not the
menu. The menu is what becomes *newly possible* when the pieces already
present are combined the way the conventional stack never combines them:
generators that already cost their lines, the math every GPU already
executes, real measurements and data, and the single-pass architecture.
§9's response-field texture is one instance: the atlas was skipped not to
save memory but because a per-pixel synthesized response is a *capability an
atlas does not have* — draw-independence, zero resampling, exact per-pixel
gradients. When a graphics question comes up, the working question is
"what new capability does this combination unlock", not "how would a game
engine do this".

And the quality bar, in the words that set it:

> **I genuinely want a good graphics, at least let's try to get the graphics
> to like Kitten Space Agency game if DLSS 5 / Ghost of Yotei is too hard to
> achieve. At least.**

So: **Kitten Space Agency is the floor** — structured surfaces, panel
detail, real specular, believable atmosphere; materials that read as
materials. *Ghost of Yōtei*-class art direction (limited palette, dramatic
light, living motion; the seven-point strategy below) is the stretch
target, and falling back to the KSA floor is explicitly acceptable — but
the floor is not. Reference projects and what to take from each are kept in
[`REFERENCE-PROJECTS.md`](REFERENCE-PROJECTS.md).

## 1. One "art sun", two Z leans

`sun_state_uchinoura()` gives a real ephemeris vector, but at solar noon that
vector is nearly vertical over a north–south street, which drops the whole
canyon into shade and makes every facade black. The world pass therefore
post-processes it into an **art sun**: the elevation is clamped to 0.40–0.60 and
the azimuth is biased toward `-X` (along the street) so light rakes down the
facades. Its Z component keeps a fixed magnitude and only its *sign* follows the
surface:

| surface | Z lean | why |
| --- | --- | --- |
| facade facing +Z (`N0.z > 0.25`) | + | lit from the street side |
| facade facing -Z | − | ditto |
| ground / roofs | flips near `z ≈ 6.4` | each half of the street is shaded by the row it faces |

Blending two opposite unit suns instead of flipping the sign cancels the Z
component and puts an almost-vertical sun back — that failure mode looked like
"half the street is night".

The interior keeps the true ephemeris vector; it drives the window sunbeam mask.

## 2. Shadows are geometry, not paint

The street sun-visibility function ray-tests the camera-ray position against a dozen boxes that
mirror the real massing of the town geometry (planned: the town module in the geometry crate):

* near row: facade `z = 2.22`, bodies extend to `-Z`;
* far row: facades `z = 11.45` / `11.75`, bodies extend to `+Z`;
* thin slabs for each 2F kawara eave and 1F hisashi, so the shade under an eave
  is the depth of its overhang divided by the sun's tangent.

The occlusion test returns a *fraction*, not 0/1: the fraction of the ray that
actually travels inside the box. A grazing ray is only partly shadowed, and that
penumbra grows with ray length (capped at 0.30 m, so a 0.28 m eave slab still casts a
real shadow from across the street) — which is the reason a slab's shadow edge does not
read as a hard decal on the neighbouring wall.

If `town.rs` geometry moves, these boxes must move with it. There is no shadow
map and there never will be at this budget.

The exterior eave-shadow pass keeps only the *fine* gobos: dappled zelkova
canopy inside the tree footprints, plus the utility-pole and overhead-wire
stripes on the ground plane. The old per-storey y-band "eave shadow" ramps are
gone — they ignored the sun direction and read as dirt.

## 3. Fill light is the sky

A vertical surface in shade on a clear day still receives a lot of light from
the sky, and a soffit receives it from the sunlit street below. Both are
modelled explicitly:

```
skyFill    day = (0.425, 0.495, 0.742)   // hemispherical blue, canyon-desaturated
groundFill day = (0.24, 0.20, 0.15)      // warm concrete bounce
ambient *= mix(0.66, 1.0, shadowVis)     // shade is dimmer, never black
ambient += groundFill * (1-shadowVis) * dayMix * (1-upness) * 0.15
ambient  = mix(ambient, ambient*1.85 + groundFill*0.55, soffitMask)
```

Without these two terms, ACES' quadratic toe crushes sky-lit timber to `0.01`
and every eave reads as a hole punched in the wall.

Two calibrations learned the hard way:

* the fill is **less blue than the sky**. A street canyon shows a facade maybe
  40° of open sky, and what reaches it has bounced. A fully saturated fill
  turns every shaded surface navy; at `(0.40, 0.50, 0.78)` a shaded steel wall
  measured `(12, 20, 35)` against a lit `(100, 110, 118)` — a hole, not a shade.
* a big shaded-vertical bounce (0.34 of `groundFill`) flattens the whole scene:
  view 05 dropped from 29 % dark to 19 % in one step.

Indoors the same structure runs on different numbers: `skyFill` 0.335/0.412/0.610
and a warm timber `bounceFill` 0.418/0.302/0.183, both multiplied by
`computeRoomAO()`. At the old values the room was 81 % dark at mean 0.153.

## 4. Grade to the reference's histogram, not to taste

The comparison tool prints the distribution of every rendered view next to the reference frame. **The
tool does not exist yet** — it is a Block 1 deliverable, listed here so the measurement is defined
before the renderer is written. The reference is a low-key image:

| | mean | p25 | p50 | p95 | dark<0.15 | hot>0.85 | sat | warm/cool |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| reference | 0.288 | 0.092 | 0.228 | 0.684 | 39 % | 0 % | 0.444 | 55/38 |
| 01 room window | 0.178 | 0.099 | 0.126 | 0.495 | 67 % | 0 % | 0.469 | 62/31 |
| 02 window vista | 0.394 | 0.187 | 0.449 | 0.787 | 18 % | 2 % | 0.474 | 59/33 |
| 03 gallery | 0.360 | 0.137 | 0.246 | 0.780 | 27 % | 0 % | 0.419 | 44/46 |
| 04 street machiya | 0.339 | 0.178 | 0.295 | 0.757 | 18 % | 0 % | 0.462 | 80/13 |
| 05 street meadow | 0.328 | 0.149 | 0.326 | 0.617 | 25 % | 0 % | 0.489 | 48/49 |
| 06 sky cumulus | 0.393 | 0.178 | 0.391 | 0.829 | 13 % | 3 % | 0.441 | 30/54 |
| 07 interior desk | 0.278 | 0.114 | 0.226 | 0.754 | 41 % | 1 % | 0.319 | 47/27 |

Captures must be reproducible byte-for-byte from a fixed scene state, so that a change in this table is
a change in the renderer and not in the weather.

The film chain is: `aces(lit * 0.52)` → sRGB → gamma 1.10 → 22 % S-curve →
vibrance `1.05 + 0.46·(1-sat)` → split tone (cool violet shade, warm amber
light) → lifted black point `x·0.975 + 0.012`.

The street views sit close on mean/p25/p50. 01 is still too dark (one window,
deliberately) and 02/06 carry the brightest highlights because they are the only
frames that look at the sky. 03/05 have drifted *cool* since the street was
rebuilt from the kit: the kawara roofs and the galvanised annexes now carry real
slate and steel area, which pulls them toward 44/46. Warm them back with the
sun/ambient split, not by re-tinting the roofs. 07's saturation (0.319) is the
next interior target: the room is lit entirely by one window and reads grey.

Matching the *mean* while carrying 15 % dark pixels is the classic failure: it
produces pastel product renders. Match the distribution.

## 5. Sky

An analytic deck (`rd.xz / max(rd.y, 0.02)`) with three noise scales: tower
grouping, billow shape, and a fine octave that **erodes** the rim. Weight it
toward the grouping scale (0.62 grouping / 0.40 billow / 0.12 erosion) — at
equal weight the deck reads as out-of-focus smoke. The sky pass is `highp`:
`pow(sunAmt, 2400.0)` in mediump prints concentric rings around the sun
instead of a disc. The field is biased so
coverage peaks 15–40° above the horizon, which is where the reference's towers
stand over the ridge line. Bases self-shadow toward the sun sample and darken at
low elevation; crowns keep a silver lining.

## 6. Things that look wrong and are therefore deliberate

* **Grass is geometry.** Five tapered, two-segment blades per tuft on a
  golden-angle fan, dark root to lit tip, double-sided. That is 8 triangles a
  blade, and grass is the largest single triangle line item in the scene.
* **The meadow is one box.** It is a backdrop; it is muted (`0.072, 0.132,
  0.055`) and gets the distance haze so it recedes instead of glowing. Its
  rice-paddy checkerboard is *baked vertex colour*, not a shader pattern:
  washing the albedo toward a haze colour at distance does not remove it and
  just turns the hillside into a grey-blue wall, because the haze pass tints it
  a second time. Leave the plots and fade only the noise octave.
* **Cover quads pattern in world space.** Blades use their own UV; the verge
  strips and the meadow use `x z · 0.55`, because a 0..1 box UV stretched over
  60 m of hillside prints the noise grid as a visible checkerboard.
* **Interiors are dark.** A 25 m² room with one window is mostly below 0.15
  luma, and that is the point — the window is the brightest thing in the game.
  View 01 (mean 0.180, 66 % dark) is the deliberate cost of that rule.
* **Plaster is nearly neutral.** Lime plaster is grey-cream, not ochre. A
  yellow-biased albedo multiplied by a warm key turns every facade into a
  cartoon, which is why the `kominka_*` palettes are all within ~12 % of grey.

## 7. How to iterate

The loop is: build the wasm, serve it, capture the reference views headlessly, and diff the histogram
against §4. Use a lighting-share debug view (sun contribution vs. total) to find out why a surface is
black — it separates "no sun" from "no light at all". The three scripts this used to name
(`server.mjs`, `tools/screenshot.mjs`, `tools/art-compare.mjs`) belonged to the abandoned build and are
part of the Block 1 work, not prerequisites for reading this document.

## 8. What the kit costs

The modular kit (planned: the `modules` and `rooms` files in the geometry crate) was sold as
"author a part once, compose every building". The obvious question is whether
composing them is cheaper than hand-modelling. Measured on the previous build, against the
version with three hand-authored machiya and three flat neighbour boxes:

| | hand-authored | kit |
|---|---|---|
| static triangles | 41,724 | 44,138 |
| static vertices | 65,474 | 70,234 |
| buildings composed as buildings | 3 | 6 |
| triangles for those buildings | 5,200 | 7,360 |
| triangles per building | 1,733 | 1,227 |
| street furniture (non-building) | 20,050 | 19,772 |
| wasm | 194,358 B | 217,911 B |
| draws, ms/frame (headless, 1280×720) | 3, 0.6–1.4 ms | 3, 0.6–1.4 ms |

So: **29 % cheaper per building, 5.8 % more expensive per street** — because the
street now has six composed buildings where it used to have three plus three
boxes, and the far row got windows, eaves, balconies and downpipes it never had.
The wasm grew by 12 %: the kit is more code than three bespoke façades, but that
code is paid once and every new building after the sixth costs no code at all.

`build_static_world` is not a useful tie-breaker: measured over 400 builds in
release it is 4.1 ms for 44 k triangles against 3.9 ms for 41.7 k, i.e. about
93 ns a triangle on both — the same work per triangle, done once at startup.

If the total has to come down rather than the per-building cost, the budget is
not in the kit. The static world is (round numbers): buildings 7.4 k, the
player's house 17.0 k, and **grass 13.4 k** — 30 % of every triangle in the
scene is sixteen `summer_grass_strip` calls at 40 triangles a tuft. That is the
lever, and it is a foliage decision, not a modularity one.

### Detail levels

`BuildingSpec::detail` is the LOD seam. `0` is a building across the street that
is only ever seen through a window: flat windows without casings or sills, no AC
units, meter boxes, crates, signage or lanterns, and no `marugawara` eave caps —
1,062 triangles for a two-storey house. `1` is a building you walk past, 1,614.
The street uses `1` for the three buildings on the player's side and for House
#1 (the centrepiece of the window view), `0` for the two buildings behind it.

### Where the kit was wasting triangles

Every one of these was found by profiling parts individually rather than by guessing, and none of them
changed a pixel in the seven reference views:

* **Boxes for faces.** A board, a slat, a baluster, a rafter tail, a sill, a
  door plank, a shoji frame member, a tatami weave band: all were `add_box` at 12
  triangles. A surface is 2. This one rule took the static world from 57,466
  triangles to 44,138.
* **The plinth was drawn on every storey.** `skin_panel` put the Oya-stone
  course at the bottom of *each* panel, so a house had a stone band 2.7 m up its
  wall — wrong, and 24 triangles a panel.
* **Trim repeated per panel.** The plaster field above the boards and its timber
  rail were re-emitted for every panel, so a wall cut by three windows paid for
  them ten times. They are faces now, 4 triangles a panel.
* **Window casings doubled at the corners.** Two corner blocks were coplanar
  with the head casing: pure z-fighting *and* 24 wasted triangles per window.
* **The door's back panel sat exactly on the building's mass plane** at
  `z = -0.24`, so every door in the street z-fought. Moved 1 mm forward.
* **`marugawara` eave caps** were 5-sided cylinders with 6-gon end discs, 16
  triangles each, twenty per roof. Three sides and a 4-gon disc read the same at
  5 m for 60 % of the cost, and the far row skips them entirely
  (`add_kawara_eave_slope_lod(..., caps)`).
* **Shoji were fourteen boxes** (168 triangles) for a flat screen; they are
  thirty-eight triangles of plate now, with the paper keeping its volume because
  paper is the one thing on a shoji with two sides.

## 9. A texture is a response, not a picture (2026-12-03)

The doctrine above rules out textures, models and extra passes, so every
surface is painted by a generator. That was still not enough: a room of
careful procedural *albedo* reads as painted cardboard, because an eye reads a
material from its **response** — how light breaks across relief, how a
highlight stretches along a grain, how cloth glows at the grazing angle — and
a painted colour answers none of that.

The design question is not "how do we paint a better texture" but the one this
project always asks: **what new capability becomes possible when the
unconventional combination is taken seriously** — the generators already paid
for, the math hardware already in every GPU, and the single-pass architecture
already built? The answer: a texture stops being a picture *on* a surface and
becomes a *response field* — per-pixel relief, roughness, sheen and
anisotropic grain, the thing a baked atlas exists to fake, synthesized with
**zero texture memory, no second pass, no extra uniform, no state**. What an
atlas stores as pixels, this shader computes as the surface's own behaviour.

In the room shader (`web/index.html`) that is five pieces, one per material
plus three shared:

* each material writes a **relief gradient** in closed form beside its albedo
  (the tatami weave's slope is the derivative of the same `sin()` that painted
  its tone; the rush fibre and the ceiling planks likewise);
* one shared **microfacet lobe** (GGX + Karis visibility) answers every light
  that has a direction — the sun through the beam, the aperture as an area,
  the pendant — with Fresnel and the surface's own roughness;
* **anisotropic grain**: the lobe stretches along the boards' and the slats'
  run, which is why varnished timber glistens in lines and paint cannot;
* **sheen**: cloth and paper scatter back at the grazing angle (curtain,
  futon ticking, rush heri);
* **analytic veiling glare** toward the aperture — the halo a real lens puts
  around a window, computed from a direction instead of a bloom pass this
  budget does not have.

### The determinism rule (learned by measurement, not theory)

The first implementation read relief from screen-space derivatives —
`dFdx` of a height field, Mikkelsen's surface-gradient bump. It measured the
**draw, not the surface**: `dFdx` spikes wherever a quad straddles a material
branch, and at clipped quads (the floor-partition tiles rasterize real
triangles) the spike depends on which lanes the driver kept. Measured damage:
same-state renders differing by up to **11/255** between draw routes
(`tools/check-floor-regions.mjs` parity clauses), and camouflage-scale
blotches wherever the spikes landed. A pixel's shading depended on how the
frame happened to be drawn.

Fixed by construction: gradients are written out from the generators
themselves (pure functions of the pixel's own position), and the pixel
footprint is *computed* — distance × pixel angle (`lensY` / half-res) ÷ the
ray's foreshortening on the surface — instead of `fwidth`-measured. Every
parity clause now measures **max 0/255, bit-exact**, across draw routes,
resizes and kernel states.

> **Rule: anything that shades from a cross-lane operator can see the draw.**
> A surface property must be a pure function of the pixel's own position.
> Where a generator has no closed-form gradient (value-noise plaster, prop
> grain), it carries no bump — its texture leans on albedo, sheen and the
> light's lobes, which are pure.

The pass moved the R7 luma gates the right way (walls gradient 1.77:1,
ceiling spread 15.3 luma, room range 6.2:1 against floors of 1.4 / 12 / 3.0)
and the full room suite passes on the final shader. The reference for the
look is credible material response (e.g. *Kitten Space Agency*-class
spacecraft rendering): structured surfaces, real specular, believable
atmosphere — not painterly noise.
