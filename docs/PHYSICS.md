# Physics — the plan: from Planck scale to galaxies, with a measured divergence

> **Status: plan, opened 2026-12-13. No code.** It amends one refusal in [`LAWS.md`](LAWS.md) (LAW-3's "the
> star's interior is someone else's universe") and adds the metric that makes the whole ambition falsifiable.
> It does **not** claim what `LAWS.md` §1 already refused and refuses again here: absolute precision.

The brief, verbatim: *"that lighting should come from the sun undergoing nuclear fusion … the Kullback–Leibler
divergence between real physics and Helicity's physics must approach 0 … from the sub-atomic level (Planck
scale) — quantum mechanics to general relativity … 118 elements + laws of physics, dark energy, dark matter,
the four fundamental forces … quarks, neutrinos … don't just rely on your own knowledge."*

---

## 1. The demand, split into four claims — three of which are achievable

| # | Claim | Verdict |
|---|---|---|
| P1 | **The sun's light is produced by fusion**, at a rate derived from nuclear cross-sections — not a colour constant | **Achievable, with a falsifiable test.** §4 |
| P2 | **Every domain is computed from the best available theory and data**, with provenance | **Achievable.** §5, §6 |
| P3 | **D_KL(Helicity ‖ reality) → 0, globally** | **Not well-defined.** §2 — replaced with a per-observable metric that *is* |
| P4 | **Everything from the Planck scale up**, simulated | **Not achievable, and not by anyone.** §3 |

P3 and P4 are not refusals of ambition; they are the two places where the ambition, stated naively, would be a
lie that a player could catch. Both are replaced below with something stronger, because it is *measurable*.

### 1a. Amendments to `LAWS.md` — declared, with reasons

The brief overrides four refusals and one scope note. They are lifted here explicitly, because `LAWS.md` is
binding and a silent contradiction would be worse than either document alone.

| `LAWS.md` says | status now | why |
|---|---|---|
| LAW-3: "nucleosynthesis … we render its *surface*, not its furnace" | **LIFTED** — §4 | the brief's first example: the light must be fusion. It is now a testable source term |
| §4 "not in scope, ever: geodesic GR" | **LIFTED** for Schwarzschild/Kerr (Phase 5) | other planets and stargazing make PPN secular terms insufficient; Kerr is closed-form and cheap |
| §4 "not in scope, ever: quantum chemistry" | **LIFTED, offline only** (Phase 3) | molecules are now gameplay content; solved at build time into tables, so runtime cost is unchanged |
| §4 "not in scope, ever: per-particle N-body at planetary scale" | **STANDS** | nothing in the brief requires it, and it is unbounded cost |
| §4 "not in scope, ever: Earth house-level truth / photograph provenance" | **STANDS** | outside physics; `CREDIBILITY.md` §1 governs it |
| LAW-2 "frame-dragging refused forever" | **LIFTED** with Kerr (Phase 5) | frame-dragging is not an add-on to Kerr, it *is* Kerr's off-diagonal term; keeping the refusal while claiming Kerr would be incoherent |
| D12 "absolute precision is refused" | **STANDS, and is strengthened** | §2 does not restate it — it *measures* it, per observable, with a gate |

The one refusal that does not move is P4: no in-engine quantum gravity, and no invented replacement for it.

---

## 2. Making the divergence operational (this is the load-bearing section)

"You cannot manage what you cannot measure" applies hardest here, and D_KL against "real physics" has two
problems: real physics is **not fully known** (there is no quantum gravity — so there is no reference
distribution to diverge from at the Planck scale), and KL divergence needs **a common measurable space and a
reference distribution**, which "physics" is not.

So the metric is defined per **observable**, which is what physics itself does:

```
For each observable X in a domain:
  reference:  P_ref(X)  — a published distribution (measurement central value + uncertainty), from a
                          named dataset at a pinned revision;
  engine:     P_hel(X)  — our predictive distribution (analytic, or Monte Carlo with a fixed seed);
  divergence: D_KL(P_hel ‖ P_ref), estimated; if only a Gaussian is published, the KL between two
              Gaussians in closed form: log(σ_ref/σ_hel) + (σ_hel² + (μ_hel−μ_ref)²)/(2σ_ref²) − ½.
```

