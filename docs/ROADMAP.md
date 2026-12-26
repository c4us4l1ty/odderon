# Helicity — the roadmap, measured (2026-12-19)

**Status: a map, not the record.** The record is `BUILD-PLAN.md` §4b (rung by rung) and `BLOCKS.md`
(block by block, with the numbers each landed). The target is `PHYSICS.md` v3 (M0–M6). The gap analysis is
`REMAINING.md`, dated 2026-12-09, and §6 there is stale in three measurable ways, listed at the bottom of this
file rather than quietly patched out.

This document exists to answer one question in one page: **how far along is this, and what is left?** It is
written the way the other documents are not — as a snapshot, with counts. Counts go stale; the counting method
is in §1 so anyone can rerun it.

---

## 1. What is in the tree, counted today

| Measurement | Value | How it was counted |
| --- | --- | --- |
| Rust | **45,842 lines** across 7 crates | `wc -l crates/*/**/*.rs` |
| Of which the physics kernel | **9,252 lines** (`units` 832 + `state` 1,121 + `closure` 2,019 + `laws` 5,280) | same |
| Of which the game kernel | **30,788 lines** (`astro`: orbits, J2, Lambert, frames, sessions, city, economy) | same |
| Tests | **1,148 `#[test]` sites** (astro 786, laws 252, closure 35, state 34, units 22, dmath 15, wasm 4) | `grep -rc '#\[test\]' crates/` — re-measured 2026-12-13, because the row had drifted: it read 934 with `laws 91` while the tree held 252, so the old figure was nearly four hundred short of the command printed beside it |
| CI gates | **9 jobs, 12 checks, all armed** — the suite is sharded into `test (dmath)`, `test (laws)`, `test (laws-periodic)`, `test (astro)` and `battery (B0 metrology)`, and `test (native)` aggregates them (green only when all five are); two convergence studies (about 22 minutes together on GitHub) run after merge (`slow-tests.yml`); beside it `solar model (M1 gate)`, `build (wasm32)`, `kernel policy lint`, `class certification lint`, `clippy`, `rustfmt` | `ci.yml`; every one can fail a branch. Sharded 2026-12-15: the whole run went from ten minutes to under three |
| Battery rows | **55** — 17 metrology (B0), 9 gravity (B1), 5 spectra (B2), 3 entanglement (B2), 18 matter (B3), 3 hydrogen molecule (B3) | the six `ROWS` arrays in `helicity-closure` |
| Class gate | **14 OPEN, 8 GATED, 5 present** over **198 kernel files** | `node tools/check-classes.mjs` |
| Data shipped | **zero** — `data/` holds only READMEs naming files to fetch | `git ls-files data` |
| Renderer | **deleted 2026-12-13, deliberately** — `web/index.html` is 54 lines that render nothing and say why | the file |

The two numbers that matter most: **the physics kernel is already the size the plan says the whole core would
be** (`PHYSICS.md` §10: ~9,000 lines), and **it covers one of six milestones**. The code is not the gap. The
coverage is.

---

## 2. Two coordinate systems, and their mapping

`BLOCKS.md` splits the build into ten blocks. `PHYSICS.md` splits it into seven milestones. They were
written a week apart and never cross-referenced, so here is the mapping:

