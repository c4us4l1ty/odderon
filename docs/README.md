# Helicity — documentation index

Read in this order. Each link says what the document is *for* and what it is authoritative over.

| # | Document | What it is | Authority |
| --- | --- | --- | --- |
| 1 | [`IMPORTANT-1.md`](../IMPORTANT-1.md) | The original vision, in full: hard physics, real universe, zero UI, Eidos/Akashi/Esse, open-ended sandbox. | **The non-negotiables.** Nothing may contradict these. |
| 2 | [`IMPORTANT-2.md`](../IMPORTANT-2.md) | The second brief: the "Shadows of a Summer Noon" art direction, the nobody-on-Earth start, the four life paths. | as above |
| 3 | [`VISION.md`](VISION.md) | The thesis, the flywheel, the **nine** laws and what enforces each one, crate layout, determinism, data pipeline, the honest tension table. | Architecture. |
| 3b | [`GENESIS.md`](GENESIS.md) | The minimum kit (plan, 2026-12-13): the ~thirty numbers, one action and one initial condition from which the universe emerges, and the audit that says how much of it the real universe actually spends. | **What may be authored at all.** |
| 3c | [`PHYSICS.md`](PHYSICS.md) | The plan of record (v3, 2026-12-13): one state many readings, twelve declared laws, the five books of the ledger, chemistry as applied QED rather than an engine, tiers, closure as the metric, one clock, and the M0–M6 build order with a falsifiable gate on each. §0 records the deletion of the room. | **How the world computes.** Where it disagrees with anything on this page about physics, it wins — see D13. |
| 4 | [`GAME-DESIGN-BIBLE.md`](GAME-DESIGN-BIBLE.md) | The playable design: the Loop of Consequence, five pillars with falsifiable tests, the pedagogy machine, failure design, onboarding minute by minute, session architecture, progression without XP, Esse/Akashi/Eidos, **the block ladder (§17, Blocks 1–27)**. | Gameplay and build order. |
| 5 | [`GRAPHICS.md`](GRAPHICS.md) | The renderer: Analytical Perceptual Reconstruction, the two target GPUs, the five innovations, the memory envelope, and the R1–R3 tests. | **All rendering and frame cost.** |
| 5b | [`crates/`](../crates/) | The kernel, as it actually exists — seven crates: `helicity-dmath` (transcendentals, `no_std`, no host libm, eleven files), `helicity-units`, `helicity-state` (the state vector and the five books of the ledger), `helicity-astro` (orbital mechanics, time systems, thermal, cryo, survey seam), `helicity-laws` (matter's electronic ladder: Gaussian integrals, SCF, MP2), `helicity-closure` (the 55-row battery), `helicity-dmath-wasm` (the boundary shell). | **What is built.** Every claim in `docs/` about existing code is checked against this directory. |
| 5c | [`ci/`](../ci/) | The gates: `kernel-policy.sh` (six mechanically enforced laws), `determinism.sh` (native vs wasm32 hash comparison), `annotate.sh` (failure reporting). | **What is enforced.** A rule not in here is a rule that is merely intended. |
| 5d | [`tools/`](../tools/) | The scripts: four of them are gates in CI (`check-workflows`, `check-classes`, `check-row-count`, `determinism`), the rest are things a person or an agent runs — `check-lambert`, `check-static-path`, `verify-math`, and the harness (`serve`, `screenshot`, `gl-info`). [`tools/README.md`](../tools/README.md) says which is which. This row claimed "62 `check-*.mjs` gates" until 2026-12-15; there are fifteen files and three gates. | **What is checked.** A claim with no checker is a claim, not a fact — and a checker that does not run is a ritual. |
| 6 | [`ART-DIRECTION.md`](ART-DIRECTION.md) | The look and how it is calibrated: art sun, box occluders, fill light, histogram targets, deliberate-looking-wrong choices. | The visual target. |
| 7 | [`PERFORMANCE.md`](PERFORMANCE.md) | Platform doctrine that survives any renderer: no game loop, events not ticks, audio carries latency, zero allocation, idle = nothing scheduled. | Platform behaviour. |
| 8 | [`IMMERSION.md`](IMMERSION.md) | Why there are no loading screens, the diegetic boot, the 8.6-order descent, the nine rules, the hitch budget. | Transitions. |
| 9 | [`CREDIBILITY.md`](CREDIBILITY.md) | How the claims get earned: the rung ladder, the V&V suite with tolerances, the export bridge, Proof-of-Flight, HIL, the honest limits. | Claims and evidence. |
| 10 | [`DATA-LICENSING.md`](DATA-LICENSING.md) | Which public datasets may ship in a commercial build, which may not, the per-file manifest, the two CI gates, and why catalogue uncertainty is a game mechanic. | **Data rights — a shipping gate.** |
| 11 | [`CLASSES.md`](CLASSES.md) | The class-certification gate: `OPEN`/`GATED`, `src/classes.json`, and `check-classes.mjs` failing in both directions. | **What the kernel may contain at all.** |
| 12 | [`SCALE.md`](SCALE.md) | Reach and frames: the four meanings of "1:1", the precision-vs-catalogue-error arithmetic, the frame ladder, tiles, the L0/L1/L2 surface bands, and the world-revision programme (§5a): the universe that keeps being corrected. | **Distance, catalogue streaming, surface fidelity, world revisions.** |
| 13 | [`INTERACTION.md`](INTERACTION.md) | Law 9, *nothing drawn is inert*: the interaction chain, the six gestures, the scale table, the affordability argument, and the scene manifest. | **What is player-addressable.** |
| 14 | [`LIFE.md`](LIFE.md) | One universe, many lives: what a save is, epoch pinning, the shareability rule, and per-life Esse. | **The shape of a saved game.** |
| 15 | [`BUILD-PLAN.md`](BUILD-PLAN.md) | How the work is actually done: the three layers, the toolchain, the build→instrument→measure→correct loop, what "Block 1 done" means as five measurable claims, and the risks specific to the way we build. | **Process.** |
| 15b | [`AGENT-BRIEFING.md`](AGENT-BRIEFING.md) | The orientation pack for a session with no memory of the last one: the invariants, the merge loop, what can be checked without a compiler, and the traps that have cost pushes. | **How a cold start works here.** |
| 15c | [`WORKSTREAMS.md`](WORKSTREAMS.md) | Who owns which paths when more than one session works at once, the shared surface nobody edits, and the rules that keep parallel branches mergeable. | **Who may change what.** |
| 16 | [`DETERMINISM.md`](DETERMINISM.md) | The six determinism rules and how CI enforces each; the golden hash; and the **CI-as-compiler** loop that exists because the dev sandbox has a different toolchain. | **Correctness of replay + how Rust gets built.** |
| 17 | [`REFERENCE-B.md`](REFERENCE-B.md) | The runbook for the reference phone (Kirin 710 / Mali-G51): device preparation, the instrument order, the exact run, and how numbers get recorded — including what it cannot produce (a per-frame measurement without a GPU timer). | **How Reference B evidence is made.** |
| 18 | [`LAWS.md`](LAWS.md) | The kernel of laws (D12): the six closed layers — LAW-1 conservation core, LAW-2 gravity point-first with additive PN terms, LAW-3 equilibrium chemistry from CEA data + Gibbs minimisation, LAW-4 materials + failure criteria, LAW-5 lumped thermal/fluids, LAW-6 narrow-band EM — and the five truthfulness bands on the `Prov` type. What "the game advances as science advances" means for physics. | **The physics the game stands on, and what is refused in each layer.** |
| 19 | [`REMAINING.md`](REMAINING.md) | The completion gap analysis (2026-12-09), measured: what exists with numbers, what is missing by category (stars/data/legal/chemistry/audio/shipping), what "completely complete" means, order of operations, honest sizing. | **What is left.** Updated in the same commit that closes a row of it. |

## Which document wins

When two documents disagree, [`DECISIONS.md`](DECISIONS.md) decides. It holds the authority table and a
register of every contradiction that has been closed, with what was deleted as a result. It is short,
it is binding, and it is the first place to look before changing a number that appears twice.

---

## Where the project stands

Status as of 2026-12-22. **The status of record is [`BUILD-PLAN.md` §4b](BUILD-PLAN.md)** — that table is
kept current, rung by rung, with the measurement that closed each row. This section is a summary and is
deliberately not allowed to contradict it. On the chemistry leg specifically, the ledger is
[`M2-PLAN.md`](M2-PLAN.md) with its two enforced artifacts: the ten-molecule fidelity matrix
[`M2-FIDELITY-MATRIX.json`](M2-FIDELITY-MATRIX.json) (30/30 tree-vs-PySCF pinned; measured: atomization
10/10, vibration 8/10, optical 10/10 recorded — 8 pass, O₂/CH₄ instrument-blocked) and the atomic reference
manifest [`M2-REFERENCES.json`](M2-REFERENCES.json) (`partial`; Z=1…108 IE, 11 EA sentinels and 118
configurations from an MIT-licensed redistribution, `DECISIONS.md` D15/D16).

**What exists and is tested:**

- **`helicity-dmath`** — our own `sin`, `cos`, `atan`, `atan2`, `exp`, `ln`, `pow`, `sqrt`, `cosh`, `sinh`,
  `acos`, `asin` in `no_std` with no libm symbol. Errors measured in the suite, not asserted in a comment.
- **`helicity-astro`** — ~24.4 k lines across ~45 modules and **40 integration test files**. Two-body
  propagation (energy conserved bit-exactly over 1000 periods), state↔elements, first-order J2 secular
  *and* the full J2/J3/J4 field through Dormand–Prince 5(4), Lambert to ~1e-9, ecliptic frames, Hohmann
  transfers, Schwarzschild periapsis advance (Mercury's 43.0″/century within 1 %), time systems
  (UTC 1972–2026, leap-second table, typed refusals), ground stations, pass prediction, thermal network,
  company/economy/city/contracts, anomaly and Elo, survey seam, `Prov` provenance.
- **The determinism gate is armed** — reproduced natively and in wasm32 by CI; the committed hash and its history live in [`DETERMINISM.md`](DETERMINISM.md) §1.4 (this page does not pin a hash that moves).
- **The shell renders and has been measured on real silicon** — Reference B, Mali-G51: full shade 26.63 ms,
  `blitFramebuffer` 1.27 ms, texture-read pass 1.65 ms. R2 is *supported* (1.27 ms against a 1.5 ms
  budget) and **claim 4 is still open** because no single direct per-frame measurement exists (§4b).
- **The playable session exists**: Blocks 20–27 — mission arc, orbital mission with light-cone, ghost run,
  protégé, survey/museum/mail, clipboard, ending, anomaly resolve — each with its own `check-*-session.mjs`
  gate. The CI gate list is row 5d's, not a count quoted here.
- **The frame ladder is tested at 4,000 and 8,000 ly** (`tests/frame-ladder.rs`, 6 tests) — the first
  arithmetic in the repository that touches 10¹⁹ m, and it corrected `SCALE.md` on its first run.
- **The root README carries the current test count** (counted by grep; it rots with every commit); a number
  on this page is not the authority and this page no longer carries one. CI is the gate — this line was
  "749 tests" until 2026-12-22, when the stale counts were retired rather than re-pinned.

**What does not exist, stated plainly:**

- **No star catalogue.** No `data/` directory; the shipped binary has zero stars. The `Survey` *seam* is
  built; no backend is. `CLASSES.md` §4 lists 18 of 22 classes as `absent`.
- **No ephemeris** (`deep-space-ephemeris`), no surface path, no frame *graph*, no Life bundle format, no
  scene manifest. `SCALE.md`, `INTERACTION.md` and `LIFE.md` describe these as plans and say so in their
  own text.
- **A hand exists, barely.** The page has a ray-consistent picking path (visor tags, and taps on the
  curtain, the lamp, the fuse box, the street's four ids) — but most verbs in the session era are still
  DOM `<button>`s, so **D7's debt is open** at system level. See `REMAINING.md` §E.
- **The room looks like a room now** (the 2026-12-09 machiya pass: the exterior street, kawara roofs,
  koshi, hanging cloths, the bicycle and the maple; PR #180). Nobody outside this repository has
  ever played it, nothing has been measured on Reference A. The ear exists as of 2026-12-09 (synthesized,
  event-driven; `check-audio.mjs`). See `REMAINING.md`.

**The honest caveat about *how* this is built:** the sandbox toolchain is 1.85.0 while CI pins 1.83.0, so
**CI is the compiler of record**. A local pass is evidence; a pinned-toolchain pass is proof. And GPU
timings from this sandbox are meaningless (SwiftShader) — **the only performance measurement is the
user's**, on Reference A and B.

---

## House rules for these documents

1. **No document describes a file as existing.** If it is not tracked, write it as a plan.
2. **No number without a unit and a test.** A budget not expressed in the units the hardware charges
   in is decoration.
3. **No second source of truth.** Two documents may not define the same number. The authority table
   decides, and the loser is corrected in the same commit.
4. **A claim above its evidence is retracted publicly.** `CREDIBILITY.md` §1 forbids speaking rung-6
   language from rung 1, and that applies to the design documents too.
5. **A document with no code is written as a plan.** `SCALE.md`, `INTERACTION.md` and `LIFE.md` are new
   and have no implementation behind them; each carries a "what is not built" section for that reason.
6. **Fake the appearance, never the state.** Where synthesis is permitted (`SCALE.md` §5), it must be
   separable from state by one toggle, and interaction must withdraw it.
