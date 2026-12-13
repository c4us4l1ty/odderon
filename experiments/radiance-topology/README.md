# Radiance topology: falsifiable first experiment

**Status: CPU proof of concept plus two limited opt-in game experiments; no performance claim.**

The question is whether compiling stable image structure can remove expensive
visibility and lighting work, rather than merely make a per-pixel shader more
complicated. This prototype tests an intentionally narrow subproblem before
committing the game to a new architecture. It does not establish a new rendering
paradigm or solve the screenshot's art quality.

## Run

```
node experiments/radiance-topology/test.mjs
node experiments/radiance-topology/experiment.mjs
```

The first command checks correctness; the second emits JSON with CPU timings,
counts, cache invalidation and error. Timings are diagnostic only, not GPU times.
They include a deliberately slow JavaScript rasterizer, depend on JIT and host
load, and are not comparable with Helicity or native rasterization. No result
from this program should be described as DLSS quality or a 4 GB device benchmark.

## In the game: a first integration

The room has an opt-in **experimental window lighting** switch in the
instrument, or use `?rtr=1`. The **show light regions** button reveals the
transmission mask (orange = transmitted light, blue = none); it is diagnostic
false colour, not a proposed art style, and excludes object shadows. Both
buttons are reversible and the standard renderer remains the default.

This is deliberately narrower than the region renderer described below. It
compiles the real sun-direction projection once on the CPU, keyed by the sun,
and uses the actual window bounds and curtain position in the existing GPU
shader. It skips cloth/blind work outside the conservative penumbra boundary.
Camera and curtain changes reuse the compiled projection; a sun change
recompiles it. Existing intersection, material, shadow and output passes remain
in place, so every changed frame is still shaded across the full image. This is
partial evaluation and a single causal dependency, **not** partitioning the real
room into drawable region polygons. It adds a shader branch and could be slower.
The original room and the game physics remain authoritative.

`npm run check:radiance-window` compares both paths on the actual WebGL room at
multiple camera positions, sun dates and curtain settings, including a sunlit
floor, stairs, the ground floor, and missing-kernel fallback. In local
SwiftShader captures, no channel differed by more than 1/255. It also tests the
diagnostic, curtain response and invalidation. This is a narrow equivalence
check on one software renderer, not a perceptual-quality or device-speed test.
The 30-view CPU tests below exercise a different, simplified proxy.

## Actual floor-region experiment

The separate **try floor regions** control (or `?floorregions=1`) partitions the
actual upper-room floor, using the same room and window bounds, sun and camera
as the game. The standard renderer remains the default. These controls are
independent of the earlier experimental window path; turn that one off for an
isolated comparison. **Show floor regions** is false-colour: blue is a region
proved outside the conservative window penumbra; orange is a candidate region
requiring the full window/cloth/blind calculation, not necessarily a lit area.
The banner returns to the normal view.

The CPU clips the floor into convex polygons along conservative projected
window boundaries. Camera and curtain changes reuse this partition; a change in
sun recompiles it. Polygons slightly overlap to prevent cracks; candidate
polygons expand further and draw last, so a potentially lit pixel receives the
complete window calculation. The pass clears its target, preventing old cached
pixels from hiding missed coverage. Invalid optical inputs, or a camera below
the floor, fall back to the ordinary renderer.

The full-screen pass still traces scene visibility but defers shading visible
upper-floor hits. The GPU then rasterizes the real floor polygons, retracing
visibility for each covered fragment to preserve furniture and other occluders.
For a blue polygon the shader sets the direct window beam to zero instead of
calling the aperture calculation. Candidate polygons still use the full existing
lighting, material and shadow calculations. This eliminates a particular
calculation for those floor fragments at the *shader* level, but does not prove
fewer GPU instructions or faster frames: the clear, CPU compilation, uploads,
extra draws, overdraw and repeated visibility can outweigh it, and GPU SIMD
execution matters. It is not a whole-scene region renderer, higher-quality art,
antialiasing, or a DLSS comparison.

