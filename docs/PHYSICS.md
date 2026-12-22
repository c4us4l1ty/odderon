# Physics — the plan

> **Status: plan, v3, 2026-12-13.** No simulation code is written against it. v2 deleted the room and named its
> own narrowness; v3 retracts the sentence that was still wrong and answers the demand that makes the rest
> structural: **chemistry is not a subsystem. Chemistry is applied QED, and the world must satisfy the QED.**

---

## 0. The room is deleted

`web/index.html`, its furniture, window, street, glazing bars, sudare, light shaft, 57 painted material
branches, `src/scene.json`, the floor-region compiler, the benchmark pages, the radiance prototype, and
seventy-odd tools whose entire subject was that page: gone in one commit. Recoverable from history; not
returning in that form. CI went 1,191 → 245 lines and stopped asserting things about a file that no longer
exists. The page that remains renders nothing, and says why.

The room did not look wrong. It was the wrong **shape** of world, and so was my plan for the physics. Both went
together because they were one error.

---

## 1. The principle, stated once

> **One state. Many readings.**

Temperature, colour, rigidity, orbital period, flame colour, electronegativity, neutrino flux: all readings of
one state. That is also, word for word, how physics works. The art plan had the principle and lost it in the
mechanism; my first physics plan had mechanisms and no principle.

> **A player-visible number is a reading of the state, or it does not exist.**

---

## 2. Three retractions, each of which changes the architecture

**2.1 "Eight domain modules, ~1,500 lines each."** One bespoke solver per phenomenon is the `id ==` branch
problem at a larger scale. Retracted: laws, not modules.

**2.2 "Integration on the sim tick, not the frame."** A cache that says *physics happened earlier* is a texture
pretending to be a cause. Retracted: one clock, and no anonymous cache (§7).

**2.3 "118 elements is a CSV."** Wrong, and the wrongness is the plan. An element is not a row of properties;
it is a **solution**. Valence, ionisation energy, electron affinity, electronegativity, radius, polarisability,
allotropy, and everything those imply about element-with-element combinations are *outputs* of one Hamiltonian
applied to Z protons and N electrons. Written as columns, they are 118 authored behaviours pretending to be
measurements — the same category error as "this material is oak so it looks like oak", one level down.

The only per-element data are **nuclear** numbers (masses, isotope abundances, half-lives), because they come
from QCD, which nobody can solve at this budget — and that is a measurement, not a rule. **Nuclear numbers are
measured. Chemical behaviour is computed.** That split is the whole of §4.

---

## 3. The primitives

The layer above this one — what may be *authored at all*, and why the authored content of a universe fits on a
page — is [`GENESIS.md`](GENESIS.md). Read it first if the question is "what should exist"; read this document
if the question is "how does it compute".

### 3.1 State

One partitioned state vector, bands from nuclear to astrophysical, every value carrying its provenance
(`Measured{σ}` / `Defined` / `Derived{method}` / `Assumed{basis}` / `Unknown`). The type already exists; `NaN`
already fails loudly.

### 3.2 Laws, declared

A law declares what it changes, in which band, over what validity range, from which reference, at which tier.
One integrator stack underneath. The electronic-structure law is one of these — the largest one — not a
neighbouring "chemistry" product:

gravity · radiation transport · equation of state · **electronic structure (QED)** · nuclear network ·
thermodynamics (as a contraction of the electronic law) · level populations · dielectric/optical response ·
conduction and convection · elasticity and failure · kinetics · Planck emission.

### 3.3 Ledger

Five books: **energy, momentum (incl. angular), charge, nucleon number, entropy production ≥ 0.** Every law
declares what it moves; the books are checked every step in f64. `LAW-1` promoted from a rule to the
enforcement mechanism.

> **Code holds laws. Data holds measurements. Behaviour is never data, and no entity owns a law.**

---

## 4. Matter: chemistry is applied QED, not an engine

### 4.1 The law

Chemistry is the low-energy limit of quantum electrodynamics: electrons and nuclei interacting by Coulomb
forces, with the relativistic corrections that QED insists on (mass–velocity, Darwin, spin–orbit, Breit). One
Hamiltonian:

```
H = Σ p²/2m  −  Σ Ze²/r  +  Σ e²/r_ij  +  relativistic corrections
```

Everything chemical is a functional of its solutions: bond energies (energy differences), geometry (minima),
vibrational spectra (Hessian), electronic spectra (excited states and transition dipoles), colour, polarisability,
magnetism, conductivity, reaction barriers (saddle points), and phase behaviour (free energy from the same
surface plus phonon entropy). No equation in that list is a chemistry equation. They are all one equation.

