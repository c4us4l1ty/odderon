# Reference projects — what to take from each

> Companion to [`ART-DIRECTION.md`](ART-DIRECTION.md) §0 (the design
> philosophy and the KSA quality floor). This file records the projects the
> quality bar and ideas were drawn from, and — per the philosophy — which
> *combinations* they demonstrate that this codebase can reuse. Entries
> record what was verifiably observed; anything unverified is marked as
> such. Update entries as new ground is seen firsthand.

## Kitten Space Agency (RocketWerkz) — the floor

Space simulation (PC, 2025-11-14). What sets its look is not resolution:
**structured materials** — panel lines, seams, believable wear — answered
by **real specular**, on spacecraft surfaces that read as metal and
composite rather than painted noise. That is the material-response standard
this renderer is held to (the response-field pass in
[`ART-DIRECTION.md`](ART-DIRECTION.md) §9 was designed against it).
Transferable: material readability comes from *structure + response*, not
texture megabytes. (Observed via published screenshots and coverage;
not run here.)

## Ghost of Yōtei (Sucker Punch, PS5) — the stretch

The "living painting" look: a deliberately limited palette, dramatic light,
denoising, constant ambient motion; behind it, compute instancing/culling,
depth-aware clouds and volumetrics. It uses PSSR upscaling + ray-traced GI
— **not** DLSS 5 (DLSS 5 is NVIDIA's 3D-guided neural final-stage
renderer, RTX 50-only; it *generates* photoreal detail on an already
rendered frame and creates no art). The transferable strategy is the
seven-point list in [`ART-DIRECTION.md`](ART-DIRECTION.md): art-direction
discipline, parametric generators, procedural materials, detail in shaders,
lighting as the multiplier, a small post chain, cheap life. (Observed via
published coverage; not run here.)

## Project Atlas · Universe (PaulB7, HuggingFace Space) — data as placement

<https://huggingface.co/spaces/PaulB7/atlas-universe> — "Google Earth for
the universe": a continuous browser map from the rovers on Mars to the
cosmic microwave background. Visited firsthand (2026-12-03: landed on Mars
and walked the surface).

The design move worth stealing is stated on the page itself:

> **Real catalogs, not a texture: every star, planet and galaxy is placed
> from its measured position.**

What that means concretely (cited on the Space): NASA Exoplanet Archive
(6,417 exoplanets + 11,961 candidates), JPL Small-Body Database (56,385
asteroids incl. near-Earth/trojan/Kuiper), ATNF Pulsar Catalogue (3,625
pulsars, 41 black holes), SIMBAD, Harris (2010) clusters, McConnachie
(2012) dwarf galaxies (gas-rich and old), 2MASS redshift survey (43,564
galaxies), Planck (ESA) CMB, JPL Horizons ephemerides, NASA 3D Resources
(rover/lander models); surface operations at real sites (Perseverance,
Curiosity, Zhurong, InSight, Opportunity, Spirit, Pathfinder, Viking 1–2,
Phoenix) with cached spacecraft paths (Voyager, Pioneer, New Horizons,
Cassini, Juno, Parker Solar Probe). Delivery: a ~4.4 MB map of measured
data downloaded once and **cached in the browser**, so the next visit opens
at once.

Transferable, in the philosophy's terms — what new capability does the
combination unlock:

1. **A few MB of measured numbers beats a texture atlas**, for both
   fidelity and size. This is the §9 response-field move at catalogue
   scale: no picture of the universe is stored; placement *is* the data.
2. **One continuous scale hierarchy in one browser tab** — walking height
   on Mars through to the CMB with no scene cut. Same architectural shape
   this renderer already uses for its single pass, pointed at planetary
   scale.
3. **Generated/derived state cached client-side** — first visit computes
   (or downloads) once; after that it is instant and repeatable.

Honest limits of this record: the engine internals and terrain method are
unpublished (the Space's `/about` data page did not fetch), and the
firsthand part is the user's own walk — material quality at the surface is
not verified here. If surface rendering technique becomes relevant, record
what the walk actually shows.

## cosmos (MatthewJBarnett/cosmos, GitHub) — scale hierarchy done right

<https://github.com/MatthewJBarnett/cosmos> — a 1:1-scale universe in
WebGL2, zero dependencies, no build step: from 1.7 m above a surface to
intergalactic space with no loading screen. Two combinations worth noting:

* **Double precision where it matters, relative rendering everywhere
  else**: camera position kept at three levels (Mpc / parsec / metres) in
  float64, everything drawn relative to the camera in float32 — the
  existing-hardware answer to float depth destruction at cosmic scale.
* **Real maps where they exist, procedural detail *below* data
  resolution**: Blue Marble/ETOPO, LROC/LOLA, Viking/MOLA mosaics at their
  real ~10 km/px, then procedural fill (forest and fields, rock on steep
  slopes, snow line, ridges) under the map's floor. Data and generator are
  one material, not alternatives.

(Plus physical brightness + auto exposure, so a sunlit planet hides the
stars — the same "light is the measurement" discipline as
[`ART-DIRECTION.md`](ART-DIRECTION.md) §4. Observed from the repository's
own frames and README; not run here.)

## SurceBeats/Atlas (GitHub) — nothing stored

<https://github.com/SurceBeats/Atlas> — a procedural universe from a single
seed (Three.js front end): galaxies, systems, planets, surfaces generated
on demand, deterministic from the seed; LOD streams billions of systems
(a galaxy is a glow far away, individual stars up close); per-planet-type
GLSL surfaces with single-scattering atmospheres (limbs glow, sunsets
redden at the terminator). The transferable line: **"Nothing is stored…
everything and nothing exists until you look at it, and it is always the
same when you come back"** — determinism as the capability that makes
procedural content shareable (links, P2P multiverses). The same
determinism this renderer now enforces by rule
([`ART-DIRECTION.md`](ART-DIRECTION.md) §9: pure per-pixel response,
bit-exact across draw routes).