`npm run check:floor-regions` checks the real shader against the standard path
at twelve camera poses and six additional floor, wall, grazing, downstairs and
stairs poses. It also checks the CPU partition on sampled optical conditions,
invalid-input fallback, camera/curtain reuse, sun invalidation and diagnostic
exit. One local 400×250 SwiftShader run produced 0/255 maximum channel
difference in those sampled views. In one diagnostic pose, the output contained
16,100 blue and 1,515 orange pixels; these are visible colour-coded pixels, not
GPU instruction counts or all fragment invocations. The results do not cover
all cameras or hardware and are not a performance or perceptual-quality result.

### Visibility-mask variant

The floor experiment also offers **use visibility mask**, or `?floormask=1`.
The full-screen pass resolves scene visibility once and writes a one-channel
floor/non-floor mask. Region fragments well inside a visible floor area reuse
that decision and reconstruct just the floor-plane hit, skipping the second
full scene-intersection loop. To preserve the baseline's derivative behaviour,
fragments next to a floor/non-floor boundary retrace visibility. Non-floor
interior fragments are discarded. As before, polygon overlap and the existing
material, light and shadow calculations remain in effect. The visibility mask
is rebuilt each full shade, so moving furniture and the camera change it.

A direct stencil-only attempt retraced no boundaries, but differed by up to
9/255 around occlusion edges in the local test; it was not retained. The
boundary fallback in this version matched the standard output within 1/255 in
sampled SwiftShader views, including moving furniture and missing-kernel cases.
In a 400×250 diagnostic pose, 17,138 unique floor pixels were classified as
interior and 477 as boundary. These counts come from an **untimed mask
readback**, not from GPU shader invocation or instruction counters; overlaps,
helper lanes and SIMD mean they do not establish how much work the GPU saved.

The mask is an additional render-size R8 texture: **nominally one byte per
pixel** (1,067,754 bytes at 1418×753), not a measurement of actual driver
allocation or traffic. It adds an MRT write, up to ten texel reads per region
fragment, extra draws, CPU setup and boundary retraces. These may cost more than
the work avoided. A failed mask framebuffer falls back to the standard renderer,
and the benchmark aborts rather than label that fallback an experiment. No
hardware speedup, total memory figure, visual upgrade, or motion-stability
result is established. The standard and original retrace modes remain available.

`npm run check:floor-mask` exercises the real renderer, mask readback, moving
props, diagnostic, the fallback and the same sampled views. Other devices,
cameras, near-plane clipping, motion, drivers and memory costs need testing.

In the room benchmark, choose **Floor regions (retrace)** or **Floor regions
(visibility mask)** in the Experiment menu to compare standard A / selected
experiment / standard B using the same scripted poses. Choose **Compiled window
lighting** for the earlier window experiment; the selected
path is recorded in the report, including compact exports. The floor report also
records per-frame draw calls, region triangles and uploaded vertex bytes; the
mask report includes the nominal R8 allocation and untimed unique-pixel mask
samples, or says when readback is unavailable. These are not GPU instruction
counts or a count of executed fragments. GPU queries, when
available, bracket the full shade including region draws, but not presentation
or blit; buffer uploads and scheduling gaps may contribute. CPU submission
includes CPU-side preparation, but is not GPU completion. Old full reports
remain loadable. Run experiments separately if you want to compare their reports; this is not a simultaneous three-way quality-controlled benchmark.

## The subproblem

A **hand-authored proxy**, not the actual Helicity room: a box-shaped interior,
one box cupboard and a rectangular aperture. A directional light projects the
uncovered part of the aperture onto the rear wall. A top-down curtain changes
its exposed area. The patch is clipped to the wall, and the cupboard occludes
it through depth testing. Camera position/yaw, light offset and curtain amount
are independent state variables. The aperture is represented as a light source
boundary, not a visible window or a cut-out in a wall. There are no curved
objects, texture, grain, soft shadows, indirect light or spectral calculations.

Three CPU paths consume the same proxy and colors:

1. **Ray reference:** independently intersects every pixel-centre ray against
   unsplit triangles and evaluates the aperture test at the hit point.
