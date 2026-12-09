# Helicity — the kernel of laws

**Status: binding design, opened 2026-12-09 (D12). Specifies the physics the whole game stands on, and
the estimation policy for everything the universe has not yet told us.** This document is the answer to
the review question *"how do you plan to simulate the whole universe — with absolute visual, mathematical
and scientific precision?"* The answer is: **nobody does; we simulate a closed kernel exactly, and we label
everything else with the provenance it actually has.** House rule 5 applies: this is a design, not a claim
of implementation. `LAWS.md` sequences design before code, exactly as D11 does for the data pipeline.

Authority: `DECISIONS.md` D12. Where this disagrees with `IMPORTANT-1.md` on *precision*, D12 won;
where it agrees on *teaching real physics,* this document is in service of it.

---

## 1. The thesis, and the three refusals inside it

The user's words that opened the question:

> "We've to write the periodic table of elements paired with the laws of physics to get a genuinely
> combinatorial … For things we've not discovered — we'd estimate it. The game advances as science
> advances."

Which decomposes into three claims, each of which must be decided, not absorbed:

1. **"Absolute visual/mathematical/scientific precision."** *Refused.* It does not exist for any
   artifact, at any budget, anywhere — Google Earth included. The achievable contract is four
   properties, in order:
   - **Conservation laws hold exactly in-engine.** Energy, momentum, angular momentum, element and
     charge balance close to rounding error at every subsystem boundary, every tick, every frame.
   - **Every communicated fact carries provenance.** The `Prov` type already encodes
     `Measured{σ} | Defined | Derived{method} | Assumed{basis} | Unknown`; a fact without one of
     these labels does not exist in the game.
   - **Everything is labelled measured / derived / estimated / not-known**, and the label is visible in
     the fiction (the visor), not only in a manifest.
   - **The world gets truer on the science revision cadence** (D11 — the Science Wire), never by
     mid-playstate rewriting.
2. **"Write the periodic table paired with the laws of physics."** *Adopted, with one substitution.*
   The periodic table is data, and data is real and useful; but a wall chart does not compose. The
   load-bearing substitution: **we never enumerate reactions — we solve for equilibrium at runtime from
   thermodynamic data** (the NASA CEA method, already named in `CREDIBILITY.md` and classified `OPEN`
   in `src/classes.json` as `thermo-cea`). Enumeration explodes; Gibbs minimisation does not.
3. **"For things we've not discovered, we'd estimate it."** *Adopted, with a hard wall.* Estimates are
   permitted only as **visible, labelled, revision-pinned** quantities. The invisible guess is
   forbidden — the build already refuses it (the Moon's `J2` and the Sun's oblateness are `NotKnown`
   with recorded reasons, not estimates, because a wrong guess there is load-bearing and silent). An
   accepted guess is an `Assumed{basis}` with the basis written down; everything else the universe has
   not told us stays `Unknown`, and `NaN` arithmetic fails loudly rather than plausibly.

**What "the game advances as science advances" means mechanically** — it is already D11's decision
and this document changes none of it: pinned data revisions; replay bit-exact for the pinned revision;
the Science Wire announces what changed and what is still unmeasured; L2 approximations become L0
truths as missions measure them; the visor shows the seam. D12 adds the *physics* half of the same
promise: when the papers change, the laws' inputs (tables, coefficients) are what get revised — the
laws themselves are not negotiable between revisions.

---

## 2. The kernel — six layers, closed, each with its refusal

A layer exists if some player-meaningful system needs it. Nothing else is physics. Every layer lists
what it guarantees and what it *refuses*, and the refusal is part of the spec — an engine that does
less, silently, is a lie; an engine that refuses, loudly, is a world.

### LAW-1 — Conservation core (never a layer; the substrate)

Guarantees, exact to rounding:
- **Energy** (mechanical, thermal, chemical, electrical, radiant — one ledger),
- **Linear and angular momentum** (every contact, detent, thrust, and reaction wheel),
- **Element and charge balance** (reaction networks conserve atoms; species never appear from nowhere).

Refusal: any subsystem that "just works" without closing its balance — a failure cascades that leaks
energy, a combustion that gains atoms — is a defect, not a convenience. This layer is why the game can
promise transferable real-world intuition at all.

### LAW-2 — Gravity, point-mass first, corrections as additive refinements

Guarantees:
- Universal inverse-square on spherical bodies (two-body closed forms, universal-variable propagation,
  the `Kepler` path already implemented and validated — see `BUILD-PLAN.md` §4b and
  `tests/edge-cases.rs`).
