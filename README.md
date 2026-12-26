# Helicity

> A real aerospace workstation and a real universe, computed rather than painted.

A browser simulator of astronautics, astrodynamics and space-company economics that runs on a 2015
laptop with integrated graphics — and produces artifacts a real engineer can audit: a committed
prediction, a debrief, a technical report, an exported GMAT script or NASA CEA deck.

**Status: the world is being rebuilt from its laws.** On 2026-12-13 the room was deleted — deliberately,
with its furniture, window, street, glazing bars, 57 painted material branches and the 17,711-line
renderer that carried them. It was the wrong *shape* of world: its light came from a colour constant,
its wood from branches keyed on an object id, its physics from a surface authored to look right rather
than derived to be right. `docs/PHYSICS.md` §0 records why it went and what replaces it; its §2 records
the three retractions that follow from the same error. The short version is the principle the rebuild
is organised around:

> **One state. Many readings.** A player-visible number is a reading of the state, or it does not exist.

So chemistry is not a subsystem to be authored: it is applied QED. An element is not a row of
properties, it is a *solution* — valence, ionisation energy, radius and everything those imply are
outputs of one Hamiltonian applied to Z protons and N electrons. The only per-element data are nuclear
numbers, because those come from QCD, which nobody can solve at this budget. **Nuclear numbers are
measured; chemical behaviour is computed.** `docs/GENESIS.md` is the layer above that: what is allowed
to be authored at all.

**What exists and is measured today is the kernel, and it is not a prototype.** Seven crates, no
external dependencies, and a `no_std` arithmetic kernel that owns its own transcendentals so that the
same inputs give the same bits on every platform — which is what makes a replay verifiable. 48.9k lines
of Rust and 961 tests; the gate is ten CI checks whose critical path is the closure battery, about three
minutes. Every number the kernel publishes is compared against something that is not the code under
test: the closure table has **55 rows** across six report tables, each pinned to a published value, and
`cargo run -p helicity-closure --example battery-report` prints the whole table, misses included.

`helicity-astro` carries the model layer: two-body and elements, the J2 secular rates (the ISS-class
nodal regression is reproduced), J2+J3+J4 through a Dormand–Prince 5(4) integrator, Lambert to ~1e-9
with the 180° case solved directly, the Schwarzschild periapsis advance (Mercury's 43.0″/century, from
first principles), UTC 1972–2026 with a published leap-second table and typed refusals outside it, the
frame ladder, light-time, the lumped thermal network, and the 1-D cryo network whose failure the game
turns on.

`helicity-laws` is matter's electronic ladder, and it is where the honest number lives: H₂ correlation
in a two-centre spheroidal basis reaches **411.6 of 458.1 kJ/mol** of `D_e` — 89.9 % — and the remaining
residue is a *basis* residue, measured rather than argued: 24.8 kJ/mol of the 71 is the π channel and
46.5 is the σ basis, which is not what the earlier docs predicted and is now what they say. The answer
to a basis residue is a basis, so B3.11 ports a many-centre Gaussian solver rather than linking one
(`DETERMINISM.md` §2.3 rules a kernel dependency out, so PySCF is an offline oracle only): **B3.11a**,
the basis, the product theorem and Boys' function, is held to quadrature at 2.7e−13; **B3.11b**, the
angular nuclear attraction and the two-electron integral; **B3.11c**, the self-consistent loop on top of
both — helium, Li⁺ and beryllium land within 5.5e−7, 3.2e−6 and 5.3e−5 hartree of their published
Hartree–Fock limits, never below them, and the three rows they add to the table are the first whose
integrals were never written in spheroidal coordinates. **B3.11d** puts correlation on top of that loop, reusing
the block transform, and holds it against the one answer no published number can supply: two electrons in four
functions across two centres, diagonalised exactly over sixteen determinants. MP2 recovers **22.9 %** of H₂'s
in-basis correlation at 1.4 bohr and **28.1 %** at 4.0, stays above the exact answer at both, and its residue
grows from 2.36×10⁻² to 6.78×10⁻² hartree — the single-reference failure measured rather than described.
Water's published correlation energy waits on **B3.11e**, because a number quoted "per basis" needs the basis.

**Start here: [`docs/README.md`](docs/README.md)** — the documentation index, in reading order, with an
authority table for which document decides what. The plan of record is
[`docs/PHYSICS.md`](docs/PHYSICS.md). Working on it with an agent?
[`docs/AGENT-BRIEFING.md`](docs/AGENT-BRIEFING.md) is the orientation pack and
[`docs/WORKSTREAMS.md`](docs/WORKSTREAMS.md) is who owns what.

## What runs today

```bash
npm ci
npm run fetch:wasm        # or build it: cargo build -p helicity-dmath-wasm --release --target wasm32-unknown-unknown
npm run serve             # http://localhost:8080/
npm run check:classes     # the licence gate, and its self-test
npm run determinism       # native-vs-wasm golden hash
bash ci/kernel-policy.sh  # the six mechanically enforced laws
```

