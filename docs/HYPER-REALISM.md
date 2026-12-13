# Hyper-realism — the plan, before any code

> **The renderer this document describes was deleted on 2026-12-13** — the room, its materials, its
> windows, and the 17,711-line page that carried them. This file is kept as judgement, not as a
> description of the codebase. What replaces it is [`PHYSICS.md`](PHYSICS.md): one state, many readings.

> **Status: plan, not doctrine, not measurement.** Nothing in the renderer has been changed to satisfy this
> document. It exists so the work is chosen once instead of patched per object, and so the codebase does not
> grow linearly with the number of *things in the world*.

Two frames are the whole argument: the room as it renders today, and a photograph-grade interior lit by a low
sun raking across tatami through shōji lattice. The difference is not resolution, and it is not "more
polygons". It is five mechanisms, only one of which we have.

---

## 1. The constraint that decides everything: the codebase must not grow with content

Today, near the start of the material ladder in `web/index.html`:

| | now | consequence |
|---|---|---|
| shader file | 17,711 lines | one file, one pass |
| material branches (`id ==`) | **57** | one bespoke block per object |
| lines per material branch | **~30** | each one hand-tuned: albedo, relief, occlusion |
| value-noise call sites | 97 | every one a hand-placed single octave |

At 30 lines per material, **1,000 materials is 30,000 lines and 10,000 is 300,000.** That is the 50-million-line
future, and it arrives by exactly the road we have been on this week — one object patched at a time, each patch
locally correct and globally unaffordable. A 4,000 LY universe does not need 10,000 hand-written materials; it
needs **eight archetypes and a data file**, which is what the world generator already is.

So this plan has a hard rule, and it is the opposite of the last three commits:

> **Every mechanism below must be shared. Adding a material must add ZERO code — a row of numbers in the world
> data. The finished shader should be SMALLER than today's, not larger.**

The target is ~600 lines of material code total (a ladder of archetypes), replacing ~1,700 lines of branches,
with detail quality that is *higher* than today's. If a proposed change adds a branch per material, it is
rejected on sight.

---

## 2. Why ours reads cartoony, in order of how much it matters

Not guesses — each one is visible in our own frame and each is a mechanism, not an object.

1. **The light is not the story.** The reference is lit by a hard, low sun that rakes across the floor and puts
   a lattice shadow on it. Ours is ambient-dominated: a blown cream patch on the wall, everything else a flat
   violet or brown mid-tone with no falloff. Realism reads first as *contrast with a direction*; a surface with
   no gradient has no form, whatever is painted on it.
2. **Detail exists at one scale only.** Every material carries a single octave of noise at a hand-chosen
   frequency. Real surfaces have structure at 0.1 mm (fibre), 1 mm (pore), 1 cm (weave, grain), 10 cm (wear,
   patchiness) and 1 m (staining). Walk closer and ours gets *smoother*; the reference gets *more to see*. That
   is the entire "up close it is slop" experience.
3. **Occlusion exists only between objects.** `propAO()` gives 8-box contact occlusion on room surfaces, and
   materials only got a self-occlusion channel yesterday (tansu only). Cavities — drawer reveals, mat seams,
   the base of every wall, the undersides — receive full light. Real interiors are read largely from the dark in
   the creases.
4. **Response is not derived from the same field as the paint.** Where relief exists (tatami, ceiling) it is
   hand-derived and disconnected from the albedo structure. Where it doesn't (most materials), the light has
   nothing to break on.
5. **No wear, no use.** Nothing in the room has been touched. Edges are uniformly sharp, handles are the same
   colour as the case, floors have no traffic path. The reference's realism is substantially *history*.
6. **No photographic resolve.** The reference is a photograph: shallow depth of field, bloom around the
   window, film grain, slight lens character, a tonemap matched to a measured histogram. We have an ACES curve
   and a veiling-glare term.
7. **Interiors are deliberately dark** (ART-DIRECTION §6). At that exposure fine detail physically cannot
   read. This is a doctrine choice, and it is now in conflict with the stated goal.

---

## 3. The five mechanisms (shared, data-driven, ordered by gain per line)

### M1. One detail field, footprint-driven — replaces 97 hand-placed noise calls
A single band-limited fBm over position with an **octave count chosen by the pixel footprint**
(`detail(p, freq, gain, foot) → value, slope`). Close up: 6–8 octaves, at 0.1 mm. Far: 1 octave, correctly
band-limited so it never aliases. This one function is what makes "walk closer and find more" true, and it is
the mechanism the reference has that a single-octave noise call can never have.
- **Cost**: near pixels pay 6–8 octaves; screen-average ~2.4. Offset by deleting the 84 bespoke calls.
- **Anti-bloat**: materials declare `(freq, gain, anisotropy, seed)`; the octave logic exists once.

### M2. Response derived from M1 — one gradient, not per-material algebra
The relief slope comes out of the same field ("slope" returned by `detail`), plus per-archetype *shapes*
(groove, plank, seam, chamfer) which are also shared. A material's relief is then two numbers, not 20 lines.
- Keeps §9's determinism rule: closed form, no `dFdx`.
- Today's tatami/tansu/tansu-gradients become instantiations rather than implementations.

### M3. Cavity occlusion from the same field — one mechanism, every material
Analytic cavity AO from the detail field's own Laplacian plus the existing geometric AO chain into the one
`matOcc` channel. One function; every material gets creases for free.
- This is the single largest perceptual jump per line, because the reference's solidity is mostly occlusion.

### M4. Use and wear — one rule, parameterised
`wear(p, exposure)` driven by declared *touch areas* (handles, edges, thresholds, the path across a floor) and
by the surface's own field: polished where used, dusty where not, chipped on edges. Data per material, code
once.