Three rules make it honest:

1. **A divergence is a gate, not a badge.** CI fails if any observable's D_KL *rises* between revisions. The
   plot of D_KL over the science-revision cadence (D11) is the game's actual claim: *the world gets truer*.
2. **Where reality is contested, we track a vector, not a scalar** — D_KL to *each* live model (e.g. ΛCDM vs
   modified gravity; WIMP vs axion dark matter), and the visor shows the spread. Claiming a single divergence to
   "truth" where physics has four candidate theories would be the exact dishonesty `LAWS.md` §1 forbids.
3. **Where no theory exists — quantum gravity, the measurement problem, dark energy's microscopic origin — the
   observable is not computed. It is `Unknown`, with the reason, and the game says so.** P4 dies here, and it
   is the only place it can honestly die. The thesis converts this from a hole into the design: the world's
   `Unknown`s are the list of what science has not yet finished.

**Refusal, stated once:** there is no D_KL to a theory that does not exist. Helicity can promise D_KL → 0 to
**the best published description of each observable in each regime**, and it will hold that promise with gates.

---

## 3. The scale ladder — what is computed, what is tabulated, what is refused

Physics is already built this way: effective theories with explicit domains and renormalisation between them.
We copy the structure, not just the equations. Each layer is a module behind one interface, fed by data with
provenance (`Prov`: `Measured{σ} | Defined | Derived | Assumed{basis} | Unknown`).

| layer | regime | computed in-engine | from data | refused (visibly) |
|---|---|---|---|---|
| **L0 metrology** | all | unit algebra, exact constants, SI-2019 definitions, error propagation | CODATA 2022 | — |
| **L1 particles** | ≲ 10⁻¹⁵ m | kinematics, decays by sampled branching ratios, annihilation thresholds | PDG (masses, widths, BRs, cross-sections) | solving QFT; hadronisation detail below PDG granularity |
| **L2 nuclei** | ~10⁻¹⁴ m | reaction networks, Q-value energy release, decay chains | REACLIB rates, ENDF/EXFOR cross-sections, NUBASE masses | lattice QCD; shell-model spectra |
| **L3 atoms/molecules** | ~10⁻¹⁰ m | small-molecule electronic structure where cheap; level populations, spectra | NIST ASD levels, partition functions, precomputed SCF results | real-time correlated *ab initio* for arbitrary molecules |
| **L4 chemistry** | bulk | Gibbs minimisation, kinetics, phase equilibria | NASA CEA polynomials, NIST thermochemistry | enumerating reactions (already refused, LAW-3) |
| **L5 materials** | bulk | lumped/section models, failure criteria | handbooks, MATWEB-class tables, S–N | FEA, crystal structure |
| **L6 continua** | bulk | 1-D fluids, thermal networks, radiation transport | correlations, US76 atmosphere | CFD, two-phase beyond 1-D, acoustics |
| **L7 gravity/astro** | ≥ planetary | ephemerides, n-body, PPN corrections, Schwarzschild/Kerr geodesics | JPL DE440/SPICE, IAU 2015, Gaia DR3 | full numerical relativity in-engine; quantum gravity |

The **coupling** between layers is the part that makes this a universe rather than eight toys: L2 drives L7's
stellar luminosity, which drives an L6 surface temperature, which drives L7's photometry, which is what the
player sees. Every coupling is a named arrow with its own error budget, and §2's metric is evaluated **on the
arrow**, not only inside a layer — a divergence that appears only after coupling is the one nobody finds.

---

## 4. The sun, concretely — the first falsifiable piece

This replaces LAW-3's refusal ("we render its surface, not its furnace") with a model that *is* the furnace,
at a fidelity that can be checked against published numbers.

