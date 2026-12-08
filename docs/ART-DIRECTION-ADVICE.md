# Art direction advice — how to actually get to the reference

*Advice only, 2026-12-08. Nothing here is implemented by this commit; the commit carries the room as it renders today, and the advice stands as advice. Where a number comes from the current build it is quoted from a gate or a screenshot taken today; where it comes from the reference doctrine it is quoted from `ART-DIRECTION.md`, which itself warns those numbers belong to an abandoned build. I did not have image-9 as a workspace file when writing this — the target is quoted through `IMPORTANT-2.md` and `ART-DIRECTION.md` §1–§6, not eyeballed.*

## 0. The single most important fact about today

Until this afternoon, ids 41–47 and 45 — the **futon, the pillow, the squat pan, the cistern, the low table, the chair and the screen partition** — were painted by a chain nested inside `else if (id >= 21 && id <= 26)`, i.e. by nothing. Every one of them fell through to the mid-grey "unassigned id" face at the bottom of the shader, and the room was lit and graded for props that were never there. Measured in the frame:

* the "futon" read as a smooth grey-blue slab with no ticking,
* the toilet read as two blown-out white blocks,
* the partition filled a third of the spawn view as a blank cream slab,
* check-light's large-surface statistics were computed over that missing paint.

`tools/check-shader-ids.mjs` did not catch it, because that gate checks that every assigned id appears *textually* in the albedo ladder, not that its branch is reachable. That hole is worth closing (see §6).

**Consequence for everything below: any art-direction judgement made before today's fix is stale.** The first art-direction act available is not a filter, a grade, or a texture — it is signing off the room as it now renders (spawn, nook, futon top-down: `.artifacts/fix2-*.png`). The frame finally contains the objects the composition was built around.

## 1. The order of operations, and why the order matters

The reference is not "prettier" than the current frame; it is *structured* differently. Do these in order, and stop when the histogram matches:

1. **Histogram.** The reference lands at mean ≈ 0.29, 39 % of pixels under 0.15, p95 ≈ 0.68, zero pixels hot. The current frame is far darker and flatter; `ART-DIRECTION.md` §4's own rule is "match the distribution, not the mean". Every proposal below is judged against the a histogram diff, not against taste. The capture must be byte-reproducible (`?sun=…`, fixed state) — the repo already does this.
2. **Value structure.** The reference is warm where the sun lands, cool where it does not; the eye reads that hierarchy before it reads any object. Our sun beam is good; **the wall gradient gate fails at 1.51:1 against its ≥ 1.8 clause** because the wall is one albedo end-to-end. Fix the *albedo steps* on the wall (§3a), not the light — the light model is off-limits by decision.
3. **Composition.** The reference puts a dense, lived-in set of objects in the near field and a luminous street beyond. We now have 30 props (post-rescale) covering ~23 % of the spawn view per `check-furniture`; the frame's anchor is the condenser on the right jamb (the one object the brief names) — keep it. Resist adding density for density's sake; the reference's foreground objects are all *functional* (a bed, a workbench, a place to sit to eat), which is what we have.
4. **Silhouette and occlusion.** The reference's depth comes from object breakup against the window light. The futon's ticking, the crate slats, the partition edge, the sansevieria's ragged blade tips — those now render and do exactly this job. The next silhouette win is the **plug/cord or shadow line under the desk** (occlusion is the cheapest depth cue we have) and a visible dark seam at the futon–pillow junction.
5. **Grade, last.** Only after 1–4 are settled does the split-tone/lift question arise. Abandon any change to `emit()`'s split-tone until 1–4 are green — every change there moves check-light's luma bins and the gate is off-limits without the user's call.

## 2. What NOT to do (measured, not opinion)

