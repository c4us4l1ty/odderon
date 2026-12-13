# Helicity — The Renderer: Analytical Perceptual Reconstruction (APR)

> **The renderer this document describes was deleted on 2026-12-13** — the room, its materials, its
> windows, and the 17,711-line page that carried them. This file is kept as judgement, not as a
> description of the codebase. What replaces it is [`PHYSICS.md`](PHYSICS.md): one state, many readings.

> **Research correction:** This document records the APR proposal and historical
> measurements, not proven guarantees about the present renderer. In particular,
> the assertions below that visible GI is “zero-cost” or that a thermal solution
> supplies visible radiance are not established: geometric view factors may be
> shared, but visible and thermal responses need separate calibrated spectral
> models. Exact analytical visibility can be more expensive than an approximation;
> the relevant objective is cost at a specified visual error. The original text
> predates the current code and should not be read as a measurement of it. See
> [`experiments/radiance-topology`](../experiments/radiance-topology/README.md) for
> a falsifiable boundary-first experiment and its explicit limitations. None of
> these hypotheses establishes DLSS-equivalent quality or target-device speed.

**Status: historical APR design and measurement record.** The implementation now exists and has
changed since this proposal was written. Its measurements, device conditions and implementation path
must be checked individually; the design's proposed costs and quality are hypotheses, not guarantees.
The experiments in §5 are useful tests, but do not by themselves establish every claim below.

Companion docs: [`VISION.md`](VISION.md) (thesis), [`ART-DIRECTION.md`](ART-DIRECTION.md) (the look and
its calibration), [`PERFORMANCE.md`](PERFORMANCE.md) (platform doctrine: no game loop, audio latency),
[`IMMERSION.md`](IMMERSION.md) (no loading screens).

---

## 0. The position

**Do not build a weaker DLSS. Build a different rendering paradigm.**

DLSS exists because a conventional engine is *mathematically blind*. It throws millions of
disconnected triangles and compressed bitmap textures at the screen, traces one noisy ray per pixel,
and then uses a neural network to guess where the edges, shadows and bounce light were supposed to be.
It is an expensive apology for having discarded the maths.

Helicity never discards it. With zero pre-made meshes and zero bitmap textures, the Rust kernel holds
the exact, continuous equation of every surface, curve, material and light in the scene. You do not
need a network to guess where a sub-pixel edge or a shadow penumbra is when you have its analytical
derivative in closed form.

**That is the whole thesis of this document: an engine that knows its own geometry can replace
reconstruction with evaluation.**

---

## 1. Know the silicon

Two chips, two architectures that fail in opposite ways. The target is set by the project, not by
convenience: **Intel HD 520+ (and UHD 620) on a 2015-class laptop, and Android 8+ on a HiSilicon
Kirin 710 (Mali-G51 MP4)**. Both sit in a **4 GB total system RAM** envelope.

| Metric | Intel HD 520 (Skylake GT2) | ARM Mali-G51 MP4 (Kirin 710) | The architectural consequence |
| --- | --- | --- | --- |
| Rendering architecture | Immediate-mode (IMR) | Tile-based deferred (TBDR) | HD 520 writes every draw straight toward system memory; Mali renders 16×16 tiles in on-chip SRAM before writing once. |
| Compute | ~190 GFLOPS (24 EUs) | ~120 GFLOPS (Bifrost, 4-wide clauses) | Both have ample ALU for analytical equations **if you do not stall them waiting on memory.** |
| Memory bandwidth | ~15–25 GB/s (shared DDR3L/DDR4) | ~10–14 GB/s (shared LPDDR3/LPDDR4) | **Bandwidth is the #1 killer.** Deferred shading, SSAO, bloom and TAA will drop both chips to a slideshow. |
| Usable RAM for the app | < 350 MB of 4 GB | < 250 MB of 4 GB | No 4K textures. One uncompressed 4K PBR set (85 MB) is a third of the entire budget. |

> **The golden rule: trade memory bandwidth for ALU.**
> On both chips, reading a texel from system memory costs roughly two orders of magnitude more energy
> and time than evaluating a polynomial or trigonometric expression inside a register. Every decision
> below is that trade, made explicitly.

**Precision note (Mali):** FP16 (`mediump`) runs at roughly twice the rate and half the register
pressure of FP32 on Bifrost. Camera-local coordinates are small enough that all lighting and colour
math can run in native `mediump`. The exceptions are known and must be `highp`: the sun disc test
(§ART-DIRECTION 5), sky gradient near the horizon, and any accumulated temporal buffer.

---

## 2. Five rendering innovations

### Innovation 1 — Thermal-visual unification (zero-cost global illumination)

Why does the reference look alive rather than flat? Indirect bounce: sunlight hits green grass and
bounces onto the underside of the porch; it hits warm timber eaves and bounces into the shade; the
blue sky fills every upward-facing shadowed surface.

Lumen-class engines spend a 300 W GPU on this. Helicity gets it for near-zero GPU time, because the
kernel already models rooms, buildings, spacecraft and habitats as **thermal networks exchanging
radiative heat via view factors**:

```
B_i = ρ_i ( E_i + Σ_j F_{i→j} B_j )
```

That is the radiosity equation, and it is identical for thermal infrared and for visible light. The
consequence is unusual and worth stating plainly: **the gameplay pillar "the apartment is a
spacecraft" and the rendering pillar "free global illumination" are the same code.**

The mechanism:

1. The world is clean parametric surfaces (walls, roofs, ground planes, cylinders), so view factors are
   computable.
2. The Rust kernel computes low-order spherical-harmonic (L1/L2) radiosity transfer **only when
   geometry or sun angle changes** — a few times a second at most, sub-millisecond on CPU.
3. Each surface receives two small SH vectors. Evaluating multi-bounce bounce light in the shader is
   then a handful of multiply-adds and **zero rays**.

This replaces the hand-tuned `skyFill` / `groundFill` constants in `ART-DIRECTION.md` §3 with a
computed version of the same idea — but the hand-tuned values stay as the **calibration target**: if
the solver disagrees with them by a lot, one of the two is wrong, and that is a useful signal.

### Innovation 2 — Analytical contact-hardening shadows (zero shadow-map memory)

Look at the power-line and leaf shadows in the reference. Where the AC unit meets the wall the shadow
is razor-sharp; where a wire is five metres from the wall the edge is soft — because the Sun is a
0.53° disc, not a point.

Conventional engines spend 64 MB on a 4096² shadow map and still show pixelated staircasing. Helicity
rasterises **nothing**: every eave, truss, power line (a catenary) and AC box is a primitive, so each
surface cluster carries a tiny **analytical occluder list** (a few KB of uniform buffer) and the shader
computes the exact signed solid-angle intersection between the **0.53° solar cone** and the primitive.

The penumbra width falls out of the geometry — `w = d_occluder · tan(0.53°)` — so you get
infinite-resolution, noise-free, contact-hardening shadows that never alias, even a millimetre from the
wall, using **0 MB of texture memory**. `ART-DIRECTION.md` §2 documents the box-occluder model this
generalises; the two must agree.

### Innovation 3 — Analytical filter integration (sharpness beyond native 4K)

Why do games need TAA or DLSS? Because when a thin wire or a corrugated sine profile
(`z = A sin(ωx)`) becomes smaller than a pixel, rasterisation point-samples it and you get flicker and
jaggies.

Helicity integrates instead. Because the pattern is a known function `f(u)` with a known integral
`F(u)`, and because WebGL2 gives screen-space derivatives free (`dFdx`/`dFdy`), the shader knows the
exact width `Δu` of the current pixel on the surface and evaluates the exact average across the
footprint:

```
f̄(u) = [ F(u + ½Δu) − F(u − ½Δu) ] / Δu
```

Corrugated walls, wooden slats, dial markings and distant wires then never shimmer, never alias and
never blur — at one sample per pixel. This is mathematically cleaner than DLSS because it is not a
guess; it is the integral of the light hitting that pixel.

**The cost of this innovation is that every procedural pattern must ship with its antiderivative.** A
material that cannot be integrated is a material that will shimmer, so it is not allowed in the
catalogue. That constraint belongs in the material definition, not in a later fix.

### Innovation 4 — Procedural micro-surface synthesis (the 64-byte material)

Weathered wood, painted metal, concrete and grass have to feel tactile with no image texture. So a
material is a **64-byte parametric recipe** — multi-scale analytical noise and cellular functions
evaluated only where visible:

