# Genesis — the minimum kit

> **Status: plan, 2026-12-13.** The answer to *"if you were God, what is the smallest set of ingredients, rules,
> mechanisms and initial conditions from which this universe emerges?"* It is the layer above
> [`PHYSICS.md`](PHYSICS.md): that document says how the world computes, this one says **what is allowed to be
> authored at all**. No code.

---

## 0. The claim, in one line

> **The universe is about thirty numbers, one action, one initial condition, and everything else is emergence.**

If that is true of the real universe — and §1 shows it is, at the level of counting — then it is the strongest
possible answer to the code-size problem, and the strongest possible test of honesty: **every number in the game
that is not in that kit must be either measured or computed, or it is a lie we wrote ourselves.**

---

## 1. The audit: what the real universe actually spends

| layer | authored content | count |
|---|---|---|
| stage | 3+1 dimensional spacetime, Lorentzian signature | 1 |
| principle | one action; extremise it | 1 |
| symmetry | gauge group SU(3)×SU(2)×U(1) | 1 |
| fields | 3 generations × (6 quarks, 3 charged leptons, 3 neutrinos), 8 gluons, W/Z, photon, Higgs | ~17 species |
| numbers | 19 minimal Standard Model parameters (3 gauge couplings, 9 fermion masses, 4 CKM, 2 Higgs, θ_QCD) | 19 |
| numbers | + 7 for Dirac neutrinos (3 masses, 3 PMNS angles, 1 phase); +2 if Majorana | 26–28 |
| numbers | + G, Λ, H₀, Ω_m, Ω_Λ, A_s, n_s | ~33 total |
| initial condition | hot, dense, almost uniform, almost flat, tiny nearly-scale-invariant perturbations, low entropy, baryon asymmetry ~6×10⁻¹⁰ | ~6 |
| rule | quantise; decohere at the macroscopic limit | 1 |

**That is the entire authored budget of the universe.** Everything else — every element, every molecule, every
star, every rock, every colour — is a *consequence*, and the count of authored things does not grow when the
world does.

The numbers themselves: Λ ≈ 1.1×10⁻⁵² m⁻², v = 246 GeV, m_H = 125.25 GeV, α_s(M_Z) ≈ 0.1179, θ_QCD < 10⁻¹⁰,
η_b ≈ 6.1×10⁻¹⁰, and so on — every one of them **measured, none derived**. That fact is the most important
sentence in physics and it is also this plan's licence: a universe cannot be authored beyond its constants,
because the real one wasn't.

### 1a. What this audit does *not* buy (added 2026-12-13, after the Hercules pass)

Three corrections, all of which change the plan rather than decorate it. Full audit in [`BLOCKS.md`](BLOCKS.md).

- **The 33 numbers are the kit, not the fidelity.** Nothing a player sees is computed directly from them: between
  a quark mass and a nuclear mass sits QCD. Most of the realism comes from **measured data layers** — reality's
  own answers, imported with source, revision and σ. A measured table is a cache of a computation we cannot
  perform; a behaviour table is a cache of somebody's intent. Only one of those is allowed.
- **Not every mechanism is derived.** Star formation efficiency, convection, turbulence, differentiation are
  closed with **declared parameters calibrated to published targets** (MESA calibrates its mixing length to the
  Sun). Those parameters join the kit and are published beside the constants, because an unpublished calibration
  is a fudge.
- **Energy does not close globally.** An expanding universe has no global time-translation symmetry, so no
  globally conserved energy: photons redshift. The books close in *local freely-falling frames*; expansion enters
  as a declared transport term. A ledger that hides this would fail its own first cosmological step.

---

## 2. The four layers, with authorship rules

Your four-layer split is the plan's structure. Each layer gets exactly one author, and the author is not always
us.

| layer | what it is | who provides it | rule |
|---|---|---|---|
| **1. Ingredients** | spacetime, fields, energy, matter | **us**, ~17 species | fixed count; never extended per content |
| **2. Rules** | the action, symmetries, conservation, ~30 constants | **us** | a constant we cannot measure is a constant we do not get to choose |
| **3. Mechanisms** | expansion, cooling, collapse, fusion, chemistry, selection, feedback | **computed** by the engine | a mechanism is a *consequence* of 1+2 + initial condition, never a scripted event |
| **4. Outcomes** | stars, planets, minerals, chemistry, life-shaped chemistry, civilisations | **nobody** | never authored, never placed, only enabled |