| Milestone | What it is | Block(s) that deliver it | State |
| --- | --- | --- | --- |
| **M0** | ledger, propagator, gravity | B1 (books, clock, leapfrog, expansion, 9 gravity rows, both propagators booked at every step) | **done** — a boosted Sun–Earth system closes energy, linear momentum, and angular momentum over one full period; duplicate replays are bit-identical; isolated three-body momentum is also gated over 10,000 steps. The fixed-primary propagator makes no barycentric momentum claim |
| **M1** | the star: nuclear network → L☉, T_eff, neutrinos | B4 (nuclear data) + B7 (stellar model) | **gate met from mass and composition** (2026-12-22) — structure and evolution from the zero-age main sequence (`structure`, `evolve`), with Opacity Project opacities (GATED; CI fetches them, nothing committed), SF-III rates and element diffusion. Y₀, Z₀ and α are tuned to L☉, R☉ and surface Z/X, as in every standard solar model; then, untuned: pp, ⁷Be, ⁸B within 0.7 σ of B23 and 0.3 σ of Borexino/SNO, surface helium 0.245 (helioseismic 0.2485 ± 0.0035), convection-zone base 0.714 R (0.713 ± 0.001), 1361.4 W m⁻² at 1 AU. Not modelled: the pre-main sequence, a real atmosphere |
| **M2** | the atom: one Hamiltonian, the ladder, generated periodic table | B2 (spectra) + **B3 (the ladder)** | **in progress** — generated Aufbau/Slater table covers Z=1…118 and now corrects Cr/Cu 3d ground configurations; spin-resolved average-configuration HF/Koopmans, neutral–cation ΔSCF, and electron-affinity ΔSCF paths cover Z=1…18 with generated STO bases, but are not basis-converged or NIST-validated. Other configuration anomalies and sodium D remain open. All ten molecules are now engaged on both production bases with same-basis PySCF-pinned three-instrument gates (reaction energy, vibrational spectrum, singlet-TDA optical absorption where defined), a CI-checked molecular fidelity matrix (`M2-FIDELITY-MATRIX.json`, the molecular half of WP4) and a frequency-dependent sum-over-states response rung (`tda::dynamic_polarizability`); the M2-REFERENCES.json manifest keeps its 0/30 molecule-observable records open because this environment cannot retrieve CCCBDB/WebBook (and their redistribution is unassessed), so the molecular acceptance is not claimed. `M2-REFERENCES.json` freezes the source/molecule inventory and now carries the tracked reference: an MIT-licensed redistribution of the same evaluated facts (`DECISIONS.md` D15) — 108/118 first ionisation energies (Z=1–108; Z=109–118 have no measured neutral values anywhere), 11/11 EA sentinels, 118/118 ground configurations, status `partial`; molecule acceptance remains unclaimed (0/30 molecule-observable records) because WebBook/CCCBDB retrieval and redistribution for that seam are unassessed — the measured λ values live in the molecular fidelity matrix instead. A locally held NIST ASD v5.12 export remains a local-only seam, not the tracked reference. See [`M2-PLAN.md`](M2-PLAN.md) for the sequenced exit gates |
| **M3** | bulk matter: bonds → bands → phases, colour as a reading | B8 (+ B3's outputs) | **thermal/combustion readings landed; optical response zero — gate unmet** — `helicity-laws::thermo` (enthalpy-method phase change with latent heat, finite fuel sources, stability-limited exchange) and `::combustion` (Gibbs equilibrium over H₂/O₂/N₂/H₂O/CO/CO₂/CH₄, adiabatic flame temperatures 2241 K CH₄/air, 2431 K H₂/air) landed 2026-12-26 with a ledger-closed integration test; bands and colour remain open |
| **M4** | the sky: a radiance field from a 3-D catalogue | the `Survey` seam + class-gated data | **zero** (seam exists, no backend) |
| **M5** | the surface: irradiance in, temperature out — the room returns | B8's display layer | **surface and buried room landed; no renderer** — `surface`: lunar regolith (Hayne 2017), conduction under the burned star's light: 385 K at noon and 93 K before dawn at the equator (Diviner 392 / 94 K); under a mare, the ground a metre down holds what the Apollo 15/17 probes measured, within their ± 5 K; far and near resolutions agree on the budget to 0.1 %. Earth's surface environment landed alongside (`helicity-astro::surface_env`, 2026-12-26): Somigliana local gravity, Clapeyron phase lines, Meeus Sun/GMST, Kasten–Young air mass, Rayleigh clear-sky irradiance — the readings a surface in the game actually needs |
| **M6** | instruments: player-run metrology, closure table, the player | B9 | **four instruments** — bolometer, spectrometer (recovers T_eff), a neutrino scintillator that counts Borexino's pp, ⁷Be and pep rates within 1.1 σ (oscillation included), and a clock flown on M0's leapfrog in GPS orbit (+38.57 µs/day). **Not done:** calorimeter, analysis bench, closure table. Environment instruments landed with the surface readings (local gravity vs latitude/altitude, boiling point vs pressure, solar-constant from nominal luminosity at 1361.2 W m²) |

B5 (BBN) and B6 (CMB) are not on any M row: they are the tests that the nuclear and thermal pieces work at
temperatures nothing else in the game reaches, and they belong to M1/M4's validation rather than to a milestone
of their own.

---

## 3. The blocks, one line each

| Block | State | The number that decides it | Hit? |
| --- | --- | --- | --- |
| **B0** metrology | **shipped** | c, h, e, k_B, N_A bit-exact; α⁻¹, R∞, m_p/m_e, G within σ | **yes**; open: PDG ingestion, full `Prov` |
| **B1** ledger + gravity | **done** | Mercury 42.98″/c, Pound–Rebka 2.5×10⁻¹⁵, GPS 38.6 µs/d, Cassini γ, LLR Ġ/G, GPB geodetic 6601.8 ± 18.3 mas/yr | **9 of 9**; GPB's frame-dragging sibling is a refusal, printed as one |
| **B2** quantum substrate | **3 rungs landed** | Lyman-α 121.567 nm, Hα 656.28, 21 cm 1420.405 751 768 MHz, CMB 2.725 48 K, CHSH 2√2, two-slit 0.633 mm | **all but sodium's D doublet** (needs B3's multi-electron solve); named residuals: Lindblad decoherence, fine structure + Lamb |
| **B3** the electronic ladder | **12 rungs landed**, plus the first slice of a thirteenth (the cell) | H₂ 74.14 pm / 435.99 kJ/mol; water, ice, benzene, NaCl, gold, mercury, n = 1.333 | **1 of 10** — see §4 |
| **B4** nuclear data | **closed first-order network rung landed; evaluated network data outstanding** — provenance-bearing masses/Q-values, ENDF interpolation and Maxwellian rates, audited MT=16/102/103–107 mappings, and `ReactionNetwork`: one-parent channels apply complete product multisets, retain per-channel provenance, and check baryon/charge on implicit branching/cyclic steps (64-species workspace); no evaluated AME/NUBASE/REACLIB network data are bundled | D–T 17.59 MeV; U-238 half-life; neutron-lifetime tension | **not yet**: evaluated network data, nonlinear multi-reactant kinetics, and source-table validation remain |
| **B5** BBN | **spec only** | Y_p 0.2470; D/H 2.44–2.53×10⁻⁵; ⁷Li/H gap printed | **zero** |
| **B6** recombination | **hydrogen history plus coupled helium Saha rung landed** — source-tagged H I/II and He I/II/III equilibrium with shared charge closure and caller-sourced helium ionization energies, alongside the hydrogen-only one-level Peebles RK4 and Thomson visibility history; synthetic visibility peaks near z≈1.08×10³. Helium non-equilibrium kinetics, reionization, CMB anisotropies, spectral distortions, and acoustic-peak solver remain open | z_rec ≈ 1100; first peak l ≈ 220; \|μ\| < 9×10⁻⁵ | **not yet** |
| **B7** gravity + star | **stellar structure and gross-source integration rungs landed** — dimensionless Lane–Emden profiles, conditional SI scaling, source-gated ideal-gas thermal profiles and reaction powers, plus a spherical volume integral returning cumulative enclosed mass/gross luminosity and per-channel totals; analytic n=0/n=1 and synthetic multi-channel integral gates. No collapse. The solar network, transport and calibration landed with M1 (`structure`, `evolve`, `tests/solar_model.rs`) | L☉ 3.828×10²⁶ W; pp/⁷Be/⁸B fluxes vs Borexino | **met** (2026-12-22) |
| **B8** bulk + surfaces | **spec only** | water 4.18 J g⁻¹ K⁻¹; copper 401 W m⁻¹ K⁻¹; Wien 9.66 µm | **zero** |
| **B9** instruments + closure | **spec only** | standard gravity; local g; **the closure fraction itself** | **zero** |