- **Weathered cedar (shopfront):** cylindrical domain-warped sine rings, anisotropic fibre specular via
  a Kajiya-Kay analytical highlight, AO darkened into the plank joints.
- **Corrugated galvanised steel (the left building):** analytical integral of `sin(ωx)` normals (§3
  above), Voronoi crystal spangle, and vertical rain-streak oxidation *gradient derived from the roof
  overhang distance* — because in reality rust only streaks where rain drips off an overhang, and the
  CAD geometry already knows where that overhang is.
- **Summer grass (foreground):** instanced quadratic Bézier blades animated by a travelling
  wind-wave equation in the vertex shader, shaded with an analytical translucent subsurface term when
  backlit.

**Corollary for the material system:** a material is defined by wavelengths, amplitudes, phases and
physical state, never by pixels. A material that needs a bitmap is rejected by test R1.

### Innovation 5 — The "living still" temporal cache (near-zero idle GPU)

In Helicity the screen is usually temporally coherent: a desk, a pad, a console. Conventional engines
redraw 100 % of the screen 60 times a second and heat the laptop while you stare at a gauge.

The **spatio-temporal tile scheduler**:

1. The screen is logically divided into 32×32 tiles.
2. The kernel knows exactly which tiles intersect a moving thing (swaying grass in the bottom fifth,
   the AC fan, drifting cloud, a needle moving through two degrees).
3. Static tiles are retained and skipped via hardware scissor/stencil masking.
4. Better: for static tiles, the first ~8 frames after motion stops accumulate jittered sub-pixel
   samples — so the moment you stop moving, the image sharpens to roughly 8× supersampled quality,
   and GPU usage then drops to a few percent, updating only grass and cloud.

This is the renderer's half of `PERFORMANCE.md` I1/I3: the sim already never runs a loop, and this is
how the presenter also stops.

---

## 3. One scene, two hardware paths

Both chips share the scene representation and the mathematics, and branch at initialisation.

```
                  ┌──────────────────────────────────────────┐
                  │   RUST ANALYTICAL SCENE & THERMAL GRAPH  │
                  │  (Parametric Surfaces + SH Bounce Light) │
                  └────────────────────┬─────────────────────┘
                                       │
              ┌────────────────────────┴────────────────────────┐
              ▼                                                 ▼
┌───────────────────────────────────┐             ┌───────────────────────────────────┐
│   PATH A: INTEL HD 520 (laptop)   │             │    PATH B: MALI-G51 (Android)     │
│    Immediate-mode architecture    │             │     Tile-based (TBDR) silicon     │
├───────────────────────────────────┤             ├───────────────────────────────────┤
│ 1. Zero-overdraw pre-pass:        │             │ 1. Strict single-pass forward:    │
│    a compact visibility/depth     │             │    NEVER flush off-screen buffers │
│    buffer first, so heavy         │             │    to system RAM. Keep shading    │
│    procedural shaders never run   │             │    inside on-chip 16×16 SRAM.     │
│    on occluded pixels.            │             │                                   │
│ 2. Perceptual adaptive shading:   │             │ 2. FP16 (`mediump`) fast-math:    │
│    high-contrast edges at native  │             │    coordinates are camera-local,  │
│    pixels; smooth interiors at    │             │    so lighting and colour run in  │
│    1:4 with bilateral, edge-aware │             │    native FP16 at 2× rate and     │
│    interpolation.                 │             │    half the register pressure.    │
│ 3. Dirty-rect scissor updates:    │             │ 3. Tile transaction elimination:  │
│    when the camera is still, only │             │    identical analytical sky/wall  │
│    redraw the bounding boxes of   │             │    tiles hit Mali hardware CRC    │
│    moving primitives.             │             │    elimination — 0 bytes written  │
│                                   │             │    to LPDDR4.                     │
└───────────────────────────────────┘             └───────────────────────────────────┘
```

**Why Path B is the interesting one.** Mali compares a hardware CRC of each finished 16×16 tile
against the previous frame and skips the write on a match. This normally almost never fires, because
real renderers dither, jitter and temporally accumulate — every tile differs by a few LSBs. Helicity's
static surfaces are *noise-free analytical evaluation*, so a tile where nothing moved is **100 %
bit-identical** and the hardware eliminates it for free, cutting memory-bus power to near zero.

That is a real dependency, and it is the reason dithering is forbidden on static surfaces: **dithering
would cost us the phone's battery.** Any temporal noise must be confined to surfaces already declared
moving.

---

## 4. The memory budget

On a 4 GB machine, crossing roughly ~400 MB gets the tab swapped or killed by the Android low-memory
killer. The envelope:

| Subsystem | Allocation | How it stays small |
| --- | --- | --- |
| WASM binary | ~3.5 MB | Pure Rust, no framework bloat |
| Catalog octree + ephemeris | ~24 MB | Active spatial chunk + Chebyshev polynomials for the solar system |
| Physics & provenance heap | ~32 MB | 1-D fluid/thermal graphs, analytical orbital tables, CAD state |
| Parametric mesh cache | ~18 MB | Generated from CAD equations; LRU-evicted out of view |
| Texture memory | ~0.5 MB | Zero asset textures; one SDF glyph sheet for instrument typography |
| Framebuffers | ~24 MB | Colour + depth + one temporal accumulation buffer |
| WebAudio buffers | ~4 MB | Procedural sound ring buffers |
| **Total engine footprint** | **~106 MB** | Leaves > 3.8 GB to the OS and browser |

Ceiling: **≤ 180 MB desktop / ≤ 120 MB mobile resident**, gated (`GAME-DESIGN-BIBLE.md` §13.4).

---

## 5. Falsifiable rendering tests

Three tests, enforced in code review and in CI. These are the whole of "is the renderer honest".

**R1 — The zero-bitmap law.**
Search the repository and the network tab for `.png .jpg .jpeg .webp .dds .ktx .obj .fbx .gltf
.glb`. If any exists outside the single SDF glyph sheet, **the build fails.** Every visual surface must
be a function `S(u, v, t)` derived from physical state.

**R2 — The static-camera power test (the painting test).**
Load the summer-noon street on Reference A, **shading at no more than 1.15 megapixels** (CSS-upscaled
to the display, see the resolution clause below). Take your hands off the input. Within 250 ms of the
last change, no further frame is drawn at all, and frame cost must fall **below 1.5 ms** (< 10 % GPU
load). Edge quality must be indistinguishable from a supersampled offline render of the same scene.
*If it does not settle, the temporal cache is lying about what is static.*

**R2's resolution clause, MEASURED AND CORRECTED — TWICE.** An earlier revision of this section named
1.15 Mpx as the clause. That number was an assumption, and it was falsified the hard way: a texture read
was measured at **2.29 ms at 1.04 Mpx**, which made a 1.15 Mpx frame cost 2.53 ms — over budget before
any shading happens.

The **0.68 Mpx** clause that replaced it was derived from that 2.29 ms figure, and **that figure was then
retracted**: the same device, re-measured on 2026-11-24, prices the shipped texture-read pass at
**1.65 ms**, not 2.29 ms. So the 0.68 Mpx clause was arithmetic done correctly on a measurement that no
longer stands, and it has been withdrawn with it. This is worth stating plainly because it is the same
failure twice: a number that looked derived because it had a derivation, resting on a quantity nobody
had re-checked.

The clause is now **1.068 Mpx**, derived from the pass the renderer **actually runs** and the margin this
project actually quotes: `blitFramebuffer` at **1.27 ms** per 1.04 Mpx is 1.221 ms/Mpx, so 1.5 ms buys
**1.228 Mpx**, and the **~15%** margin for a single session on three-year-old phone silicon that
`BUILD-PLAN.md` uses for R2 leaves **1.068 Mpx**. That is `MAX_PIXELS = 1_068_000` in `web/index.html`,
declared as `CLAUSE_MPX`, and `tools/check-pixel-budget.mjs` recomputes the derivation from these three
numbers and fails if this doc, that constant and the arithmetic ever disagree again.

**R2's resolution clause, and why it had to exist.** R2 was written as a time with no pixel count, and
that makes it unfalsifiable rather than strict: frame cost is very nearly linear in pixels, so "1.5 ms"
describes an entirely different shader at 0.5 Mpx than at 4 Mpx. Measured on Reference B (Mali-G51),
34.50 ms at 0.96 Mpx is 36 ns/pixel, which is roughly 340 ALU operations per pixel; a 1.5 ms budget is
roughly **15**. Fifteen operations is a flat colour, or a counted few layers — not analytic shadows,
corrugation, aerial perspective, tonemap and grain. So R2 is satisfiable and unsatisfiable depending
only on resolution, which makes it a policy statement wearing a hardware test's clothes. The clause
names the budget: **1.068 Mpx**, i.e. roughly 1033x1033, and on Reference B's 1.04 Mpx screen it is
reached at native resolution.