**Model:** a standard solar model profile (radius, density, temperature, composition) as **data** — from a MESA
run or a published SSM (BP2004-class) — plus an in-engine nuclear reaction network over the pp chain and CNO
cycle using REACLIB's seven-parameter rate fits, energy release from mass defects (Q-values), and neutrino
production per branch.

**The claim is testable three ways, which is the point:**

| observable | reference | tolerance to pass |
|---|---|---|
| total luminosity `L☉` | 3.828×10²⁶ W (IAU 2015) | within published SSM error, ≲ 1 % |
| **pp / ⁷Be / ⁸B neutrino fluxes** | SNO + Borexino, per-flavour | within published uncertainties — this is the check that the *fusion* is real, not the surface colour |
| solar neutrino energy spectrum shape | SNO/Borexino | D_KL below a threshold set in Phase 1 |

If the light in the room comes from `L☉` computed this way, then the theorem "the light is released by H→He"
is not a texture note — it is the number that produced the pixel, and it can be wrong, and CI will say so.

*(Second-order honesty: the Sun's light reaching the tatami in the room shader still goes through the
renderer's own simplified transport. §4 governs the **source term**, L6/L7 govern the transport. The
divergence metric covers both, separately.)*

---

## 5. What we take from the open-source world (researched, with licences)

The rule that makes this legal and durable: **build-time oracles may be GPL; runtime may not.** Any code we
link must be permissive. Anything else is run offline to generate data or reference values, and cited.

| need | project | licence | how we use it |
|---|---|---|---|
| stellar structure, EOS, opacity, burning | **MESA** | LGPL-3.0 | **offline**: generate SSM profiles + track tables; never linked |
| thermonuclear rates | **JINA REACLIB** (~74.5 k rates, 7-parameter fits, ±5 %, versioned snapshots) | public data, cite | data file, revision-pinned |
| rate cross-checks | **NACRE II / STARLIB / BRUSLIB** | public, cite | oracle + uncertainty spread |
| nuclear cross-sections | **ENDF / EXFOR** (NNDC/IAEA) | public, cite | data |
| particle properties & decays | **PDG tables** via scikit-hep **`particle`** | BSD-3 | data; `particle` used offline to emit our tables |
| particle transport (oracle) | **Geant4** | custom Geant4 licence — *not* OSI/DFSG-free (patent clause) | offline oracle only; would be a licensing hazard if shipped |
| event generation (oracle) | **Pythia 8** | GPL-2.0 | offline oracle only |
| GR geodesics / ray tracing | **Gyoto** (Kerr, arbitrary 3+1 metrics) | GPL-3.0 | **reference oracle** for our own integrator; and the source of the Kerr test vectors |
| GR geodesics (linkable) | **EinsteinPy** | MIT | candidate to vendor for Kerr/Schwarzschild/KN |
| ephemerides, time, frames | **SPICE/DE440**, **ERFA/SOFA** | free / BSD-3 | runtime |
| cosmology parameters | **Planck 2018** (ΛCDM) | public, cite | data |
| chemistry equilibrium | **NASA CEA** polynomials, **Cantera** (BSD) | open / BSD | data / oracle |
| thermodynamics of fluids | **CoolProp** (MIT) | MIT | candidate to vendor |
| quantum chemistry (offline) | **PySCF** (BSD), **Psi4** (LGPL) | permissive / LGPL | offline table generation for gameplay molecules |
| neutron transport (offline) | **OpenMC** (MIT) | MIT | reactor/isotope oracles |

This is the part of the answer to "don't rely on your own knowledge": **we do not invent constants, rates or
profiles. We import them, pin the revision, and measure our divergence from them.**

---

## 6. Code shape — data-heavy, code-light (the LOC guarantee)

The art plan's rule holds here for the same reason: **content must not grow linearly with code.**

- One `Observable` record: value, uncertainty, `Prov`, dataset id, revision. One `Domain` module per layer:
  `step(state, dt) → state`, plus `observe(state) → [Observable]` used by the divergence harness.
- Physics enters as **tables**, not branches: REACLIB rates, ENDF sections, PDG rows, CODATA — parsed into
  fixed-layout binary at build time (no parsing at runtime, no per-frame allocation).