So: **one shipped (B0), one done (B1), five with code (B2–B4, B6, B7; each still partial against its stated exit), and three spec-only (B5, B8, B9)** — ten rows, which is the number of blocks. The class gate's "14 OPEN / 8 GATED / 5 present" is the same statement in data terms — five
of twenty-two data classes are present, and none ships a byte in a binary.

---

## 4. B3 in detail — twelve rungs, and what they bought

B3 is where the work is, and it is the only genuinely large component in the plan (`PHYSICS.md` §10 calls the
solver stack "large *once*"). Its rungs, each landed with a gate:

| Rung | What it added | The measured result |
| --- | --- | --- |
| **B3.1** | two-electron atoms, self-consistent radial HF | He −2.861 704 Ha vs −2.861 68 (8×10⁻⁶); Li⁺ −7.236 52 |
| **B3.2** | several radial functions: closed-shell Roothaan | many-function bases, `rhf.rs` |
| **B3.3** | angular momentum, the ceiling that moved | `l` in the basis; the spheroidal route opens here |
| **B3.4** | correlation on one centre: MP2 | Ne −128.543 074 + −0.155 212 (54.1 % of correlation) |
| **B3.5** | the second focus: two-centre ERIs, spheroidal expansion | H₂ 1s-only: r_e 1.386 bohr, D_e 0.1282 Ha |
| **B3.6** | polarization | **D_e 349.3 kJ/mol, r_e 1.379 bohr (73.0 pm)** |
| **B3.7** | MP2 on two centres | **D_e 386.8 kJ/mol** (E_HF −1.133 040, E₂ −0.014 274) |
| **B3.8** | the `m ≠ 0` kernel, gated by the φ-Fourier of `1/r₁₂` | 6 rows to **1e−14**; `m = 1` ready, `m = 2` not |
| **B3.9** | general `m`, and the identity B3.8 said was missing | `m ≤ 3` to **6e−12**, where the oracle is the limit |
| **B3.10a** | π functions: a transverse Cartesian power, not a `cos φ` | `S = π/ζ⁵`, `T/S = ζ²/2`, `⟨1/r⟩/S = −ζ/2`; π_g −0.4178, π_u +0.2013 |
| **B3.10b** | the m-summed ERI (`m = 0, 1, 2`) | six one-centre π Coulomb integrals to **3e−6** of the spherical channel sum |
| **B3.10c** | the π virtual in MP2 | **D_e 411.6 kJ/mol** of 458.1 (89.9 %); the π channel is 24.8 of the missing 71 |

The molecular ladder against the exact answer, which is the honest scoreboard for the molecular part of the block.
The periodic home-cell model is a cell truncation whose accuracy depends on cell size (§B3.33); at a converged cell,
the transfer convention is measurable rather than hidden by that truncation (§B3.35).

```
D_e    0.128 → 336.6 → 349.3 → 386.8 → 411.6 │ 458.1   kJ/mol   (89.9 % of exact)
r_e                                                     73.0 │ 74.14 pm  (98.5 %)
```

**What is left inside B3**, in dependency order:

1. ~~**B3.9 — general `m`.**~~ **Landed**, and the identity B3.8 said did not exist was there in a line of algebra
   — `Q_l^{m+1}` from the derivative identity. `m ≤ 3` now gates to 6e−12.
2. ~~**B3.10a — π functions.**~~ **Landed**: `x e^{−ζr}`, with closed forms as its gate. ~~**B3.10b — the
   m-summed ERI.**~~ **Landed**: `Σ_m [A_m A_m + B_m B_m] K_m`, σ anchors unmoved, π checked against a spherical
   channel sum. ~~**B3.10c — the π virtual's MP2.**~~ **Landed**: 411.6 kJ/mol, and it *measured* the claim B3.7
   made — the π channel is 24.8 of the missing 71, not all of it. **The remaining 46.5 is a σ-basis residue**, and
   that is B3.11's question.