### M5. Photographic resolve — the frame, not the surface
Depth of field (cheap, from the existing depth), bloom/veiling glare (already partly there), grain modulated by
the settle frame count, and a tonemap graded to the reference histogram (§4's table already exists as the
target). This is where "looks like a photo" lives, and it is ~100 shared lines.

---

## 4. The material archetypes (the anti-bloat core)

Every material in the game is one of a small number of *physical* behaviours, not one of 10,000 objects:

| archetype | examples | what it needs |
|---|---|---|
| **fibrous sheet** | tatami, paper, cloth, shoji | weave frequency + direction, fibre gain, sheen, transmission |
| **wood** | tansu, planks, beams, sills | ring/grain freq + axis, pore, varnish roughness, end-grain |
| **mineral** | plaster, stone, concrete, tile | trowel/pit field, cavity strength, stain |
| **metal** | iron straps, pulls, rails | roughness variation, oxidation, edge polish |
| **glaze / glass** | sash, bottle, visor | F0, roughness, transmission, thickness |
| **vegetation** | grass, maple, bamboo | blade/leaf field, backlight transmission |

A material row in the world data would look like:

```
{ archetype: "wood", base: [0.212,0.136,0.078], rough: 0.38, grainAxis: "y",
  grainFreq: 55, relief: 0.9, cavity: 0.55, wear: ["pulls","edges"], stains: 0.2 }
```

Adding a chestnut tansu, an oak bench, and a cedar door is then **three rows**, not three branches. The shader
holds the six archetypes and nothing else.

---

## 5. Phases, each with a measured acceptance criterion

No phase is "it looks better to me". Each has a gate that runs in CI and a number it must move.

**Phase 0 — the measuring stick (½ day, no visual change).**
Build the gate that this plan is judged by: for each of 7 named viewpoints, measure (a) the §4 histogram,
(b) **detail energy in three spatial-frequency bands**, at three eye distances (0.5 m, 1.5 m, 4 m), (c) local
contrast in 16 px tiles. Store baselines. This is what "genuine detail" means numerically: a surface is
detailed if it has energy in the high band at close range *and* that energy falls off correctly with distance
(band-limited, no aliasing). Without this, every later claim about realism is taste.

**Phase 1 — M1 detail field on the five materials you actually see** (tatami, tansu, plaster, ceiling, shōji).
Acceptance: high-band energy at 0.5 m up by ≥3× on all five; no aliasing (energy at 4 m must not rise);
frame cost ≤ +0.6 ms at 1.868 Mpx; **net LOC ≤ 0** (the bespoke noise calls they replace are deleted).

**Phase 2 — M3 cavity occlusion, all materials.** Acceptance: crease luminance drop ≥ 12 % against Phase 1 at
the tansu reveals, mat seams, wall/floor line; histogram dark share within 2 pts of the §4 target.

**Phase 3 — light.** One sun with real lattice shadow on the floor, direct/aperture ratio set so the floor
patch reads as the brightest thing in the room, fill raised until detail is legible at the reference's
exposure. Acceptance: §4 histogram matched within the table's tolerances; "0 frames while idle" and the
settle ladder unchanged.
- **Decision needed**: ART-DIRECTION §6 says interiors are dark by design. Phase 3 contradicts it. This is your
  call, and it is the single biggest realism lever in the document.

**Phase 4 — M2 + M4 response and wear from the same field.** Acceptance: gradients identical across draw
routes (existing parity gates), no derivative reads (compile-time grep gate), wear visible on the five
materials' touch areas.

**Phase 5 — M5 photographic resolve.** Acceptance: bloom/DOF/grain measurable against the reference's histogram;
idle frames still 0; posted cost ≤ 0.3 ms.

**Phase 6 — collapse the ladder.** Delete the 57 branches in favour of the six archetypes and the data rows.
Acceptance: 23 reference views bit-identical or better per the Phase 0 gate; **shader ≤ 9,000 lines**.

---

## 6. Decisions only you can make

1. **Post chain.** Bloom, DOF, grain, lens character are "a post chain", which `ART-DIRECTION.md` §0 rules out
   by name. The reference has all of them. Do we take them (and amend the doctrine), or refuse them and accept
   that "photographic" is unreachable by construction?
2. **Exposure.** Keep interiors as dark as §6 demands, or lift them so detail is legible? "Realistic detail you
   can see" and "the room is 67 % below 0.15 luma" are in direct conflict.
3. **Textures, finally.** M1 computes everything per pixel, which is what keeps the doctrine intact but costs
   ALU on integrated silicon. A precomputed *noise table* (4 KB, static, generated at load) would cut M1's cost
   by 5–10× and is not "an atlas" — but it is a texture, and the doctrine would have to say so explicitly.

---

## 7. What this plan refuses

- **Per-material art patches.** Every one of them is a line the galaxy cannot afford.
- **Texture atlases and normal maps**, unless decision 3 says otherwise.
- **Temporal accumulation/reprojection/DLSS-style upscaling.** The settle ladder (more pixels while the eye is
  still) is the doctrine-compatible version and already exists.
- **A second pass.** Everything above is one fragment shader over one target.

## 8. Risk that must be named

The reference frame is almost certainly a rendered illustration, not an interactive frame: it is 1×1-ish
composition with heavy DOF, a lens flare, and lighting that a real-time single pass cannot match at 1.868 Mpx
on integrated silicon *without* the temporal tricks this project forbids. The plan can close most of the gap in
**surfaces and light**; it will not match that image's post-processing under the current doctrine. If matching
it exactly is the bar, the doctrine has to move first — and that is decision 1 and 2, not something to discover
in Phase 5.