### 4.2 The ladder, and why an error bound is the point

The Hamiltonian cannot be solved exactly for many electrons — that is the exponential wall, and it is a fact
about the universe, not about the engine. Real chemistry lives on a ladder of *controlled approximations* to
that one law, and the literature quantifies every rung:

| rung | method | error, reaction energies | reach |
|---|---|---|---|
| mean field | HF / DFT(GGA, hybrid) | 1–5 kcal/mol, systematic | hundreds of atoms |
| correlated | MP2, DLPNO-CCSD(T) | 0.3–2 kcal/mol | tens to hundreds |
| benchmark | CCSD(T), CBS-extrapolated | **~0.3 kcal/mol** | ~30 atoms |
| exact-ish | QMC, DMRG, FCI | reference-grade | small systems |
| measurement | experiment | the only ground truth | whatever exists |

The target is the standard one: **chemical accuracy, 1 kcal/mol = 4.18 kJ/mol = 0.0434 eV.** Every rung declares
its domain and its measured error. That is what makes the rest falsifiable rather than atmospheric.

### 4.3 Why no chemistry engine can pass, and a solver can

A "chemistry engine" — functional groups, electronegativity tables, heuristics — is a look-up of behaviour, and
it fails one specific, mechanical test: **mutual consistency across independent instruments.** Ask the same
substance for its colour, its heat of formation, and its Raman lines. A table stores three answers and they
disagree at the third decimal. A solver stores *one* energy surface and reads all three off it, so they cannot
disagree.

Three consequences worth stating plainly:

- **The periodic table becomes output, not input.** The in-game periodic table is *generated*: shell filling
  (2, 8, 8, 18, 18, 32) emerges from the solutions rather than being encoded; ionisation energies reproduce the
  measured curve; noble-gas inertness emerges from closed shells; the d-block anomalies (Cr, Cu) emerge from
  exchange; the lanthanide contraction emerges from imperfect screening. Nobody authors it. The universe does
  not store the periodic table either — it stores the law, and the table is a human compression of that law's
  solutions. Ours should be a second compression of the same solutions, and if the solver is right, it looks
  like ours.
- **Your list of "functions" becomes a list of readings.** Valence electrons: the ground-state occupation.
  Ionisation energy: `E(N−1) − E(N)`. Electron affinity: `E(N) − E(N+1)`. Electronegativity: Mulliken's
  `(IE+EA)/2` — and the check is that bond dipoles and Pauling's scale fall out of it, not that we typed it.
  Polarisability: the second derivative of the energy in a field. Radius: a `Defined` quantity, because
  "atomic radius" is definition-dependent (covalent, ionic, van der Waals, isocontour) and pretending otherwise
  would be a lie — we ship the definition with the number.
- **Element-with-element stops being a table and becomes a landscape.** 118² is 13,924 ordered pairs; the
  accessible organic space is estimated near 10⁶⁰ molecules. Nobody can tabulate that, and the game must not
  pretend to. The engine **searches**: global structure optimisation over the energy surface at the stated
  conditions (basin hopping, evolutionary structure prediction — real methods, not metaphors). When the search
  does not converge, the answer is `Unknown`, and in-world that is a discovery rather than a bug. The
  combinatorial space you are describing is the *play*, and it is only playable because it is searched rather
  than stored.

### 4.4 Allotropes, isotopes, and the heavy elements — three free wins

- **Allotropy** is two minima of the same surface. Diamond and graphite are not two rows; they are two
  solutions at different (P, T). Polymorphism of a drug, the several phases of ice, white and grey tin: all the
  same mechanism, and the one that is stable at the player's conditions is the one that wins on free energy.
- **Isotopes** are the same Hamiltonian with a different nuclear mass. Heavy water's higher boiling point, the
  kinetic isotope effect, isotopic line shifts in a spectrum: none of it is authored.
- **Relativity is the proof of the architecture.** Gold is yellow and mercury is liquid because of
  relativistic contraction of the 6s orbital — effects that are QED, not chemistry. A table-based engine has to
  *know* that gold is yellow. A solver gets it for free, and cannot get it any other way. If our gold comes out
  yellow and our mercury comes out liquid while our silver stays white, the architecture is demonstrated, not
  asserted.