3. **B3.11 — the fork in the road: DECIDED, 2026-12-14 — *ported*, with the offline oracle.** Everything after
   this needs a *many-centre, many-electron* solver, and the spheroidal two-centre basis is an H₂-shaped
   instrument. `PHYSICS.md` §11 named PySCF (BSD-3) as the candidate to vendor; the decision is **not** to link
   it. PySCF is Python and C, it cannot be a dependency of a `core`-only wasm kernel, and `DETERMINISM.md` §2.3
   forbids kernel dependencies outright — so "vendor" would have meant a runtime seam, which trades the one asset
   this repository has (*the number is a computation, and the computation replays*) for features. The many-centre
   solver is **written here**, and PySCF's role is the one B3.10b already demonstrated: an **offline oracle**,
   generating anchors on a machine that never ships, that the ported kernel is gated against.

   The sub-rungs, in dependency order — each one gated by a closed form or an oracle, like everything in B3:

   | rung | what it adds | the gate |
   |---|---|---|
   | ~~**B3.11a**~~ **Landed** — [`gaussian`]: the product theorem, the Hermite coefficients, overlap and kinetic in `i j k`, an `s`-only nuclear attraction, and Boys' function | Boys against its own quadrature — **2.7e−13** measured, the gate at **5e−13**, `m ≤ 6`, `t ≤ 10⁴`; `S`/`T`/`V` against closed forms to 1e−13; the angular-free elements against a `C`-centred spherical quadrature to 1e−11 |
   | ~~**B3.11b**~~ **Landed** — [`gaussian`]: the angular nuclear attraction and `(μν\|λσ)` for any four centres, both from one differentiated-Boys series | `(ss\|ss)` against its closed form **1e−13**; angular elements against an `s`-potential integrated on a Cartesian grid, bra side and ket side separately (the ket carries a sign), **1e−10**; eightfold permutation **4e−16**; the Schwarz bound over 1296 quadruples; and the pinned `(p_x\|1/r\|s) = −0.1090887817853`, the case the prototype got 79 % wrong |
   | ~~**B3.11c**~~ **Landed** — [`gaussian_rhf`]: Roothaan's equations on the gated integrals, reusing `rhf.rs`'s orthonormaliser, Jacobi eigensolver and generalised solve; plain 0.5 mixing, no DIIS | He, Li⁺, Be within **5.5e−7**, **3.2e−6** and **5.3e−5** Ha of their published Hartree–Fock limits, and never below them; stationarity `F P S − S P F` **7.9e−12**; parity on beryllium **1.1e−14**; H₂ at `R = 1.4` monotone from above the limit with the four-function row pinned. Three battery rows — the first from the many-centre path |
   | ~~**B3.11d**~~ **Landed** — [`mp2::gaussian_correlation`]: correlation on the many-centre integrals, over the occupied/virtual split, reusing the block transform | H₂ at two centres against the **in-basis exact** answer, sixteen determinants: 22.9 % of the correlation at 1.4 bohr and 28.1 % at 4.0, MP2 above the exact answer at both, its residue growing 2.36×10⁻² → 6.78×10⁻² Ha, and the determinant's own expectation returning the SCF energy to 1e−9. **H₂O's published value needs B3.11e's bases**, which have since arrived as a reader and a contraction layer |
   | **B3.11e, two halves landed**: [`basis`], a reader for the exchange's schema `0.1` with refusals for every member it cannot honour, and [`contraction`], where a contracted basis becomes the functions a solve takes — one SCF loop now serves both assemblers — plus the class record that keeps the tables out of the build | Oxygen reads as **5** functions in STO-3G and **9** in 6-31G, hydrogen as **2**, and the exponent and coefficient sums of all four element/name pairs reproduce an independent count to 1e−9 — from files that are **not in the tree** (`redistributable: false`), so that gate is `HELICITY_BASIS_DIR=… cargo test -- --ignored`. An uncontracted basis through the contraction layer is the primitive path **to the last bit**, contracting can only raise the energy, and water reaches the solver at **7** and **13** functions, converging at **−74.962 949 874** and **−75.983 970 583 Ha**, which PySCF 2.15.1 reproduces to **2.4e−8** and **7e−9 Ha**. **Still to come:** MP2 in a real basis against PySCF, which is where water's correlation energy arrives, MP2 now runs on a contracted basis (`helicity_laws`'s `contracted_correlation`, gated bit-for-bit against the primitive path, at −0.035 503 and −0.128 800 Ha on water, pinned to PySCF's −0.035 502 827 379 and −0.128 800 145 307 to **8e−10** and **5e−9 Ha**), the dipole integral exists and is gated against a Cartesian quadrature (1.726 254 and 2.631 295 D, within **1.3e−7** and **2.4e−8 D** of PySCF's 1.726 253 575 and 2.631 294 441, so the 7 % against B3's measured 1.8546 D is the basis's error and not the tree's), and a bracketed geometry search finds water's own minimum at **98.93 pm / 100.02°** and **94.94 pm / 111.56°** against the measured 95.72 pm / 104.45°, and second differences at those points are positive in both coordinates (4.46e−4 Ha/pm² and 9.05e−5 Ha/deg² for STO-3G, pinned to PySCF's 4.459 996e−4 / 9.045 088e−5 and 4.190 868e−4 / 5.353 844e−5 to **3.2e−8** and **4.5e−10** worst) while the linear geometry sits 5.51e−3 Ha above 170° — so the minimum is a stationary point and 180° is the saddle the sign has to find, and **the force is analytic**: `contraction::gradient` differentiates the converged reference through the shift identity, the Hellmann–Feynman term that moving a nucleus contributes and the Pulay `−Tr(W Ṡ)` that a frozen-density quotient cannot see — the term that was worth 0.31 Ha/bohr where water's whole oxygen force is 0.06 — and matches a difference quotient of `solve`'s own energy to **5e−9** Ha/bohr on all nine of water's components, with the translation sum at 1e−15, a rotation to 1e−10 and a lone atom at 1e−12 — and the force vanishes where the *gradient-free* bracketed search had already put water's minimum: 4.5e−6 Ha/pm against the 6.7e−5 that a 0.15 pm stopping rule can leave, restoring on both sides, so two instruments that share no code agree about where a stationary point is — and a third one now *follows* the force: BFGS from the under-optimised geometry reaches the same tenth of a picometre (98.94 pm / 100.03° and 94.96 / 111.55°) in **seven** gradient evaluations against the bracketing search's thousands, leaving 3.6e−9 Ha/pm behind, so the search that only compares energies and the search that only follows slopes agree with the force measured at the first one's answer, and a relaxed scan along the bend — seven points, each a full one-dimensional relaxation seeded from the last — puts the curve's minimum at **100.04°** against the free searches' 100.02°, its relaxed curvature 8.91e−5 Ha/deg² softer than the frozen slice's 9.045e−5 exactly as letting a coordinate follow must — and the curvature matrix itself is now read from the force (`contraction::curvature`): 4.4641e−4 and 9.0446e−5 against the energies' 4.4597e−4 and 9.0447e−5, with the off-diagonal predicting that same softened bend to 0.02 %, so the second derivative and the first agree about the surface they are both of — and the Cartesian matrix (`curvature_cartesian`, 9×9 from 18 independent solutions) puts **4.1e−14** Ha/bohr² of curvature on three rigid translations and **7.6e−4** on three rotations against a stiffest 8.0e−1, then projects back onto the internal 4.4582e−4 / 9.0035e−5: the six directions that are not shape cost nothing, which is the one oracle no answer key has to supply — and the same bend walked to linearity puts the first saddle in the tree on record: a relaxed barrier of **1.134 205e−1 Ha** (3.09 eV, 24 893 cm⁻¹) against the frozen slice's 1.212 994e−1, the stretch tightening to 93.26 pm (93.2613 on PySCF's golden section), both barriers pinned to PySCF's energies at the same geometries to **1.9e−9** and **1.2e−9 Ha**, and `∂²E/∂θ²` turning from **+9.045e−5** to **−9.311e−5 Ha/deg²** between the minimum and 180° while the stretch stays positive at both. **And the searches are no longer about water's two coordinates:** `minimise`, `minimise_by_gradient`, `scan` and `curvature` are generic in the number of coordinates, the 225 gates written for the two-coordinate surface compile against the new signature and pass unedited, and the third coordinate — two independent O–H lengths — reproduces the section's symmetric stretch (**4.4645e−4** both ways) and bend (**9.0450e−5** both), adding the asymmetric stretch **4.9024e−4** that a two-coordinate surface cannot express and equal r–θ couplings to 1e−8 relative. **And the molecule answers a field:** `solve_in_field` adds `F·⟨p|x|q⟩` to the core Hamiltonian, and the polarisability is measured twice over — the energy's curvature in `F` against the moment's slope, agreeing to parts in a million — giving STO-3G **α = [5.5059, 2.5656, 0.0400]** a.u. (mean 0.4007 Å³) and 6-31G **[7.2445, 5.1072, 1.3400]** (0.6763 Å³), with the out-of-plane component moving by **33×** between the bases, which is the minimal basis's missing `b₁` virtual rather than water — and all six components pinned to PySCF 2.15.1's finite field to **1.4–4.7e−7 a.u.** (gate 1e−5). **And the correlated surface has a minimum of its own:** a bracketed search on `E_hf + E₂` — no derivative needed, only a number per point — puts water at **101.35 pm / 97.27°** (STO-3G) and **97.46 / 109.28°** (6-31G) against the reference geometries' 98.93 / 100.02 and 94.94 / 111.56, so correlation lengthens the bond by **2.4–2.5 pm** and closes the angle by **2.3–2.8°** on two bases whose reference geometries differ by 4 pm and 11° — the shift is the method's, not the basis's — and the correlated minima are graded from outside too: PySCF's MP2 gradient with geomeTRIC puts them at 101.3459 pm / 97.2740° and 97.4469 / 109.3009°, 0.004 and 0.013 pm away, with this tree's correlated surface at PySCF's own point within **2.6e−8 and 1.2e−8 Ha** — and both minima are graded by an outside optimiser as well: PySCF 2.15.1 with geomeTRIC 1.1.1 finds **98.9452 pm / 100.0191°** and **94.9628 / 111.5471°** against the searches' 98.9409 / 100.0269 and 94.96 / 111.55 — 0.004 pm and 0.008° apart on their analytic gradient. **And the ceiling moved from `p` to `d`:** `basis` reads an `spd` shell as **six** Cartesian functions per `d` column (`gaussian::components(2)`, the Pople 6d convention) — and only when the caller says so: schema `0.1`'s `electron_shell` has no member distinguishing six Cartesian functions from five pure ones, so `basis` refuses a `d` column with `BasisError::Harmonic` and `basis_cartesian` is the claim, `contraction` places them through the one function that fixes their order, and the integral layer needed no change at all — except `Series`' capacity, which was 64 on the strength of a comment whose own arithmetic was wrong and which fired on the first `d`–`d` ERI; it is **256** against a **measured** worst case of **70** terms at eight orders in a single axis. Six gates, none of them needing a table: the cube (each `∫d_c² = 1` and every off-diagonal agreeing with `overlap`, with `⟨xx‖yy⟩ > 0.1` so the set is provably Cartesian), `T = ½∫∇g·∇h` over the same grid, the nuclear cusp for all six components and three partners, `⟨p‖d⟩ = 0` in `S`, `T` **and** `V` beside `⟨s‖d⟩ ≠ 0`, the axial/mixed energy split, and a `d` function strictly *lowering* the SCF energy. **And the harmonic problem is open:** `contraction::modes` mass-weights the Cartesian Hessian and returns its eigenvalues ascending, `λ = ω²`, negative ones left negative; gated with no molecule in the way against the diatomic closed form `ω² = k/μ` three ways (the written Hessian, one mass doubled so the ratio must be `μ/μ'`, and the same spring turned along `(1,1,1)/√3` so every block is populated and the index order cannot be right by accident), and on water at its relaxed minimum — **98.9409 pm / 100.0269°**, reached by `minimise_by_gradient` from the reference's 98.93 / 100.02 — where the three rigid rotations fall from **7.6e−4** to **2.9e−7 Ha/bohr²** (translations 1e−13), the nine eigenvalues become **six below a ten-millionth** of the stiffest and **three** at 2.700982e−1, 1.158099 and 1.488683 Ha/bohr², on a Cartesian Hessian whose **81 elements** are pinned to PySCF 2.15.1's analytic one to **1.4e−6 Ha/bohr²** (gate 5e−6, the stencil's own truncation), and the conversion `√(λ·u/m_e) × 219 474.631…` needed an isotope mass — which arrived as a **table**, not a constant: `helicity-units::isotope` carries ¹H, ²H, ¹⁶O, ¹⁷O and ¹⁸O as `Measured` values tagged `ame2020` / `2020`, atomic masses in u with the published parentheses read as sigma, gated against a *different* table by a closed form — `¹H = m_p + m_e − ½α²(m_e/u)` to **3e−11 u**, and a strictly decreasing chain of nucleon steps (1.0062767, 1.0042171, 1.0000279 u) because a bound neutron is lighter than a free one. With it the column exists: **H₂¹⁶O 2170.04 / 4140.00 / 4391.07 cm⁻¹**, **D₂¹⁶O 1584.83 / 2990.84 / 3211.19**, **H₂¹⁸O 2161.52 / 4130.34 / 4374.19**, zero-point 0.024379 / 0.017740 / 0.024299 Ha, held by the **trace identity** `Σλ = Σ H_ii/m_i` to 1e−10, by the six rigid directions surviving the weighting, and by the shift's size (D/H 0.722–0.731, ¹⁸O/¹⁶O 0.9961–0.9977) — pinned to PySCF 2.15.1's nine wavenumbers at this tree's minimum to **0.005 cm⁻¹** (gate 5e−2), with the isotope masses handed over: PySCF's default average weights would have put every mode **0.9 cm⁻¹** away, which is why the mass table had to arrive as a table. **And the split basis has its own column, re-derived at its own minimum** (94.9631 pm / 111.5454°, its 81-element Hessian held to PySCF's analytic one at **4.9e−7 Ha/bohr²**): 1737.01 / 3988.50 / 4145.43, 1276.18 / 2864.21 / 3046.29 and 1729.04 / 3981.83 / 4127.09 cm⁻¹, zero points 0.022488 / 0.016373 / 0.022413 Ha, nine wavenumbers inside **2.6e−3 cm⁻¹** and the zero points inside **3.5e−10 Ha** — the bend moving 20 % between the two bases while the stretches move 3 %, which is what twelve functions buy and which of the two answers is the basis's fault. **And the saddle has a spectrum:** five flat directions instead of six (the sixth rotation is about the molecular axis and moves nothing), then a **doubly degenerate imaginary bend** — the tree's own matrix degenerate to 3.8e−15 relative — at −2412.29 cm⁻¹ twice in H₂¹⁶O and −1799.22 twice in D₂¹⁶O, pinned to PySCF's analytic Hessian at 93.2613 pm / 180° to **1e−3 cm⁻¹**, with the two stretches stiffening to 4506.85 and 5055.66 against the minimum's 4140.00 and 4391.07. **And the loop got shorter:** Pulay's extrapolation over six Fock matrices takes water from **71 to 12** iterations in STO-3G and **78 to 18** in 6-31G with both energies unchanged to every printed digit, needs the core Hamiltonian as its first guess (a zero density has a zero error) and a second convergence condition — `max|F P S − S P F| < 1e−9` — without which the first version reported He at −2.7499 Ha in two iterations; helium's atom does not improve at all (48 either way, a one-orbital error space being nearly collinear), and a gradient costs about twenty-five solves, so the suite's wall clock did not move and the next performance rung is integral reuse, which then landed with Pulay's extrapolation taking water to **12 / 18** iterations and the suite to 656.83 s against 654.01 — the honest result, since the saving is twenty-seven SCF iterations and a gradient is twenty-five solves. **And the first slice of the cell exists**: `helicity_laws::periodic::ewald` splits a point-charge lattice into real, reciprocal and self parts and is graded by **three published Madelung constants** — rock salt **1.747 564 594 633** (residue **1.86e−13**, gate 1e−12), caesium chloride **1.762 674 773 076** and zincblende **1.638 055 053 388** (residues 2.69e−8 and 5.34e−8 against eight-digit references, gates 1e−7) — plus a split independence that moves the two halves by more than **0.1 Ha** while the total holds to **1e−10 relative** across four values of α, a scale invariance to **1e−12** that no unit can leak through, and a **typed refusal** of a charged cell rather than the background term that would make it converge. It needed `erfc`, which the kernel did not have: `helicity_dmath::erfc` is a series below 1.2 and a continued fraction above, held to `math.erfc` at fourteen points to **2e−15** with the branches meeting **at the same argument** to the same bound, and the golden hash moved for it (recorded in `DETERMINISM.md`). No basis and no SCF: this is the arithmetic the periodic integrals will be checked against, not ice's density, which needs them — and the identity the periodic integrals rest on is in and gated