- Zonal harmonics `J2` (secular theory, validated against the ISS class) and the full `J2/J3/J4`
  potential through Dormand–Prince 5(4) for the rendezvous case (done, self-consistent < 50 m / 7 days
  at LEO).
- Post-Newtonian corrections as **additive secular terms on the Newtonian elements**, never as a
  modified propagator (Schwarzschild periapsis advance implemented; Mercury reproduced at 43.0″/c < 1%).
- Special-relativistic layers for interstellar flight: `γ`, time dilation, Doppler, relativistic
  momentum and rocket equation — correction factors on LAW-1 quantities, applied at the SR ceiling.

Refusals (documented, not silent): frame-dragging (Lense–Thirring, ~1000× smaller than Schwarzschild
at Mercury); full GR geodesic integration; `N`-body per-particle gravity for planets' interiors;
UT1 (measured, not defined — the module cannot point a telescope and says so); UTC beyond the IERS
announcement horizon (leap seconds after 2026-12-31 are a typed refusal, not a guess).

### LAW-3 — Equilibrium chemistry (the combinatorial engine)

Guarantees:
- **Elements as tables, with provenance:** `Z`, standard atomic weight, electron configuration, common
  oxidation states, Pauling electronegativity. ~118 rows of data; licence: public-domain atomic masses
  (IUPAC publishes tables; redistributability to be pinned per class list before shipping).
- **Thermodynamics as tables:** `ΔGf°(T)`, `ΔHf°(T)`, `Sp°(T)`, cp polynomials — Gordon & McBride
  (NASA CEA) coefficients, already classified `OPEN` (`thermo-cea`, state `absent` — the first data
  task this document authorises).
- **Equilibrium solved, not scripted:** a Gibbs free-energy minimisation over the system's species
  yields the actual composition of a chamber at `(P, T, feed)`. No reaction list, no "rocket fuel A +
  oxidiser B = magic Isp 340". The player's novel architecture (an Antimatter-catalyzed anything) is
  calculated from the same tables plus the rates they supply.
- **Transport properties as tables:** viscosity, thermal conductivity, Prandtl, conductivity — same
  provenance rule.

Refusals: enumerating reactions (there are ~10²⁰ organic-valid combinations; none of them are
in boxes); excited-state/quantum fidelity for bulk propulsion (catalysis and kinetics stay empirical
and labelled `Assumed{basis}` with the basis); nucleosynthesis (the star's interior is someone else's
universe — we render its *surface*, not its furnace); phase-change kinetics beyond lumped-correlation
accuracy (see LAW-5).

### LAW-4 — Materials and failure (the layer that makes invention calculable)

Guarantees:
- **Structural properties as tables:** yield/ultimate strength, stiffness, density, melting/softening,
  thermal conductivity, specific heat, fatigue (S–N where published), fracture toughness, ablative
  mass loss rate.
- **Explicit failure criteria**, each a named inequality evaluated when stresses/temps are computed:
  yield, buckling (Euler/Johnson with end fixity), creep rupture, spalling/thermal shock (\(\Delta T\)
  limits), ablation burn-through, hydrogen embrittlement flags.
- **The inventory is the invention system** (`IMPORTANT-1.md` §1, the open-ended propulsion architectures):
  a player who invents something the tables cannot decide gets `Unknown`, honestly — never a score
  "85/100 novel technology".

Refusals: simulating crystal structures; FEA at this price point (lumped/section-property models only);
manufacturing tolerance as a distribution (a single worst-case + margins rule, documented); material
*discovery* (a real project, not a game feature — the database is literature, updated per revision).

### LAW-5 — Lumped thermal and fluids (the layer the room already uses)

Guarantees:
- **One energy-balance integrator** (nodes + conductances + capacitances) — already built as
  `helicity-astro::thermal` and measured live in the room's AC (`room_cooling_w`, the breaker read-out).
- **Correlations as published, coefficients pinned:** conduction/convection/radiation terms;
  Copeland/ASHRAE heat-pump COP correlation for the compressor (already in the kernel, classified
  OPEN, `PUBLIC-DOMAIN-PHYSICS`); Stefan–Boltzmann by SI definition.
- **Fluids one-dimensional:** 1-D cryogenic network (chilldown, boil-off, cavitation thresholds) for
  the pad/fill loop — the Block 2 failure mode depends on it.

Refusals: CFD; two-phase flow beyond 1-D correlations; acoustics as a solved field (the *silence* rules
are an art-direction decision, `PERFORMANCE.md` I3, not a fluid solve).

### LAW-6 — Radiation and EM, in the narrow band the mission needs