The page serves **[`web/index.html`](web/index.html)**, which renders nothing — on purpose, and it says
why in its own source. A blank page is currently the only thing this repository can render that contains
no claim that is not true. Everything that used to be behind it (the room, `room-benchmark.html`, the
floor-region compiler, the radiance-topology experiments and the seventy-odd tools whose entire subject
was that page) was deleted in the same commit and is recoverable from git history.

## The build order

`docs/PHYSICS.md` §9. Each milestone ends in something a player can falsify.

| | what it adds | its gate | status |
|---|---|---|---|
| **M0** | ledger, propagator, gravity | energy and momentum close over a full period; determinism holds | **partly**: the five books are audited at every step of the state's own dynamics (1e-15), and both astronomical propagators now book an orbit through the same books — the J2+J3+J4 integrator at every step it accepts (`integrate_zonal_observed`), the closed-form one at its single closed evaluation, still against `zonal`'s 1e−9 and `edge-cases`' published bound, each with a case that must fail (`helicity-astro/tests/conservation.rs`); GPB's geodetic precession is the ninth gravity row (6601.8 ± 18.3 mas/yr, +1.0σ, the residual traced to the reference radius), and its frame-dragging sibling prints as a refusal. M0's gate is met for energy and angular momentum; linear momentum has a mover and no law with a conserved one to test |
| **M1** | the star: composition and mass in, nuclear network out, L☉, T_eff, spectrum, neutrino fluxes | L☉ = 3.828×10²⁶ W within SSM error; the player's bolometer at 1 AU reads 1361 W/m² | **gate met** (2026-12-22; see ROADMAP) |
| **M2** | the atom: the Hamiltonian, the ladder, the generated periodic table | the ionisation-energy curve across Z, shell structure emergent, three instruments consistent on ten molecules | **in progress**: B3.11a–e landed as far as the instruments extend (many-centre Gaussian integrals/SCF/MP2, gated offline against PySCF at identical bases; benzene, the tenth molecule, in flight). The ten-molecule three-instrument matrix is landed and CI-gated (`docs/M2-FIDELITY-MATRIX.json`, `tools/check-m2-fidelity.mjs`): 30/30 tree-vs-PySCF rows pinned; measured legs: atomization 10/10, vibration 8/10, optical 10/10 recorded (8 pass; O₂ and CH₄ stay `unsupported` — the tree's closed-shell singlet instrument cannot grade O₂'s triplet, and CH₄ has no singlet TDA ladder; the measured λ is in the ledger anyway). The 118-element reference manifest is populated — 108 first ionisation energies, 11 EA sentinels, 118 ground configurations — from an MIT-licensed redistribution of the same evaluated facts (`docs/DECISIONS.md` D15); the atomic *exit* is the solver gates, not data rights; Z=109–118 have no measured neutral ionisation energy anywhere |
| **M3** | matter in bulk: bonds → bands → phases, allotropes as minima, free energy at (P, T), optical response | gold yellow, mercury liquid, a measured refractive index recovered from the rendered image | **in progress**: thermal/combustion readings landed (2026-12-26); optical response open |
| **M4** | the sky: a radiance field from a 3-D catalogue | constellations as a consequence of standing somewhere | seam built (`Survey`); catalogue backend open |
| **M5** | the surface: irradiance in, temperature out, Planck out — the room returns | its warmth is a reading of the same ledger as the star's core | **in progress**: surface + room + Earth-environment readings landed; renderer open |
| **M6** | instruments: player-run metrology and an analysis bench | a mined asteroid becomes a structure calculation at the player's chosen fidelity | **in progress**: four instruments landed; calorimeter/bench/closure open |

## The argument in four lines

```
   physics gives you an advantage  ->  you learn the physics to win
            ^                                   |
            |                                   v
   a stranger trusts the proof  <-  your work product is real
```

Every educational simulator breaks at the last step: the skill is real but the artifact is a game
score. Helicity's whole bet is that the artifact can be real.

## What is fixed

- **Real physics, no shortcuts.** One kernel; conservation of energy, momentum and mass absolute; no
  FTL; relativity where it matters.
- **Real universe, never invented.** Public catalogue data only, preprocessed offline. What is unknown
  is *shown* as unknown, with error bars — never filled with procedural noise.
- **Zero 3D assets.** Every nozzle, tank, pipe, building and instrument is generated from mathematics —
  and, after the rebuild, so is its appearance.
- **Zero UI.** The control panel is a physical object: valves, throttles, switches and hands. There is
  no button that says "add propellant".
- **Near-zero idle cost.** The universe is a function of time, not a loop. When nothing happens, nothing
  is scheduled.
- **Transferable skill is priority one.** Exports in formats real tools read; ratings verified by
  deterministic replay, not by our word.