**R2 and R3, measured against each other.** These were written independently and had never been
checked against each other. They are not in conflict, but the margin is narrow and worth stating.
Measured on Reference B at 1.04 Mpx:

| pass | measured | ratio to a flat fill |
| --- | --- | --- |
| flat fill, no memory traffic | **0.67 ms** | 1.0x |
| **"blit" — actually a texture read of the cache** | **1.25 ms** | 1.9x |
| one texture read into the same target | 1.58 ms | 2.4x |

**This table is retracted.** A reference-device run on 2026-11-24 (Mali-G51, 1.04 Mpx) measured the
shipped texture-read pass at **1.65 ms**, and repeated the earlier **1.27 ms blit** and **0.67 ms flat
fill**. The shipped pass does **not** pass R2: 1.65 ms exceeds the 1.5 ms budget at native resolution,
before any shading, interpolation or input. `1.25 ms` is **withdrawn** — it is not reproducible on the
device and path it claims to describe, and the row it came from ("blit — actually a texture read") was
one of the two *identical* operations the next section describes.

What the same run measured instead:

| pass at 1.04 Mpx | measured | ratio to flat fill |
| --- | --- | --- |
| flat fill, no memory traffic | **0.67 ms** | 1.0x |
| `blitFramebuffer`, no shader | **1.27 ms** | 1.9x |
| **texture read — the pass `web/index.html` actually runs** | **1.65 ms** | 2.4x |

So the shipped per-frame pass costs **1.59 ms per megapixel**, and 1.5 ms buys **0.94 Mpx**, a render
scale of **0.95x** on this screen. A hardware blit would pass at 1.27 ms; the renderer does not perform
one. **The gap between 1.27 and 1.65 ms is the whole of R2's margin on this device**, which is why
`blitFramebuffer` versus texture read stopped being a detail and became the decision.

**The bandwidth ceiling derived from 1.25 ms goes with it.** Subtracting the flat fill from 1.25 ms left
0.58 ms for 8 bytes/pixel and gave **~11 B/px**; from the measured 1.65 ms it is 0.98 ms and **~6.5
B/px** at native resolution. Neither figure is quoted as a result: the whole calculation is a
difference between two microbenchmark rows on a device whose timer resolves 125 us, and it is being
re-derived from a number (`1.25 ms`) that does not reproduce. What survives is the shape of the
argument — **R3 is not the binding constraint at native resolution; R2 is**, and it binds on the
texture read rather than on bandwidth. *An earlier revision of
this section claimed R2 and R3 were incompatible, based on a 2.29 ms texture-read figure that turned out
to be measuring a different operation from the one the renderer actually performs. The correction is
recorded rather than quietly deleted.*

**Three floors, and they are not interchangeable.** A flat fill, a texture read, and a hardware
framebuffer copy are three different operations. An earlier note treated "one texture read" as the cost
of the blit and concluded the cache was insufficient. **That correction was itself wrong in its
explanation, and the error is corrected here rather than deleted.**

This section previously said the cached pass is *cheaper* than an ordinary texture read "because the HUD
samples a framebuffer's colour attachment rather than a general texture." That sentence describes a
mechanism the renderer does not use and a cost difference that was never measured as such:

- **There is no `blitFramebuffer` in `web/index.html`.** The per-frame path is
  `gl.bindTexture(TEXTURE_2D, cache.tex)` followed by a fragment shader whose entire body is
  `texture(uShaded, uv)`. The word "blit" in this document has always been a nickname for *a shader that
  samples the cache*. It is not a blit.
- **The reason given does not exist.** Once a colour attachment is bound as a `sampler2D` it *is* a
  texture; there is no cheaper sampling path being taken. The two "floors" in `web/ablate.html` were
  byte-identical GLSL differing only in which texture object they sampled — so any cost difference
  between them was memory placement, not mechanism.
- **The measured gap is below the instrument.** The first real-hardware run of the fixed ablation page
  (a laptop, 2026-11-24, timer tick 63 µs, instrument error bar 2.8%) read **0.25 ms** for the texture
  read and **0.24 ms** for the "FBO→screen blit" at 1.86 Mpx. That is **10 µs — 0.16 of one tick** —
  against spreads of 49% and 17%. It is not a finding, and the old paragraph explained it anyway.

**What changed in the instrument.** `web/ablate.html` now has a row that performs an actual
`blitFramebuffer`, which runs no fragment shader at all, and it says so if the browser refuses. That
makes "texture read vs blit" a question that can be answered instead of one that was assumed.

**The two Reference B numbers, and why the derivation no longer stands.** The table above quotes
**1.25 ms** for "the cached frame" and **1.58 ms** for one texture read at 1.04 Mpx. Those are now known
to be the same operation measured two ways, 33% apart, and the document cannot say which is the shipped
path's cost. That matters, because the bandwidth ceiling was derived *from* 1.25 ms:

| floor used | ms above flat fill per 8 B/px | 32 B/px would cost | R2 ceiling |
| --- | --- | --- | --- |
| 1.25 ms (as previously used) | 0.0725 | 2.99 ms | **~11 B/px** |
| 1.58 ms (a texture read) | 0.1138 | 4.31 ms | **~7 B/px** |

The conclusion *"R3 is not the binding constraint at native resolution"* holds under both, and holds
more strongly under the second. But **the specific figure ~11 B/px is not supported** and is withdrawn
until the shipped per-frame path is measured as itself, by `web/index.html`'s own timer query rather than
by a microbenchmark. Note also that 1.58 ms **exceeds the 1.5 ms budget**, so if the texture read is the
true cached cost at 1.04 Mpx then R2 does *not* pass on Reference B with 17% to spare — it fails.

**Answered, 2026-11-24.** That question was: is the cached cost the 1.25 ms or the 1.58 ms figure? The
answer is **the larger one, and it is worse than 1.58 ms.** A reference-device run measured the shipped
texture-read pass at **1.65 ms** at 1.04 Mpx — against 1.27 ms for a `blitFramebuffer` the renderer does
not perform. The two "identical operations" in this section turn out to have been *not* identical in cost
after all: the blunt floor row (`outColor = vec4(texture(...).rgb, 1.0)`, no other work) reads 1.25 ms,
and the ablator's own texture-read row, run on the same device in the same session, reads 1.65 ms. That
33% is not yet explained and is not being explained away; what is settled is that **R2 fails at native on
the shipped path**, on every number either run produced above 1.5 ms.

**Reference B cannot report a frame time at all, and that is now stated rather than worked around.**
The phone's own run (2026-11-24) printed `5.00 ms vsync-bound, no GPU timer`: `EXT_disjoint_timer_query_webgl2`
is **absent** on that device, so `gl.finish()` there returns **one refresh period** — 5.00 ms at 200 Hz —
whatever the renderer did. Two instrument faults were found underneath that message and both are fixed:
the timer-query read happened **before the result existed** (`QUERY_RESULT_AVAILABLE` is false immediately
after `gl.finish()`; it becomes true two frames later), and a batch of twelve outstanding queries is less
reliable than twelve serial ones — this sandbox left some permanently unready and reported one blit at
**6 673 632 ns** for an operation that times at **1 395 ns** alone.

Neither fix helps Reference B, because on Reference B there is no extension to poll. So the panel now
measures an **upper bound** when no timer exists: K completed blits over T ms, each forced to finish, so
one frame costs at most T/K. It is an upper bound and not a measurement because a `gl.finish()`
stall is included — which is also what makes it useful: **if the bound clears 1.5 ms, the true cost cannot
fail it.** If it does not clear, the panel says *inconclusive, not a failure*, because a stall-dominated
number overstating a pipelined frame is the expected failure mode.