The design principle you have been enforcing, stated for a universe:

> **You do not create a star. You create a condition under which stars collapse. You do not create chemistry.
> You create a law whose solutions are chemistry. You do not create intelligence. You create a world in which
> intelligence is possible — and then you let the player be it.**

And the corollary that makes it falsifiable: **an outcome that fails to emerge is a bug in the kit, not a
missing asset.** If no stars form, the diagnosis is a missing mechanism (no cooling → no collapse), and the fix
is upstream. That discipline is what keeps the code from growing: you never patch an outcome.

---

## 3. Fundamental versus emergent — the sharp list

**Fundamental (authored, then measured for its constants):**
spacetime as a dynamical metric · one action · gauge symmetry · the field content · ~33 numbers · one initial
condition · quantisation.

**Emergent (computed, and therefore testable):**
geometry's response to matter (GR's equations are the ingredient; frame-dragging, lensing, orbit precession are
outputs) · thermodynamics and entropy · atoms and the periodic table · chemical bonding and reaction networks ·
phases of matter, minerals, materials · nucleation, turbulence cascades, structure formation · stars, fusion,
nucleosynthesis · planetary differentiation and atmospheres · spectra and colour · light propagation and
sky.

**Measured, not authored and not derived** — the honest third category, and the one that keeps the fantasy
true: nuclear masses, cross-sections, isotope abundances, decay half-lives, stellar catalogues, molecular
reference data. These come from QCD, turbulence, or biology, none of which is solvable at this budget. They
enter as `Measured{σ}` rows, and they are *targets*, never rules.

**Refused** (named, labelled, not faked): quantum gravity · the measurement problem · abiogenesis as a
mechanism · consciousness as a mechanism · why the constants have these values · why there is something rather
than nothing.

---

## 4. The mechanism ladder — how complexity actually develops

Authored once (layers 1–2), then a chain in which each rung is the *cause* of the next:

```
expansion → cooling → baryogenesis (measured, unexplained)
          → BBN (t ≈ 1 s)          : H, He, D, Li
          → recombination (t≈380 kyr): photons decouple, CMB, 2.7255 K
          → gravitational instability: ΔT/T ~ 1e-5 seeds structure
          → Jeans collapse (M_J ∝ T^{3/2} n^{-1/2}) → first stars
          → fusion → nucleosynthesis → 118 elements (measured nuclear numbers)
          → dust, planetesimals, planets → atmospheres, surfaces
          → chemistry (QED) → minerals, water, organic molecules
          → energy gradients + selection → the conditions for life
          → the player
```

Each arrow is a *test site*: the rung's output must match a published number, or the rung above it is
built on nothing.

---

## 5. The twenty questions, answered as design commitments