2. **Conventional raster analogue:** projects unsplit triangles, rasterizes them
   and evaluates the aperture test at each depth-passing fragment.
3. **Region reconstruction:** splits the rear wall into constant-radiance
   rectangles at the projected patch boundary, projects the rectangles, then
   fills them with depth testing. This is a degree-zero radiance function;
   it does not fit a general radiance field. Final coverage and color writes
   are still per pixel. There is no sparse framebuffer update in this prototype.

The compiler caches the two projected groups separately. Camera changes
invalidate both. Curtain/light changes rebuild the wall regions but retain the
static group's projected geometry. An unchanged state rebuilds neither. These
are explicit, manually specified dependencies, **not** a general OCG or an
automatically derived Jacobian. Even when no group is rebuilt, the image is
rasterized again; the existing game's idle renderer can already avoid a frame.

All three paths sample the pixel centre. Near-plane clipping, perspective-correct
world reconstruction, depth testing and occlusion are exercised. The aperture
and light boundary is ideal and hard. This is not antialiasing, sub-pixel
coverage or a test against a high-quality physical ground truth.

## Local observations

At 160 × 100, the six scripted transitions plus 30 deterministic camera/light/
curtain states match the independent ray reference within 1/255 per channel.
For the scripted transitions, the measured linear-RGB RMSE and adjacent-frame
*delta* RMSE are zero. This verifies consistency for the toy model; it says
nothing about perceptual similarity to the real room. The checks also verify
that the static projected group survives curtain/light updates and that camera
updates rebuild both groups.

For the initial state on this implementation, the conventional path evaluates
its simple material/patch function at 18,708 depth-passing fragments. The
region path uses 30 projected triangles and 19,232 covered fragments; it still
performs per-fragment depth tests and color writes. Those counts are not GPU
instructions, and the conventional patch function here is trivial. Replacing
that tiny test is not by itself a meaningful speedup. Boundaries and overdraw
can grow until the region approach loses. The timings in the JSON should not be
used as evidence that one approach wins in real silicon.

The screenshot's conspicuous hard-edged sun polygon, uniform surfaces, coarse
objects, missing material variation and limited indirect-light cues cannot be
fixed solely by changing the unit of computation. A credible result also needs
better art direction, geometry, measured/calibrated appearance, soft lighting
and stable sub-pixel detail. A flat proxy matching itself is not that result.

## Art direction: a high-end look without a bigger codebase

The target is the perceived quality of games like *Ghost of Yōtei*, reached
procedurally. Two clarifications first. DLSS 5 (NVIDIA, 2026) is a neural
rendering filter that *generates* photoreal lighting and material detail on
top of an already-rendered frame; it enhances existing content, creates no
art, is RTX 50-only, and *Ghost of Yōtei* does not use it (PS5: PSSR upscaling
plus ray-traced GI). What makes *Yōtei* look expensive is not a filter: it is
art-direction discipline (a "living painting" — bold colour, dramatic light,
a deliberately limited palette, denoising), density produced by GPU
instancing and procedural-assisted authoring rather than hand-placed assets,
volumetric atmosphere, and constant motion. None of those require a larger
codebase, because content is *generated from parameters* instead of written
as code. The transferable strategy, in order of visual payoff:

1. **Art-direction discipline.** A limited palette and dramatic light are
   choices, not code. Restraint reads as expensive.
2. **A few parametric generators, not per-object code.** One building
   generator, one vegetation generator, one prop generator — each a few
   hundred lines, each producing endless variety from a seed. New content is
   new parameters, not new functions.
3. **Procedural materials instead of textures.** Value noise plus palette
   plus masks generates wood grain, tatami weave, plaster and fabric at
   runtime. No texture assets, no per-object texture code.
4. **Detail in shaders, not meshes.** Procedural normal perturbation and
   roughness variation add surface richness without a single extra vertex —
   where code-drawn games beat asset-based ones.
5. **Lighting as the multiplier.** Soft penumbra, bounce, ambient occlusion
   and fog are small shader code and the biggest visual lever. DLSS 5's
   entire existence proves the point: NVIDIA built an AI to fake what good
   lighting does.