Guarantees:
- **Link budgets** (free-space path loss, antenna gains, noise temperature, coding loss) — the
  light-cone ledger in the orbital session is already kernel-owned and gated.
- **Inverse-square spreading & Beer–Lambert absorption** for light transport; the art sun's cookies
  are paint, not physics — the *instruments'* photometry (flux, magnitude) is physics.
- **Atmospheric opacity by column density** (US Standard Atmosphere 1976, classed OPEN, `absent` —
  feeds both the telescope and the radiative sky colour).

Refusals: Maxwell's equations solved; EM effects on electronics beyond dose/latch-up flags with
published cross-sections; atmospheric scattering beyond (optically thick surface) × (thin surface)
composites — the sky is a lookup, the instrument is the model.

**Everything else is a model, and labelled as one:** geology (isostatic histories, albedo maps),
biology (closed-loop mass balances + population models), economy (§12.1 contract price model + fold),
sociology/sentience (the protégé's noticing rule) — all kernel folds of recorded inputs, all listed as
`Derived`/`Assumed` with basis, all recomputable from the verified replay. None of them get to
contradict LAW-1.

---

## 3. The truthfulness bands (one notation, one place)

| Band | Meaning in the visor | In the manifest | Numerics |
| --- | --- | --- | --- |
| **Measured** | the number as published, σ shown | `Measured{sigma}` | exact literal |
| **Defined** | by SI/IAU definition | `Defined` | exact rational |
| **Derived** | computed from measured inputs, method shown | `Derived{method}` | kernel function |
| **Assumed** | an estimate, the *basis* shown, e.g. "Copeland COP at 75 % second-law efficiency" | `Assumed{basis}` | pinned literal |
| **Unknown** | the universe hasn't told us | `Unknown` | `NaN` — arithmetic fails loudly |

Rules:
- The bands are the `Prov` type the kernel already carries (`provenance.rs`); this document does not
  create a second notation. The Eidos visor renders the band; nothing else may render certainty.
- An `Assumed` must carry the basis string; an estimate without its basis is not shippable. D11's
  Science Wire is the only channel through which bands change inside a pinned revision.
- Revisions may promote `Assumed → Derived → Measured`. They must **never** change a `Defined`.
- Saves pin the revision (D11): a `Measured` from revision N and the same measurement re-derived in
  revision N+1 are both legal to encounter; replays never see a different universe mid-run.

---

## 4. What this buys, and what it costs, stated before any code

**Buys:** every engine architecture a player can invent is a function of tables the repo can ship;
every number on screen is labelled; the universe's indifference is a *mechanic* (you estimate, you
fly, the sky tells you something else tomorrow, and the game changed its mind with evidence); the
"advance as science advances" promise becomes replay-safe by construction.

**Costs, plainly (none waived):**
- A permanent data pipeline and newsroom (D11 already priced this), plus a **thermo/materials/atmosphere
  acquisition programme** — reading NASA/IUPAC publications, classing them (`OPEN`/`GATED`), attribution.
  The CEA coefficients alone are thousands of species-rows; acquisition is measured in person-months.
- `thermo-cea`, `atmosphere-1976`, and a materials class do not exist yet → **zero chemistry code may
  be claimed until at least `thermo-cea` ships.** Engines remain scripted-performance fiction until it does.
- The bands are only honest if the UI renders them; a `Prov` that never reaches the player is a
  code-review artefact, not a feature.
- Two of the layers' second-order terms (frame-dragging, GR propagation) are refused, *forever*, not
  deferred — this document is where that refusal is written down.

**Order of work (design-before-code, both entries):**
1. `thermo-cea` acquisition + classing (D11/D12 authorise the data task; no code).
2. LAW-3 equilibrium solver against CEA reference cases (the existing `CREDIBILITY.md` chemistry rows).
3. LAW-4 materials tables + failure criteria for the engine screen (the first place invention becomes
   calculable).
4. LAW-5 1-D cryo network (unblocks the Block 2 fill/chill failure mode).
5. LAW-6 atmosphere table (telescope + sky colour for the first star field).
6. The star Survey backend (D11 deep-space train) — *then* LAW-2's outer reaches are real.

**Explicitly not in scope, ever:** enumerating reactions; quantum chemistry; geodesic GR; per-particle
N-body at planetary scale; Earth house-level truth; photograph provenance anywhere; a "scientific
accuracy" marketing claim stronger than the bands (`CREDIBILITY.md` §1 rung honesty applies).

---

## 5. The one-sentence version

**Five layers of closed physics, every quantity labelled by how the universe was convinced of it, and
a world that gets truer every time a telescope lands — never faster than the telescope.**
