# Helicity — scale: 4,000 light-years, and the galaxy after it

**Status: binding for frame handling, catalogue streaming, and surface fidelity. Nothing here is
implemented yet.** Every number below is either arithmetic from a stated constant or a published
figure named in the text. Where a figure is not yet measured in this repository, it says so — the
house rule (`docs/README.md`) is that a plan is written as a plan.

Authority: this document owns **how distance is represented and how far the world reaches**.
`GRAPHICS.md` owns what a pixel costs; `DATA-LICENSING.md` owns which bytes may ship; the block ladder
lives in `GAME-DESIGN-BIBLE.md` §17.

---

## 0. "1:1" is four claims, and only three of them are true

The brief says the universe is 4,000 ly from Earth in every direction, later 8,000+, later a galaxy,
and that it should be **1:1**. That word hides four separate promises with four different answers.
They are separated here because a single "yes" would be the kind of claim this repository exists to
refuse.

| # | Claim | Achievable | Bound by |
| --- | --- | --- | --- |
| S1 | **Metric 1:1** — positions in metres, no compressed or unscaled space | **Yes** | Nothing. See §1: f64 is not the constraint anywhere inside the galaxy. |
| S2 | **Population 1:1** — every catalogued object exists at its real place | **Yes, as far as the catalogue reaches** | Gaia/2MASS/exoplanet archives, not by us. Holes remain holes. |
| S3 | **Perceptual 1:1** — what you see matches a real observer there | **Yes** | Angular size, magnitude in named bands, extinction. A rendering problem, not a data one. |
| S4 | **Surface 1:1 at metre resolution, everywhere** | **No** | Planetary basemaps are 30–463 m/px. Sub-metre data exists only where a spacecraft was targeted. |

**The standing statement for S4:** surface detail is 1:1 only where humanity actually looked. Where it
did not, the surface is *synthesised from that body's own measured statistics* and is labelled as such
(§5) — the industry-standard fake, made falsifiable.

---

## 1. Precision: the number is 10¹⁴ times better than the fact

f64 has a 53-bit mantissa, so **the gap between adjacent representable values is a power of two and is
constant within a binade** — it is *not* value × 2⁻⁵². For `2ᵏ ≤ |x| < 2ᵏ⁺¹` the gap (`ulp`) is exactly
`2ᵏ⁻⁵²`, which means it can be nearly **twice** value × 2⁻⁵² near the bottom of a binade. Every row below
is computed with `f64::from_bits(x.to_bits() + 1) − x`, and asserted in
`crates/helicity-astro/tests/frame-ladder.rs`.

| Distance | Metres | f64 ulp | As an angle |
| --- | --- | --- | --- |
| 1 AU | 1.496×10¹¹ | **30.5 µm** | 4.2×10⁻¹¹ as |
| 1 ly | 9.461×10¹⁵ | **2 m** | 4.4×10⁻¹¹ as |
| **4,000 ly** | 3.784×10¹⁹ | **8.192 km** (2¹³) | 4.465×10⁻¹¹ as |
| **8,000 ly** | 7.568×10¹⁹ | **16.384 km** (2¹⁴) | 4.465×10⁻¹¹ as |
| Far side of the galaxy (100 kly) | 9.461×10²⁰ | **131 km** (2¹⁷) | 2.9×10⁻¹¹ as |

The angular column is **scale-invariant** — 4.465×10⁻¹¹ arcsec at every range, because range and ulp
scale together. That is the single cleanest fact in this section: *never* render an absolute position as
a float, always render a direction plus a range, and precision stops being a function of reach.

Now the data. At 4,000 ly a Gaia parallax of ≈0.82 mas with ≈0.02 mas uncertainty puts that star's
distance uncertain by ≈2.5 %, i.e. **±30 pc ≈ ±9.3×10¹⁷ m**.

> **The coordinate is exact to 8.192 km. The star is known to 30 pc. The number is ~1.1×10¹⁴ times more
> precise than the fact it represents.**

Three consequences, all of them simplifying:

1. **No wider number type is ever needed for reach.** Not double-double, not `i128` fixed point, not a
   4,000-ly special case. Scaling to 8,000 ly or the whole galaxy costs no precision work at all.
2. **The binding constraint is provenance, not arithmetic.** What must be right is that the *error bar*
   travels with the coordinate — which is already the job of `Prov` in `helicity-astro`.