* **ACES.** Measured earlier in this project: worse on every reference frame than the current Reinhard-family chain — crushed toe, pastel product-render mid-tones. The doctrine already records the ACES film fit constants; those are not free wins here.
* **A runtime painterly post-pass.** Attempted, failed, reverted. A screen-space brush filter either (a) banded the sky (the one surface with real smooth gradients), (b) left sensor-noise-like grain everywhere, or (c) had to be tuned so hard it was indistinguishable from the unfiltered frame. Style is not added at the end; it is added by making the *scene* behave like a painting (large masses, one key, hard shadow edges, one warm accent).
* **Textures, meshes, shadow maps.** `GRAPHICS.md` R1/R2/R3 and the whole kernel relationship rule them out. The reference is reachable without them; nothing outside the current technology set is required.
* **Re-tinting surfaces to fix composition.** "Warm them back with the sun/ambient split, not by re-tinting the roofs" is the recorded rule for the street; the same applies indoors.
* **More props to fill the frame.** The 6-jō footprint is the constraint that makes every object read. Adding furniture breaks the walk path (check-furniture's 0.0 % clearance clause) and the sightline rule the table/chair were placed under.

## 3. The moves, in priority order, all inside the doctrines

### 3a. Wall albedo variance (paint, not light — the biggest lever we have)

The walls are the largest error source in the histogram. Give them the same treatment the floor and cloth already get:

* ±6–8 % amplitude large-scale `vnoise` on wall albedo, hue-neutral, scale ≈ 0.6 m;
* a warm patch on the plaster beside the window (the sun's bleed — paint it, don't light it), fading over ~1 m;
* a cooler, dirtier band along the bottom 30 cm (rising damp + wear — the skirting already exists; deepen just above it);
* barely-darker corners (two `smoothstep` on `abs(rc)` of nothing — corners are where two wall ids meet; the picker does not know about them but the paint does not care).

Expected effect: the 1.51:1 wall-gradient clause is a *luma* measurement of near-to-far wall bins and albedo variance moves it a little, not all the way; the ≥ 1.8 clause will still need the user's decision (light model or room spec). But it moves the *read* of the wall completely — variance is what the eye uses to judge distance on a blank plaster wall.

### 3b. Ceiling board faces, warmed

The ceiling is the current frame's biggest dead zone (joists + boards, uniform cool timber, reads as "outdoors at noon"). Nudge the *board* albedo ~10 % warmer than the joists (joists stay dark), so the ceiling divides into dark bands on a warm field — the reference's ceiling is exactly this. Pure paint.

### 3c. The sky behind the window

The aperture is the emotional centre (the file's own words). Today's sky: clear blue, 64 % saturated at the top of the view, deepening 1.34:1 → 2.45:1 blue-over-red upward, sun-side silver lining on cloud — already structured, but from inside the room you only see 15–40° elevation and the cumulus deck is thin there. Increase the erosion octave's weight (0.12 → 0.18) and shift the coverage peak down a few degrees toward the ridge line. This is sky paint, not the light model; it changes the window's read and nothing else.

### 3d. The window jamb highlight

The reference's opening is blinding because the *jamb* — the 0.5 cm of plaster return around the hole — is the brightest lit vertical in the frame. Ours is painted flat. Give the jamb face (id 2, the face whose normal is ±z at the aperture) a rim: albedo ×1.25 on the plaster return only, fading with `abs(rim distance from aperture edge)`. One extra `smoothstep`; costs nothing; sells "blinding daylight outside" more than any sky tweak.

### 3e. Grade only after 1–4: lift, don't tint

If the histogram still drags under 0.15 after the above, the single cheapest move is raising the lifted black point (`c * 0.975 + 0.012` → e.g. `c * 0.94 + 0.022`). This is *not* the light model and *not* the kernel — but it moves every luma bin, so it **must be re-measured against check-light before trusting it**, and whether its ratio clauses move for or against is an open question (lifting darks compresses ratios, probably making 2.2:1 → ~2.0:1; the near/far wall clause would move the same direction). Treat it as the user's call once data is in hand, not as a free lunch.

### 3f. One warm accent, exactly one

The reference's sun/shade split is cool-leaning everywhere except the surfaces the sun touches. Our frame's warmest accent should be the floor's sun patch + the condenser face. The futon ticking is already warm-cream-on-indigo; leave it. Do not let the desk lamp shade, the crates, and the tatami jostle for warm points — three warm accents is a bazaar.

## 4. The "small room, vast universe" brief (IMMERSION.md §3 / ROOM-DEPTH.md)

The psychological trick is **contrast of scale**, not decoration: the room should make the orbit feel huge *afterwards*, not illustrate it. The levers available to this scene:

* the window is an aperture onto the only open vista the player gets on Earth; it must award the street back generously — which it now does (20 m deep terrace, catenary, condenser). Keep the window large in frame at spawn;
* the room must feel *small*: low ceiling, joists close, one chair, one futon, one table — the current build does this correctly; do not add height or width props;
* the emotional peak (epistemic peak → golden hour) is kernel-owned; the art job is only to make sure the *normal* hour is beautiful enough that the peak reads. Right now it is close; 3a–3e are the remaining distance.

## 5. Pipeline recommendation (the question left open: "art pipeline undecided")

Recommendation: **stay procedural, fold the reference into the grade, never into the frame.** Concretely:

1. Keep the analytic raymarch + `emit()` grade. It is byte-reproducible, which is why every number in this document exists.
2. Build the (planned, never-built) histogram-diff tool as a *verification* step, not a runtime pass: capture the fixed spawn frame, print the §4-style table next to the reference's, keep it in `.artifacts/`. It is a 100-line node script around Playwright + a PNG histogram; no renderer change.
3. If a painterly/grade idea is worth trying, it belongs in `emit()` as constants derived from that table (curve, lifts, split tone) — measured, one change at a time, gates re-run each time. Never as a screen-space brush.
4. The painter PNGs (`.artifacts/painter-*.png`, `.artifacts/wide2-washiki*.png`) showed that compositing a stylized pass over the frame produces a filter, not a style — the style has to live in the scene's own value structure, which is what §3 is.

## 6. Close the gate hole that hid today's bug

`tools/check-shader-ids.mjs` passed while seven ids painted the mid-grey fallback. A reachability assertion belongs next to the textual one: for each id in PROP_TABLE/manifest, evaluate a synthetic pixel through the albedo ladder — or, more cheaply, parse the ladder's nesting with a brace-counter and refuse any `else if (id == N)` whose enclosing condition cannot contain N (this session proved a 40-line brace parser would have caught exactly this). Do not weaken or delete the textual check; it catches a different failure class (an id nobody paints at all). I did not implement this — it is a gate change and deserves its own review.

## 7. What this build already does right (measured today)

* The tatami floor reads correctly (kyōma modules, blue heri band) from any pose — verified visually.
* The fuse-box cluster, clipboard, crate slats, lamp — all painted and all legible at spawn.
* The sun patch is cast, not placed (`apertureVis`), and survived the rescale.
* The wire/terrace/kerb street pipeline is gate-green end to end (`check-street` passes 14 assertions) from a legitimate at-the-glass pose.
* The dead-code fix means the frame now contains its own cast: the room finally reads as *lived in* rather than *lit*.

The honest summary: today is the first day the art-direction brief is actionable at all. Everything before the fix was measuring a room full of mid-grey boxes.
