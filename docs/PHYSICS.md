# Physics — the plan

> **Status: plan, opened 2026-12-13.** No simulation code is written against it yet. It replaces the first
> draft of this document, which was narrow in a specific and instructive way — §2 names it. `LAWS.md` is
> amended by §4, declared, not contradicted.

---

## 0. The room is deleted

`web/index.html`, its furniture, window, street, glazing bars, sudare, light shaft, 57 painted material
branches, `src/scene.json`, the floor-region compiler, the two benchmark pages, the radiance prototype, and
seventy-odd tools that existed to assert things about that page: gone, in one commit, 2026-12-13. Recoverable
from history; not returning in that form. CI went from 1,191 lines to 245 and it no longer lies about what it
checks. The page that remains renders nothing and says so.

The reason is not that the room looked bad. It is that the room was the wrong **shape** of world, and so was
my plan for the physics. Both are the same error, which is why they went in the same turn.

---

## 1. The principle, stated once

> **One state. Many readings.**

That sentence is already this project's art principle — a shared detail field that surfaces *read*, rather than
a thousand author-placed strokes. It is also, word for word, how physics works: there is one state of the
world, and temperature, colour, rigidity, orbital period, flame colour and neutrino flux are all *readings of
it*. The art plan had the principle and lost it in the mechanism; my physics plan had the mechanism and lost
the principle. This document is the principle applied to everything.

Concretely: **a player-visible number is a reading of the state, or it does not exist.** No painted constants.
No "this material is oak so it looks like oak". No colour chosen because the previous build looked right.

---

## 2. What the first draft got wrong (named, because the error repeats)

I wrote: ten domains, ~1,500 lines each, a data row per nuclide, isotope, element, material. Every clause of
that is the `id ==` branch problem at a bigger scale:

| the draft said | why it is the same mistake as 57 material branches |
|---|---|
| eight **domain modules** | one bespoke solver per phenomenon. Ten phenomena, ten implementations, ten places to grow |
| **a data row per nuclide / material** | behaviour stored per entity. A new material needs an author, so cost is O(content) again |
| integration on the **sim tick, not the frame** | a cache that says *physics happened earlier*. That is a texture pretending to be a cause |
| **118 elements is a CSV** | true only if the row is a *measurement*. The moment a row holds "how it behaves", it is paint |

The corrected rule, and it is one line:

> **Code holds laws. Data holds measurements. Behaviour is never data, and no entity owns a law.**

A nuclear mass is a measurement — the universe does not publish it in closed form. Hundreds of those rows are
free. A material's appearance is *behaviour*, so it can never be a row: it has to be computed from composition
and structure by a law that already exists for every other material.

---

## 3. Three primitives (the whole engine)

### 3.1 The state

One partitioned state vector, bands from nuclear to astrophysical. Every value carries its provenance
(`Prov`: `Measured{σ}` / `Defined` / `Derived{method}` / `Assumed{basis}` / `Unknown`) — the type already
exists and `NaN` already fails loudly. The state is sparse per band, and **only one clock** drives all of it
(§6).

### 3.2 Laws, declared

A law is a declared term: what it changes, in which band, over what validity range, from which reference, at
which tier. The integrator is one stack (adaptive; symplectic where the law is Hamiltonian — the existing
Dormand–Prince 5(4) is the seed of it). Laws are ~dozen, not ~dozen per domain:

| law | moves | validity | tier |
|---|---|---|---|
| gravity (Newton + J2–J4 + PPN + Kerr where it matters) | momentum, position | from metres to Mpc | T1 |
| radiation transport (Beer–Lambert, view factors) | energy | bulk media | T1 |
| equation of state (ideal gas → degenerate where relevant) | T, P, ρ | banded | T1 |
| nuclear network (REACLIB rates, Q-values, decays) | nucleon number, energy | ≤ Fe-burning and beyond, cached by regime | T1 |
| equilibrium chemistry (Gibbs minimisation, CEA) | element inventory, energy | gas/solid, 200–6000 K | T1 |
| level populations (Boltzmann/Saha) | emitted/absorbed spectrum | atomic lines | T1 |
| dielectric response (from composition and density) | reflectance, transmission, n, k | optical | T1 |
| conduction/convection (lumped) | energy | continua | T1/L2 |
| elasticity and failure | strain, fracture | solids | T1 |
| kinetics | species over time | away from equilibrium | T1/T2 |
| Kirchhoff/Planck emission | radiance | all | T1 |

Adding a phenomenon = adding a law with a validity domain. Adding a *thing* (a planet, an isotope, a metal) =
adding measurements and zero laws. That is the O(1)-in-content property the art plan demanded — applied to
physics, where it is not a stylistic preference but the actual structure of the subject.

### 3.3 The ledger

Five books: **energy, momentum (incl. angular), charge, nucleon number, entropy production ≥ 0**. Every law
declares which entries it moves; the ledger is checked every step, in f64, to rounding. This is `LAW-1`
promoted from a rule to the enforcement mechanism: a law that invents energy fails a gate rather than a review,
and a new phenomenon cannot be added without saying what it does to the books.

**This is the load-bearing structure.** Domains stop being modules and become bands of one state, coupled
through conservation. A star's fusion, a planet's warmth and a room's temperature are three readings of one
ledger — which is why the coupling cannot silently invent a factor of two between them.

---

## 4. Verified versus unverified — the tier rule

You drew this line and it is now structural. Every law and every reading is tagged:

- **T1 — measured.** The value has been measured, and we match the measurement within its stated uncertainty.
  Time dilation: Hafele–Keating flew caesium clocks and found the predicted ~10⁻¹³; GPS clocks run 38 µs/day
  fast and the system corrects them; Gravity Probe A, Pound–Rebka. Gravitational waves: GW150914 matched a
  GR waveform template. The Standard Model Lagrangian: tested to ~10⁻¹⁰ in g−2, and it is an *effective* theory
  with a declared domain, which is exactly the honesty this document wants.
- **T2 — derived, untested.** Follows deductively from T1 laws, but no experiment isolates it: Kerr
  frame-dragging, a black hole's shadow geometry, the solar neutrino spectrum below the current thresholds.
  Allowed in the world **as a consequence**, never as a mechanism we tuned to: the player may compute it, and
  it carries the label.
- **T3 — speculative.** No experimental anchor: quantum gravity, holography, string vacua, the microscopic
  origin of Λ. **Never touches mechanics.** It exists only as content a player reads — visibly marked as what
  nobody knows yet — which is the in-universe version of a science wire, not a physics engine.

One refinement to your example, because precision here is the whole point: de Sitter space is an exact
solution of Einstein's equations with Λ > 0, and Λ is *measured* (Planck 2018) — that geometry is T1 as
geometry. What is T3 is the claim that the geometry is a **hologram**. The tier is a property of a sentence,
not of a word.

---

## 5. The metric: closure

The global "KL → 0" is replaced by one number that can actually be evaluated, and it is the same number for
every band:

> **Closure = the fraction of observable classes in which a measurement made *inside the world* reproduces the
> published measurement, within its uncertainty.**

Per observable it is still a divergence (Gaussian KL where only moments are published), and the CI gate is
unchanged in spirit: closure must not fall between revisions. What changes is the *instrument*: the reference
is now reachable by the player. Put a bolometer at 1 AU: 1361 W/m². Point a spectrometer at a sodium lamp:
589.0 and 589.6 nm. Weigh a litre of water: 998 g at 20 °C. Watch a clock at orbital altitude: 38 µs/day.

Where a reference is weaker than a declared uncertainty ceiling, it is reported **weak**, never as agreement.

---

## 6. One clock