6. **A small post chain.** Tone mapping, colour grade, grain, vignette — a
   few dozen lines that turn a flat render cinematic.
7. **Cheap life.** Dust, drifting particles, subtle motion. Stillness reads
   as cheap; motion reads as expensive.

Audit against this codebase: items 2–6 are already implemented. The exterior
buildings are parametric; tatami, plaster, timber and ceiling boards are
procedural materials with noise, seams and per-piece tone variation; surface
detail lives in the shader; the sun patch is an analytic aperture projection
with a physical penumbra, plus facade bounce, a deliberately high ambient, a
raymarched light shaft and fog; and the output stage is Reinhard tonemapping
with a split-tone/vibrance/black-lift grade and sensor grain (ACES was tried
and rejected on measurement). The shader values are measured, not eyeballed,
so they are not to be retuned casually.

**2026-12-03, the material-response pass.** The audit above had one honest
weakness: every procedural material answered the light with *albedo only*, so
"individual textures still looked bad" — painted noise on flat surfaces. The
fix is not a better picture of a texture; it is the question this project asks
of everything: *what becomes possible when the generators already paid for,
the hardware already present, and the single-pass architecture are combined
unconventionally?* A texture stops being a picture on a surface and becomes a
**response field** — per-pixel relief, roughness, sheen and anisotropic grain,
the thing a baked atlas exists to fake, synthesized with zero texture memory
and no second pass (`docs/ART-DIRECTION.md` §7 records the design). In this
shader that is: the tatami weave and rush fibre written as closed-form relief
slopes (the weave now glistens along its slats in the sun patch), a shared
microfacet lobe per directional light (sun through the beam, the aperture as
an area, the pendant), anisotropic highlights stretched along board and slat
grain, cloth/paper sheen at grazing, analytic veiling glare toward the
aperture, and interleaved-gradient-noise grain (blue-noise-like: film grain
instead of white static).

