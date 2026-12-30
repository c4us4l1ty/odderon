# Helicity — what is actually left, measured (2026-12-09)

**Status: the completion gap analysis. Authority: `BUILD-PLAN.md` §4b (the rung-by-rung status of
record); this document summarises it and adds the categories the ladder does not track. Where the
two disagree, BUILD-PLAN §4b wins.**

> **Note, 2026-12-13, after D13:** the room was deleted, and four rows of §1 are now wrong rather than
> merely dated. The renderer row describes `web/index.html` as ~13,970 lines — it is 54 lines and renders
> nothing, by decision. The Rust row counts three crates at ~20,700 lines — there are seven, at 48,861.
> The test row counts 766 `#[test]` sites — there are 961. The gate row counts 64 `tools/check-*.mjs`
> and 7 CI jobs — there are 16 tool files, 3 of them gates, and 8 jobs producing 10 checks. The analysis
> in §2 stands; its *subject* has moved from a rendered room to a kernel, which is what §2's chemistry
> and data categories were always about. Opened after D12 (`LAWS.md`), because the question it answers is
the one D12 was opened by: *is this game completable at all, and what does complete mean?*

> **Note, 2026-12-27, after M2/M3:** §1 is dated again (its renderer and gate rows were already
> superseded by the 2026-12-13 note above), and §2B's physics claims are superseded in part. The
> kernel is now seven crates and 103,559 lines of Rust by `wc`, with 1,508 `#[test]` sites by
> grep; the library suite passes 510 tests (5 ignored) in release, and the 2026-12-27 CI run
> passes 13 checks. The atomic substrate §2B priced at zero now exists and is gated:
> self-consistent Kohn–Sham atoms (Schrödinger and Dirac, spin-polarised) reproduce the dftatom
> pin for Z = 1…92 (`atom_reference`); the ionisation curves pass their pre-registered bands
> (production Curve A: 118/118 finite-positive, 86/108 within 1.0 eV, MAE 0.5979 eV; Dirac
> Curve B: 53/54 genuine within 1.0 eV, MAE 0.1560 eV under Dirac/LB94 since its 2026-12-27
> promotion — Dirac/LSDA read 0.2685 eV — no unsolved rungs); the molecular
> fidelity matrix passes 30/30 rows; and the periodic engine passes its diamond dielectric
> gate (E = −299.316161311618 Ha/cell — the value moved under the M3 general-lattice rung's screened-quadrature correction; see D18) — all recorded in `M2-ATOMIC-SOURCE-AUDIT.md` and
> `M3-OPTICAL-AUDIT.md`. What has *not* moved: LAW-3 equilibrium chemistry and LAW-4 materials
> are still zero as game systems (no `thermo-cea` data class has been acquired, and no
> Gibbs/combustion network exists), §2A's data-class census and §4's game order of operations
> stand unchanged, and no bridge from the atomic kernel into playable chemistry has been built.
> The D12 refusal of quantum chemistry as a gameplay system is untouched; the M2 engine is
> kernel substrate, not a game-chemistry claim. The Dirac band runs the production LB94 potential
> since its 2026-12-27 promotion (Dirac/LB94: MAE 0.1560 eV over 54/54 solved tracked values,
> Hs108 the sole >1 eV miss): the Dy (Z = 66) convergence blocker that delayed it was the
> Gram–Schmidt inclusion threshold, raised 1e-6 → 1e-5 with the old Dirac/LSDA gate revalidated
> (max IE move 0.0068 eV) before promotion — see the 2026-12-27 addenda in
> `M2-ATOMIC-SOURCE-AUDIT.md`. M2 itself completed the same day: the 118-element atomic fidelity
> matrix is published and CI-checked (`M2-ATOMIC-FIDELITY-MATRIX.json`), the molecule reference
> ledger is reconciled to the fidelity matrix by decision D17 (the manifest molecule section stays
> enumerated-empty by design; its `partial` status now scopes exactly the unmeasurable Z=109–118
> tail and the unassessed NIST licences), and the exit is recorded in `M2-PLAN.md` and the audit
> addendum of 2026-12-27.

> **Note, 2026-12-29, after the Au+H rung:** the periodic engine is no longer dielectric-only. It
> converges a heavy-element cell self-consistently — primitive fcc Au with H at (½,½,½), def2-SVP +
> def2-ECP, 42 functions and 20 electrons against PySCF FFTDF: ΔE = 4.7e-6 Ha in 33 iterations, under
> canonical orthogonalisation (38 of 42 functions kept; the truncated Bloch overlap is indefinite) —
> recorded as BLOCKS B3.44, density-fixed and self-consistent gates both in the slow-tests job. What
> has not moved: one assembly build still costs ~55 minutes at this size, Au+H bands on a mesh are
> toy-gated only and unmeasured at scale, and the D12 refusal above is untouched — kernel substrate,
> still not a game system.


> **Note, 2026-12-29, after the build profile (B3.45):** the "~55 minutes" in the note above is now
> measured properly and reduced. `home_one_electron` was 2293 s of the Au+H assembly build (the mbar
> fill and Bloch contractions behind it are ~2 minutes and seconds); after the ECP-series, Boys-table
> and quadrature-rule fixes it is 1565 s, and the density-fixed gate re-runs green in 1566.57 s
> end-to-end. What has not moved: the remaining build time is the ECP harmonic series, the screened
> moments and the attraction reciprocal sum in roughly that order; Au+H bands on a mesh are still
> toy-gated only and unmeasured at scale; and the D12 refusal above is untouched.

> **Note, 2026-12-26, after Au+H mesh bands (B3.46):** that last clause is closed. `mesh_bands` no
> longer walks the B3.21 kernel per quartet per point — it contracts the factorised Poisson sum
> (direct hoisted once across the off-Γ points, exchange on the shifted `G+k` grid) — and the
> real-embedding eigensolver that capped every mesh solve at thirty-three shells is retired in
> favour of a direct Hermitian solve in the kept subspace (levels are each written once now; the
> `MeshBands.doubling` field is gone). The 2×2×2 Au+H mesh at the certified density runs in
> 1508.68 s (against ~25 h/k-point extrapolated for the kernel walk), 38 levels a point — the same
> canonical subspace as the Γ Fock — checksum −1551.2394204493. What has not moved: an hour of that
> is still `home_one_electron` inside the one Γ assembly build; the D12 refusal above is untouched.
> (Close-outs: `bands_at_points` hoisted its direct term the same way — B3.47; and `mesh_solve`'s
> thirty-three-shell cap is lifted with its Fock assembly factorised onto the complex-density Poisson
> form — B3.48, rung 1 of the M3 gold-gate campaign: computed colour for Au, silver as control; and
> the mesh loop carries Pulay DIIS over prepaid assembly pieces, admitting odd electron counts under
> smearing — B3.50, rung 2 first step: primitive Au at Γ converged smeared in fourteen passes where
> plain mixing had not in two hundred. The MP2+ cross-check against PySCF is open on both sides'
> costs.)

House rule: no number without a unit; where a quantity is not measured, this document says so instead
of estimating. Nothing here is a forecast. Sizing language is used only for order-of-magnitude honesty
(§6).

---

## 1. What exists, measured today (2026-12-09)

| Thing | Measured state |
| --- | --- |
| Rust kernel (`helicity-dmath`, `helicity-astro`, `helicity-dmath-wasm`) | ~20,700 lines of Rust, **no external dependencies**, `no_std` discipline on the math |
| Tests | 766 `#[test]` sites by grep; docs cite **749 passing natively** (1.85.0 sandbox); `clippy -D warnings` and `cargo fmt --check` clean; native-vs-wasm32 golden hash armed (`0xde40c5c2bd62aadb`) |
| Gates | **64 `tools/check-*.mjs`** plus 7 armed CI jobs (check-audio added to `shell-claims`) (native test + golden hash, wasm32 build, kernel-policy lint, class-certification lint, shell claims, clippy, rustfmt) |
| The world renderer | `web/index.html` (~13,970 lines): the Block 1 room — a kyo-ma machiya second floor, exterior street (kawara roofs, kōshi, cloths, spans, maple, bicycle, laundry rail, pots; PR #180, merged 2026-12-09), picking path, visor/curtain/lamp/fuse-box verbs, in-page thermal kernel read-outs, localStorage archive |
| Orbit math | two-body + elements, J2 secular (ISS-class nodal regression reproduced), J2/J3/J4 through DP5(4), Lambert ~1e-9, Hohmann, Schwarzschild periapsis (Mercury 43.0″/c < 1%), UTC 1972–2026 + leap seconds (typed refusal past 2026-12-31), frame ladder at 4,000/8,000 ly, light-cone/light-time, thermal network |
| Session era | Blocks 20–27 kernel-wired and gated (session, orbital mission, ghost run, protégé, survey/museum/mail, clipboard, ending, anomaly) |
| Reference-B performance | full-shade pass 26.63 ms; blit 1.27 ms (vs 1.5 ms budget) → **R2 supported; claim 4 open** (no direct per-frame GPU measurement — Mali-G51 has no GPU timer on the runbook) |

Frame budget on **Reference A** (HD 520 laptop): never run. Frame cost on any real GPU: two laptop
runs, one of them on SwiftShader, timings meaningless there.

## 2. What is missing, by category

### A. The universe itself is empty — *zero celestial bodies, zero stars, zero planets, no ephemeris*

- `CLASSES.md`: **17 of 22 classes are `absent`** (`thermo-cea`, both GATED Gaia/Hipparcos sets,
  `DE440`, small bodies, exoplanets, 2MASS, Pan-STARRS, Tycho-2-mirror, planetary surfaces).
  Five `present`: body-constants (4 bodies, provenance-bearing), thermal-network (no data),
  atmosphere-1976 (the standard atmosphere model; record corrected 2026-12-26 — the code had
  landed without the state being flipped), and the two B23/dftatom fixture records.
- No `data/` directory. The binary ships zero star fields. `SCALE.md` §3's runtime HTTP-range tile
  pipeline is **spec, not code**; `helicity-preprocess` does not exist.
- `Survey` seam exists; **no backend**. The sky the player looks at cannot be rendered as catalog
  content — today's "sky" is a shader dome with a pinned art sun.
- Consequence: the 4,000 ly claim currently survives on 6 arithmetic tests of the frame ladder and
  nothing else.

### B. The physics D12 just specified is not written (LAWS.md)

- **LAW-3 equilibrium chemistry: ZERO.** No `thermo-cea` acquisition, no Gibbs solver, no species
  network, no combustion validation. Until this lands, every engine in the game has scripted
  performance — the exact inversion `IMPORTANT-1.md` forbids.
- **LAW-4 materials: ZERO.** No tables, no failure criteria; the invention system cannot be
  *calculable* yet.
- LAW-5 exists and runs in the room (the AC's thermal network). **The 1-D cryo network is also built**
  (`crates/helicity-astro/src/cryo/`: ChillPlan → residual heat → flash fraction → cavitation; four
  files, 936 lines including the module's own argument, a pure function of the input log) and gated (`tools/check-pad.mjs`, 20 checks, static half
  green; the wasm boundary re-runs in CI). What is missing for Block 2 is not the kernel — it is
  **the stand itself**: the physical place the player fills, bleeds and chills, and the hand-on loop in
  the page. The firing bench was deliberately stripped from the room, so today the failure exists only
  as numbers behind a session button.
- LAW-6 narrow band only; `atmosphere-1976` not acquired (telescope photometry and sky colour blocked).
- Permanently refused (recorded in D12): frame-dragging, geodesic GR, enumerated reactions, quantum
  chemistry. Time systems refuse dates past the IERS horizon — an ops duty, not a one-time task.

### C. Licensing and legal is a pipeline, not a flag

- `deep-space-ephemeris` = `yes-with-indemnity` — needs a **legal read** (TSPA export
  classification + Caltech/NASA indemnity) before paid release.
- `exoplanets` = `needs-authorisation` — the NASA Exoplanet Archive terms page has never been quoted
  verbatim into the manifest.
- GATED classes (Gaia DR3, ESA Hipparcos/Tycho) may only ever arrive through a player-side
  `Survey`; nothing may ship them as defaults. Enforcement is `check-classes.mjs` + manifest
  review — a **release process**, not a feature.
- No legal entity, IP search on the name *Helicity*, terms of service, privacy policy, age rating,
  export classification — **none of this has been started** (nothing in the repo suggests it).
- A **permanent science-intake newsroom** (D11's cost, plainly): someone reads every revision's
  papers, updates tables, re-classes, and writes the Science Wire. Person-months per year, forever.

### D. Block 1 (*The Room*) is not finished against its own brief

The brief (bible §17) is *wake up, walk, close the curtain, watch the room cool, watch the AC draw
fall, the sky through the window*. Measured state:

- The room exists visually and thermally-coupled (breakers, bulb, curtain — measured).
- "Wake up, walk" — walk exists; **no door, no schedule, no sleeping/waking ritual, no day cycle**.
- Audio: the ear now **exists** as of 2026-12-09 — a synthesized, event-driven `SFX` (eight cues, zero
  asset files, lazily created AudioContext, never on the frame path, `check-audio.mjs` + one CI step);
  still unbuilt: room tone, the AC's hum, failure sounds, designed audio content, and any human judgment
  that it sounds good. I3 is *started*, not satisfied.
- The apartment-as-spacecraft framing (bible §6.7) has no code.
- **Never run on Reference A** (HD 520) — the machine the brief names. Reference B: R2-only evidence.
- The mobile/touch story: untested; bible's own pre-mortem says if touch fails on a phone, mobile
  becomes "design and review" and must be said publicly — that verdict is open.
- Boot/hitch/descent (`IMMERSION.md`) — unverified; the room renders on demand but nothing has been
  measured against the hitch budget on device.

### E. Blocks 2–27: wired and gated, not *playable*

Every block 20–27 has a kernel module + a `check-*-session.mjs` gate. None of it has been played,
tuned, paced, or shown to a second human. Specific open debts recorded by the project itself:

- **D7 (button world):** most verbs in the session era are still DOM `<button>`s. The picking path
  exists as of this month (visor, curtain, lamp, fuse box, street ids) but covers a tiny fraction of
  the 40 button verbs. Law 9 (*nothing drawn is inert*, `INTERACTION.md`) is unmet at system level.
- **No second human has ever played any block.** `GAME-DESIGN-BIBLE.md` pre-mortem lists this; the
  gate that cannot be written is the playtest. Zero external playtests to date.
- **Content breadth:** the economy (`economy.rs`, `company.rs`, `city.rs` — kernel + gates exist) has
  never been validated against a real price sheet; the contract price model (§12.1) is pinned to
  constants chosen in-session, not to a market.
- The Museum (Block 7) foundation exists in code; no archive has ever accumulated a career.
- Esse (the ELO) folds exist; **no calibration study exists**; the bible calls for a published,
  honest rating — unmeasured.
- The Akashi page export: `clipboard.rs` implements it in-kernel; no external verifier has validated
  a bundle produced by the shipped build.

### F. D11/D12 — the two science trains: design complete, implementation **zero**, on purpose

- No data revisions exist to pin; the manifest hash has nothing to hash; the Science Wire does not
  exist; `LIFE.md`'s epoch pinning and per-life Esse have no wire-format implementation; no
  world-revision pipeline has ever run; `LAWS.md` (this commit) is the first artifact and it is a
  refusal document, correctly.

### G. Shipping, business, audience: nothing exists

- No website, no storefront, no Steam page, no press kit, no community, no support channel, no
  privacy-safe telemetry, no crash pipeline.
- No pricing decision (the brief fantasises NASA/ESA/SpaceX recommending it; that is a product
  claim requiring customers, a sales motion, and — the original ambition — an organisation).
- The **kill criteria** in `BUILD-PLAN.md` §3 / `CREDIBILITY.md` §14 (if X is red after N days, cut
  Y and say so publicly) have never been invoked — nor explicitly checked against.

## 3. What "completely complete" actually means (and what it costs to claim)

The game's own brief defines the finish line behaviorally: **aerospace professionals recommend it to
sharpen intuition.** No checklist reaches that. The measurable subset of "done" this repository can
honestly hold itself to is:

1. Blocks 1–27 all playable by a stranger on **Reference A and Reference B**, each phase past its
   kill criterion, each rung of `CREDIBILITY.md` declared with the evidence it stands on.
2. The full truthfulness contract live: `Prov` in every instrument, bands in the visor, `thermo-cea`
   + materials shipped as data packs through the class gate, one Science Wire revision issued and
   verified by an outsider.
3. One complete **Proof-of-Flight verification** by a third party (rung 4 of the credibility ladder).
4. The mobile verdict decided and said out loud (device pass, or public "design and review" pivot).

## 4. Order of operations — what to do first, in dependency order

1. **Reference A pass of the current build** (one machine, one afternoon) — closes or fails the
   frame claim the entire renderer doctrine stakes itself on.
2. **`thermo-cea` acquisition + class referencing** (LAWS-3 prerequisite; also the last
   no-code-needed step before any chemistry claim).
3. ~~Audio pillar~~ **done 2026-12-09** (events drive synthesized cues; `check-audio.mjs`; headless proof: button presses log `buttonTick`).
4. **The Block 2 stand, wired into the page** — the kernel for the failure exists (cryo/,
   check-pad green); the missing rung is the physical stand the player acts on by hand, where
   "you can watch a rocket die of your own checklist" happens as play, not as a panel readout.
5. **D7 debt sweep**: move verbs off buttons onto the picking path block-by-block (starting with the
   session verbs), one gate per block.
6. **The first star field** — Tier-0 backend before any data ships: `ir-stars-2mass` / `optical-stars-tycho2-adc` (both
   classed `OPEN`, clear licences) → a sky the player can actually look at.
7. **The mobile verdict** (Reference B instrument runs already exist; they need the full frame-cost
   table, not the R2 point).
8. Only then: the science-intake/newsroom hiring decision — which is a business question wearing a
   pipeline's clothes.

## 5. Honest sizing

The bible's own pre-mortem lists *"this is a decade of work"* as a fatal risk and answers it with
the block ladder and per-block kill criteria — which is the only honest answer available. This
document will not invent person-months. It will say: **what exists is a strong, gate-covered kernel
and one room. What is missing is the universe it was written for, the chemistry that makes invention
calculable, the designed audio, the second player, and the organisation.** The branch ladder remains the
route; nothing here should be read as "near done", and nothing here should be read as "impossible."

## 6. Maintenance of this file

Update it in the same commit that closes a row. Deleted rows are claims retired, not rows erased —
move them to `BUILD-PLAN.md` §4b with the measurement that closed them.