The draft's "sim tick, not the frame" is retired. There is one time, and the frame *reads* it. Bands integrate
at different step sizes because they have different stiffest timescales — that is a solver property, not a
pipeline where physics is finished before rendering starts. The rule that makes this honest:

> **No cached number may enter a pixel unless it carries the state and time it was read from.**

A star's luminosity curve, an orbital ephemeris, a thermal solution: all cacheable, none anonymous. If the
frame cannot trace a pixel to a state, the pixel is not a reading, and it does not ship.

---

## 7. Build order — each milestone ends with something a player can falsify

**M0 — ledger and one law.** State, ledger, propagator, gravity. Gate: the existing orbital and determinism
suites keep passing, now as readings; energy and momentum close to rounding over a full period.

**M1 — the star.** Composition and mass in; nuclear network out; luminosity, T_eff, spectrum, neutrino fluxes.
Gate: L☉ = 3.828×10²⁶ W within standard-solar-model error; pp/⁷Be/⁸B neutrino fluxes within published
uncertainty; and the *player's* bolometer at 1 AU reads 1361 W/m². This is the milestone where light stops
being a colour.

**M2 — the sky.** A radiance field from a 3-D catalogue: positions, magnitudes, spectra. Constellations are a
consequence of where you stand. Gate: measured positions match the catalogue within arcsec, magnitudes within
0.1 mag, and the same field seen from another planet reproduces that planet's published sky.

**M3 — the surface.** A boundary shell with thermal mass: irradiance in, temperature out, Planck out, hence a
room. Gate: a surface's steady temperature closes with its measured albedo and insolation; the room's warmth is
a reading, not a light rig.

**M4 — materials.** Composition and structure → dielectric response → appearance. Gate: a material's measured
refractive index is recoverable **from the rendered image**, within its stated tolerance. That is the deepest
gate in the document: the picture must be invertible, because an invertible picture is a measurement.

**M5 — instruments.** Player-run metrology: g, spectra, melting points, chemistry, clocks in orbit. Gate:
closure published as a table, every row a measurement someone can repeat.

The room returns at M3–M4, which is why art waits: rebuilding it before then would rebuild it as paint.

---

## 8. Size, counted the way it should be

Not lines per domain. **Twelve laws, five books, six readings, one integrator.** Rough core: laws ~150 lines
each (~1,800), state and ledger and propagator (~1,200), readings (~1,200), instruments (~800) — call it
**~5,000 lines** for a world whose content is thousands of measurement rows at zero marginal code. My first
draft came to the same order *and grew with every new thing in the universe*; this one does not.

The test of the shape: **adding a planet is a data row and a position. Adding a phenomenon is one law and a
ledger declaration. Neither is a new subsystem.**

---

## 9. Gates (CI, in the order they catch mistakes)

1. **Ledger closure** every step, in f64, to rounding.
2. **Closure table** (§5): a regression fails the build; weak references are labelled weak.
3. **Tier check**: a T3 value inside a mechanical path is a build error. Mechanical, like `kernel-policy.sh`.
4. **Provenance**: no unlabelled constant, no NaN that reads as plausible.
5. **Invertibility** (from M4): a rendered pixel must invert to its quantity.
6. **Determinism**: unchanged, and now load-bearing for auditing every reading.

---

## 10. Refusals, stated once

No in-engine quantum gravity, and no invented stand-in. No holographic or string-derived mechanics. No
per-entity behaviour tables. No anonymous caches. No shader constant that stands in for a measured quantity.
No claim that the world is *exactly* the universe: the claim is that every reading is a measurement-grade
trace, labelled with the theory and revision that produced it — and that the list of things we cannot yet
compute is visible rather than hidden.

---

## 11. What this does to the paused art plan

`HYPER-REALISM.md` survives as the **reading layer**: one detail field, five mechanisms, surfaces that respond
to light. It loses its material branches and its authored archetypes, because a surface's response is now a
dielectric function of its composition (§3.2) and its wear is a history of its state. The camera stays. The
paint goes.