3. **There is a real precision problem, and it is local, not far.** It is the one `IMPORTANT-1.md` §C
   names correctly for the *wrong* range: a vehicle-local frame must not hold an absolute barycentric
   position, because subtraction of two 1.5×10¹¹ m numbers discards the metres the physics needs. The
   fix is the frame ladder (§2), and it is already how the kernel behaves — `Elements` are relative to a
   primary and `propagate` is frame-free, so the kernel has no absolute position to lose precision in.

**Correction to the brief, recorded per house rule 4.** `IMPORTANT-1.md` §C says standard floats "lose
millimetre precision" at 8,000 ly. Millimetre precision is lost much earlier: the ulp first exceeds 1 mm
in the binade `2⁴³`, i.e. at **8.796×10¹² m ≈ 58.8 AU**. At 8,000 ly what is lost is *kilometre*
precision — 16.384 km — which remains irrelevant by fourteen orders of magnitude. The conclusion of §C
(local frames, rebasing) is right and is adopted in §2; its arithmetic is wrong by about ten orders of
magnitude and is corrected here rather than quietly ignored.

**A correction to this document, recorded the same way.** Version 1 of this table was computed as
value × 2⁻⁵², which is the *spacing inside the top of a binade* rather than the ulp, and it therefore
overstated every row by up to 38× (8.4 km instead of 8.192 km at 4,000 ly; 2.1 m instead of 2 m at 1 ly;
206 km instead of 131 km at 100 kly). `frame-ladder.rs` failed on it, which is what a test is for. The
random and systematic error in the catalogue exceeds these figures by ten orders of magnitude whatever
the row says, so **the conclusion never moved** — but the numbers did, and they are the numbers now.

---

## 2. The frame ladder

Every quantity is computed in a frame centred on what it is about. No frame is the world's frame.

| Node | Parent | Transform | Where it lives |
| --- | --- | --- | --- |
| Solar-system barycentric (ICRS) | — (root) | — | the catalogue's root frame |
| Galactic | barycentric | constant rotation | described, not built |
| Heliocentric | barycentric | barycentre offset | described, not built |
| Earth–Moon barycentric | heliocentric | ephemeris | **needs `deep-space-ephemeris`** (`CLASSES.md`) |
| Earth body-fixed | EMB | `W(t) = W₀ + Ẇt` | **built** — `helicity-astro/src/frames.rs` |
| Site (geodetic) | body-fixed | ellipsoid solve | **built** — `observe.rs` |
| Vehicle local | site or orbit | state vector | described; `Elements` are already relative |
| Ecliptic | ICRS | rotation by ε | **built** — `ecliptic.rs` |

Two rules, both mechanically checkable:

- **R1 — no absolute position in an interaction frame.** An origin-relative f64 is permitted only while
  the quantity the player can act on is within **2³³ m ≈ 8.6×10⁹ m** of its origin, where f64 resolution
  is **≤ 2 µm**. Beyond that distance the value must be rebased, not carried. Stars are exempt because
  they are not acted on at metre scale — they are *looked at*, and §1 shows 8.192 km is ample.
- **R2 — time is TDB seconds past J2000 and comes from one place.** `time.rs` already owns
  `Civil ↔ TDB` with a published leap-second table and typed refusals outside 1972–2026. A frame
  transform may not invent its own clock.

This is the SPICE frame-kernel decomposition, adopted deliberately: it is why **4,000 → 8,000 → galaxy
is a data operation, not a rewrite.** The catalogue grows; the ladder does not change.

---

## 3. The catalogue: tiles, not a table

- Positions in ICRS barycentric, stored per tile as `(origin, u32 deltas)` with **tile ≈ 100 pc**.
  Quantisation is chosen so the delta noise is far below the parallax error of the faintest star in the
  tile — see §1: there is enormous headroom.
- Tiles carry their **epoch** and their **licence class**. `src/classes.json` already classifies every
  dataset as `OPEN` or `GATED`, and `tools/check-classes.mjs` fails the build in both directions.
- **The octree is a cache of truth, not a source of truth.** One kernel; many tiles. This closes the
  tension left open in `DECISIONS.md` §3 ("one octree of catalogues, or one kernel with several?").
- **The kernel can never hold a backend.** `helicity-astro` is `#![no_std]` and `#![forbid(unsafe_code)]`,
  so it structurally cannot store a `Box<dyn Survey>` or a static registry: every function takes the
  backend as an argument and the shell owns it. GATED data therefore *cannot* be compiled in. That is
  an architectural fact, not a policy.

Sizing, from the local stellar density ≈0.14 stars pc⁻³:

| Reach | Volume | Stars (density) | Catalogue reality |
| --- | --- | --- | --- |
| 4,000 ly = 1,226 pc | 7.7×10⁹ pc³ | ≈1.1×10⁹ | Gaia DR3 has 1.8×10⁹ sources sky-wide, so the *density estimate* and the *archive* are the same order |
| 8,000 ly = 2,452 pc | 6.2×10¹⁰ pc³ | ≈8.6×10⁹ | **exceeds any archive** — Gaia is magnitude-limited, so doubling the radius does **not** octuple the star count. It adds ~2× at most, and the added stars are faint |

At ≈32 B per record, order 10⁹ rows is **≈35 GB on disk** — a streaming resource with a resident cap,
exactly as `VISION.md` §5.6 already states. It is never resident.

---

## 4. The drawn set is bounded by the instrument, not by the catalogue

This is the reason the scale question is cheap, and it should be stated as a rule:

> **The number of stars drawn is bounded by the pixel budget and the instrument's magnitude limit. It is
> not a function of catalogue size.**

- **Naked eye (m ≤ 6):** essentially every such star is within ~1 kpc (`VISION.md` §5.6 says the same).
  The 4,000 ly world is **1.23 kpc**, so the entire reachable universe contains roughly *four times* the
  volume of the naked-eye sphere — and most of the extra volume is invisible without an instrument.
  That is physically correct, and it is the intended aesthetic.
- **Through the telescope:** the drawn set is set by the instrument's limiting magnitude and by
  **1.07 Mpx** (`CLAUSE_MPX`, held by `tools/check-pixel-budget.mjs`). A star occupying ≥1 px with
  margin gives an order of **10⁴–10⁵ drawn objects per frame**, whatever the catalogue holds.
- **Therefore:** going 4,000 → 8,000 ly adds **reach**, not frame cost. The cost of reach is disk, RAM
  residency, and download time — all capped and all measurable.
- **Dust is not optional.** Extinction in the galactic plane is ≈1 mag kpc⁻¹ in V, so the plane is
  largely opaque: what you see of the far side is what the dust permits. `VISION.md` §5.6 already plans
  a 3D extinction map; it is the mechanism that keeps "unknown" honest at distance.

---

## 5. Surfaces: three bands, and the rule that keeps synthesis honest

Industry fakes water and gets away with it because the *invariant* survives the fake. The same standard
applies here, stated as a law:

> **Synthesis may refine appearance. It may never refine state. And it must be separable from state by
> one toggle.**

| Band | What it is | Source | May the player act inside it? |
| --- | --- | --- | --- |
| **L0 — measured** | real elevation / reflectance rasters | SRTM 30 m (Earth); MOLA 463 m/px global (Mars); LROC NAC ≈0.5 m/px and HiRISE ≈0.25–0.5 m/px — **targeted only, ≈2 % of Mars** | **yes** — this is the only band the hand may touch |
| **L1 — derived** | resampling, interpolation, slope from L0 | `Derived{method}`, with a stated bound | yes, at the honesty L1 carries |
| **L2 — synthesised** | sub-band detail below L0's floor | **statistics measured on that body**: crater size–frequency distribution, slope histogram, albedo variance | **no** — horizon only |

L2 is not white noise. It is a statistical reconstruction parameterised by *that body's own measured*
distributions — which is what planetary scientists already do when they crater-date a surface. That is
what makes it defensible: a synthesised patch of Mars has Mars's grain, not generic grain.

Three enforcement rules:

1. **Interaction withdraws the lie.** A landing, a rover traverse, or a sample must be inside L0 or
   inside a declared L1 bound; otherwise the kernel **refuses and says the surface is not measured
   there**. Synthesis is for the horizon, never for the hand. (Same discipline as `Prov::Unknown`
   carrying `NaN` so arithmetic on it fails loudly.)
2. **The visor reveals the seam.** Visor down: continuous surface. Visor up: L2 fades out and the edge of
   what humanity has measured becomes visible. This is the visor's most important job and it is why the
   toggle exists (`GAME-DESIGN-BIBLE.md` §5.2, §13).
3. **If it cannot be switched off, it is not synthesis — it is a lie.** The gate (`check-surface.mjs`,
   §7) fails if a synthesised pixel has no provenance tag, or if an L2 patch is reachable from inside
   the interaction radius.