The honest edge: superheavy elements (Z > 103) have chemistry that is mostly *predicted*, with lifetimes of
milliseconds. Those readings ship as **T2/T3, labelled** — oganesson as a solid rather than a gas, because
that is what relativity and correlation say, with the observation that nobody has confirmed it. That label is
not a weakness; it is the same honesty the tier system exists for.

---

## 5. Tiers — what is allowed to be true in the game

- **T1 measured.** We match the measurement within its uncertainty. Hafele–Keating's ~10⁻¹³; GPS correcting
  38 µs/day; Pound–Rebka; GW150914 against a GR template; the Standard Model Lagrangian, tested to ~10⁻¹⁰ in
  g−2 and honestly an effective theory with a declared domain.
- **T2 derived, untested.** Follows from T1 laws but no experiment isolates it: Kerr frame-dragging, a shadow's
  geometry, superheavy chemistry. Allowed as a *consequence*, labelled.
- **T3 speculative.** No anchor: quantum gravity, holography, string vacua, the microscopic origin of Λ. **Never
  touches mechanics**; exists only as text a player reads.

Precision, because it is the product: de Sitter spacetime with a measured Λ is an exact solution of Einstein's
equations, so that *geometry* is T1. What is T3 is the claim that the geometry is a **hologram**. The tier
belongs to a sentence, not to a word.

---

## 6. The metric: closure

> **Closure = the fraction of observable classes where a measurement made *inside the world* reproduces the
> published measurement, within its uncertainty.**

Per observable it remains a divergence (Gaussian KL where only moments are published), gated so it cannot fall
between revisions. What changes is that the reference is reachable by the player: a bolometer at 1 AU reads
1361 W/m²; a spectrometer reads Na at 589.0 and 589.6 nm; a calorimeter burns H₂ and gets 286 kJ/mol; a clock in
orbit reads 38 µs/day. Chemistry's version is chemical accuracy, 1 kcal/mol, on reaction energies. A weak
reference (σ above the declared ceiling) is reported **weak**, never as agreement.

---

## 7. One clock, and the orphan rule

There is one time; the frame reads it. Bands integrate at different step sizes because their stiffest
timescales differ — a solver property, not a pipeline where physics is finished before rendering begins.

> **No cached number enters a pixel or an instrument unless it carries the state, the time, the law, and the
> error bound it was read from.**

A precomputed electronic structure is therefore legal — it is a *contraction of the law* with a certified error,
exactly like a solved thermal field. It is illegal the moment it cannot be regenerated from the law. Which is
checkable, and is §8's second test.

---

## 8. The battery — what makes this lethal

Twenty tests, each a published number with an uncertainty. A solver passes them all; a table-based engine
cannot, because the tests are mutually dependent and the table's entries were authored separately.

**The periodic table as output:** first ionisation energies across Z = 1…118 against NIST's measured curve;
electron affinities including the negative ones (noble gases, alkaline earths); the 2/8/8/18/18/32 shell
structure emerging, not encoded; Cr and Cu anomalies; the lanthanide contraction.

**Molecules:** H₂ at 74 pm and 436 kJ/mol; water at 104.45°, 1.85 D, and an ice density below its liquid's;
benzene's aromatic stabilisation; NaCl's lattice energy; the CO₂ dipole of exactly zero.

**Colour as a reading:** the Au interband edge making gold yellow while silver stays white; Hg's melting point
at −38.8 °C; a copper flame at 578 nm coming from level populations, not a lamp colour.

**Consistency (the test a table fails):** pick a substance at random, ask three instruments, and require the
reaction energy, the vibrational spectrum, and the optical absorption to come from one surface.

**Orphan scan:** each build regenerates a random sample of cached material properties from the law and fails on
any mismatch beyond its certified error. Release builds run the full sweep.

**Combinatorial refusal:** two elements never paired in any authored content, at stated conditions — the engine
must return a structure, a spectrum and a free-energy ordering, or `Unknown` with the reason. If it returns a
plausible-looking number it cannot derive, that is the failure mode this whole document exists to prevent.

---

## 9. Build order — each milestone ends in something a player can falsify

**M0 — ledger, propagator, gravity.** Gate: energy and momentum close over a full period; determinism holds.

**M1 — the star.** Composition and mass in; nuclear network out; L☉, T_eff, spectrum, neutrino fluxes. Gate:
L☉ = 3.828×10²⁶ W within SSM error; pp/⁷Be/⁸B fluxes within published uncertainty; the player's bolometer at
1 AU reads 1361 W/m². Light stops being a colour here.