**And it was wrong once, in the most instructive way available.** The first version called `gl.finish()`
after *every* blit. On a desktop driver that is cheap; on a phone `finish()` waits for the next refresh
boundary, so K iterations pay **K refresh periods**. Reference B reported **`< 4.08 ms`** against a 250 Hz
display — **4.00 ms, the display again, wearing an upper-bound label**, which is the precise fault this
file has documented since the first 7.00 ms blit. The fix is structural: issue K blits, then **one**
`finish()`, so the presentation stall is amortised over sixty-four frames and contributes 0.06 ms per
frame rather than 4 ms. `tools/check-cache.mjs` now asserts that the per-iteration unit contains **no**
`finish()` and **no** `readPixels`, because a per-iteration stall is how a bound silently becomes a
measurement of vsync — and it was checked against the old code, where both assertions fail. The bound blits from a texture written
by a shader and never sampled, so it cannot be served from cache; and it uses `finish()` rather than
`readPixels`, because a 1-pixel readback measured **9.3 ms** against `finish()`'s **0.008 ms** on ANGLE —
a bound built on readbacks would have been a measurement of the readback.

**Route 1 has been taken: the renderer now performs a real `blitFramebuffer`.** `web/index.html`'s
per-frame pass crosses from the cache framebuffer to the default framebuffer instead of sampling the
cache in a full-screen triangle. The cache remains a texture, so the capture path and the fallback still
work.

*What this does and does not establish.* It is a **code change whose image has been verified and whose
timing has not.** Verified: the blit is pixel-identical to the texture-read fallback outside the HUD
(0 of 313,600 sampled pixels differ by more than one level, `tools/check-cache.mjs`), and the fallback
path still renders when the blit is unavailable. **Not verified: that the shipped renderer now costs
1.27 ms on Reference B.** That figure came from the ablation matrix, which uses its own FBO and its own
shader; the renderer's pass is a different call site with a different cache. The honest statement is
that the mechanism with the better measured cost is now the one in the code, and the renderer's own
number must come from its own GPU timer — `measure frame time`, which reports `gpuBlitMs` from
`EXT_disjoint_timer_query_webgl2` rather than from `gl.finish()`. **R2 is not claimed to pass.** The
previous claim was withdrawn for resting on a mechanism the code did not run; replacing it with a claim
that rests on a measurement taken at a different call site would repeat the error in the other
direction.

**A precondition that is easy to lose.** `blitFramebuffer` from a single-sample attachment into a
MULTISAMPLE default framebuffer is `INVALID_OPERATION` (0x0502): no pixels, no exception, no console
message. `antialias: false` is what prevents it, and a device may hand out a multisampled framebuffer
regardless. The renderer therefore **tests the operation at startup** rather than trusting the
attribute, records the result in `bench.blitSupported`, falls back to the texture-read triangle when it
is false, and **names the live mechanism in the HUD**, because a silent fallback would put 1.65 ms on the
clock while the page claimed 1.27.

**Reference B, 2026-11-24: two independent instruments, 5.5% apart.** The renderer's own bound read
**`≤ 1.20 ms`** at 1.04 Mpx on the shipped `blitFramebuffer` pass. The ablation matrix's separate
`blitFramebuffer` floor row read **1.27 ms** at the same resolution, measured in a different page with a
different framebuffer and a different source texture. On the budget the two bracket it:

| | ms at 1.04 Mpx |
| --- | --- |
| renderer's bound (upper estimate) | **≤ 1.20** |
| ablator's blit floor row (median) | **1.27** |
| R2 budget | **1.5** |
| margin on the larger of the two | **15%** |

The panel's other fields agree with its own geometry — 756×1382 is 1.04 Mpx, and 12 B/px is 12.54 MB —
so this is not a resolution that got quietly scaled.

**The two are not the same call, and the 5.5% is expected rather than suspicious.** The renderer blits
from its live cache texture (`756×1382`, written by the shade, so it lives in framebuffer memory); the
ablator blits from a 1024×1024 attachment clamped to `min(w,h,1024)` that was initialised by upload and
never shaded into. A 5.5% spread between those two is well inside what the ablator's own run-to-run
spreads (2–30% per row) would produce.

**What this changes and what it does not.** It is the first time a number from the renderer and a number
from the ablator have agreed on the same device, and that agreement is the most convincing evidence yet
that the cached-frame cost on Reference B is around **1.2–1.3 ms against a 1.5 ms budget**. It is still
not a single direct measurement of one frame: one side is an amortised upper estimate and the other is a
median of an emulated call. **R2 moves from "open, previously failing" to "supported by two agreeing
estimates with a ~15% margin, awaiting one direct measurement."** That last step needs a GPU timer, which
Reference B does not have.

Route 2 — **moving R2's resolution clause** — is no longer a route; it is **done**. The clause was
`MAX_PIXELS = 1_150_000` in `web/index.html`, a number with no derivation, sitting above the 1.228 Mpx
the budget buys with no margin and disagreeing with this document's 0.68 Mpx. The old text here said the
disagreement was "**still open**" and that the blit did not resolve it. That was true and it was not a
plan. The clause is now **1.068 Mpx**, derived from the 1.27 ms blit and the quoted margin, declared as
`CLAUSE_MPX` with `MAX_PIXELS` computed from it, and held in place by `tools/check-pixel-budget.mjs`,
which fails if this document, that constant and the derivation ever disagree. What it cost: a 1600x1000
window renders 7% fewer pixels than before, and 3.6% softer. What it bought: the number on the panel and
the number in this document are now the same number, and neither is a ghost of a retracted measurement.

`BUILD-PLAN.md`'s "R2 passes at 1.25 ms with 17% margin" stays withdrawn.

Any future measurement of the per-frame path must measure that path — with the shader the renderer
actually runs, on the buffer the renderer actually reads.

**What 1.5 ms at 0.68 Mpx is for.** It is the *idle* budget — what a settled frame costs, which on a
render-on-demand renderer is zero because nothing is drawn. The cost of a frame that is actually drawn
is a separate quantity and the honest target is the one the ablation matrix measures per scene, not a
single global number. Do not use R2 to justify a per-moving-frame budget; that is R3's job.

**The settle frame — the one frame R2 does not govern.** Render-on-demand means the frame after the
player stops is going to sit on the screen until something changes, so charging it the moving-frame price
buys nothing: nobody is watching a frame rate that no longer exists. `web/index.html` therefore keeps two
pixel budgets. `MAX_PIXELS` (1.068 Mpx) is the one the clause is written about and the one restored on the
first input. `pixelBudget` is the same number, raised to `MAX_PIXELS x 2.25` (1.5², or 1.25² on a touch
device) by `runSettle()` when the page has been quiet for 240 ms, and dropped back by `dropSettle()`,
which is the first line of `requestFrame()` — so any input, any resize and any state change restores the
clause before the frame that consumes it is drawn.

Measured on this sandbox at a 1600x1000 window (`tools/check-settle.mjs`, 7 checks): moving, the buffer is
`1307x817` = 1.068 Mpx and `pixelBudget` is `1068000`; settled, the buffer is `1600x1000` = 1.6 Mpx and
`pixelBudget` is `2403000`; the pause costs **exactly one** full shade (`bench.settleShades` counts shades
drawn above the clause, 1 -> 2 over one pause) and then nothing is drawn for as long as the player sits
still; the first key press puts the buffer back at `1307x817`. The frame is shaded, not upscaled — the
first version of this feature only resized `canvas.width`, which produces a NEAREST upscale of the cached
1.068 Mpx image: more pixels, no more information, and a screenshot of it that looks *sharper* than the
frame before it. That is why the gate reads `gl.drawingBufferWidth` and the shade counter rather than the
canvas element.

It is not an R2 result and must never be quoted as one. The clause is a per-moving-frame price and this is
a single frame drawn while nothing else is scheduled. The guards that keep it from becoming a stutter are:
it refuses when the page's own frame-time signal says `f² x frame >= 40 ms`; it refuses while the room
clock is ticking (the clock asks for a frame every 100 ms, and each request calls `dropSettle`, so a
settle armed then would pay 2.25x, be torn down, and re-arm — measured firing twice before the first input
of a load); it does nothing when the window already fits under the clause; it never runs in a hidden tab;
`?settle=0` turns it off and `?settle=force` bypasses the cost guard so a gate can see the path on a
software rasteriser. What it bought, at 1600x1000: the still image a player actually looks at is shaded at
1600x1000 instead of 1307x817 — the sash, the ceiling/wall junction and the tatami weave stop being
staircases. Artefact: `.artifacts/settle-ab.png` (same pose, 2x nearest-neighbour crop).

**The solved field: what it contains, and what it must not.** `?radiosity=1` replaces the ambient term of
the room shader with a radiosity solve (`experiments/box-radiosity/`) fitted to six coefficients per
surface. Two things about it had to be measured rather than assumed.