Two costs, both already doctrine: `GRAPHICS.md` requires **every procedural pattern to ship its
antiderivative** (so L2 filters without aliasing), and the renderer permits **no deferred passes** — so
L2 is evaluated analytically per pixel, which is precisely the ALU-for-bandwidth trade R3 encodes.

**Day/night is not faked.** The catalogue has measured rotation rates and the kernel has the real sun
direction; faked lighting would be a regression. **Fake texture; never ephemeris.**

---

## 5a. World revisions: the universe that keeps being corrected

**Design, not built. Nothing in this section exists in code, in data, or in a pack format. It is the
doctrine the surface bands (§5) grow into, and it is written down so the pipeline is designed to serve it
from the start — not retrofitted to it later.**

The thesis, in the user's words: **"the game whose world gets more true as science advances."**

Humanity keeps measuring things. SRTM, LOLA, MOLA, MESSENGER, HiRISE, New Horizons, Gaia DRn, the
lunar polar orbiters — every release is a patch the universe ships to us for free, and it is almost
always truer than the embodiment a game shipped last year. Helicity is designed to be **the game whose
build pipeline includes reality itself**: an L2 region becomes L0 the day humanity measures it, and the
act of playing a *newer life* is the way the player sees the difference.

### The rule that makes it deterministic: the pin, not the patch

Epoch pinning (`LIFE.md` §4) is the whole mechanism, and it refuses the two failure modes this idea
flirts with:

- **No "in real time" inside a life.** Appearance may be synthesized; state may not (§5/D9). A moon that
  rewrites its craters mid-campaign is the lie the whole surface doctrine exists to refuse. The world a
  Life remembers is the world as its epoch knew it — forever, bit-exact.
- **No silent world swap.** A saved bundle pins a manifest hash; opening it in 2031 reproduces the 2028
  world, not the 2031 one. Determinism is not a nice-to-have; it is the claim the Pareto ledger stands on.

What survives of the idea, and it survives as **the two trains**:

| train | tick | examples |
| --- | --- | --- |
| deep space | mission cadence — years, sometimes a decade | Gaia DR4/DR5; a new ephemeris; an orbiter's calibrated mosaic (LROC, HiRISE); a landed probe's targeted DEM |
| Earth | as-measured — annual-ish | glacier retreat, coastline change, landcover updates, urban growth, deforestation — measured on Landsat/Sentinel revisit, not on fiction |

**New Lives see the new universe; old Lives keep the one they were born under.** The same universe, the
freshest truth — and the seam of what is still unmeasured (§5) moves outward on every revision. A landing
forbidden in one revision (outside L0, or outside a declared L1 bound) can become legal in the next:
science literally unlocks the walk.

### Earth is the special case, and "real bones, fictional skin" is its architecture

Earth is the one body where *every square metre has a person on it who did not consent to being in anyone's
game*. And it evolves on a political lifetime, not a mission lifetime. The architecture splits by scale:

- **L0 — the bones (measured, public, mostly US government work):** terrain, coastline, bathymetry
  (GEBCO), landcover *statistics* (Landsat/MODIS classes, not photographs), glacier fronts — the things
  no privacy law protects because no privacy attaches to them.
- **L1 — the streets (derived, attributed):** street graph and building-footprint *statistics* from open
  data (e.g. OSM; its share-alike obligation is settled per revision, never assumed). Heights, roof
  types, setbacks, window rhythm — distributions, stamped into district priors.
- **L2 — the skin (synthetic, statistical):** every facade, awning, alley-prop and clutter function
  generated from those priors. **There is no photographic provenance chain anywhere in the pipeline** —
  a procedural facade cannot be someone's real house, because it never had a reference photograph in the
  first place. Google blurs houses because it ingests photographs; we never ingest photographs, so there
  is nothing to blur. This is the privacy solve at the architecture level, not the policy level.
- **Icons are opt-in, massing-level, and public:** e.g. the Eiffel's measured structure (public in the
  engineering-draw sense) as a silhouette, never as a photographic skin; Everest's SRTM shadow. An icon
  ships only when a public, licensable source exists for its *shape*, and even then it is geometry, not
  skin.
- **Interiors are always authored or statistical, never measured real** — the first room (§ the room) is a
  machiya *typology*, not a real address. The fiction quarantine is explicit: no real house is ever
  depicted from inside, because interiors are generated or painted by hand from priors.
- **Takedown protocol, structural:** every curated district is parameterised geometry; a jurisdiction, a
  community or a person who wants their region removed from the world can have it swapped out of a later
  revision without touching anyone's pinned save. A takedown is a content-pack decision, never an
  emergency.