against itself: `gaussian_lattice_direct` and `gaussian_lattice_reciprocal` are the two sides of Poisson summation,
agreeing to **3.4e−16 … 1.5e−15 relative** across four exponent/offset pairs (gate 1e−13), with a whole-cell shift
moving the reciprocal sum by **exactly 0.0** and the eight-image direct sum by **1.6e−16**, while a two-image direct
sum moves by **1.7e−2** — a truncated lattice sum is not a slow one but a wrong one, and the test prints the size. **And the three lattice sums
a Fock matrix is built from:** `lattice_overlap` and `lattice_kinetic` over a contracted cell, agreeing with closed
forms (the Poisson identity at `μ = α/2`, and the derivative's `μ(3 − 2μR²)` through an independent path) to **1e−13**,
translation-invariant to **1e−13**, with Gaussian tails measured shell by shell — and `lattice_potential`, whose tail
is `1/R` and therefore reaches its limit at `1/n`: a tight cloud at rock salt's cation gives the environment potential
**+3.495 126 38** at six image shells and **+3.495 128 78** at ten against `M/d = 3.495 129 189 3`, residues
**2.8e−6** and **4.1e−7**, for **74 000 integrals per matrix element**. That table is the argument for the screened
kernel — `∫ erfc(α|r−C|)/|r−C| · g_a g_b` — which has now landed for **s pairs**: `screened_pair` evaluates `∫ erfc(α|r−C|)/|r−C|·G_γ,P` through
`erf(x)/x = (2/√π)∫_0^α e^{−x²t²}dt` and a Gauss–Legendre rule with **no table** — 24 nodes integrate all 47 promised
degrees to the last bit (gate 1e−14), and at the module's 40 the residue against an order-120 rule is 1e−15 inside the
Ewald range and **5.4e−13** on a deliberately hard set, against 12 points being 7.3e−3 away. `ewald_pair_potential`
then gives the same lattice potential for `α` from 0.9 to 2.2 to a spread of **4.8e−14** and **6.0e−14** on two
densities, converged at **three** image shells to **1.9e−13** where the unscreened sum needed ten for 2.8e−6 and
sixteen for 6.8e−8, and agreeing with that unscreened sum to 2.8e−6 — its own truncation. The ceiling is stated in the
doc rather than implied: two-centre only, because a `p` or `d` pair needs the three-centre Hermite machinery |

Against B3's own `Decides it on` list — H₂, water's angle/dipole/bond length, ice's density, benzene's C–C,
NaCl's lattice energy, H/He/Ne/Cs ionisation, Cl's electron affinity, gold's interband edge, mercury's melting
point, water's refractive index — **one is landed (H₂, to 89.9 % of D_e) and one partially (H and He ionisation
energies are battery rows)**. Eight of ten groups are untouched. The next of them is water, and it is B3.11e's gate — the basis
sets, without which a correlation energy "per basis" has nothing to be measured in.