| # | question | layer | in the game | tier | the test that decides it |
|---|---|---|---|---|---|
| 1 | Why anything exists | — | **not answered**; one initial condition is posited, not justified | T3 | none possible — and the game says so |
| 2 | Smallest ingredient set | 1 | ~17 field species, one action | T1 | reproduces SM cross-sections and decays |
| 3 | Things, fields, information or relations | 1 | fields on a dynamical metric; relational/emergent space is *not* used | T1 / T3 | redshift, frame-dragging, GW speed = c |
| 4 | What are space and time | 1 | 3+1, metric is a field, not a container | T1 | GP-B frame-dragging 37.2±7.2 mas/yr; Pound–Rebka |
| 5 | Fundamental laws | 2 | one action; Noether gives conservation | T1 | ledger closure, to rounding, every step |
| 6 | Why these laws | — | **refused**; never explained, never justified in-world | T3 | — |
| 7 | Which constants must be specified | 2 | ~33, each pinned to CODATA/PDG/Planck with σ | T1 | closure to published uncertainty |
| 8 | Possible states of reality | 1 | ensembles and densities, never a 2^N state vector | T1 | decoherence statistics; no hidden full state |
| 9 | Initial conditions | init | hot, dense, flat, almost uniform, low entropy, η_b | T1 | CMB 2.7255 K; Ω_b h² = 0.02237 |
| 10 | Why time has a direction | 3 | **emergent from the low-entropy start**, not a flag in the code | T1 | reverse the dynamics: entropy must fall |
| 11 | Simple rules → complex structures | 3 | the ladder of §4 | T1 | each rung's published observable |
| 12 | Particles → atoms → chemistry | 3 | one electronic Hamiltonian + solver ladder | T1 | chemical accuracy 1 kcal/mol; generated periodic table |
| 13 | Stars, galaxies, planets | 3 | gravity + cooling + fusion; no placed objects | T1 | L☉; BBN abundances; Jeans mass; exoplanet statistics |
| 14 | Non-living → living | 3 | **conditions only**; abiogenesis is not implemented as a mechanism | T3 | the world provides CHNOPS, water, gradients, minerals |
| 15 | Evolution → complexity and intelligence | 3 | variation + inheritance + differential reproduction, on a **labelled model** substrate | T2/T3 | model stated as a model; no claim of real biology |
| 16 | Consciousness from physical processes | — | **refused**; NPC cognition is a model, and is labelled one | T3 | never claimed; the player is the intelligence |
| 17 | Information, memory, learning | 3 | memory is a physical state; Landauer cost is real; erasure costs kT ln2 | T1 | measured heat per bit; a demon cannot win |
| 18 | Cooperation, morality, societies | — | game design, explicitly **not** derived from physics | n/a | must never be presented as physics |
| 19 | Limits to what can be known | 3 | light cone, Bekenstein bound, uncertainty, horizons, undecidability | T1 | these are *content*: the world refuses to tell you |
| 20 | Can the universe understand itself | — | the premise; the player is that event | n/a | not simulated, inhabited |

Questions 14–18 are where a plan like this usually lies. The commitment is that they stay labelled: the world
enables life-shaped chemistry and the player's mind does the rest, and nothing in the engine claims to have
crossed a line we have not crossed.

---

## 6. The Planck length, honestly

"Down to the last Planck length" needs three answers, because it is three demands at once.

**First, there is no theory there.** Below ~10⁻³⁵ m the description is not known — quantum gravity has no
verified formulation. Naming a simulator that resolves it would be inventing physics, which this project has
spent three documents refusing.

**Second, most of it does not matter — and we can say why.** Renormalisation-group decoupling means high-energy
details wash out of low-energy observables: dimensionful corrections to gauge couplings and masses are
suppressed by powers of (E/M_Planck). That is why chemistry at 1 eV is predictable without knowing Planck
physics.

**Third, decoupling is not a free pass, and pretending otherwise would be the lie.** Two quantities refuse to
decouple: **scalar masses** (the hierarchy problem — the Higgs mass is quadratically sensitive to any heavy
state) and **the vacuum energy** (the cosmological constant, off by ~120 orders). So the honest position is
narrower than "Planck physics is irrelevant": it is irrelevant to *everything except the two numbers that are
already known to be unexplained*. And those two are handled the only honest way: **measured and labelled**.
Λ is measured at 1.1×10⁻⁵² m⁻²; m_H is measured at 125.25 GeV; *why* is T3 and stays T3.

**So "the last Planck length" is re-specified as:** every observable is pinned to a measured value with an
uncertainty, the domain boundary of each law is declared in the state, and the map ends where the theory ends —
with the edge drawn, not papered over. That is not a retreat from the demand; it is the only version of the
demand that cannot be faked.

---

## 7. The Hercules pass — the destructive rebuild, as a procedure

Every innovation gets dismantled before it is built. Five steps, recorded in the document, not in someone's
head:

1. **State the claim** as a number and an uncertainty.
2. **Build the cheapest fake that passes the obvious test.** (A constant colour passes "the room is warm".)
3. **Find the test that kills the fake.** (Three instruments, one surface — the fake has three answers.)
4. **Only then implement**, against the killing test first, the claim second.
5. **Record the fake and its killer** in the doc, so the next person cannot reintroduce it in a refactor.

This is why the plan's gates are adversarial rather than descriptive: the orphan scan, the tension test
(§8), and the three-instrument rule exist specifically to execute step 3.

---

## 8. The tensions must survive — the most lethal test in the plan

A model tuned to agree with everything is a fake, because the real universe does not agree with itself
everywhere. Three published disagreements, each of which the world must reproduce *as a disagreement*:

- **The lithium problem.** Standard BBN predicts ⁷Li/H ≈ 5.6×10⁻¹⁰; observation gives ≈1.6×10⁻¹⁰. If our BBN
  "fixes" lithium, it has been tuned and is worthless. It must land at the prediction *and* show the
  discrepancy.
- **The muon g−2** and the **Hubble tension**: the world must land on the same side of each as the published
  world does, not on a comfortable average.
- **Matter–antimatter asymmetry**: η_b ≈ 6.1×10⁻¹⁰ is *posited* in the initial condition and remains
  unexplained; the game must not pretend the SM explains it (it does not).

Agreement on the agreements and disagreement on the disagreements is the signature of a real model. That single
rule is worth more than any of the gates above.

---

## 9. Build order — the universe's own chronology, which is also the test order

**G0 — metrology and the kit.** Constants, units, one action, the ledger, the propagator. Gate: ledger closure;
the ~33 numbers reproduce to published σ.

**G1 — expansion and cooling.** T ∝ 1/a. Gate: CMB temperature 2.7255 K today from the initial condition.

**G2 — nucleosynthesis.** The four light abundances *and* the lithium discrepancy (§8).
Gate: Y_p = 0.2470, D/H = 2.44×10⁻⁵, ⁷Li = 5.6×10⁻¹⁰ predicted against 1.6×10⁻¹⁰ observed, N_eff = 3.044.

**G3 — the first atoms.** Recombination, the CMB as a blackbody with 10⁻⁵ anisotropies, hydrogen and helium
spectra generated from the Hamiltonian.

**G4 — gravity and structure.** Jeans mass, collapse, the existing orbital kernel as a reading.

**G5 — the star.** As `PHYSICS.md` M1: L☉, T_eff, pp/CNO neutrino fluxes.

**G6 — the atom and the table.** The generated periodic table; chemical accuracy on reaction energies.

**G7 — bulk matter and surfaces.** Allotropes, phases, optical response; the room returns here.

**G8 — instruments and the player.** Metrology as gameplay; the unknown as discovery.

Life and mind arrive not as simulated mechanisms but as the player: the universe producing, at last, a system
that can measure it.

---

## 10. Research ledger — what was checked this turn, and what must be checked before G2

**Verified now (sources in the PR body):** the ~19/26/33 parameter count and its composition; the Pyykkö result
that gold's colour is a 5d→Fermi edge at ~2.3 eV and that mercury's interatomic well is ~45 % of its
non-relativistic depth (so relativity is demonstrable, not asserted); the decoupling caveat (scalar masses and
vacuum energy do *not* decouple); BBN numbers and the lithium discrepancy (η₁₀ = 6.10, Y_p = 0.2470,
D/H ≈ 2.44×10⁻⁵, ⁷Li predicted ≈5.6×10⁻¹⁰ versus observed ≈1.6×10⁻¹⁰).

**Must be verified before G2 is coded** — not from memory, from sources: the nuclear reaction-rate library and
its uncertainty budget for the pp chain and BBN (REACLIB and its ⁷Be(n,p) rates are the known lithium lever);
the neutron lifetime tension (879.4 s vs 877.75 s); N_eff's precise SM value including finite-temperature QED;
the QCD equation of state used in BBN; and the Planck likelihood's exact parameter set at the revision we pin.

**Must be verified before G6 is coded:** basis-set convergence practice and the reference method for each
element band; relativistic effective core potentials for Z > 36; and the measured uncertainties of the
CCCBDB/NIST targets we intend to score against.

---

## 11. The budget, in one paragraph

Thirty-three numbers, one action, one initial condition, seventeen field species, five ledgers, twelve laws, one
solver stack, six readings — and a measurement corpus that grows forever at zero marginal code. The authored
content of the universe fits on a page. Everything a player can see, mine, burn, weigh, taste or put in a
telescope is either a solution of that page or a measurement someone published — and the gap between those two
categories is exactly the list of things humanity does not yet know, which the world renders as a labelled
unknown rather than as scenery.

The build order, the eleven flaws found in this document and their fixes, and the exact measurements each block
must reproduce against the real world: [`BLOCKS.md`](BLOCKS.md).