### The Science Wire: revisions are authored, not ambushed

A world revision is delivered in-world as a newsstand/wire artefact — the release note *is the content*.
Example (illustrative, not real product ids):

> WORLD REVISION v2031.2 — Landsat-9: 4.1 % of the Volta Basin reclassified agriculture (was savanna).
> OSM delta 2028→2031: 1,204 new buildings, Gangnam block xxxxx. LOIRP: south polar LOLA seam closed.
> Clipper: Europa sub-resolution cells 214–291 upgraded L2→L0.  **Det Kappa: still unmeasured.**

The footer is the soul of the brand — it names what is *still not known*. Patch notes cite papers; the
release note's bibliography is the credits roll of the scientific process, and it is the cheapest press
this project will ever get ("the game that publishes science revisions, not weapon skins").

### What it costs, stated plainly

1. **A standing editorial function**, not a one-off: detect release → license re-read → re-derive L2
   priors → hash → manifest entry → revision note → ship. An ops newsroom, forever.
2. **Per-pack legal review forever** (`DATA-LICENSING.md` §5; the class gate re-runs). The indemnity
   question never migrates off ephemerides.
3. **Cadence honesty:** Earth will be seen changing more than any other body; neither it nor deep space
   will change often enough to re-light a room on demand. The marketing line is *lifetimes*, not
   telemetry.
4. **The risk is ours:** the moment a revision ships a "look" upgrade for an unmeasured body, the game
   is faking. Every pack cites a named mission and a named product id, or the gate refuses it (§5's
   enforcement, plus `R6`–`R8`).
5. **Nothing here is built.** Land until the Tier-0 backend, the surface bands, the visor, the manifest
   pipeline and `check-surface.mjs` all exist — this section is the reason those are designed the way
   they are.

## 6. What is not built, stated plainly

- **No catalogue ships.** There is no `data/` directory; the shipped binary has **zero stars**
  (`CLASSES.md` §4: only `body-constants` and `thermal-network` are `present`).
- **No ephemeris.** `deep-space-ephemeris` is `absent`; the Earth–Moon barycentre node in §2 is a
  placeholder until it arrives.
- **No frame graph.** `frames.rs` and `ecliptic.rs` are real; the *graph* that composes them, and the
  rebasing rule R1, are described here and not implemented.
- **No surface path at all.** §5 is a specification with no code behind it.
- **No world-revision pipeline.** §5a is a programme description: no pack format, no revision
  notice, no newsstand; nothing reads from or writes to a revision manifest.
- **`check-surface.mjs`, `check-scale.mjs`, `check-life.mjs` do not exist.** They are named in this
  document as deliverables, which by house rule 1 is what they are until they are tracked.
- **`frame-ladder.rs` DOES exist** (added 2026-12-03, `crates/helicity-astro/tests/`). Everything about
  *arithmetic* in §1 is now tested; everything about *streaming* in §3 is still paper.

---

## 7. The tests that would make this true

Each is a gate, and each must be **shown failing** before it is trusted (`BUILD-PLAN.md` §3).

| Test | Asserts | First expected failure |
| --- | --- | --- |
| `helicity-astro/tests/frame-ladder.rs` | a star at 4,000 ly and at 8,000 ly, transformed up and down the ladder, round-trips below **1 µas** | **BUILT 2026-12-03 — 6 tests, all passing.** It failed first, and on a real defect: §1's table was computed as value × 2⁻⁵² instead of the ulp, overstating every row by up to 38×. The corrected numbers are in §1. Measured: 8.192 km at 4,000 ly, 16.384 km at 8,000 ly, **angular resolution scale-invariant at 4.465×10⁻¹¹ as**, and the ratio of catalogue error to float error **1.13×10¹⁴**. One test is a negative control: an unrotated frame is wrong by degrees, 11 orders of magnitude above the tolerance |
| `tools/check-scale.mjs` | no origin-relative f64 beyond 2³³ m survives into an interaction frame; float error < catalogue error at every rung | today's page holds absolute scene coordinates for everything |
| `tools/check-surface.mjs` | every synthesised pixel carries a provenance tag; no L2 patch inside the interaction radius | no surface path exists, so it fails on absence first |
| `tools/check-life.mjs` | a Life bundle round-trips; a bundle containing GATED-derived rows is refused | see `docs/LIFE.md` |

The frame-ladder test is the one to write first: it is the only claim here that can be settled on this
machine, today, with the kernel that already exists.