---

## 5. What is left outside the ladder

- **The universe is empty.** No `data/`, no catalogue, no ephemeris; `Survey` is a seam with no backend. The
  sky is a shader dome or nothing, and since 2026-12-13 it is nothing.
- **Chemistry beyond 2 electrons is absent.** `LAW-3` (equilibrium chemistry, `thermo-cea`) is zero.
- **The star's structure is borrowed.** M1's light now comes off a network rather than a lamp, but the T(r), ρ(r)
  it burns are a published solar model's; this tree cannot yet solve them.
- **There is no renderer.** Deleted in one commit, on purpose, because it was a painted universe. Nothing
  renders until a scene's pixels are readings of the ledger. This is the bravest and the most expensive
  decision in the repository, and it moved the finish line backwards on purpose.
- **Nothing is playable end to end.** The session-era kernel (Blocks 20–27) exists and is gated; the page it
  drove does not.
- **Shipping and business:** nothing exists.

---

## 6. The next ten rungs, in dependency order

| # | Rung | Why here |
| --- | --- | --- |
| 1 | ~~B3.9 general `m`~~, ~~B3.10a π functions~~, ~~B3.10b the m-summed ERI~~, ~~B3.10c the π virtual~~ **landed**, and ~~the B3.11 fork~~ **decided** with its first three sub-rungs landed (row 5) | B3.10c closed the channel the kernel existed for and showed the residue is basis, so the next rung was the scope decision, not another exponent — and the decision has its own row now |
| 2 | ~~H₂ into the battery~~ **landed** — 3 rows, all labelled weak (`hydrogen_molecule.rs`) | E₂ as its own row would have been a fourth statement of one gap |
| 3 | ~~one `Summary` over every row~~ **landed** — 55 rows, one footer | two row types, so `block_rows()` and two loops, not one `chain` |
| 4 | ~~B1's Gravity Probe B row~~ **landed** — geodetic precession at +1.0σ, with the frame-dragging half refused | — |
| 5 | ~~**B3.11 decision**~~ **decided: ported, PySCF offline only**; ~~**B3.11a**~~, ~~**B3.11b**~~ and ~~**B3.11c**~~ **landed** (the basis, the integrals, and the RHF loop — He, Li⁺ and Be to 1e−4 of the published limits, and the first three battery rows from the many-centre path) — **B3.11d has since landed** (MP2 on many centres, gated at two centres against the in-basis exact answer), and **B3.11e has started** — its reader for the exchange's schema `0.1` is gated offline against the real files and a contracted basis now reaches the solver, while MP2 in a real basis, the class records and water's correlation energy still wait | everything chemical waited on the decision; the port keeps the replay, a seam would have sold it; the machinery rungs were gated by quadrature, and the first measured numbers are RHF energies held against published HF limits |
| 6 | B4 ENDF parser, thermal rates, audited mappings, and full-stoichiometry first-order decay network **landed**; **AME, NUBASE and REACLIB still next through the seam** | M1 needs externally validated rates and a source-backed network |
| 7 | ~~M1: the star~~ **landed**, structure and evolution solved (row M1 above) | the first light that is not a constant |
| 8 | B6/B5: recombination and BBN | validates 7 and B4 at conditions nothing else reaches |
| 9 | M5: the room returns — as a reading | needs 7 (light) and B3 (materials) |
| 10 | M6: the closure table published | the number the project exists to make meaningful |