**M2 — the atom.** The Hamiltonian, the ladder, and the generated periodic table. Gate: the ionisation-energy
curve across Z, shell structure emergent, and the three-instrument consistency test on ten molecules.

**M3 — matter in bulk.** Bonds → bands → phases: allotropes as minima, free energy at (P, T), optical response
from electronic transitions. Gate: gold yellow and a measured refractive index recovered from the rendered
image. Mercury liquid was part of this gate until 2026-12-22 and moves to a later milestone: the published
calculation that melts it near 234 K (Calvo et al., Angew. Chem. 52, 7583, 2013; 250 K) is built on a model
fitted to mercury alone, which §13 rules out.

**M4 — the sky.** A radiance field from a 3-D catalogue; constellations as a consequence of standing somewhere.

**M5 — the surface.** Irradiance in, temperature out, Planck out: a room. This is where the room returns, and
its warmth is a reading of the same ledger as the star's core.

**M6 — instruments.** Player-run metrology: bolometers, spectrometers, calorimeters, clocks, and an analysis
bench where a mined asteroid becomes a structure calculation at the player's chosen fidelity.

---

## 10. Size, counted the way it should be

Twelve laws, five books, one integrator, six readings, plus **one solver stack** (integrals, SCF, correlation,
geometry and saddle search, spectra) that is the only genuinely large component — and it is large *once*.

Rough core: laws ~1,800 lines; state, ledger, propagator ~1,200; readings ~1,200; instruments ~800; solver
stack ~4,000 (or vendored from a permissive project, §11) — **~9,000 lines** for a world whose content is
thousands of measurements at zero marginal code, against a v1 plan that reached the same order *and grew with
every new thing in the universe*.

The test of the shape: **adding a planet is a data row and a position; adding a phenomenon is one law; adding a
molecule is nothing at all.** Chemistry is the only domain where "adding content" costs literally zero, because
content is solutions.

---

## 11. Leverage, licence-filtered

Build-time oracles may be GPL; runtime may not.

| need | project | licence | use |
|---|---|---|---|
| electronic structure | **PySCF** | BSD-3 | **offline oracle only** (B3.11 decided 2026-12-14: the solver is ported, not linked) |
| high-level references | **Psi4**, **NWChem** | LGPL / ECL-2.0 | offline oracle only |
| solid-state / bands | **Quantum ESPRESSO** | GPL-2.0 | offline oracle |
| basis sets, geometry, QC data | **Basis Set Exchange**, **QCElemental** | open / BSD | data + schemas |
| measured chemistry | **NIST CCCBDB**, **NIST ASD** | public | validation targets |
| nuclear numbers | **NUBASE / AME**, **ENDF**, **REACLIB** | public | measurement rows |
| stellar structure | **MESA** | LGPL-3.0 | offline, to generate profiles |

**Explicitly not a source of behaviour:** cheminformatics toolkits and force fields that encode chemistry as
rules (functional groups, SMARTS, atom types). They are the antipattern this document names. Learned potentials
(neural or otherwise) are admissible only as *runtime accelerations of the same law*, carrying their training
domain and a measured error, and subject to the orphan scan.

---

## 12. Gates

1. **Ledger closure** every step, f64, to rounding.
2. **Closure table** (§6): regression fails the build.
3. **Orphan scan** (§8): cached numbers must regenerate from the law.
4. **Tier check**: a T3 value in a mechanical path is a build error — mechanical, like `kernel-policy.sh`.
5. **Provenance**: no unlabelled constant; no NaN that reads as plausible.
6. **Invertibility** (from M3): a rendered pixel inverts to its quantity.
7. **Determinism**: unchanged, and now load-bearing for auditing every reading.

---

## 13. Refusals

No in-engine quantum gravity, and no invented stand-in. No holographic mechanics. No chemistry engine, no
functional-group tables, no per-entity behaviour. No anonymous caches. No shader constant standing in for a
measured quantity. No claim that the world *is* the universe: the claim is that every reading is a
measurement-grade trace, labelled with the theory, the method and the revision that produced it — and that the
list of what we cannot yet compute is visible rather than hidden.

---

## 14. What this does to the paused art plan

`HYPER-REALISM.md` survives as the **reading layer**: one detail field, five mechanisms, surfaces that respond
to light. It loses its material branches and its archetypes, because a surface's response is now a dielectric
function of its composition (§4) and its wear is a history of its state. The camera stays. The paint goes.