*The decomposition.* The field is `sum over the six surfaces of F x B` — the light that has bounced at
least once. The aperture is an emitter in the SOLVE but not in that sum: direct light through the window
is `winLit`/`ceilSky`/`fillCol` and the sun patch is `patchLit`, and they are sharper than any six
coefficient fit can be. Fitting the direct light in as well was tried: it raised the fitted mean from
0.109 to 0.576 and pushed the fit from 1.6-2.3 % RMS to 8-37 %, because a bounded bright rectangle is not
a smooth function of a surface's coordinates. The first version of the branch replaced the *whole* diffuse
stack with the field, and the room went flat and brown: `?radiosity=debug` (the field alone, no albedo,
no direct terms) measured 1.19:1 across a frame whose gradient the direct terms were carrying. The field
replaces `amb` — the term that claims to be multiple scattering — and nothing else.

*The basis.* The earlier plan for this work was "cubic or quartic per surface in reciprocal depth". It was
measured before it was built, on the solved field itself, with `fieldFit()` (a diagnostic that samples the
field the shader actually receives and least-squares fits each candidate basis, reporting RMS residual as
a percentage of each surface's mean):

| surface | uv quadratic (shipped) | radial 1/(r+c)^3 + cos | depth 1/(d+c)^3 + lateral | tensor cos x q^3 | depth t^5 |
|---|---|---|---|---|---|
| floor | **1.60** | 6.98 | 5.70 | 6.98 | 7.41 |
| ceiling | **2.27** | 5.81 | 5.95 | 5.81 | 7.50 |
| window | **1.57** | 8.31 | 6.21 | 8.31 | 6.97 |
| back | **1.42** | 7.99 | 6.04 | 7.96 | 6.70 |
| left | **2.22** | 5.40 | 2.27 | 5.40 | 5.47 |
| right | **2.12** | 4.91 | 2.41 | 4.91 | 5.55 |

The quadratic wins everywhere, by 2.5x to 5x. Reciprocal depth is the right variable for a ONE-dimensional
profile — that is what the prototype measured — but as a 2-D basis it trades away the cross term and the
other axis, and it loses. The premature conclusion that "the fit cannot follow the depth and that is why
the room is flat" was a conclusion about a 1-D fit being applied to a 2-D problem.

*What the field is worth.* At matched mean light (91.9 against the hand path's 91.7) the solved room is
warmer and no longer a wash: saturation 0.220 against 0.211 and 0.161 for a grey field, warm pixels 97 %
against 83 %, because the solve is per channel — `(I - rho F) B = rho E` three times, with the surface's
own albedo in each channel — so the tatami's bounce is warm because the tatami is warm, not because a
constant said so. What it does NOT buy is contrast: the solved multi-bounce measures p25->p75 70->92
(1.3:1) where the hand-written ambient measures 57->110 (1.9:1) over the same pixels. The hand term was
inventing contrast the physics does not support. That is the finding that redirects the rest of this
work: the room's flatness is not a light-transport problem and cannot be fixed in the transport, because
the transport is already solved and it is honestly flat. It is a DETAIL problem — surface structure,
contact shadow, material variety — and that is where the next pass goes.

Instruments: `?radiosity=1` (the field), `?radiosity=debug` (the field alone), `?radiosity=amb` (the hand
term alone, same output path), and `window.__helicity.fieldFit(grid)`. The two debug modes override the
LAST thing the fragment does; the first version overrode `col` immediately after the diffuse line, so the
specular lobe, the shaft in the air and the haze all landed on top of what was supposed to be a bare
measurement — and a calibration was taken from it. An instrument that measures its subject plus three
other things is not an instrument.

**Contact occlusion — the furniture's share of the same idea.** The paragraph above ends by saying the
room's flatness is a detail problem, and the first item on that list is the one that costs nothing: a box
that darkens nothing where it meets the floor floats, and the room is a room with eight boxes in it.

The term is `propAO(p, n, sid)` in the fragment: a signed distance to eight axis-aligned boxes, a reach
that is rational in that distance (`sc²/(sc²+d²)`, one over one plus the square — the shape a big flat
panel's occlusion actually has), a contact term that is exponential in it, a facing term from the surface
normal, and `ao *= 1 - 0.62 * facing * (0.55*reach + 0.45*contact)`. It is 40 lines, it runs inside the
shade that already exists, and it writes nothing: **zero bytes per pixel, no second pass, R3 untouched.**
`tools/check-contact.mjs` asserts that last claim the only way a shader-only term can be asserted — a
camera move costs one full shade with the term and one without it.

*Which eight boxes.* The loop is fixed-length, so its cost is the slot count at every pixel whether or not
a box is near. Eight slots, ranked by `sc` — half the footprint's diagonal, the number that sets the
reach — from the props that stand on the floor. Ranked by floor AREA it picks the pillow over the 2.7 m
cupboard, because a 4 cm-thick screen panel has no area and a long reach; the gate asserts the ranking is
monotone in `sc` for exactly that reason. The page rebuilds the list on every shade from
`visibleRoomProps()`, so a moved prop moves its shadow.

*The failure this gate found.* The first version multiplied the room's corner proxy and the furniture's
term together **inside one `mix`** for the aperture light. The instrument said the term was working: drawn
alone (`?ao=props`) it moved the tatami beside the low table by 24 %. The shipped picture moved the same
pixels by **0.9 %** — the product of two factors inside a `mix(0.46, 1.0, x)` sits next to 1 almost
everywhere, so the term existed and did nothing. It is now two mixes, one per quantity: the corner proxy
stays gentle on the aperture (light with a direction is partly hidden by a corner, not mostly) and the
furniture term takes the full response it deserves. That is a class of bug this project has now paid for
three times: **an instrument that measures the term is not a measurement of the picture.**

*What it measures, at the standing pose `(0.25, 1.0, yaw π, pitch −0.15)` in `.artifacts` frames:*

| quantity | `?ao=0` | shipped | note |
|---|---|---|---|
| frame mean | 91.0 | 88.9 | −2.3 % |
| p25 (the shadow side) | 58 | 55 | −5 %, where an indirect term can show |
| p95 (the sun patch) | 230 | 230 | **unchanged**: contact occlusion must not touch direct light |
| foot/open ratio, `?ao=props` vs `?ao=0` | 1.156 | 0.884 | −24 %, the term itself |
| ceiling, 2.3 m above the room | — | 98.9 % of open-floor | no floor box reaches it |
| drawing buffer, full shades per camera move | 1280×800, 1 | 1280×800, 1 | the term adds no pass |

The p95 row is the one that keeps this honest: the same test applied to the ALBEDO would have darkened the
sun patch too, because darkened paint is darker whatever the light is doing. The darkening is on the light
stack (`amb × ao`, the aperture and ceiling terms, the radiosity field), not on the surface, and the
radiosity A/B at matched mean (91.9 / 91.7) therefore still holds: a solved field and a contact term are
different quantities and both survive.

*Instrument.* `?ao=debug` draws the whole term (corner proxy × furniture), `?ao=props` draws the furniture's
alone — the only one that can be compared against exactly 1.0 in open floor, since the corner proxy is a
function of position and is never 1 anywhere inside a room. `?ao=0` uploads zero occluders, which is the
control arm: identical page, identical shader, the loop's first iteration breaks.

**R3 — The single-pass bandwidth ceiling (the Mali test).**
Profile a frame on Reference B. External memory bandwidth must never exceed **32 bytes per screen
pixel** (one colour write + one temporal read/write). Any effect that requires flushing a full-screen
intermediate to RAM and reading it back is forbidden — which is what rules out SSAO, bloom, and a
conventional TAA chain before anyone proposes them.

A fourth, project-level gate lives in `PERFORMANCE.md` and `IMMERSION.md` N9: **no shader compiles
after boot, no synchronous GPU stalls in the loop, no allocation in the frame path.**

**How these are measured, since that is where this document previously misled itself.** The build ships
its own instruments, because the sandbox that compiles the code has no GPU and a timing from it would
be a fabrication:

| instrument | answers | how it stays honest |
| --- | --- | --- |
| `web/index.html` + HUD | what a frame costs on real silicon | labels every number `gpu` / `stalled` / `submit only`; never presents submit time as frame time |
| `web/ablate.html` | which feature costs what, and at what resolution R2 fits | removes one feature at a time from the *real* shader, extracting it at runtime so a copy cannot drift. **Interleaves the variants over 7 rounds, reports a median and a spread, and re-measures the baseline as a control row whose disagreement with the baseline is the error bar.** Refuses to print a resolution verdict when that error bar exceeds 10%. Resolves the shader's own template interpolations from the page's own generators (§5.4) and hands the run out as tab-separated text. |
| `web/shadow-check.html` | whether the soft shadow agrees with physics | brute-force 256-ray sun as the reference; measures the penumbra rather than deriving it; chooses the tap count from a sweep |

**The first run that produced numbers, and what it says.** Firefox 160 on an X11 desktop, 1246×662 CSS at
dpr 1.5 — a 1.86 Mpx drawing buffer, i.e. *above* the clause, which is itself the finding below the table.
Seven interleaved rounds, 18 rows, 29.9 s of shader compilation, control agreeing with the baseline to
better than one timer tick.

| row | px | ms (median) | ns/px |
|---|---|---|---|
| full shader (as shipped) | 1.86 M | **8.00** | 4.3 |
| floor — shades nothing | 1.86 M | 0.13 | 0.1 |
| floor — one texture read | 1.86 M | 0.25 | 0.1 |
| floor — blitFramebuffer | 1.86 M | 0.24 | 0.1 |
| resolution 0.71× | 0.94 M | 4.00 | 4.3 |
| resolution 0.50× | 0.46 M | 2.00 | 4.3 |
| resolution 0.35× | 0.23 M | 1.00 | 4.4 |
| resolution 0.25× | 0.12 M | 0.51 | 4.4 |

Three things follow, and only the third was new.

1. **The cost model is linear through the origin at 4.25 ms/Mpx.** Five points spanning a factor of 15 in
   pixel count, all within 3 % of one slope. 1.5 ms therefore buys 0.353 Mpx on this device, and the full
   shade at the 1.068 Mpx clause would cost ~4.5 ms — three times the clause, on a desktop.
2. **R2 is met on the shipped path.** A cached static frame is the texture read (0.25 ms), not the blit
   (0.24 ms) — the two agree within 20 µs here, which retires the argument that the blit was buying
   anything. 0.25 ms against 1.5 ms leaves 83 % of the budget.
3. **No individual term in the shader is measurable on this device, and that is a result.** Every one of the
   seven feature rows landed at exactly ±0.13 ms — one quantum, since the timer ticks at 1 ms and a row
   spans 8 frames (125 µs). At 1.6 % of an 8 ms baseline, `− shadow`, `− contact occlusion`, `− haze`,
   `− tonemap` and the rest are all inside the instrument's own step. So the shader is uniformly
   ALU-bound: the only lever this device has is pixels, not features. The instrument now says so rather
   than printing `0.13 ms` seven times (`?rows=features&sample=250` is the schedule that can resolve 1 %).

**And the instrument was measuring the wrong buffer.** That canvas was sized to `innerWidth · dpr` and
ignored `MAX_PIXELS`, so "resolution 1.00× (native)" meant "the window", not "the frame `web/index.html`
draws". On this window those are 1.86 Mpx and 1.068 Mpx. The table above is therefore a table about a frame
the renderer never draws — true, and not the question. There is now a row capped at the clause (read out of
`web/index.html` at load, not hard-coded: a hard-coded 1.068 would go stale the day the clause moves, which
is the failure this document has recorded four times), and `tools/check-ablation-clause.mjs` asks the page
for both buffers on a hidpi viewport in CI.

**The second run, with the clause row in it.** Same device, same window: the capped row reads **4.54 ms at
1418×753 (1.068 Mpx, 4.3 ns/px)**, against 8.00 ms at native 1.86 Mpx. The slope predicted 4.60. So the
frame that ships on this device costs **3.0× the 1.5 ms clause**, and the honest scale for a 1.5 ms shade is
0.348 Mpx — 0.33 of the clause, 0.19 of native. R2 itself is unaffected and still met, because the settled
frame is the 0.25 ms texture read, not a shade.

**And a third instrument fault, visible only in the spreads.** That run reported medians agreeing to 1.5 %
while `baseline` spread **92 %** and `control` spread **122 %** — the two rows that can sit *first* in an
interleaved round, since the schedule reverses on odd rounds. The other sixteen rows were 2–43 %. A
positional effect that size is a device changing speed across the inter-round pause (a clock that dropped
while the loop was idle, a compositor, a driver queue), sampled as if it were a shader. Five untimed draws
(~40 ms) had not been enough to outlast it.

The sampler now **primes until two consecutive draws agree** — in pairs, since a 1 ms timer on a single
8 ms draw can only be judged to ±6 % — with a 12-draw and a 40 ms cap, and the number of prime draws each
row needed travels in the table and in the copied text. A row that needed eight met a real stall, and the
summary says so above the error bar. The rule (`stationary()`) is pure, so `tools/check-ablation.mjs` tests
it against doubling, halving, sub-tick and first-draw cases rather than hoping a phone reproduces the stall.

**The feature-delta run: the shader is not shading-bound.** `?rows=features&sample=250` on the same device,
which is ~32 µs of timer resolution per row instead of 125:

| row | ms | Δ vs baseline | spread |
|---|---|---|---|
| full shader | 7.79 | — | 106 % |
| − solar-disc shadow (8 taps) | 7.84 | +0.05 | 2 % |
| shadow 8 → 4 taps | 7.83 | +0.04 | 2 % |
| − contact occlusion (8 boxes) | 7.87 | +0.08 | 3 % |
| − room aerial perspective | 7.77 | −0.02 | 2 % |
| − body sphere test | 8.03 | +0.24 | 2 % |
| − tonemap + gamma | 7.90 | +0.11 | 2 % |
| − sky sun glow | 7.76 | −0.03 | 3 % |

Nine-of-nine rows agree within ±0.24 ms, and the spreads say that agreement is real, not a quantum. So on
this device **no shading term in the shader is more than ~3 % of it**, including the tonemap — removing a
`pow` on three channels across 1.86 Mpx is invisible. That is a different claim from the previous run's "not
measurable": at 32 µs resolution these are resolved and they are small. The cost is in the INTERSECTION and
MATERIAL stages, which is where the next two rows point: `material_only` (returns the painted albedo before
any light is evaluated) and `no_props` (the 32-box per-pixel prop loop in the intersection).

**The bisection: 5.51 ms of 7.73 is intersection and material, 2.22 ms is light.** With the two rows in the
next run, everything above becomes one sentence:

| row | ms | share of the frame |
|---|---|---|
| full shader | 7.73 | — |
| **MATERIAL ONLY · albedo returned before any light** | **5.51** | **71 %** |
| − prop intersection loop (up to 32 boxes) | 7.67 | 1 % |
| − all seven shading terms | ≈7.7 each | < 3 % each |

So the 32-box per-pixel prop loop is not the cost (0.07 ms), and no single light is either; the paint and the
intersection that feeds it are. That kills the obvious optimisation plans (fewer shadow taps, cheaper AO,
skip the tonemap) and points at the material stage — the procedural weave, plank and bark evaluators that run
per pixel — as the only place with 5.5 ms to give back. It also means the two features added in this
document's most recent passes cost, between them, under 0.1 ms: contact occlusion and the radiosity field
are free at 1.86 Mpx on a desktop GPU, which is worth knowing before anyone trades them away.

### Where the 7.9 ms is, and why the shader work stops here

The 12:28 profile — eight rows, one press, 6.5 s of compile, baseline 7.90 against a control of 7.83 — is the
first run whose report contained its own conclusion. It repeats the ladder and prices the largest block inside
the sky:

| stage | step | share |
|---|---|---|
| shell, aperture, street, ground floor | 0.33 ms | 4 % |
| furniture loop, outside props | 1.33 ms | 17 % |
| **the sky** — of which the cumulus deck is **0.63** | **1.53 ms** | **19 %** |
| the curtain | 0.03 ms | 0 % |
| the material ladder | 2.38 ms | 30 % |
| light and tonemap | 2.30 ms | 29 % |

**The deck is the whole noise bill.** `no_vnoise` removes every value-noise evaluation in the shader — all 84
of the material ladder's call sites plus the sky's — and was measured at 0.71–0.84 ms across three runs.
`no_clouds` removes four of those samples inside the sky and measures **0.63 ms**. So the 84 noise calls in the
material ladder, the thing this pass spent three turns aiming at, cost **≈0.1 ms between them**. The noise that
matters is one block, in the sky, doing four samples per window pixel; it is also fully resolved at this pose
(`cFoot = fwidth(cp) ≈ 0.004`, three orders of magnitude below the point where the deck's own LOD would fire),
so this is not aliasing that could be faded away — it is detail the eye is looking at.

**Why the LOD is not the fix here.** The deck already carries a footprint term (`cFoot`), which fades detail
that cannot be resolved. At the clause pose the deck's footprint is ~0.004 cells per pixel: the LOD never
engages, and it should not. There is no "detail that cannot be resolved" to delete — the window is large on
screen and the deck is the subject. The 0.63 ms is what four noise samples cost, times the divergence factor
of every quad that touches the opening, and removing it means removing the clouds.

**The frame is spread evenly, and that is the finding.** 4 / 17 / 19 / 0 / 30 / 29 with nothing above 30 %. Every
block left is per-pixel arithmetic the picture requires: the ladder is 45 branches whose cost is quad
divergence, not arithmetic that can be hoisted, and the lighting is one shared block already priced term by
term (shadow 0.20, contact AO 0.13, specular 0.37, tonemap 0.13, haze 0.10, sky glow 0.06). There is no
remaining single win of the kind this pass was looking for, and the honest engineering statement is that the
shader sits at a local optimum: **7.90 ms at 1.86 Mpx = 4.3 ns/px**, which scales to ~4.6 ms at the 1.068 Mpx
clause and ~1.4 ms at a quarter of the pixels.

That is also why the budget question is settled elsewhere. R2 is met by the temporal cache (a cached static
frame is 0.24 ms at native resolution, `docs/` R2 note), and the full-shade path stays under the 1.5 ms budget
below 0.35 Mpx. Further shader work buys fractions of a millisecond per stage at the risk of the picture; the
next real work is visual, not arithmetic: the tansu's missing bevel and floor junction line, and judging the
radiosity field on glass.

### The frame in stages, and the instrument that now says so

The 12:22 run answered the question with four early returns, and the answer is not one target but five:

| stage | step | share |
|---|---|---|
| shell, aperture, street, ground floor | 0.33 ms | 4 % |
| furniture loop, outside props | 1.36 ms | 17 % |
| the sky | 1.53 ms | 19 % |
| the curtain | 0.03 ms | 0 % |
| the material ladder | 2.38 ms | 30 % |
| light and tonemap | 2.34 ms | 29 % |

Two facts fall out that the earlier bucket could not show. **The sky costs 1.53 ms for a window** — the most
expensive per-pixel block in the frame by a wide margin, and the only one that is a pure function of ray
direction, which is what makes it cacheable. And the furniture step (1.36 ms) is *not* the prop loop, which
`no_props` prices at 0.35: the rest is the furniture section's per-id sub-branches and the outside props, and
that discrepancy is now a labelled fact rather than an argument between two rows.

**The instrument fought the reader on the way there.** Those four rows are a *ladder* — each returns to flat
colour earlier than the last, so their deltas against the baseline are cumulative by construction — and the
page's additivity rule, written to catch ablations collapsing onto a shared floor, condemned the one run whose
numbers were internally consistent: *"5 independent feature removals each claim more than 25 % of the frame …
323 % of the baseline … Do not quote any of them."* Bracket rows now carry a `bracket` index and a `step`
name, are excluded from the additivity rule, and the report prints the decomposition above itself. Three
consequences, all of them about who pays for the work:

- **UX**: a `profile the frame` button runs seven rows instead of twenty and prints the answer.
- **DX/AX**: nobody — human or agent — does subtraction on a pasted table to find out where the frame goes,
  and the gate asserts the printed steps sum to the baseline (`tools/check-ablation.mjs`, fixture
  `ladder2026_12_13`).
- The five runs it took to learn 0.33 / 1.36 / 1.53 / 0.03 were five runs of instrument debt, not of shader.

### 2026-12-13 12:14 — the bucket was not the intersection

The second run of the day added `no_street` and `no_wires` and settled two things.

**The street is free at the clause pose, and that is a measurement artefact, not a result.** Both rows came
back at 0.00 and −0.03 ms, and the reason is visible in the shader: the whole outside world is behind
`if (throughWindow || ...)`, and the instrument's fixed clause camera looks at the room. Those rows measured a
branch the pose never enters. A row that does not exercise its feature is not "under the error bar" — it was
never evaluated, and the honest reading is *no information at the clause pose*, not *free*. Any future street
measurement needs a window-facing pose, which the instrument does not have.

**And the row that looked most solid was measured against a mislabelled anchor.** `INTERSECTION ONLY` returns
at the top of the material ladder — but the ladder does not begin where the intersection ends. Between them
sit two more blocks of per-pixel work:

| block | what it is |
|---|---|
| geometry | ray setup, room box, aperture, ground floor, furniture loop, outside props |
| **the sky** (`if (id == 0)`) | clouds on a projected plane, hills, sea, sun glow — ~240 lines |
| **the curtain** | the curtain as a surface in the opening |

So the 3.21 ms is geometry **+ sky + curtain**, and the phrase "the intersection is 41 % of the frame" was
drawn about a bucket with a name on it. The row is relabelled `EVERYTHING BEFORE THE LADDER`, and four
brackets now divide it in one run with early returns: `before_furniture` (shell + ground floor),
`geometry_only` (+ furniture and outside props), `before_curtain` (+ sky), and the ladder row (+ curtain).

**One hypothesis checked and discarded** rather than reported as a lead: the app draws the shader through
`drawFloorRegionFrame()`, which for the floor-region strategy issues a *second* full-screen pass (mask
prepass, `uFloorPass = 6`) before the colour pass — which would have made the real frame twice the measured
one. `floorRegions.enabled` defaults to `false` and is opt-in via `?floorregions=1`, so the normal app draws
the shader once per frame and the instrument's single pass is the honest number.

### 2026-12-13 12:02 — the intersection is the largest stage, and the ladder is not

The three rows added for this pass were run on the Firefox device at 1.86 Mpx, 7 rounds, 250 ms window,
baseline **7.80 ms** against a control of 7.84 (0.5 % disagreement — the instrument agreed with itself that
morning). The result is not the one this pass was looking for:

| row | ms | what it leaves |
|---|---|---|
| full shader | 7.80 | — |
| FLOOR (shades nothing) | 0.12 | the fixed cost |
| **INTERSECTION ONLY** | **3.21** | ray setup + shell + props + street, painted flat |
| **MATERIAL ONLY** | **5.62** | that, plus the whole material ladder |
| − value noise (all 84 sites) | 7.06 | — |
| − microfacet specular (both lobes) | 7.60 | — |
| − the street | *this run* | — |
| − prop loop / body sphere | 7.52 / 7.79 | — |

Read as a decomposition of the 7.80: **intersection 3.21 (41 %), ladder 2.41 (31 %), light and tonemap
2.18 (28 %), fixed 0.12.** The material stage this pass set out to optimise is real, but it is the *second*
largest stage, and the intersection that feeds it is the first.

The noise question is answered and the answer is **no**. `no_vnoise` — which deletes *every* value-noise
evaluation in the shader, all 84 call sites, visually destroying every material — buys **0.74 ms**, the only
material-side row that clears the error bar. A footprint LOD cannot collect more than a fraction of that,
because it only fires where detail is sub-pixel, so its ceiling is the 0.2–0.3 ms band that this instrument
resolves as noise (the row deltas it reports as sub-bar in this very run: 0.06–0.28 ms). **I was one commit
away from rewriting 84 call sites for a number the instrument would not have been able to see.** The rows
were worth their four minutes for that alone. `no_spec` (0.20 ms) closes the same door on the BRDF.

So the target moved: the 3.21 ms intersection, of which `no_props` accounts for 0.28 and the body sphere 0.01,
leaving ~2.9 ms in the room shell and the street. The street is the suspect, for a structural reason rather
than a stylistic one: it is guarded by `throughWindow`, so it runs only on the quads that contain window
pixels — and its wire loop is 7 spans × 8 segments = 56 `iPlane` calls, with

```glsl
float thick = 0.020 + fwidth(q.y) * 0.5;   // a derivative, inside a branch, in non-uniform control flow
```

which is the exact hazard `gradBump`'s note in this document is about: a screen-space derivative whose value
depends on which pixels of the quad took the branch. Two rows now divide it — `no_street` (the whole outside
world: roofs, poles, wires, ground, sea) and `no_wires` (the 56-segment loop alone). If `no_wires` carries a
large share, the fix is the computed footprint that the tatami already uses, not a cheaper wire.

### The first material-stage saving, and it is image-identical by construction

The tatami's rush fibre — the individual strands a mat is woven from, 190 per metre — was computed and then
multiplied by a footprint fade:

```glsl
float fibre = sin(fibArg) * (1.0 - smoothstep(0.002, 0.010, fpS));   // 1 cm footprint kills it
```

Past a centimetre of footprint that smoothstep is **saturated**, so the term contributes exactly `1.0` to the
albedo multiply and exactly `0.0` to the gradient — and the sine, the cosine in the gradient, and the divides
inside them were paying full price for both. The fade and the work now share one branch:

```glsl
float fibFade = 1.0 - smoothstep(0.002, 0.010, fpS);
if (fibFade > 0.0) { ... sin ... }
if (fibFade > 0.0) { ... cos ... }   // in the mat gradient, below
```

The fade is a pure function of the computed footprint and changes slowly across the mat, so the branch is
coherent over a quad almost everywhere. **Verified image-identical, not eyeballed**: the same pose
(`tools/.radpose.mjs`) rendered twice from the unmodified shader is bit-for-bit identical (`0` of 3,072,000
bytes differ), and rendered again after this change is identical to both again — because below the threshold
nothing moved and above it the removed terms were already multiplying zero. This is the cheapest possible
kind of optimisation and the only kind this document accepts without a device number: it cannot change the
picture, so it does not need one.

It is also the pattern the rest of the material stage would follow — detail that has been faded to nothing
should not be computed — and why the next two paragraphs exist rather than 84 speculative edits.

### Three rows that will price the material ladder

`MATERIAL ONLY` says the intersection and the ladder together are 5.51 ms. It cannot say how the 5.51 divides,
and the census says the answer matters: across the ~600-line ladder there are **84 `vnoise` calls, no `fbm`,
and three `pow`** — so the material cost is *breadth* (many branches, each doing a few single-octave noise
evaluations), not octave depth. Rewriting 84 call sites to add a frequency-aware noise LOD is a morning's work
if noise is a third of the frame and a wasted one if it is 200 µs. Three rows settle it in a single run:

| row | what it removes | what its delta means |
|---|---|---|
| `intersection_only` | everything after the first line of the ladder | `material_only − this` **is** the ladder: shading vs intersection |
| `no_vnoise` | `vnoise`, one function, all 84 call sites | the entire value-noise bill, in one number |
| `no_spec` | `microSpec` + `microSpecAniso` | both GGX NDF/Smith lobes, where every `pow` lives |

`no_vnoise` returns `0.5` (the noise mean) from the first statement, so the image goes flat-but-correct rather
than black, which keeps the row a valid timing rather than a speculatively-fast one. The readings to act on:
if `no_vnoise` is ≥ 1.5 ms, the noise LOD is worth the morning and the branch-skip above is its template; if
it is under 0.5 ms, the ladder's cost is its own arithmetic and the lever is the number of *branches* a pixel
walks, i.e. an early-out on screen coverage, which is a different change with a different risk profile.

**Two more instrument faults, both from that run.** It printed `incomplete` after finishing nine rows,
because the features schedule had no `floor` row and `summarise()` anchors every number against baseline
*and* floor — the schedule now carries both floors, and an incomplete report says which row it is missing.
And the 92 %/122 % spreads survived priming (baseline 106 %, control 77 % again), so the positional stall is
not in the first 30 ms of a row but in the first quarter second after the inter-round pause: the first row
of each round is now **measured twice and the first sample discarded**, with the discarded number printed as
BURN-IN so the report says whether that discard was doing anything or was theatre.

A fifth finding belongs to the *instrument* rather than to the image, and it cost a whole phone run on
2026-12-13: `ablate.html` read the **source text** of `FRAG`, which is a template literal containing
`${OTHER_ROOM_GLSL}` and `${GROUND_ROOM_GLSL}` — the boxes of the room opposite and the floor below,
generated from the same arrays the picker uses. Every variant therefore shipped a literal `$` to the
driver and every row failed with `ERROR: 0:1500: '$' : invalid character`, after a minute of compiling, on
a device where the page is the only instrument that can measure anything. Six other rows reported
`ablation did not apply` because their anchor strings had drifted with the shader (the smooth sun shadow
was `sunShadow(...)`, not `planeVis(...)`; the haze row still named the street's term rather than the room's).
The page now resolves the interpolations through the page's own generator block and fails loudly naming
any placeholder it cannot resolve, and `tools/check-ablation.mjs` re-runs that extraction in Node and
asserts **every ablation anchor still exists inside the fragment the page compiles** — so drift is caught
in CI, not on a phone.

**A sixth instrument fault, and it was a UI lie rather than a shader one.** Two of the four buttons are
schedule *selectors*: they rewrite `?rows=` and reload. On a phone that produced a page that looked
byte-for-byte like the one they had just pressed — same panel, same four buttons, same `ready` banner, no rows
— because the reloaded page still waits for a press, and the button whose label says **run full matrix** is
the one wired to the six-row schedule. The report from the device was two words: *now what*. Fixed in the
instrument, not explained away: a press now carries `auto=1` and the schedule it selects **starts on arrival**
(the banner says `pressed — starting…` first and the run begins one tick later, so a compile that blocks the
main thread cannot make the press look dead), the run button is relabelled to name the schedule it will
actually run, and a URL *typed by hand* still waits for a press. `tools/check-ablation-clause.mjs` asserts all
three — 25 checks now, including the negative.

Three findings from those instruments are recorded here because they are the kind of thing this
document got wrong by assertion:

1. The penumbra of a 0.78 m occluder is **23 mm**, about 7 screen pixels — not the 92 mm an earlier
   note claimed, which had multiplied the sun's angular size by the distance from the camera rather
   than from the occluder.
2. The soft shadow's taps were offset in **world XY**, which is only the plane of the solar disc when
   the sun is overhead. The penumbra was therefore sharp along one axis and soft along another, and it
   looked entirely plausible. Measured worst error against the brute force: 0.3177, versus a
   quantisation floor of 0.0833.
3. Two exact closed forms for that shadow were attempted and **withdrawn with numbers**: a
   parallelogram (worst error 1.0000 — the shadow of a resting box is its footprint Minkowski-summed
   with a segment, i.e. a hexagon) and a correct hexagon (0.3038 — the Minkowski identity assumes
   parallel light, and the receiver here is metres away, not at infinity). Neither shipped.
4. **The matrix disagreed with itself by 43%, which made five of its own rows meaningless.** The
   "full shader (as shipped)" row read **3.00 ms** on Reference A and the "resolution 1.00× (native)"
   row read **1.71 ms** — the same shader, same resolution, same device. Rows ran once each in
   sequence, so a row measured late was compared against one measured early and the clock drift between
   them was printed as a feature cost. Five ablations then landed within 2% of each other at ~1.5 ms,
   which is not five features costing the same: it is the instrument reporting its own drift. The rows
   are now **interleaved over 7 rounds with a control row**, and the page prints **no verdict at all**
   when the control disagrees with the baseline by more than 10%. Every delta in the table above under
   ~40% is **unmeasured**, and the large ones (shadow, taps, resolution) survive only because they are
   bigger than the bias.

---

## 6. What this buys, and what it costs

**Buys:** a world that looks like a Makoto Shinkai film on a $150 2015 laptop and a mid-range 2017
phone; a 2-second load on a poor connection; zero-bitmap download; near-zero idle GPU; and a renderer
whose correctness is a property of the maths rather than of a neural network's approximation.

**Costs, stated honestly:**

| Cost | Consequence | Mitigation |
| --- | --- | --- |
| Every procedural pattern must ship an antiderivative | Material authoring is harder than texture painting | Bake the antiderivative into the material definition; reject non-integrable materials at the catalogue boundary |
| Every occluder must be an analytical primitive | No shadow from arbitrary geometry | Geometry is parametric by law; if it cannot be described as a primitive, it cannot occlude |
| Static surfaces must be noise-free | No dithering on statics | Confine noise to declared-moving surfaces (§3) |
| FP16 lighting | Precision artefacts at high dynamic range | `highp` for sun disc, sky gradient, temporal accumulation |
| Two GPU paths | Two shader sets to maintain | The analytical scene is shared; only the execution strategy branches (§3) |
| **The whole document is unmeasured** | It may not hold on real silicon | §5's tests, run on Reference A and B before any further rendering work |

That last row is the one to take seriously. The previous build was abandoned partly because its
performance claims were never measured against the quantities the hardware actually charges for.
**No number in this document is a result until it appears in a benchmark run on Reference A and
Reference B, with the misses included.**