Offline H₂ thermochemistry: on 6-31G, RHF / MP2 give `D_e` 342.265402 / 387.720738 kJ/mol, ZPE
0.010584771 / 0.010328242 Ha, `D_0` 0.119777236 / 0.137346788 Ha and ΔH(298 K) 318.191654 / 364.320507 kJ/mol.
PySCF 2.15.1 same-geometry residues are at most 1.43e−6 kJ/mol, 5.13e−10 Ha, 1.54e−10 Ha and 4.04e−7 kJ/mol
(gates 8e−6 kJ/mol, 3e−9 Ha, 6e−9 Ha and 2e−5 kJ/mol). The experimental target, 435.99 kJ/mol, is an enthalpy,
not `D_e`; same-basis full CI at 385.157233 kJ/mol leaves most of the MP2 gap in place. No battery row was added.

Offline water optics: at 25 °C, using the rounded measured density 0.997 g/cm³ and sodium D-line index 1.333
([NBS J. Res. 19, p. 347](https://nvlpubs.nist.gov/nistpubs/jres/19/jresv19n3p347_A1b.pdf), consulted 2026-12-15),
Lorentz–Lorenz gives dimensionless indices **1.085262022 / 1.145801717** for STO-3G / 6-31G. PySCF 2.15.1
at the same geometry (98.93 pm, 100.02°) gives mean static polarizabilities **2.703832616 / 4.563921976 a.u.**
and indices **1.085262017 / 1.145801721**, within **5.32e−9** of the tree (gate **3e−8**). An independent Python
SI conversion agrees within **5.62e−12** (gate **1e−10**). The measured index would require **9.940632370 a.u.**
in this model. Adding only diffuse functions in the PySCF 6-31++G diagnostic raises the mean to **5.934817305 a.u.**
and the index to **1.191635173**: missing diffuse response explains part of the gap, not all of it. The finite-field
calculation is static and isolated-molecule RHF; it does not model optical dispersion or liquid-phase interactions.

---

## 7. Three places this repository's own documents disagree with the tree

Recorded because a roadmap that inherits stale claims is worse than none.

1. **`REMAINING.md` §1 (2026-12-09)** reports "64 `tools/check-*.mjs`" and "7 armed CI jobs (… `shell claims` …)".
   The tree has **nine** `tools/check-*.mjs` scripts and **ten** checks in **eight** CI jobs, a count
   `tools/README.md` §1 keeps current. `shell-claims` was removed with the page it asserted things about. The rest
   of that document survives the room's deletion; its counts do not.
2. ~~**There is no `Summary` over the whole battery.**~~ **Closed on this branch.** `summarise()` now walks the
   metrology rows *and* `block_rows()`, and the footer prints one count. 55 rows, 55 scored.
3. ~~**B3.5–B3.8's results have no battery row.**~~ **Closed on this branch:** three rows in
   `helicity-closure::hydrogen_molecule`, and the summary now covers every row of both kinds (§6 rungs 2–3).
