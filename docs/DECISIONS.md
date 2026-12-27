# Helicity — Resolved Contradictions

**The single register of contradictions that have been closed, and of which document is authoritative
for what.** Written because a design document set this large will always develop two answers to the
same question, and the only defence is one page that says which answer won and why.

Rule: when two documents disagree after this page was written, **the authority column decides**, and
the losing document gets corrected in the same commit. Do not add a reconciliation paragraph — delete
the loser.

---

## 1. Authority by topic

| Topic | Authority | Superseded / not authoritative |
| --- | --- | --- |
| The vision, philosophy, non-negotiables | `IMPORTANT-1.md`, `IMPORTANT-2.md` | — |
| Thesis, architecture, crate layout, determinism, data pipeline | `VISION.md` | old milestone ladder (deleted, see D2) |
| Gameplay, pedagogy, psychology, career, economy, block ladder | `GAME-DESIGN-BIBLE.md` | — |
| **Rendering, frame cost, GPU strategy, R1–R3 tests, memory envelope** | **`GRAPHICS.md`** | pixel-pipeline content of `PERFORMANCE.md` (see D3) |
| The look: light ratios, palette, histogram targets, geometry budget | `ART-DIRECTION.md` | — |
| Platform doctrine: no game loop, events, audio latency, allocation | `PERFORMANCE.md` | its old frame ledger (deleted, see D3) |
| No loading screens, boot, hitch budget, descent | `IMMERSION.md` | — |
| V&V, export formats, Proof-of-Flight, HIL, credibility rungs | `CREDIBILITY.md` | — |
| **Hardware targets** | `GRAPHICS.md` §1 and bible §13.4 (must agree) | — |
| **What to build next, in what order** | bible §17 (block ladder) | — |
| **Reach, frames, catalogue streaming, surface fidelity** | **`SCALE.md`** | `IMPORTANT-1.md` §C arithmetic (see D8) |
| **What is player-addressable; what "interactive" means** | **`INTERACTION.md`** (law 9) | the fixed-camera diorama and the button-verb pattern (see D7) |
| **The kernel of laws, truthfulness bands, estimation policy** | **`LAWS.md`** (see D12) | "absolute scientific precision" as an engineering target; enumerating reactions; unlabelled estimates |
| **What a save is; many playthroughs** | **`LIFE.md`** | the word "world" doing two jobs (see D10) |

---

## 2. Closed contradictions

### D1 — The documents described a codebase that does not exist

`ART-DIRECTION.md` was a precise post-mortem of a renderer — file paths, commit hashes, per-building
triangle counts, a kit-versus-hand-authored cost table, scripted capture tooling — and the bible's
decisions table asserted *"Block 1 … is built: `index.html`"*. None of it is in the repository.

**Resolved:** the earlier attempt failed and the project restarts from this commit. Residue has been
removed from the documents rather than preserved as history:

- `ART-DIRECTION.md` keeps its **doctrine** (light ratios, value structure, palette, which
  deliberate-looking-wrong things are deliberate, the histogram method) and drops its measurements to
  the status of "previous build, not evidence about the current one".
- The bible's decisions table no longer claims a build exists.
- Named scripts (`server.mjs`, `screenshot.mjs`, `art-compare.mjs`), paths (`crates/…`, `tools/…`,
  `.artifacts/…`) and a short hash were removed or re-framed as **Block 1 deliverables**.