- Estimated budget: **~1,500 lines per domain** for the solver + ~0 for each new nuclide, isotope, element or
  material (a data row). 118 elements is a CSV, not 118 functions. Ten thousand molecules is a table.
- Determinism: one seeded RNG per domain boundary; stochastic physics is verified distributionally (D_KL on the
  sampled BRs), so a seed change must not move the metric.

---

## 7. Phases — each one falsifiable, in this order

**Phase 0 — the harness (this is the whole plan's foundation).** `observable.tsv` (name, value, σ, source,
revision), the closed-form Gaussian KL, a CI job that fails on regression, and the Science-Wire revision
machinery already specified by D11. Acceptance: the harness reports a D_KL for ≥ 20 observables we already
compute today (orbital elements, thermal network, unit constants), with sources cited.

**Phase 1 — the sun (P1).** SSM profile data + pp/CNO network + Q-values → `L☉` and neutrino fluxes.
Acceptance: §4's table. This is the first time the game's light is *derived*.

**Phase 2 — nuclei and chemistry.** REACLIB + ENDF + CEA in-engine; element/isotope tables with provenance;
reaction networks on a generic stiff ODE solver. Acceptance: decay chains and known cross-sections reproduce
published values; element balance exact (LAW-1). *This phase consumes `thermo-cea`, still `absent` in
`src/classes.json`, which `LAWS.md` §4 already names as the first data task — Phase 2 starts when that
acquisition lands, and not before. Phase 1 deliberately does not wait for it: a solar profile plus REACLIB
rates needs no CEA polynomials, so the brief's own example can be answered first.*

**Phase 3 — atoms and spectra.** NIST levels, partition functions, emission/absorption lines → the telescope
and the sky become measurable, not painted. Acceptance: known spectral line positions/ratios within line width.

**Phase 4 — particles.** PDG-driven decays and thresholds with sampled BRs; D_KL on decay distributions.
Acceptance: BRs reproduce PDG within binomial sampling error; seeds reproducible.

**Phase 5 — gravity proper.** Kerr geodesics (vendored MIT implementation, validated against Gyoto vectors),
PPN corrections promoted from additive secular terms to a full post-Newtonian propagator where the mission
needs it. Acceptance: Mercury 43.0″/cy and a Kerr shadow/ISCO test vector set.

**Phase 6 — cosmology and the contested set.** ΛCDM from Planck 2018, dark-matter model *vector* with spread
shown in the visor, and the `Unknown`s enumerated as first-class content.

**Phase 7 — the revision loop.** The Science Wire updates a dataset, the divergence plot moves, the visor tells
the player what changed. This is the thesis, made mechanical.

---

## 8. Honest cost, honest risk

- **Planck scale**: no in-engine simulation. Best available description, labelled; below it, `Unknown`.
- **Real-time cost**: L1/L2/L3 are *not* per-frame. Stellar and nuclear integration happens on the simulation
  tick (seconds to years), not the render tick; the coupling to the frame is a cached radiation field with
  provenance. This is the same discipline the thermal network already uses.
- **The risk that matters**: the divergence metric is only as good as the published uncertainties. Where a
  reference is a single measurement with 30 % error, a perfect engine and a lazy one both "pass". The harness
  therefore records σ and refuses to score an observable against a reference whose uncertainty exceeds a
  declared ceiling — a weak reference is reported as **weak**, not as agreement.
- **What cannot be promised**: that a player cannot find a regime where our closure is wrong. What can be
  promised: it will be labelled before they find it, and the label will name the theory and its revision.

---

## 9. The one thing this plan needs from the brief

Nothing in §1–§8 requires a decision except **order**. The art plan is now blocked behind Phase 1 at the
earliest and Phase 3 at the latest, because "photographic realism" needs light that is derived and surfaces
whose constants are real. If the intent is "physics is the foundation, art lands on top", the sequence above is
the answer and the next commit is Phase 0's harness plus the SSM data file.