The pass also produced a determinism rule the hard way. The first
implementation read relief from screen-space derivatives (`dFdx` of a height
field) — measured to be **draw-route dependent**: at clipped quads (the floor
partition tiles rasterize real triangles) the derivative spikes with whichever
lanes the driver kept, so the same pixel shaded differently under different
draw coverage — up to 11/255 between the tiled and whole-frame renders of one
state (`check-floor-regions` "diagnostic exit restores normal image"), plus
camouflage-scale blotches where the spikes landed. Gradients are now written
out from the generators themselves (the derivative of the same `sin()` that
painted the weave) and the pixel footprint is computed (distance × pixel
angle ÷ foreshortening) rather than `fwidth`-measured. Every parity clause in
`check-floor-regions` now measures **max 0/255 bit-exact** across draw routes,
resizes and kernel states. Rule: *anything that shades from a derivative can
see the draw; a surface property must be a pure function of the pixel's own
position.* The luma gates moved the right way with the pass (check-light:
walls gradient 1.77:1, ceiling spread 15.3, room range 6.2:1 — floors are
1.4 / 12 / 3.0), and every gate in the room suite passes on the final shader.
The design philosophy behind the pass ("don't limit to conventional
thinking; ask what new capability becomes possible when you combine
unconventional innovations, existing hardware, computations and new
architectures") is recorded in `docs/ART-DIRECTION.md` §0 with the quality
bar (Kitten Space Agency floor; *Ghost of Yōtei* stretch), and the reference
projects it drew from — including Project Atlas · Universe
(<https://huggingface.co/spaces/PaulB7/atlas-universe>, "real catalogs, not
a texture": a few MB of measured catalog positions, browser-cached, from
Mars rover sites to the CMB) — are in `docs/REFERENCE-PROJECTS.md`.

The honest remaining gaps are narrower still: the sun patch's penumbra is
physically correct but visually hard at some angles, the screen-space grain is
not stable across resolutions, noise-field materials (plaster mottle, prop
grain) carry no relief by the determinism rule above and lean on sheen and
light instead, and ambient motion (dust in the beam, cloth and lantern
movement) is minimal — the last deliberately, since a visible beam would read
as a smoky room. The codebase stays small precisely because content is
generated from parameters; the work is in the generators and the light, not
in more hand-written geometry.

## What would establish or falsify the hypothesis

1. Extract **the actual room** into one shared representation of planes, boxes,
   rectangular openings, their materials, camera, curtain and sun. Test exact
   polygon clipping/occlusion, the actual aperture, moving objects, near-plane
   clipping and degenerate/coincident boundaries. Compare region output against
   a higher-sample reference, including motion and disocclusion.
2. Implement a real conventional GPU raster baseline and a GPU region path
   against the *same geometry, lighting, coverage and output resolution*, plus
   the existing renderer. Account separately for compile, upload, draw, resolve,
   CPU time and memory traffic; keep quality and visibility comparable. The
   current three CPU paths are **not** that three-renderer benchmark.
3. Measure on the actual HD 520/UHD 620 and Mali-G51 targets, with a 4 GB total
   system envelope. Use GPU timer queries where supported, check disjoint status,
   report unsupported queries as unavailable, warm up, report median and tail,
   and include camera movement, curtain motion, moving sun, static frames,
   clipping/disocclusion and worst-case boundary density. Record resolution,
   GPU/driver, thermals, power and memory; a SwiftShader timing is not a device
   measurement. Compare frame-to-frame residuals, silhouette coverage, shimmer
   and a documented perceptual metric against the same high-quality reference.
4. Define a quality threshold **before** testing; within that threshold minimize
   total frame time, memory and energy, and report the quality/cost Pareto
   frontier. `D_perceptual / T_GPU` with lower-is-better is not a valid sole
   objective: making the renderer slower reduces that ratio even when quality
   stays unchanged. Report error and time separately instead.
5. Reject or restrict region rendering when boundary generation, overdraw,
   upload, approximation error or instability exceeds the conventional path.
   Test a hybrid fallback for high-frequency materials, translucency and complex
   visibility. Static caching should be compared against the existing renderer's
   no-frame idle behavior, not against an intentionally wasteful baseline.

For materials, shared geometric transport/view factors can be reused across
bands, but visible reflectance and thermal emissivity require separate calibrated
spectral models. Do not treat a thermal solution as visible illumination, or a
basis expansion as measured material data. Spectral programs and a generalized
causal compiler remain unimplemented hypotheses, not claims of this experiment.
No new language is required to test them.

## Run the room benchmark on target hardware

From the repository root, install the Node dependencies (`npm ci`) and make sure
`dist/helicity_dmath_wasm.wasm` exists. Build it using the Rust/WASM toolchain,
or use `npm run fetch:wasm` if the GitHub CLI and a CI artifact are available.
Start the local server with `npm run serve -- 8080`, then open
`http://localhost:8080/room-benchmark.html` **on the device being measured**.
Do not open the HTML directly as a `file:` URL.

Keep the tab visible and the window size fixed; plug the device in, close other
heavy workloads, and let the scene finish loading. Optionally enter device and
power/thermal notes, press **Run room benchmark**, then review the standard and
experimental captures side by side. Select **Copy compact report** and paste
that text for analysis; it contains no embedded images. The report includes
device/browser identifiers and optional notes, so remove anything you prefer not
to share. To provide visual evidence, select a scenario/frame and use **Download
displayed comparison (PNG)**, then attach the image. The optional small JSON preserves
per-step measurements without images; the full JSON still includes every image.
If you already saved a full report, load it with **Load your existing report
locally**; there is no need to run the benchmark again. Nothing is uploaded
automatically. The browser may need permission to download files. The run uses
12 scripted positions per scenario and 12 captured positions per renderer,
at up to 1280 pixels wide by default (or 640 for a smaller report). Reports can
be large. This is a fixed-rate visual sequence, **not** a recording of every displayed
frame. Playback is a preview, not measured FPS.

The checked **2× sampling reference** option adds one middle sampled pose per
scenario after all timing queries stop. At that frame, the comparison PNG has
three panels: standard, selected experiment (choose visibility mask for that
comparison), and standard rendered at twice the target buffer width and height.
The render is box-averaged in encoded 8-bit RGBA to target dimensions, then all
panels use the selected capture-size reduction. Choose **native target buffer**
for pixel-level inspection; the default 1280-wide export can reduce detail.
Actual render, target, and exported dimensions are recorded. Insufficient GPU
limits or allocation failures are reported as unavailable, not a reference;
the regular measurements remain available. The larger buffers can be slow and
require substantially more temporary memory. Uncheck the option to skip them.

If exported pixels do not agree with the report, open the separate
`/room-export-diagnostic.html` page in the same browser. It exercises synthetic
captures through the same canvas, PNG and composite steps without running the
room benchmark. Share its small text result and synthetic PNG for independent
inspection. Browser readback may itself be modified, so neither the text nor the
PNG alone can locate a discrepancy in every environment. Nothing uploads
unless you choose to share it.

On one localhost browser (Helium, a Chromium fork), this synthetic check
found a deterministic, position-dependent alteration at canvas readback:
known input vs source readback differed by mean ~0.94/255 (max 2/255, ~31%
of channels >1), reproducible in an Incognito window, while the same checks
were zero at the preview origin. Helium's built-in "Helium Noise"
fingerprinting protection adds deterministic, origin-bound noise to 2D canvas
readbacks (`getImageData`/`toDataURL`/`toBlob`): sparse on smooth regions
(~25% of a flat header changed by 1/255), denser on complex regions, stable
across repeated reads, and independent of extensions — matching every
observed property. Disabling the `helium-noise-canvas` flag and rerunning
the same diagnostic on localhost produced all-zero differences, confirming
the cause. The benchmark's captures originate from WebGL `readPixels`, but
its stored PNGs (`toDataURL`), in-page comparisons (`getImageData`) and
exported composites (`toBlob`) all pass through the noised 2D-canvas
readbacks. Same-position in-page comparisons largely cancel the noise
(identical pixels stay identical), which is why the report showed
standard-vs-mask zero while exported three-panel PNGs differed by mean
~0.83/255. GPU timer measurements are unaffected. For clean pixel
comparisons, keep the flag disabled or use another browser; exported-PNG
differences near ±1–2/255 on Helium with the flag enabled should not be
over-interpreted. The clean preview-origin result is consistent with the
preview having been opened in a different browser (unconfirmed).

This reference is a sampling aid, **not physical ground truth**, a perceptual
score, a motion-stability measurement, or a practical low-end mode. The shader's
pixel-coordinate grain and resolution-dependent derivatives change with render
size; shader filtering and encoded-space averaging can also change the image,
so differences are not solely aliasing. Scene state is scripted but other
animated elements and browser behavior can differ. Compare exported original
PNGs rather than a scaled screenshot.

The report separates a repeated standard baseline from the experimental window
path, records per-step CPU submission/wait timings, and uses non-blocking GPU
queries around the real full-shade work when available. It records sample
counts and rejects disjoint queries; GPU time is unavailable if the browser
cannot supply it. GPU query time excludes blit and presentation; queued buffer uploads and scheduling gaps may contribute.
Observed submission intervals include browser scheduling and do not measure
presented FPS. Image readback happens in a separate pass. The report includes a
stationary sequence of repeated-image differences and paired raw pixel differences, not a
motion-compensated perceptual metric; inspect the sequences for instability.
The current sun changes with dates/declination but has fixed azimuth and a
clamped elevation. The CPU path is scripted camera motion, not physical
keyboard walking. The report estimates only the known RGBA8 cache/probe
allocations and may include browser-reported JS heap; neither is total GPU or
system memory use. Close or rotate the tab during the run and it aborts rather
than reporting incomparable timings.

All experimental paths are partial implementations rather than a complete
region renderer, and the standard/experimental images are intended to look
almost identical. **This benchmark does not claim a visual upgrade, a
DLSS comparison, or a GPU speedup.** `?quick=1` is only for automated smoke tests
and is not a valid target-hardware measurement.