- The art-direction measurements that survive as *judgement* (the fill-light calibrations, the "a big
  shaded-vertical bounce flattens the scene" lesson, the noise-weight ratios) are kept, because they are
  cheap and they are the kind of thing that costs a week to re-learn. They are labelled as doctrine.

**Standing rule:** a document may not describe a file as existing. If it is not in `git ls-files`, it is
a plan, and it must be written as a plan.

### D2 — Two ladders (VISION M1–M4 vs. bible Block 1–7)

`VISION.md` §8 proposed a milestone ladder "The Room / The Pad / The Sounding Rocket / The Orbit" while
`GAME-DESIGN-BIBLE.md` §17 specified Blocks 1–7 and the decisions table closed on it. Two ladders is
how a project ends up with a Block 4 that contradicts an M3.

**Decision as asked — the best way to build Helicity:**

> **Keep the block ladder. Delete the milestone ladder.**

Reasons, in order of weight:

1. **The block ladder encodes *promises*, the milestone ladder encoded *subsystems*.** A block must be
   playable and must prove several pillars at ~1 % scope. A milestone proves one thing deeply. The
   subsystem-shaped ladder is exactly the failure mode the bible names as fatal ("building one
   subsystem perfectly for two years"), so the ladder that avoids it is the one to keep.
2. **The block ladder ends at the thing that makes the project unique.** Block 7 *The Museum* and the
   archive are the once-in-a-generation idea; the milestone ladder stopped at "The Orbit", i.e. it
   stopped before the differentiator.
3. **One of them had to produce a reviewable artifact per step.** Blocks are judged by playing them,
   on `main`, with benchmark numbers — and `CREDIBILITY.md` rung 1 requires precisely that kind of
   shipping cadence.
4. The M1–M4 content was not wasted: it was re-expressed as the block ladder's first six blocks, which
   cover the same ground in a better order (the static fire and the grease mark arrive before the
   sounding rocket, not after).

`VISION.md` §8 now states the single ladder and points at bible §17. **Nothing else may propose a
second ladder.**

### D3 — Two frame budgets (PERFORMANCE 1080p60/11 ms vs. GRAPHICS analytical APR)

`PERFORMANCE.md` carried a full GFLOP/s ledger and an "1080p at 60 fps, ≤ 11 ms worst case" contract
derived from a forward/deferred renderer, plus a "Round 1 → Round 2" benchmark history from the
abandoned build. `GRAPHICS.md` specifies a different pixel paradigm whose tests are stated in different
units entirely (bandwidth per pixel, static-camera frame time, zero shadow maps).

**Decision as asked — `GRAPHICS.md` is the newer, correct document:**

- `GRAPHICS.md` is **authoritative for all pixel and frame-cost claims.**
- `PERFORMANCE.md` was **rewritten**, not patched. Its frame ledger, its resolution contract, its
  benchmark history and its superseded innovations were **deleted**. What remains is the platform
  doctrine that is renderer-independent: decoupled sampling (I1), no game loop (I2), audio carries
  temporal resolution (I3), determinism enables skipping work (I4), zero allocation (I5) — plus two
  measurable claims (idle = nothing scheduled, input→audio ≤ 8 ms) that survive any renderer.
- `GAME-DESIGN-BIBLE.md` §13.4 had been kept in sync by editing from `PERFORMANCE.md`; it now points at
  `GRAPHICS.md` as primary and no longer asserts a frame-budget number that no document defines.
- The 1080p claim was **not** carried forward as a promise. `GRAPHICS.md` sets out to *exceed* that
  quality by other means; whether it does is R2's job to answer on real silicon.

**One lesson from the old build is kept deliberately** (recorded in `PERFORMANCE.md` §3): an earlier
governor "dropped resolution below 26 fps" and never fired, because it measured the wrong quantity.
*Any budget not expressed in the units the platform charges you in is decoration.* Hence GRAPHICS'
tests are in bytes-per-pixel, milliseconds of static-camera frame time, and draw calls counted at
runtime.

### D4 — Two mobile SoCs (Snapdragon 625 vs. Kirin 710 / Mali-G51)

The bible named a Snapdragon 625; `GRAPHICS.md` builds its entire Path A / Path B split on the Mali-G51
in the Kirin 710, and the two GPUs have different bandwidth and different tile behaviour.

**Decision as asked — Kirin 710 (Mali-G51 MP4) is the actual device.** Corrected in bible §13.4 and in the
reference-B definition at the head of the bible. Reference B is now *Android 8+, Kirin 710, 2–3 GB RAM, Chrome*
everywhere it appears.

### D5 — `GRAPHICS.md` was stored as raw pasted output

The file arrived as a paste: a literal `text` code fence, mashed strip-mine duplications
(`16×1616×16`, `0.53∘0.53∘`, `Fi→jFi→j​`), a dangling "here are five insanely novel innovations" with no
orientation, and no statement of standing relative to the other documents.

**Resolved:** rewritten as a proper specification with a status line, an authority claim, defined
reference hardware, section numbering that other docs can cite, and an explicit "this is a hypothesis
with tests" framing. **Content was not changed or softened** — the five innovations, the two hardware
paths, the memory envelope and R1–R3 are preserved. What was added is standing, precision, and the
honest caveat that none of it is measured yet.

### D6 — Editorial residue

- Duplicated `### 6.3 The Ghost Run` heading — removed.
- Duplicated sentence in `IMPORTANT-1.md` (lines 7–8, "A poorly designed rocket fails to reach orbit")
  — removed.
- `VISION.md` cited `PERFORMANCE.md` for renderer numbers — now cites `GRAPHICS.md`.
- `IMMERSION.md` cited "bible §13.3" for matte descent — now cites `VISION.md` §5.4.
- `GAME-DESIGN-BIBLE.md` §5.2 marked two canonical gestures as "M2" — now "Block 2".

---

### D7 — The world was a diorama with buttons (opened 2026-12-03)

The brief says every object, from the smallest in the room to the largest structure, must behave as it
does in reality. The build does not: `tools/check-scene.mjs` measures the room at **12 drawn ids / 2
addressable / 10 explicitly passive**, with both verbs reached through a DOM control (`#curtain`,
`#rocket-launch`), and **no picking path anywhere in the page** — three pointer handlers exist on the
canvas and none of them can name the object under the cursor. `pointermove` rewrites `sunDir` and
invalidates the frame cache; its own comment says the purpose is that *"input is not a fiction"*. No
canonical gesture from bible §5.2 exists in the room — the visor is `#visor-flip`, a button. Forty
`<button>` elements carry every verb in the game, which is a **Law 4 violation**.

**A correction recorded rather than quietly patched:** this entry first said the page had "no pointer or
keyboard handler at all". It has three. The claim that was *right in substance* (nothing is touchable) was
*wrong in fact* (input plumbing exists), and the checker written to enforce this very law is what found
it. Forty `<button>` elements in total carry every verb in the game, which is a
**Law 4 violation** (*zero UI: hands-on, physical controls and real instruments only*), accumulated
because each block was graded on its kernel wiring rather than on its hands.

**Decision as asked — "everything interactive", made falsifiable:**

> **Nothing is drawn that has no state. Nothing has state that has no affordance. Nothing has an
> affordance that refuses silently.**

- A new document, **`INTERACTION.md`**, carries the law, the six-gesture vocabulary, the scale table, and
  the affordability argument: *an object is a parameter set, and its verbs are derived from the laws it
  obeys* — the generalisation of bible §6.7's "the apartment is a spacecraft".
- Enforcement is a **scene manifest** plus `tools/check-scene.mjs`, failing in both directions like
  `check-classes.mjs`: a drawn thing with no entry is **decoration**; an entry with no affordance is
  **inert**; an affordance with no refusal path is **silent**; a seventh gesture is refused; a physical
  verb reachable only through a DOM control is **Law 4**.
- **Deleted:** the fixed camera as the room's viewpoint; the `<button>` as the room's verb mechanism
  (buttons remain for instruments and admin, never for the world); and the claim that Block 1 is
  complete — its five measurement claims stand, but *"wake up, walk"* is now an open row.
- **Not deleted:** the kernel work behind the forty buttons. That work is why a physical version is
  possible at all; the presenter, not the physics, is the debt.

**Why this is a decision and not a to-do:** it changes what "done" means for every block from here. A
block that ships kernel wiring behind a button panel is no longer finished.

### D8 — 4,000 light-years, and the claim that the float is the problem (opened 2026-12-03)

`IMPORTANT-1.md` §C states that f64 "loses millimetre precision" at 8,000 ly and prescribes local frames
and rebasing. The prescription is right; the arithmetic is wrong by about ten orders of magnitude, and
the brief also asks for a *1:1* world whose precision requirement was never separated from its *data*
requirement.

**Decision as asked — precision is not the constraint; honesty is:**

`SCALE.md` splits "1:1" into four claims (metric, population, perceptual, surface) and records that the
first three are achievable and **surface 1:1 at metre resolution is not** — planetary basemaps are
30–463 m/px, and sub-metre data exists only where a spacecraft was targeted. The arithmetic that closes
the scaling question:

| Distance | f64 resolution | Catalogue error | Verdict |
| --- | --- | --- | --- |
| 4,000 ly (3.784×10¹⁹ m) | 8.192 km (2¹³) | ±30 pc ≈ 9.28×10¹⁷ m at 0.82 mas | **the number is 1.13×10¹⁴ times better than the fact** |
| 8,000 ly (7.568×10¹⁹ m) | 16.384 km (2¹⁴) | worse still | same conclusion (5.7×10¹³) |

So **no wider number type is ever needed for reach**: 4,000 → 8,000 → galaxy is a data operation, not a
rewrite. The real precision problem is *local* — an interaction frame must not hold an absolute
barycentric position, because subtracting two 1.5×10¹¹ m numbers discards the metres the physics needs.
The frame ladder (`SCALE.md` §2) fixes that, and the kernel already behaves this way (`Elements` are
relative; `propagate` is frame-free).

- **Deleted:** the open tension "one octree of catalogues, or one kernel with several?" (§3 above). The
  answer is **one kernel; tiles are a cache of truth, not a source of truth** — and the `no_std` +
  `forbid(unsafe_code)` seam means the kernel structurally *cannot* hold a backend.
- **Corrected:** `IMPORTANT-1.md` §C's "millimetre precision at 8,000 ly" — millimetre precision is lost
  in the binade `2⁴³`, at **8.796×10¹² m ≈ 58.8 AU**; at 8,000 ly what is lost is 16.384 km, which is
  irrelevant. **And corrected again the same day:** the first version of this table used value × 2⁻⁵²
  rather than the ulp and overstated every row by up to 38×; `crates/helicity-astro/tests/frame-ladder.rs`
  failed on it. An f64 ulp is a power of two and constant within a binade, so **the angular resolution is
  scale-invariant at 4.465×10⁻¹¹ as** — which is a stronger statement than the one it replaces.
- **Added:** the rule that **the drawn set is bounded by the instrument and the 1.07 Mpx pixel budget, not
  by catalogue size** — which is why doubling the world adds reach, not frame cost.
- **Refused:** "zoom forever and find more structure". Fractal detail is physics where it is real
  (turbulence, extinction, resonance) and a **stopping rule** for where knowledge ends — never a
  generator of world. That would collide with Law 2.

### D9 — Surfaces: fake the appearance, never the state (opened 2026-12-03)

D8 records that surface 1:1 at metre resolution is impossible. The brief's answer: fake it, as the
industry fakes water and day/night cycles.

**Decision as asked — synthesis is permitted, under three rules:**

> **Synthesis may refine appearance. It may never refine state. And it must be separable from state by
> one toggle.**

`SCALE.md` §5 defines three bands: **L0 measured** (SRTM 30 m, MOLA 463 m/px, LROC/HiRISE 0.25–0.5 m/px
where targeted), **L1 derived** (resampling and slope, with a stated bound), **L2 synthesised** (sub-band
detail drawn from *that body's own measured* crater size–frequency, slope histogram and albedo variance).

1. **Interaction withdraws the lie** — a landing, traverse or sample must be inside L0 or a declared L1
   bound, or the kernel refuses and says the surface is not measured there.
2. **The visor reveals the seam** — visor up fades L2 and shows the edge of what humanity measured. This
   gives bible §5.2's visor its most important job.
3. **If it cannot be switched off it is not synthesis, it is a lie** — `check-surface.mjs` fails a
   synthesised pixel with no provenance tag, or an L2 patch inside the interaction radius.

- **Deleted:** the implicit claim that "1:1 surfaces" is a data problem to be solved later. It is a
  *fidelity band* problem, and it is solved by labelling.
- **Refused:** faked day/night. The catalogue has measured rotation rates and the kernel has the real sun
  direction; **fake texture, never ephemeris.** Faked lighting would be a regression from something
  already more honest than most games.
- **Kept, and now load-bearing:** `GRAPHICS.md`'s rule that every procedural pattern ships its
  antiderivative — L2 is procedural detail, so it must filter; and the no-deferred-passes rule, so L2 is
  evaluated analytically per pixel.

### D10 — "World" meant both the universe and a save (opened 2026-12-03)

The brief's Minecraft analogy asks for many playthroughs — a company in one, a pirate in another. But
Minecraft's worlds differ because a seed generates them, and Helicity's universe is not generated (Law 2).
One word, two meanings, is the defect D2 punished.

**Decision as asked — one sky, many lives:**

| Term | What it is | How many |
| --- | --- | --- |
| **The Universe** | the real sky: catalogue rows, ephemerides, physics | **one**, shared |
| **A Life** | one playthrough: epoch, action log, company, ledger, open loops | many, per slot |

A Life is a **manifest plus an action log** — kilobytes, because world state is a function of time
(`VISION.md` §5.1). Divergence comes from different logs, not different skies. Proper motion then makes
two lives at different epochs *visibly* different (Barnard's Star: 10.3″/yr) — the same universe, aged.

- **Added (`LIFE.md`):** the bundle format; the shareability rule — **a Life is shareable iff its
  catalogue content is OPEN or referenced**, so a bundle smuggling GATED rows is refused; epoch pinning,
  which is why scaling to 8,000 ly cannot invalidate a career; and **Esse is per-life while the archive is
  global**, which closes the obvious exploit of farming ratings with trivial lives.
- **Deleted:** "world" as a synonym for the universe. The word now means a Life, and `LIFE.md` says so.
- **Carried across lives, deliberately:** the archive, reputation, contacts and protégés. **Not carried:**
  company balance, Esse ratings, open loops, unlocked knowledge.

---

### D11 — The game whose world gets more true as science advances (opened 2026-12-08)

The thesis, in the user's words, verbatim: **"the game whose world gets more true as science advances."**

The idea on the table: for an astronomical object humanity hasn't measured, the game shows a labelled
approximation; when real data arrives later, the player visits again and sees the truer body. Two
questions ride on it — "can Earth update in real time?", and "what does this mean for a world that also
has people on it?" — because Earth is the one body that evolves on a human cadence and the one body that
contains nobody who consented to being in the game.

**Refused, before the good parts:**

- **"In real time" inside a life** — refused, twice over: appearance may be synthesized but state may not
  (D9), and a mid-campaign moon that rewrites its own craters is the exact lie D9 exists to forbid; and a
  sky that floats on a data feed destroys the bundle's replay claim — replay, proof-of-flight and the
  Pareto ledger all need "same save, same world" (`LIFE.md` §4 determinism).
- **Google-Earth-clone fidelity for Earth** — refused as a design goal: it is unaffordable, legally
  unshippable at house level, and unnecessary. Earth's scale and the player's life both live at
  architectural and statistic scale, not photograph scale.
- **Any photographic pipeline with post-hoc blurring** — refused at the architecture level: Earth's
  fabric must have *no photograph in its provenance chain at all*, so there is nothing to blur
  (`SCALE.md` §5a).

**Decision as asked — two trains, one pin, and a tag on everything:**

- **One law:** every Life is born pinned to a data revision (manifest hash). Old Lives keep the universe
  they were born under; replays are bit-exact.
- **Deep-space train:** mission cadence (Gaia DRn, new ephemerides, orbiter mosaics). A region pinned at
  L2 becomes L0 the day a mission measures it; the **interaction radius grows with the data** — a landing
  forbidden in one revision can be legal in the next, and the visor shows the seam moving.
- **Earth train:** an as-measured annual-ish *world revision*: glacier fronts, coastlines, landcover,
  urban growth — the only body that changes on something like a political lifetime, so it gets its own
  cadence, not deep space's.
- **Delivery is an authored in-world artefact**, the Science Wire (SCALE.md §5a), not a toast or a cutscene:
  the release note names what changed *and what is still unmeasured* — patch notes cite papers, and the
  revision's own footer is the brand.
- **Earth's architecture is "real bones, fictional skin."** L0 = measured terrain/coast/bathymetry/
  landcover statistics/public-icon massings; L1 = derived district priors (street and footprint
  *statistics*, ODbL settled per revision); L2 = synthetic facades with no photographic provenance; the
  authored start district is a declared fiction, quarantined by the `check-surface` discipline; takedowns
  are content-pack swaps, never an emergency. Full text in `SCALE.md` §5a.

**Deleted:** "real-time Earth" as an in-campaign service; "1:1 no-secrets Earth" as a goal anyone quotes
after this entry; any plan that touches a photograph.

**Kept, and now load-bearing:** D9's bands and the visor's seam; `LIFE.md` epoch pinning; the manifest
+ class gate as the *only* release path (`DATA-LICENSING.md` §5); provenance on every communicated fact;
the awe budget — the revision is a door, not a spoiler.

**Costs, plainly:** a permanent editorial newsroom (science intake), per-pack legal review forever,
cadence honesty, and for now — zero code: this entry sequences *design* before *surface code*, so the
pipeline is built for reality instead of retrofitted to it. Nothing here is implemented
(`SCALE.md` §6 stands).

### D12 — The kernel of laws, and the refusal of absolute precision (opened 2026-12-09)

The user's question, verbatim: **"Something is fundamentally wrong with the game … how do you plan to
simulate the whole universe — with absolute visual/mathematical/scientific precision? What's the small
set of laws that make up the whole universe? … For things we've not discovered we'd estimate it. The
game advances as science advances."**

**Refused, before the good parts:**

- **"Absolute visual/mathematical/scientific precision" as a goal.** It does not exist at any budget,
  anywhere — Google Earth included. The achievable contract is: conservation exact in-engine, provenance
  on every communicated fact, every quantity labelled measured / derived / estimated / not-known, and
  revisions that make the world truer on the science cadence. Anything stronger is a marketing claim
  `CREDIBILITY.md` §1 forbids the project from making.
- **"Write the periodic table paired with the laws of physics" read as a wall chart.** A static table
  does not compose. The load-bearing substitution: equilibrium chemistry *solved at runtime* from
  Gordon & McBride (NASA CEA) thermodynamic data — the method CEA has used in production for decades —
  never an enumerated reaction list.
- **Unlabelled estimates.** The Moon's `J2` and the Sun's oblateness stay `NotKnown` with recorded
  reasons, not guesses: a wrong guess there is silent and load-bearing. Estimates are legal only as
  visible, labelled, revision-pinned `Assumed{basis}` quantities; the Eidos visor renders the band.

**Decision as asked — one kernel of laws, six layers, one notation, one gate:**

`LAWS.md` is now the authority for the physics the game stands on. LAW-1 conservation core (energy,
momentum, angular momentum, element/charge) never bends; LAW-2 gravity point-first with zonal
harmonics and post-Newtonian terms *additive to* the Newtonian elements (Schwarzschild periapsis
advance implemented; frame-dragging and geodesic GR refused, permanently); LAW-3 equilibrium chemistry
from CEA data + Gibbs minimisation (the combinatorial engine; `thermo-cea` is the authorised first
data task); LAW-4 materials tables + explicit failure criteria (what makes invention calculable);
LAW-5 lumped thermal/fluids (already built; the room's AC rides it); LAW-6 radiation/EM only in the
band missions need (link budgets, Beer–Lambert; Maxwell refused). Everything else — geology, biology,
economy, sociology — is a `Derived`/`Assumed` model labelled as one, and may not contradict LAW-1.

The bands are the existing `Prov` type in `crates/helicity-astro/src/provenance.rs` — `Measured |
Defined | Derived{method} | Assumed{basis} | Unknown(NaN)` — not a second notation. Revisions promote
bands (`Assumed → Derived → Measured`), never redefine `Defined`; saves pin the revision (D11), so
replays never see a different universe mid-run. LAWS.md sequences design before code, like D11: **zero
chemistry code before `thermo-cea` is acquired and classed.**

**Deleted:** "absolute precision" as an ambition anywhere in the document set; reaction enumeration;
silent estimates; frame-dragging/geodesic GR as deferred scope (they are refused, not pending).

**Kept, and now load-bearing:** D11's revision machinery and Science Wire (the laws' *inputs* revise;
the laws do not); `Prov` as the single provenance type; `CREDIBILITY.md`'s rung honesty (a claim above
its evidence is retracted publicly); the class gate (`thermo-cea`, `atmosphere-1976`, and a materials
class must pass `check-classes.mjs` before any table ships).

**Costs, plainly:** a thermo/materials/atmosphere acquisition programme (person-months of reading,
classing, attributing); CEA acquisition before any engine-fidelity claim; the bands only exist if the
visor renders them — a manifest-only `Prov` is a code-review artefact, not a feature.

---

### D13 — The room is deleted, and matter is a solver rather than an engine (opened 2026-12-13)

**What disagreed.** Two ways of producing a world. The room produced one by *authoring* it: a kyo-ma
machiya, a 17,711-line renderer, 57 material branches keyed on an object id, light from a colour
constant. The ladder produced numbers by *computing* them, and its own residue said which way the
argument went: B3.10c reaches 89.9 % of H₂'s `D_e`, and the missing 71 kJ/mol is **basis**, not solver —
so the way to a surface's appearance is a dielectric function of its composition, not a painted branch.
Authored behaviour and computed behaviour cannot share one world; the room was where they met.

**Which document won.** `PHYSICS.md` v3 (2026-12-13). §0 records the deletion and why; §1 states the
principle (**one state, many readings**); §2 records the three retractions (no per-phenomenon modules, no
cache standing in for a cause, no per-element property columns); §4 is the load-bearing one — **chemistry
is applied QED**, so an element is a solution and the only authored per-element data are nuclear numbers,
which come from QCD and are measurements. `GENESIS.md` is the authority above it: what may be authored at
all. Where D12 and PHYSICS v3 disagree on LAW-3, PHYSICS v3 wins and D12's "CEA-backed engine" is
retracted below.

**What was deleted.** `web/index.html`'s scene and the furniture in it, `src/scene.json`, the
floor-region compiler, the room benchmark page and its instructions, the radiance-topology prototype,
the ~70 tools whose entire subject was that page, and the CI checks that asserted things about them —
CI went **1,191 → 245 lines**. `HYPER-REALISM.md`'s material-branch table and archetype list go with
them; the reading layer (one detail field, five mechanisms, surfaces that respond to light) survives, with
the response computed from composition. `thermo-cea` stops being the first data task and becomes one
contraction of the electronic law.

**What survives, and is now more load-bearing than before.** D12's refusals (no absolute precision, no
reaction enumeration, no silent estimates, no frame-dragging) are untouched; `Prov`, the class gate, the
determinism golden hash, the closure battery (55 rows) and the merge loop are untouched, because none of
them ever depended on the room. `GAME-DESIGN-BIBLE.md` §17's block ladder remains the *game* order.

**Costs, plainly.** Nothing player-visible exists until M2 produces a periodic table and M5 returns a
room whose warmth is a reading of the star's ledger — that is a long silence, and the page that renders
nothing is the honest statement of it. `PHYSICS.md` §9 is a plan with no code behind it yet.

### D14 — The 2026-12-22 external architecture audit: what is accepted, what is not (opened 2026-12-22)

**What this is.** An outside reviewer (an LLM-based audit, delivered 2026-12-22, static review only — it
ran no code and verified no numerics) made fifteen major findings on this tree. This entry is the ruling on
each, made by the project, so the audit's recommendations do not get adopted silently. The full text lives
in the conversation that produced this row; its numbered sections are cited below.

**Verified true, fixed in the same commit as this row.**

- §II / §XI — `System::step` reports the drift as `ΔE/|E₀|`, which is NaN for a zero-energy system; the
  ledger already carries a scale-aware form, and `StepReport::drift` now uses it. A law that produces a
  zero-energy configuration (a parabolic orbit) no longer reports NaN.
- §XI — `System::fingerprint` hashed only body bits, so two executions that reached the same body state at
  different step counts were indistinguishable; the step count is now mixed in. What fingerprint still
  cannot see (law parameters, data revision) is documented on the method, not hidden.
- §V / §XI — `CosmicTime::at` accepted `ticks == capacity`, letting the boundary instant exist in both the
  epoch it ends and the epoch it begins; epochs are now half-open everywhere (`at`, `containing`), and the
  double-representation test was rewritten into a half-open boundary test.
- §X — `docs/README.md` carried "749 tests" and "62 gates" against a root README reporting 961 tests and a
  tools/ row that had already retired the "62 gates" claim; both stale sentences now point at their
  authorities instead of pinning a number that rots.

**Verified true, not accepted as framed — the slogan is a status label, not a hidden defect.**

- §I / §IV — "three competing definitions of reality" and "chemistry is applied QED": `PHYSICS.md` has
  carried "Status: plan, v3 … No simulation code is written against it" since 2026-12-13 (D13), and the
  M2 implementation is HF/MP2 with basis/correlation honesty labels everywhere, never a claim of solving
  QED. The slogan is doing philosophical work with D12/D13's refusals beside it; it is not a claim that
  electronic structure here is a QED result. Rewording the slogan was considered and rejected — it is the
  thesis, and its scope lives in D12/D13 and in every M2 gate's comments.
- §VIII — "vertical integration / one propulsion slice before more universe": direction change. B0–M6 is
  the standing order (`PHYSICS.md` §9, `BLOCKS.md` Part B0, this page's §3, last row), and REMAINING.md's
  analysis of sequencing is the operative one. No milestone is re-sequenced by this row.
- §II — "ledger is a diagnostic, not enforcement": accurate as a description of `System::step` — the
  ledger never gates a transition — and the acceptance of that is deliberate for the orbit propagator
  (a leapfrog's error is bounded and measured; rejecting a state on residual would make replay data-dependent).
  Binding `Books` to law instances structurally (`Law::MOVES` on every `move_*` call) was considered and
  deferred: it is an API change to `helicity-state` used by the wasm and astro layers, and the honest first
  step is the documentation that now exists on `fingerprint`. If the audit is right that propagation must be
  transactional, that is a design that needs its own gate set, not a patch.
- §III — "determinism proves less than claimed": correct and already documented in `DETERMINISM.md`
  (native-vs-wasm fingerprint over 34 probes is a gate, not a theorem; the replay identity is now bigger by
  the step count above). The four-layer replay-verification architecture (arithmetic / solver / world /
  artifact) is a real proposal; adopting it is a tooling decision for the owner, not a doc patch.
- §VI — "one integrator is not universal": correct; the tree already has per-domain integrators (leapfrog
  for orbits in `helicity-state`, DP5(4)/universal-variables in `helicity-astro`, TDA's Jacobi in
  `helicity-laws`), and no law is routed through `System::step` that does not fit it. The proposal to add
  stiff/implicit families lands with M3's finite-rate chemistry, not before.
- §VII — metamorphic and out-of-domain tests, uncertainty propagation: accepted as gaps, not as blockers.
  The electronic-structure gates already grade against an outside oracle (PySCF) and carry sign-of-error
  analysis; the gravitation suite carries scaling arguments. A systematic metamorphic suite and Jacobian
  covariance propagation are listed as open work.
- §IV.4.2 — "thirty numbers" (`GENESIS.md`): the document carries its own corrections beside the slogan and
  is an authority for what may be authored, not a computable theory; the audit reads the slogan as a claim
  the document does not make.
- §IX — "analytical geometry is not free": already `GRAPHICS.md`'s position; no action.

**Not adopted.** Wholesale re-architecture, documentation-manifest CI (a real tool that would be worth
building only when there is a single status source to read), typed time coordinates (`TdbMicroseconds` and
kin: the behavioural fix for the one concrete defect — the double-represented boundary — is landed half-open
above; a full coordinate lattice is M4's ephemeris problem, not today's), and a second-pass line-by-line
kernel audit (queued behind the M2–M6 order; the atomization gate this audit would benefit from most landed
today).

**The two deferred items are scoped** as decision-grade work in `docs/AUDIT-D14-SCOPE.md` (A1 grant-token
ledger binding, A2 transactional transitions, B Layer 1–4 replay verification) — written so the owner can
accept, trim or reject them without re-reading the audit. Nothing there is built; the sequencing rule
(after M2 closes) and the open questions for the owner are stated there, not here.

**The standing cost.** `docs/README.md` can still drift from the code between edits; the defence is the
per-commit rule (this row's sibling edits in the same commit) and, later, the manifest checker the owner
may commission. Nobody should read "CI is green" as "the audit's P0/P1 list is closed."

---

### D15 — The M2 rights seam is closed for the tracked manifest by an MIT-licensed redistribution, not by waiver (2026-12-22)

**What was blocked.** The M2 atomic leg could not lawfully carry measured per-element values into
tracked files: the NIST ASD export and WebBook pages are "All rights reserved" (see
`docs/M2-ATOMIC-SOURCE-AUDIT.md`, `data/MANIFEST.json`). The benchmark manifest therefore reported
0/118 first-IE records, 0/11 EA sentinels and 0/118 ground configurations, and the NIST comparison
gates could run only against the ignored local seam with aggregate-counts-only output.

**The solution, directed by the owner 2026-12-22 ("find another solution").** The same evaluated
facts, redistributed by the mendeleev project under the MIT license, were ingested into
`docs/M2-REFERENCES.json` with full attribution:

- Source: `mendeleev-data` v1.2.0 (accompanying mendeleev v1.2.0), pinned at commit
  `665935bc115d1aaed8a8264ce4cb54c9be8b75f7`, retrieved 2026-12-22. MIT License, Copyright (c) 2024
  Lukasz Mentel — the permission notice rides the tracked copies: reproduced verbatim in
  `data/atomic/mendeleev-v1.2.0/README.md` and carried in `docs/M2-REFERENCES.json` (`license_notice`);
  the `LICENSE` bytes stay in the git-ignored capture seam because the data-seam gate tracks only
  READMEs and the manifest. Provenance row
  `mendeleev-data-atomic` in `data/MANIFEST.json` (`licence_id: MIT`, `redistributable: true`).
- Ingested (generated by `tools/extract-mendeleev-atomic.mjs`, enforced by
  `tools/check-m2-references.mjs`, regeneration documented in `data/atomic/mendeleev-v1.2.0/README.md`):
  108 neutral first ionisation energies (Z=1…108, eV, with tabulated uncertainties where published —
  Rn Z=86 publishes none, carried as `uncertainty_status: "not_published"`), the 11 pre-registered EA
  sentinels (H/F/Cl bound; He/Be/Ar/Xe negative = unbound; Ne/Mg/Kr/Rn publish no value and carry
  explicit `null` records labelled as the pre-registered sentinel classification, never as measured
  values), and 118 ground configurations (Cr/Cu promotions included, e.g. `[Ar] 3d5 4s`).
- The manifest moved `inventory_only` → `partial`. `manifest_status: "complete"` remains refused by
  the checker until the molecule half (0/30) and a predeclared tolerance block exist.
- The pre-registered WP2 comparison bands (P1–P4 in `docs/M2-ATOMIC-SOURCE-AUDIT.md`, measured
  against the local NIST seam) are unchanged and were not re-armed by this row; the manifest's
  per-record tolerance is the same P2 1.0 eV band, with the reference's own tabulated uncertainty
  recorded separately.

**What this is not, stated plainly.** (1) Not independent of NIST/CRC — these are the same evaluated
facts with redistribution rights granted by the mendeleev author, and every record says so.
(2) Not clearance for game builds: no number here is compiled into the kernel; this is benchmark
reference data, and a release build carrying it as game content is a new decision.
(3) Not the M2 exit: the atomic ladder gates still grade the *computed* table against this reference;
WP1 (d/f multiplets) and WP2 remain open work; Z=109–118 stay unmeasured (nobody has neutral
measurements there) and unsupported. (4) The local NIST seam is untouched and remains restricted;
the `nist_ie_comparison` / `nist_config_comparison` ignored gates still read it locally only.
(5) The molecule inventory (0/30 records in this manifest) is unresolved by this row; the optical measured-row question is resolved in D16 below.

**Deleted or changed as a result.** `docs/M2-REFERENCES.json` (status partial; mendeleev records);
`tools/check-m2-references.mjs` (expected sources re-pointed; explicit `uncertainty_status:
"not_published"` rule — a value may be null only as an explicitly labelled absence, never silently;
selftest updated); `tools/extract-mendeleev-atomic.mjs` (new); `data/atomic/mendeleev-v1.2.0/README.md`
and `LICENSE` (new, tracked); `data/MANIFEST.json` (mendeleev row + the previously orphaned
`data/basis/*-cl.json` / `*-na.json` now digest-registered, README updated to match); the "rights
seam" blocker language in `docs/M2-PLAN.md` and `docs/M2-ATOMIC-SOURCE-AUDIT.md` is annotated to
point here. The NIST-based gates' semantics are unchanged.

---

### D16 — Measured optical rows enter the matrix from open literature, not from NIST copies (2026-12-22)

**What was blocked.** Every optical row in `docs/M2-FIDELITY-MATRIX.json` carried 0/10 measured values;
the planned source was the NIST WebBook, whose bytes this tree may not copy (all-rights-reserved, same
regime as the ASD export; `docs/M2-ATOMIC-SOURCE-AUDIT.md`).

**Decision.** Transcribe single physical facts — one absorption wavelength each, gas phase — from openly
accessible primary/review literature, with the citation kept beside the number per row, never by copying
a compiled table. Bare numeric physical constants/facts are not copyrightable; the manifest records
source URL, conditions (phase, band assignment, roughly), the approximate photon energy (via hc, exact
relation), and the honest direction of the mean-field error (RHF/TDA sits above measurement by eV, and
the ledger says so). Rows whose instrument cannot grade them stay `unsupported` with the measured value
recorded anyway: O₂ (triplet ground state vs the closed-shell singlet instrument — the typed refusal is
the row) and CH₄ (no singlet TDA ladder in-tree; optical claim is the Td symmetry rows). The other eight
rows moved `unsupported` → `pass` with unchanged tree-vs-PySCF legs.

**What changed as a result.** `docs/M2-FIDELITY-MATRIX.json` (measured blocks, summary coverage 0/10 →
10/10 recorded; 8 pass rows, 2 instrument-blocked), `docs/M2-FIDELITY-MATRIX.md`, `docs/M2-PLAN.md`,
`docs/M2-ATOMIC-SOURCE-AUDIT.md` (pointer), `tools/check-m2-fidelity.mjs` (header wording only; the
checker's rules are unchanged and still refuse a `complete` claim on <30 pass rows). The H₂ row records
the 110.8 nm photodissociation threshold (van Dishoeck & Visser / Heays et al.); water 166.5 nm (Mota et
al. 2005 + the UCI handout); CO₂ 148 nm weaker band (Lischka et al., arXiv:1304.2469; PMC3816442); CO
≈154 nm (Bass/Simmons/Tilford/Hulburt; REMPI study); N₂ 145.03 nm (ApJ 746, Table 1, gas-phase LBH 0-0);
O₂ 242.4 nm Herzberg onset (ScienceDirect Topics; Nicolet 1983); NH₃ ≈210 nm (Ashfold et al., Phil.
Trans. R. Soc. A 1996; MDPI Proc. 2504-3900/2/13/876); CH₄ ≈127.4 nm (ApJ 746 Table 1; J. Photochem.
Photobiol. A 2020); NaCl ≈287 nm (Spectrochim. Acta B 1999 alkali-alkali-halide furnace study; Weng et
al., Appl. Spectrosc. 2018 DOI 10.1177/0003702818763819); benzene ≈255 nm (B-band E1u←A1g, ε≈200–215).

**What this is not.** Not a WebBook extract; no WebBook/ASD byte entered the tree. Not a claim that the
singlet ladder reproduces these wavelengths — it does not, and each row's note says how far above
measurement the mean-field excitation sits. Not the M2 exit: instrument gaps (triplet TDA; CH₄ singlet
ladder) and the WP1/WP2 solver packages remain.

### D17 — The molecule reference ledger is the fidelity matrix; the manifest molecule section stays enumerated-empty by design (2026-12-27)

**What was blocked.** Package 0 registered the molecule measured-leg sources as the two NIST seams
(`nist-cccbdb-molecules`, `nist-webbook-molecular-spectra`) before any molecule data existed. The
measured values actually transcribed (D16 and the gate files) cite 27 distinct primary compilations
and papers — ATcT 1.122, Shimanouchi (1972), Huber & Herzberg (1979), Coxon & Hajigeorgiou (2014),
journal evaluations — because those are the best available numbers, and none of them is a NIST
redistribution this tree may copy (D15/D16 regime). Populating `M2-REFERENCES.json` molecule records
under the NIST source ids would misattribute every row; registering 27 sources there would duplicate,
at lower fidelity, what `docs/M2-FIDELITY-MATRIX.json` already records with per-row citations and
CI-recomputed residues.

**Decision.** One fact, one ledger: `docs/M2-FIDELITY-MATRIX.json` is the molecule reference ledger
of record (measured leg, PySCF leg, tolerances, provenance per row; enforced by
`tools/check-m2-fidelity.mjs`). The manifest keeps the fixed ten-molecule enumeration with empty
`records`, each row now carrying a `reference_ledger` pointer, so neither file claims the other's
territory and the manifest's `partial` status stays exactly scoped: Z=109–118 have no measured
neutral first ionisation energy anywhere, and the NIST source licences remain `not_assessed`. The
manifest checker is unchanged in logic (empty molecule records were always valid-partial); its
header now states this design instead of implying an unfilled queue. M2 completion (M2-PLAN §4)
rests on the two fidelity ledgers together — molecular: this matrix, 30/30; atomic:
`docs/M2-ATOMIC-FIDELITY-MATRIX.json`, published the same day — plus the typed refusals both gates
exercise.

**What this is not.** Not a waiver of molecule provenance: every measured value keeps its citation
in the matrix row that gates it. Not a manifest `complete` claim: the checker still refuses one, on
the 118-record clause that no data acquisition can satisfy.


---

### D18 — The lattice is a row set, not a side; the screened quadrature and the core's symmetry are fixed where the general cell exposed them (2026-12-26)

**What was blocked.** Every periodic sum read a bare `side`: cubic cells only, per-axis `2πm/side`
reciprocals, a `side³` volume. M3's gold system needs a primitive fcc cell, and generalising the cell
exposed two latent defects the cubic-only engine had been carrying. The three screened kernels integrated
an integrand peaked at `t ≈ 0` over the whole `[0, α]` with one Gauss–Legendre piece, returning noise
that grows with separation (6.3e-4 absolute at β = 50, order 12, where the true value is ~1e-16) — the
cubic cells' image separations had been too small to show it, and a primitive cell's far images were not.
And `home_one_electron`'s two directed evaluations could centre their attraction image cubes a cell
apart when a pair centre falls exactly on a cell face — equal-exponent `s`/`p` pairs on dyadic sites
(STO-3G carbon's 2sp shell shares exponents between `s` and `p`), where `cell_of`'s floor is decided by
the last rounding bit, independently at the two ends of a matrix element. The Γ core came back asymmetric
at 1.5e-5 (on elements whose true value is ~4e-5), and the diamond SCF then ran forever stationary in
energy and idempotency with its stationarity residual pinned at 1.425e-5: no symmetric density built from
an asymmetric core can satisfy `F P S = S P F`, so no mixing or extrapolation could settle it.

**Decision.** `Lattice { rows, recip, inv, volume }` replaces `side` throughout `periodic.rs` and
`lattice_four.rs`; `Lattice::cubic` is one constructor among many and `Lattice::new` refuses non-finite
and non-positive-determinant row sets. The screened kernels (`screened_pair_ruled`,
`screened_eri_s_ruled`, `screened_eri_general_ruled`) integrate in geometric pieces from the peak outward
— first width `2/β` (resp. `2/√square`), doubling per piece — reaching ≤5e-13 against an order-48
reference at large separation. `cell_of` snaps fractional coordinates within 1e-12 of an integer before
flooring, making the cube choice translation-covariant at cell faces; and `home_one_electron` evaluates
each unordered pair once and fills both triangles from the one value, so core and overlap symmetry are
properties of the assignment, not of two truncations agreeing. Gates in `lattice_general_tests`: the
degenerate-cell refusals, fcc fractional/reciprocal algebra, the off-cubic theta identity, Madelung
primitive-vs-conventional, SCF translation invariance, and the face-symmetry regression.

**Consequences.** The diamond Γ SCF converges: E = −299.316161311618 Ha/cell, residue 1.65e-3 Ha/atom
against PySCF inside the gate's 5e-3 bracket. The M2-era −299.315457869242 was the fixed point of the
underresolved operator; after the refactor changed the arithmetic it was not even that, and the asymmetric
core pinned the iteration there. Two pins that measured the old errors were re-pinned on converged values:
`internal_cell_convergence` (true correction 1.974254e-2 at orders ≥12; order 4 reads 1.975020e-2) and
`screen_tests::the_screened_kernel_converges`, which previously asserted the old inaccuracy ("order is
doing work") and now asserts that the pieces resolve.

**What this is not.** Not the Au basis/ECP capacity rung (shell and function caps unchanged) and not
metallic k-space SCF. A Γ-only SCF energy is not invariant under cell choice — the conventional Γ folds
primitive Γ and X together — so no primitive-vs-conventional energy agreement is claimed or gated;
translation invariance on one cell is the invariant that is gated.

---

## 3. Contradictions left open on purpose

Recorded so they are not mistaken for oversights.

| Tension | Why it is not resolved yet | What will resolve it |
| --- | --- | --- |
| `GRAPHICS.md` claims vs. measured reality | Nothing has been rendered. Resolving this by argument would produce exactly the false confidence that killed the last build. | R1/R2/R3 on Reference A and B, published with the misses. |
| ~~Bigger route: is the world one octree of catalogues, or one kernel with several?~~ **Closed by D8** | — | Resolved in `SCALE.md` §3: one kernel, tiles are a cache of truth, and the `no_std` + `forbid(unsafe)` seam forbids a compiled-in backend. |
| Mobile fidelity | A zero-UI first-person sim on a 2017 mid-range phone is the riskiest requirement in the set. | The bible's pre-mortem already sets the pivot: mobile becomes design-and-review only. Say so publicly if it happens. |
| Where the player's *first* moment of awe is | The doctrine says "never announce it" and "ration by act", which is deliberately under-specified. | Playtesting. It cannot be designed on paper. |
| `GAME-DESIGN-BIBLE.md` §17 (Block 1 is the room, Blocks 2–27 follow) vs `PHYSICS.md` §9 (M0–M6, the room returns at M5) | Narrower than it looks: `BLOCKS.md` Part B0 now maps B0–B9 onto M0–M6 and shows the two agree except on the player's first hour. That one question is genuinely open. | The session that plans play decides which order the player meets; until then §9 orders the project, B0–B9 orders the code inside it, and §17 describes the game. |

---

## 4. Adding to this page

A new entry needs three things: **what disagreed**, **which document won**, and **what was deleted or
changed as a result**. An entry without a deletion is a compromise, and compromises are how a doc set
starts disagreeing with itself again.
