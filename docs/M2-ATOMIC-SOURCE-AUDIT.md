# M2 atomic reference source audit — NIST ASD export

**Disposition: primary-source export structurally verified; tracked-manifest ingestion resolved elsewhere.** The
NIST Atomic Spectra Database (ASD) Ionization Energies export and its query evidence were retrieved for the M2 audit
in this workspace. The audit below checks structure, coverage, and cross-file consistency. It does not grant
redistribution rights or certify every underlying evaluated value. As of 2026-12-22 the tracked benchmark manifest
(`docs/M2-REFERENCES.json`) no longer waits on this seam: it is populated from the MIT-licensed mendeleev-data
redistribution of the same evaluated facts (`docs/DECISIONS.md` D15). The export remains local-only and feeds the
ignored comparison gates; nothing here changed hands.

## Source and query

- Source page: <https://physics.nist.gov/PhysRefData/ASD/ionEnergy.html>
- Query endpoint and exact settings: retained in local-only `data/nist-asd/query_details.txt`.
- Reported database: NIST Standard Reference Database 78, v5.12; last data-content update November 2024.
- DOI: <https://dx.doi.org/10.18434/T4W30F>
- Source version and terms evidence: NIST landing page and citation block fetched with the export; the
  copyright/charging notice is quoted in `data/nist-asd/README.md`.
- Primary CSV SHA-256: `48578cb73510957df39cac1c375706ff57b6aabe8e9c3ff10edafc2bf72c8256` (re-capture of
  2026-12-23T19:07Z; the 14:00Z original — `39bf6b87eb1b09e426a69af3fa3f34a9aee6a81cf02e61849fe06f438eb2f901`,
  21725 bytes — was lost with its workspace, and the re-capture is verified by the export audit and by both
  consuming gates reproducing the documented aggregates; see `data/nist-asd/README.md`).
- Derived neutral CSV SHA-256: `606183d22ddb9843bae94d0481facdf34607813a2c3cd1ded203a5ec228bdb4f`
  (re-capture; original `f54c2103c04124cde73882b5300309371ac6e9951106132819062795b56190cd`).

The full export contains **202 numeric atomic rows** (108 neutral records plus 94 Ds ion-stage rows) and 11
trailing NIST note/footer rows. Selecting ion charge 0 yields exactly one neutral-atom record for each Z=1…108.
There are no neutral rows for Z=109 (Mt) or Z=110 (Ds), and no rows for Z=111…118. The derived CSV was compared
field by field against the neutral rows from the primary export and matches exactly. NIST's own result header
for the same query reported "202 Data Rows Found", matching the CSV; 18 individual rows — including all four
chunk-boundary rows — were re-queried from NIST and matched field-for-field. No HTML rendering file is
retained (the available page-fetch tooling renders to Markdown), so the audit's optional HTML parity argument
is omitted.

The neutral row for **Z=86 (Rn)** has no uncertainty reported; the source HTML explicitly says that uncertainties
of some listed values are unknown. Seven neutral records carry square-bracket value delimiters, three carry
parentheses, and 98 have no delimiter. These NIST markers and per-row bibliography identifiers must be preserved;
they are not stripped or treated as a substitute for the separate uncertainty column.

Re-run the reproducible structure/coverage audit with:

```sh
node tools/audit-nist-asd-ionization.mjs \
  data/nist-asd/nist_asd_ionization_energies_Z1-110_full_unedited.csv \
  data/nist-asd/nist_asd_neutral_only_derived_Z1-110.csv \
  data/nist-asd/query_details.txt
node tools/audit-nist-asd-ionization.mjs --selftest
```

## Alternatives checked for the missing ten

A pinned [`mendeleev-data` ionisation table](https://github.com/lmmentel/mendeleev-data/blob/665935bc115d1aaed8a8264ce4cb54c9be8b75f7/data/csv/ionizationenergies.csv)
also has neutral entries only through Z=108, so it does not extend NIST coverage. A
[periodic-table JSON mirror](https://github.com/JLindemann42/Periodic-Table-JSON-Data/blob/064bdae2b74e3f3c6f34cfb5f1bdaebd56807d7e/assets/oganesson.json)
records Oganesson ionisation energy as `---` and points to Wikipedia; a
[pinned classroom table](https://github.com/Doenet/DoenetML/blob/c921630076ad6dc8b67e8f6600eb556835969eac/packages/static-assets/src/data/atom-database.csv)
uses `#N/A` for Oganesson. These are not independent, traceable ionisation measurements and do not solve the gap.
They were not imported.

There is no defensible way to turn the absence of neutral observations for Z=109–118 into measured values. The
safe alternatives are: (a) keep those ten results explicitly `Unknown`/unsupported in the measured-reference
gate, or (b) revise the M2 contract to admit a separate, independently sourced theoretical comparison band for
superheavy atoms. Any such theoretical values must carry method, publication, and uncertainty and must never be
labelled experimental. The current scope has not been changed.

## Two blockers before manifest ingestion

1. **Retrieval-date provenance — resolved.** The export was retrieved `2026-12-23T14:00:00Z` (recorded in
   `data/nist-asd/query_details.txt`), on the current session date. The earlier future-dated-timestamp conflict
   no longer applies to this export. The version/content date is internally consistent.
2. **Rights.** The NIST landing page says “All rights reserved” and that NIST reserves the right to charge
   for these data in the future. No redistribution permission has been established. Retention is local-only.
   The source bytes are retained only in the ignored, local `data/nist-asd/` workspace seam; they are
   deliberately not checked into Git. Do not copy the numeric rows into a tracked manifest or fixture without
   rights clearance — **resolved 2026-12-22 by not copying this export at all**: the tracked manifest ingests
   the MIT-licensed mendeleev-data redistribution (same evaluated facts, redistribution rights granted by the
   mendeleev author). See `docs/DECISIONS.md` D15. The NIST quality disclaimer also disclaims warranties for
   errors or omissions.

The current checked-in reference manifest therefore still reports **0/118** accepted first-ionisation records.
This is not a rejection of the source values: it is the explicit boundary between a verified local source export
and benchmark data that is ready to distribute and use as an M2 acceptance oracle. NIST directly supports only
108 neutral atoms here. The remaining ten targets must stay missing/unsupported unless another traceable source
is approved; do not invent entries for them.

## Pre-registered ladder-vs-NIST comparison (WP2 residuals)

This section was written **before** any comparison run; the bands below are not revised after seeing results.
Outcomes, once measured, are recorded underneath in a separate results subsection.

- **Population:** every Z=1…108 with a NIST neutral first ionisation in the local export (all 108).
- **Computed side:** `ladder::first_ionisation(z, LSDA / non-relativistic / spin-polarised, kohn_sham::mesh(z))`
  in hartree — the same rung the positivity and period-closure sweeps already use — converted at
  1 Ha = 27.211386245988 eV.
- **Delta:** computed − NIST, in eV.
- **Pre-registered bands (primary, LSDA):**
  - **P1** all 108 computed values are finite and positive;
  - **P2** at least 75 of 108 have |Δ| ≤ 1.0 eV;
  - **P3** at least 35 of 108 have |Δ| ≤ 0.30 eV;
  - **P4** mean |Δ| ≤ 1.00 eV.
- **Report-only, never gated:** the maximum |Δ| and its Z; the sign split (LSDA is expected to underbind, so
  Δ < 0 should dominate); the median |Δ|; the same aggregates for RLDA
  (`Relativity::Dirac { light_speed: 137.035_989_5 }`, spin-polarised) as a secondary reading.
- **Rationale for the bands:** plain LSDA carries no self-interaction correction, so a several-tenths-of-an-eV
  deficit on light elements is expected a priori; the known configuration disagreements (the 22
  `LSDA_DISAGREES` elements) and sixth-row non-relativistic deficits are what the 1.0 eV band is sized for;
  the 0.30 eV band records how much of the table is already chemistry-grade.
- **Rights:** per-element NIST values never enter tracked files. The per-element table is printed only for the
  ignored local run (and may be saved under the ignored `data/nist-asd/` seam); tracked docs carry aggregate
  counts only.
- **Harness:** `crates/helicity-laws/tests/nist_ie_comparison.rs`, `#[ignore]`d, skips cleanly when the local
  export is absent:

```sh
cargo test --release -p helicity-laws --test nist_ie_comparison -- --ignored --nocapture
```

### Results (measured after pre-registration; bands unchanged)

Run on 2026-12-22 with `cargo test --release -p helicity-laws --test nist_ie_comparison -- --ignored --nocapture`;
the harness and bands were committed first (`44eec47`). The per-element table exists only in the ignored
`data/nist-asd/ie_comparison_report.txt` seam.

**LSDA (primary) — all four bands held:**

| band | threshold | observed |
|---|---|---|
| P1 finite & positive | 108/108 | **108/108** |
| P2 within 1.0 eV | ≥ 75/108 | **79/108** |
| P3 within 0.30 eV | ≥ 35/108 | **50/108** |
| P4 mean abs delta | ≤ 1.00 eV | **0.9019 eV** |

Report-only: median |Δ| = 0.3861 eV; max |Δ| = 8.1685 eV at Z=96; sign split 48 negative / 60 positive.
The sign split runs opposite to the naive underbinding prior written above — recorded as measured, with no
band attached to it.

**RLDA (secondary, report-only):** 98 of 108 rungs solved. Solver failures: Z=21, 22, 61, 62, 63, 65, 68, 69
(`NotConverged`) and Z=89, 90 (`Unbound { n: 5, l: 3 }`). Among the solved rungs: 92/98 within 1.0 eV,
MAE 1.0198 eV, median |Δ| 0.2582 eV — the MAE is dominated by a single 49.06 eV outlier at Z=70. These
failures are solver-robustness facts for later work packages; the RLDA leg was never gated.

### Configuration cross-check against the export (WP4)

`crates/helicity-laws/tests/nist_config_comparison.rs` (ignored; needs the local export) parses NIST's
`Ground Shells` column for all 108 neutrals — bracket legends taken from the export's own Notes block — and
holds the occupation search to the identical `1e-9 * max(1, |E|)` energy slack `atom_reference` uses, so no
new tolerance is invented. Measured 2026-12-22:

- every row parses, its electrons sum to Z, and the search never sits above the NIST configuration (hard gate);
- exact configuration agreement: **73/108**;
- disagreements at Z = 22, 23, 27, 28, 40, 45, 57, 58, 61, 62, 64, 69, 72, 73, 74, 76, 77, 78, 89, 90, 91,
  92 — precisely the documented `LSDA_DISAGREES` set, now confirmed against NIST itself rather than only
  dftatom's spectroscopic table — plus Z = 93, 94, 96–101, 103–106, 108, the actinide/transactinide range
  the 92-element gate never covered (Z = 95, 102 and 107 agree exactly);
- per-element detail stays in the local-only `data/nist-asd/config_comparison_report.txt`.

The cross-check caught a transcription error the field-count checks could not: Am's row read
`[Rn].5f7.6s2`, which expands to an impossible 6s4 shell the solver rightly refuses; NIST reads
`[Rn].5f7.7s2`. Fixed, and the digests cascaded through the manifest, README, and reference docs.

### Electron-affinity source (WP3): availability assessment

The `nist-webbook-electron-affinity` candidate source was probed on 2026-12-22 — the "verify availability
and provenance per element" its manifest entry asks for:

- **Bound-EA atoms: available.** The WebBook page for an `… atom` species carries an "Electron affinity
  determinations" table with one row per measurement: value with uncertainty, method code, and the primary
  reference (fluorine: 3.401191 ± 0.000026 eV, Blondel, Delsart, et al., 2001, plus four older
  determinations). That is exactly the provenance shape an EA gate needs. Fluorine was probed directly;
  hydrogen and chlorine are the same page pattern and were not individually probed.
- **Unbound sentinels: not in this source.** The neon atom page carries no EA section at all — only
  ionisation determinations. Whether beryllium and magnesium carry negative-EA rows was not probed; the
  eight unbound sentinels cannot be *valued* from this source, so `expected_ea_binding.unbound` stays a
  typing claim (the solver reports `Unbound`), not a numeric comparison.
- **Rights: all rights reserved.** The page states copyright by the U.S. Secretary of Commerce on behalf of
  the U.S.A., all rights reserved — the same regime as the ASD export. Any capture is local-only under the
  manifest's `redistributable: false` and never enters a tracked file.
- **Capture plan (deferred):** one page fetch per bound element of `required_ea_z` (H, F, Cl) into
  `data/nist-asd/` with a manifest row, when the EA gate itself is built. This assessment changes no
  counts: the manifest still reports 0/11 EA sentinels.

### Electron-affinity capture (WP3): the bound-sentinel determinations are captured

The deferred capture is done (fetched 2026-12-22; re-captured 2026-12-24 from the same three pages —
tables unchanged, all three selections reproduce; sha-256 `e2c709f49b0c529544f95e963d5c48c36b9ec5a6ee39206da32ec1cf55e41db0`,
2590 bytes, with the page's ± glyph transcribed as ASCII `+-` so the mechanical rule reads every stated
uncertainty): `data/nist-asd/nist_webbook_ea_bound_H_F_Cl.csv`
(gitignored, pinned by `nist-webbook-electron-affinity` in `data/MANIFEST.json`, digest-checked by the
manifest gate) carries **every determination the WebBook prints** for the three bound sentinels —
13 rows: H ×3, F ×5, Cl ×5 — each with value, uncertainty where stated, method code, and the primary
reference. The selection rule is stated in the file header and pre-registered here:

> among the direct determinations (methods `LPD`, `LPES`, `D-EA`) take the one with the smallest stated
> uncertainty, reading the uncertainty from the value cell or, failing that, from the row comment
> (parenthesised last-digit groups count at their digit scale; `cm-1` figures convert at 1 cm⁻¹ =
> 1.23984 × 10⁻⁴ eV).

Applying it selects: for H the LPES determination of Lykke, Murray, et al., 1991; for F the LPD
determination of Blondel, Cacciani, et al., 1989; for Cl the LPD determination of Berzinsh,
Gustafsson, et al., 1995. The selected values themselves stay in the ignored seam (per-element NIST
values never enter tracked files); the gate prints them only for the local run. The eight unbound
sentinels remain typing claims: the WebBook carries no EA rows for them (probed: the Ne atom page has
no EA section), so `expected_ea_binding.unbound` stays exactly that — the solver's `Unbound` verdict
against the noble gases and alkaline earths.

### Pre-registered electron-affinity gate (WP3)

`crates/helicity-laws/tests/nist_webbook_ea_comparison.rs` (`#[ignore]`d, local-only, skips cleanly
without the capture) holds the EA sentinels to two things:

1. **Capture validity:** the CSV parses to exactly the 13 determinations, and the selection rule,
   applied mechanically, yields exactly the three selections named above — pinned by method and
   reference, not by restating values in the test.
2. **Solver typing, with a conditional band:** every unbound sentinel must come back
   `Err(Unbound)`. Every bound sentinel that the anion rung *does* solve must bind positively and sit
   within **|Δ| ≤ 1.5 eV** of the selected determination. A bound sentinel reported `Unbound` is
   counted and printed as the documented anion-rung limitation, not a failure; any *other* error is
   a failure.

- **Rationale for the band:** the pyscf aug-cc-pVTZ LSDA reference recorded in the M2 gates puts
  spin-polarised LDA's Cl affinity 0.9 eV under the measured value, and LDA's self-interaction error
  on shallow anions is of exactly that scale; 1.5 eV admits the method class while still failing on
  sign errors and order-of-magnitude mistakes. It was written **before** any solver value existed —
  today the anion rung solves none of the three sentinels (probed: neutral-field, cation-field, and
  Thomas-Fermi seeds all fail `Unbound` for H, F, Cl; a fractional-charge Janak ramp later showed the
  cause is the functionals' missing −1/r exchange tail — the anion HOMO crosses zero before the
  extra electron completes — see the Curve A anion paragraph below), so the
  band is armed but not yet exercised. The moment the anion rung binds any of them, the comparison
  engages without another line being edited.
- **Rights:** the capture is all-rights-reserved WebBook text; per-element values stay in the
  ignored seam, tracked docs carry the rule and the row/method/reference identities only.

### RLDA rung robustness (WP2): which rung fails, what was fixed, what stands

The ten WP2 RLDA failures plus the Z=70 outlier were probed rung by rung (neutral / cation solved
separately, cold, cap 320; `tests/rung_probe.rs` diagnostics, since removed):

| Z | neutral | cation | first ionisation |
|---|---|---|---|
| 21 Sc | `NotConverged` (residual 0.129) | ok | fails at the neutral |
| 22 Ti | `NotConverged` (0.275) | ok | fails at the neutral |
| 61 Pm | `NotConverged` (1.067) | `NotConverged` (0.094) | fails at both rungs |
| 62 Sm | `NotConverged` (0.554) | `NotConverged` (0.137) | fails at both rungs |
| 63 Eu | `NotConverged` (0.399) | ok | fails at the neutral |
| 65 Tb | ok (was residual 0.424 at cap 160) | ok | solved |
| 68 Er | ok (was residual 4.9×10⁻⁸ but energy-unstable at cap 160) | ok | solved |
| 69 Tm | ok (was residual 1.9×10⁻⁷ at cap 160) | ok | solved |
| 70 Yb | ok — spurious shallow-4f basin | ok — deep-4f basin | solved, meaningless |
| 89 Ac | `Unbound { 5f }` (Madelung base) | ok | fixed by the demotion |
| 90 Th | `Unbound { 5f }` (Madelung base) | ok | fixed by the demotion |

Two bounded fixes came out of the probe, both conservative:

1. **`MAX_ITERATIONS` 160 → 320** (`kohn_sham.rs`). Er's neutral had already driven the density
   residual below the 10⁻⁷ threshold and died only on the energy-stability clause; Tm and Tb were
   close behind. Nothing that converged inside 160 changes — the cap is a resource, not a tolerance.
2. **Base-configuration demotion** (`ground.rs`). Madelung fills 5f before 6d, and for the early
   actinides the field binds no such 5f, so the base solve died before the occupation search that
   would have moved the electrons ever ran. When the failing shell is the outermost occupied f shell
   *and* the next Madelung subshell has room, the base retries from the demoted filling (Ac 6d1,
   Th 6d2 — the real ground configurations) and the search refines from there. Everything else —
   core failures, non-f shells, overfilled targets — keeps the original error, so anion typing is
   untouched.

A third candidate was **tried and reverted**: seeding the cation (or the neutral) from the other
rung's converged field. It fixed nothing measurable (Tb/Tm/Yb cations walked out of the seeded basin
to their electron-count attractor regardless of seed), and under plain LSDA it made Tm's seeded base
lose its 4f, whose demotion-then-overflow path broke the pre-registered P1 band. Reverted in favour
of the cold rungs the bands were registered against; the demotion kept a room check out of the same
lesson. `MIX` was never touched.

**Measured run 4** (2026-12-23, after the fixes, same harness and bands — LSDA leg identical to run 3
to every recorded digit, which is also the transcription audit of the re-fetched export):

- **LSDA (primary):** P1 108/108, P2 79/108, P3 50/108, P4 MAE 0.9019 eV; median |Δ| 0.3861 eV;
  max |Δ| 8.1685 eV at Z=96. All four bands held, bit-for-bit the run-3 aggregates.
- **RLDA (report-only):** **103/108 solved** (was 98/108); within 1.0 eV 94/108; within 0.30 eV
  60/108; MAE 1.5398 eV; median |Δ| 0.2582 eV. The demotion turned two failures into two of the best
  values in the leg (Ac Δ +0.166 eV, Th Δ −0.138 eV). The five remaining failures are the
  `NotConverged` rungs in the table above. The four newly-converged f elements are solved but wrong —
  Tb Δ −17.28 eV, Er Δ +19.50 eV, Tm Δ +31.84 eV, Yb Δ −49.06 eV — and that is a **documented solver
  limitation**, not a scatter to be averaged away: the RLDA f elements carry two self-consistent 4f
  basins per electron count, the neutral and the cation land in different ones, and a difference of
  rungs across basins is not an ionisation energy. For Yb the probe pinned it: the cation's field
  holds its 4f electrons at −0.85 hartree while the neutral's holds them at −0.10, putting the cation
  1.573 hartree *below* its own neutral. The honest statement stands: for Z = 65, 68, 69, 70 the RLDA
  leg reports basin identities, not binding energies, until the f-element SCF grows a basin-consistent
  start.

### Tracked-reference curve (WP2, 2026-12-26): the search fix, the bands re-measured in-tree

The NIST-seam harness above grades the solver against a local-only export. On 2026-12-26 the same
pre-registered bands were re-measured against the **tracked** reference (`docs/M2-REFERENCES.json`, the
MIT mendeleev redistribution, D15) by a new ignored release-sweep gate,
`crates/helicity-laws/tests/ladder_curve.rs` — so the WP2 curve is now gradeable anywhere the
repository is, with no local seam. Two things changed since run 4, and both are recorded here rather
than folded silently into the numbers.

**The occupation search stopped trusting its own screen.** `ground.rs` chose promotion candidates by
band-energy inversions in the converged field and stopped when none improved. Probed on iron: Fe⁺
from its Madelung base (3d5 4s2 — 4s fills before 3d) shows *no* 4s→3d inversion, because ε(3d↓) read
in the 3d5 field ignores the shell's relaxation once the electron moves; yet the self-consistent
3d6 4s1 total sits 0.148 Ha lower. The search was reporting a screen's local minimum as the atom's.
The fix is structural, not per-element: when the screened moves stop improving, the search probes
one-electron moves between subshells within two places in the Madelung sequence and lets the
self-consistent totals judge those too (strict descent either way; the phases differ only in which
trials get bought). Measured effect on the probe set before the full run: Fe Δ +4.18 → +0.14 eV,
Hs +7.62 → +0.29 eV, Am −3.27 → −1.68 eV. Gd and Cm did *not* move — explicit same-field totals show
LSDA genuinely prefers 4f8 6s2 / 5f8 7s2 there (functional disagreement, the documented class), so
those residuals are the functional's, now honestly found.

**Curve A results (LSDA, non-relativistic, Z = 1..=118 vs the tracked table; bands unchanged):**

| band | threshold | run 4 (NIST seam) | this run (tracked) |
|---|---|---|---|
| P1 finite & positive | 118/118 | 108/108 | **118/118** |
| P2 within 1.0 eV | ≥ 75/108 | 79/108 | **84/108** |
| P3 within 0.30 eV | ≥ 35/108 | 50/108 | **53/108** |
| P4 mean abs delta | ≤ 1.00 eV | 0.9019 eV | **0.6688 eV** |

All four bands held again, improved as the search fix predicts (values are the tracked mendeleev
redistribution of the same evaluated facts, so the aggregates are comparable). Per-period RMS runs
0.17–0.49 eV through period 6, 0.96 eV in period 7, 2.25 eV in period 8 — the non-relativistic
deficit arriving on schedule, which is what curve B grades. Z = 109..=118 solve finite and positive
but have no measured neutral IE anywhere (the documented source gap): they stay unsupported-by-
measurement, solved-but-ungradeable.

**Configurations against the tracked table.** The hard half is `check_ground`'s, ported: for every
Z ≤ 92 the search's energy must sit at or below the tracked configuration solved in the same field
(slack 1e-9·max(1,|E|)) — held for all 92. Exact configuration match holds everywhere outside the
disagreement set, which grew by two entries this run: **Z = 43 (Tc) and Z = 75 (Re)**, where the
improved search now finds LSDA's true minima (4d6 5s1 under 4d5 5s2 by 23 mHa; 5d6 6s1 under 5d5 6s2
by 21 mHa, explicit same-field totals). The old search was stuck at the Madelung filling, which at
these two elements happens to be the spectroscopic one — so they read as agreements for the wrong
reason. For Z = 93..=118 the mismatches are report-only (the 92-element gate never covered them):
93–101, 103–110 disagree, 102 agrees — the actinide/transactinide LSDA placement errors, recorded,
not gated.

**Lanthanide contraction, as a density moment.** ⟨r⟩ of the total density on the solver mesh shrinks
monotonically-ish La→Lu (0.783 → 0.641 bohr, ~18%, with half-filled-shell bumps at Eu and Yb) while
fourteen electrons locus into 4f: 4f does not shield the valence shell from +Z, computed, not
tabulated. Hf continues to 0.627 — the textbook Hf > Lu step-back is a valence-extent statement, and
on the total-density moment it does not appear; the gate asserts the contraction itself and prints
the Hf value rather than asserting a moment that doesn't carry it.

**Electron affinities: the bound sentinels are a solver limit, recorded.** Through the production
`ladder()` rung, all eight unbound sentinels (He, Be, Ne, Mg, Ar, Kr, Xe, Rn) return the typed
`Missing(Unbound)` — correct. The three *bound* sentinels (H +0.754, F +3.401, Cl +3.613 eV tracked)
also return `Missing(Unbound)`. The mechanism was pinned down on 2026-12-26 by a fractional-charge
(Janak) ramp on fluorine's 2p shell, seeded from the neutral's field: `eps_HOMO` climbs smoothly
(−0.384 Ha at q = 5.0, −0.042 Ha at q = 5.75) and crosses zero at q ≈ 5.85 while the total energy is
still decreasing (`dE/dq = eps_HOMO` by Janak's theorem), so the self-consistent LSDA anion has no
bound HOMO eigenstate at q = 6 for the solver to represent. PBE fails identically; a 300-bohr box
changes nothing; cold, neutral-seeded, and unpolarised starts all fail on the same shell. The defect
is therefore the functional, not the iteration or the mesh: Slater/VWN (and PBE) exchange-correlation
potentials decay exponentially, missing the exact −1/r exchange tail that keeps the anion's HOMO
bound (the same asymptotic failure behind LDA's shallow neutral HOMOs: F's 2p sits at −0.38…−0.44 Ha
against a 0.640 Ha ionisation energy). This supersedes the earlier "density-weighted residual in the
outer region" attribution — seeding and continuation were red herrings, exhausted above. The gate
asserts exactly this typed refusal for exactly {1, 9, 17} under a named constant
(`FUNCTIONAL_LIMIT_ANIONS`), so when the functional gains the correct asymptotic tail (an LB94-class
potential correction, or exact exchange) the gate fails loudly and the constant is retired. Until
then the anion rung for bound atoms is **unsupported with a reason** — the WP2 exit language — and
the sign of a borderline affinity from this solver is not a result.

**Curve B (Dirac band, Z = 55..=118)** grades on its own pre-registered terms stated in the gate
(≥40 of the 54 tracked values within 1.0 eV, unsolved rungs and basin artifacts counted as misses;
the run-4 RLDA f-element basin failures at Z = 65, 68, 69, 70 are expected misses, not exclusions).
**Results (sweep landed 2026-12-26, `tests/ladder_curve.rs`, Dirac/LSDA spin-polarised): the band
term passes, the artifact sanity term fails by one.** Of the 54 tracked values in Z = 55..=118:
43 sit within 1.0 eV of tracked (band ≥ 40 ✓), MAE over the 45 genuine tracked solves 0.3303 eV.
The two genuine solves outside the band are near misses (Z = 66 Dy +1.0117 eV, Z = 108 Hs +1.1233
eV — the latter matching the earlier Dirac probe's +1.12). Three rungs did not converge
(Z = 61 Pm, 62 Sm, 63 Eu; neutral NotConverged, residuals 1.067/0.554/0.399 — identical to the
pre-probe-fix run, so the neighbour-probe search change did not move them). Seven rungs returned
basin artifacts — neutral/cation pairs in mismatched 4f basins, classified mechanically
(non-positive IE, or |Δ| > 5 eV against tracked): Z = 67 Ho (−457.5 eV), 68 Er (+19.50), 69 Tm
(+31.84), 70 Yb (−49.06), 74 W (−13.29), 103 Lr (+36.51), 112 Cn (−120.5, untracked). The gate's
secondary bound (≤6 artifacts, set when the classification was introduced with only Z = 67 known)
is exceeded by one, so the Curve B gate as written **fails on that term** while passing its primary
band term (43 ≥ 40 with artifacts and unsolved counted as misses: 43/54). No goalpost is moved:
the count stands at 7, the cap at 6, and the deciding defect is the known f-element
basin-consistency problem (the ladder's cold rungs can settle in different 4f basins; see the RLDA
rung note in `atom::ladder`). One further suspect escaped mechanical classification: Z = 111 Rg
solved "genuinely" at 74.95 eV — positive and untracked, so the artifact rule cannot see it, but
no Rg ionisation energy near 75 eV is credible; recorded as a suspected artifact the rule cannot
catch. Untracked Z = 109, 110, 113–118 solved to plausible values (5.7–10.2 eV).

**Addendum (2026-12-26, later the same day): the basin-consistent pair.** The deciding defect above
is fixed in `atom::ladder::ground_pair`: the cation is no longer solved cold. It is reached
adiabatically from the converged neutral — the HOMO electron removed in fractional steps (¼,
halving on failure), the HOMO channel re-read from the latest field each step, every step seeded
from the last — then refined by band-inversion promotions only. Fallbacks, in order: a direct
seeded solve removing the outermost shell's electron, the HOMO-channel direct solve, the cold
search. Selection is by convergence, never by energy (a consistent endpoint can sit above a lower
foreign-branch point). Probes that shaped it (Dirac, cold rungs unless noted): Yb's neutral holds
4f at ε ≈ −0.10 Ha (shallow) while every cation start at the Madelung occupation lands deep
(ε ≈ −0.85) — but the spectroscopic occupation 4f14 6s1 seeded from the neutral settles shallow and
gives IE 6.5566 eV (Δ +0.30); Ho+'s cold search descends stepwise to a 4f13 5p5 core-hole point
16.8 Ha below the sane cation (the −457 eV artifact's mechanism — neighbour-probe promotions out
of 5p, which is why the pair refinement is screened-only); Dy removes 4f fractionally first, then
6s once the relaxing field drops 4f below it. A damped-only seeded iteration was tried and
abandoned (linear convergence cannot settle the stiff 4f-collapse mode inside the iteration cap;
Anderson seeded solves settle where the occupation seed is right). Tm (69) and Lr (103) defeat
every seeded start (residuals 0.09–0.73 at the cap) and keep the cold fallback. **Re-measured
(same gate, this run): Curve B passes.** 45/49 genuine tracked within 1.0 eV (band ≥ 40), MAE
0.3925 eV over genuine tracked (up from the artifact-flattered 0.3303 — Dy/Ho/Er now count as
genuine misses at +1.17/−1.40/−2.60 eV), artifacts 2 (Tm +31.84, Lr +36.51; cap 6), unsolved 3
(Pm/Sm/Eu neutrals, unchanged). Fixed outright: Ho (4.62 eV), Er (3.51), Yb (6.56, in band), W
(8.04, in band), Cn (12.00, untracked). Curve A re-measured on the same pair path: P2 86/108, P3
54/108, MAE 0.5825 eV (was 84/53/0.6688 — the pair helps LSDA too). Still suspected and still
untracked: Rg at 74.95 eV, identical before and after — a stationary point neither start
dislodges; recorded, not chased here.

### The first diatomic of the molecular set (WP3): N₂, captured, gated, and the two instruments it found

M2's fifth molecule — the first the plan's fixed ten list reaches beyond water — entered the offline
gate on 2026-12-23. The basis files arrived through the same exchange seam: STO-3G and 6-31G restricted
to element 7 (`data/basis/sto-3g-n.json`, 2343 bytes, SHA-256 `c2ff4888…b920`; `6-31g-n.json`, 3222
bytes, `e83216df…0559`), and the two 2026-12-16 H/O files were re-fetched the same day and reproduce
their original digests byte for byte. Every number below is **PySCF 2.15.1's** — all-electron RHF on
the same files at the same geometry, minima from a stated bounded Brent scan (xatol 1e-10 bohr), Hessians
its analytic CPHF second derivative, the wavenumber from `thermo.harmonic_analysis` handed the crate's
AME2020 ¹⁴N mass — and every tolerance was fixed before the first tree-side number existed.

**What is gated today** (`tests/basis_offline.rs`, `n2_the_sound_curve_is_pyscfs_and_the_measured_bond_is_armed`):

- **The parse**: digest cases for both N files — shell/primitive/function counts and the two sums, same
  shape as H and O's (STO-3G/N is 5 functions, 6-31G/N nine).
- **The sound-region curve** (bond lengths 70/80/90/100 pm, **both bases**): tree vs PySCF against a
  pre-registered 1e-6 gate. STO-3G holds **6.2×10⁻⁸ … 1.4×10⁻⁷ Ha**; 6-31G holds
  **2.5×10⁻⁸ … 4.9×10⁻⁷ Ha** (worst at 70 pm, a factor-two margin — recorded as measured). These are
  the two programs' SCF settling floors and nothing else. This is the first multi-centre,
  multi-electron surface (14 electrons, p functions on *both* centres) the Gaussian engine has
  carried, and the integrals agree with an independent implementation to 10⁻⁷ everywhere both
  engines hold the same solution — in both bases.
- **The measured bond, split behaviour**: STO-3G stays **armed** — PySCF's RHF/STO-3G energy at the
  experimental 109.77 pm is pinned (−107.495893308046 Ha) with a pre-registered 1e-8 Ha gate, and the
  tripwire asserts the *current* fact — the tree's instrument lands 0.73 Ha above it — so the day the
  root limitation below lifts, the test fails and the gate engages. The **6-31G frozen gate is
  engaged**: the split-valence walk from the same guess reaches the covalent root, residue
  **8.1×10⁻⁸ Ha** against PySCF's −108.867763375864 (settle-floor scale), held at 1e-6 Ha — twelve
  times the measured residue. The relaxed rows are armed on PySCF's numbers for both bases
  (STO-3G: 113.3851 pm / −107.500654262752; 6-31G: 108.9125 pm / −108.868005026964; k = 1.8886392188
  / 1.8769198020 Ha/bohr²; ¹⁴N₁⁴N stretch 2669.8206 / 2661.5243 cm⁻¹) until the gradient instrument
  measures them.

**Limitation 1 — lifted (2026-12-24): the contracted surface carries eighteen functions.** `rhf::MAX_FUNCTIONS`
went 16 → 18: nine is what a first-row atom carries in a split-valence basis, so the first-row diatomics
(N₂, CO, F₂) fit. `PAIRS` follows at 171, the packed pair-indexed ERI from 136² to 171² doubles
(~148 KB → ~234 KB) and the gradient tensors the same way per nuclear component — fixed arrays either
way, no allocation, and the water gates reproduce bit for bit after the lift. The named refusal
(`contraction::solve`: "the contracted surface carries N functions; M were asked") still guards the
bound; the periodic refusal gates moved with it (basis-past-the-matrices now refused at
`MAX_FUNCTIONS + 1`, the complex Hermitian embedding at `MAX_FUNCTIONS / 2 + 1` — its ceiling rose from
eight to nine with the surface), and the fixed-array test fixtures now track the constant instead of
restating sixteen.

**Limitation 2 — past ~100 pm the STO-3G SCF lands in a broken-symmetry root; LIFTED (2026-12-24) by the
superposed-atomic Hund-rule seed.** Stretched past roughly twice its equilibrium, N₂'s Roothaan surface
carries several self-consistent densities, and a core-Hamiltonian walk converges honestly — stationarity
4×10⁻¹⁵, idempotent density — to one 0.73 Ha above PySCF's: no π degeneracy, near-zero HOMO, the textbook
stretched-bond instability. The forensics are recorded because they exclude the easy fixes: a virtual level
shift (0.25 Ha, provably inert on the occupied span) was implemented, measured, and **reverted** — it changed
nothing, because the walk into the wrong basin is occupation-preserving, not an occupied/virtual flip; and no
damping schedule or DIIS variant (mix 0.3–1.0, extrapolation on and off, never/first-steps only) moved the
basin either. The guess is the whole story, verified directly against PySCF 2.15.1: from the core-Hamiltonian
guess **PySCF lands in the same broken root this tree found** — the earlier note here claimed otherwise and
was wrong. What separates PySCF's default run is its starting density: its minao guess is the superposed
atomic densities with each atom's shells **Hund-filled** (nitrogen 1s²2s²2p¹x2p¹y2p¹z — the p trio singly and
spherically). This tree now builds the same seed per nucleus (`contraction::superposed_atomic_density`:
the atom's own core Hamiltonian, ascending levels, electrons filled two per level but one per member of a
degenerate group first) and both bases hold the covalent root at the measured bond at the settle-floor
offset. Closed-shell atomic seeds (6e or 8e per atom) land in the broken root like the core guess — the
open-shell spherical occupation is what carries the covalent basin. The 6-31G walk held the covalent root
from the core guess even at the measured bond; with the seed both bases behave identically. The
relaxed-minimum, Hessian, and stretch-wavenumber rows are **engaged** on this tree's own gradient
instruments (bond by gradient descent, curvature by a central difference of the analytic gradient at
PySCF's geometry, wavenumber from the ¹⁴N reduced mass) against PySCF's analytic values (113.3851 pm /
−107.500654262752; k = 1.8886392188 Ha/bohr²; 2669.8206 cm⁻¹) — each pre-registered here before any
tree-side value existed. Two mechanics notes recorded with the lift: the seed builds one-electron matrices
only (a full per-nucleus `assemble` would put a quarter-megabyte ERI on the caller's stack, which overflowed
the field-tensor test), and the seeded walk runs **undamped** — the 0.5 mixing that steadies the core guess
quadruples the iteration count against a seed already in the right basin (water STO-3G: fifty damped steps
against ten undamped), so the damping now stays on the core-guess fallback alone.

Also recorded, because a diatomic is the smallest thing that can say it: the physics these numbers
*should* eventually carry. RHF/STO-3G's relaxed bond (113.4 pm) overshoots the measured 109.77 by 3.3%,
6-31G's (108.9) undershoots by 0.8%, and both bases' stretches (~2662–2670 cm⁻¹) sit ~13% above the
measured 2358.6 cm⁻¹ — the correlation the methods do not carry, stated on the record and graded by
nothing, exactly like the 7% dipole STO-3G misses on water.

### The anion tail lands (2026-12-26): LB94 production potential, bound sentinels bind, Curve A re-measured

`xc::Functional::Lb94` is in, and the production ladder method is now LB94: LSDA energies (Slater
exchange, VWN5 correlation) evaluated at the density settled under the van Leeuwen–Baerends (1994)
potential, Δv = −βρ^{1/3}x²/(1 + 3βx·asinh x) with β = 0.05, x = |∇ρ|/ρ^{4/3}, coded in the identical
overflow-free form −βg/(3β·asinh x + 1/x), g = |∇ρ|/ρ. It is a new variant, not an edit to `Lsda`:
`atom_reference.rs` pins pure LDA totals to dftatom at 1e-9 + 2e-10·|E| Ha, and the energy here must
stay the LSDA one at the corrected density — the ΔSCF-consistent choice; LB94's own virial-relation
energy is a different mixed definition no ladder can share. The correction is a model potential, not
a functional derivative, so `uses_gradient()` stays false for it and no PBE-style divergence term is
applied.

Two probe findings shaped the shipped form. First, continuing Δv as −1/r where ρ underflows to zero
put a −1/r spike at the nucleus for an empty spin channel and the H/He/Be/Mg neutrals would not
converge (residuals 0.02–0.79); the guard is now "ρ ≤ 0 with ∇ρ = 0 carries no correction". Second,
the per-spin-channel correction destabilised the exchange-splitting channel for open-s-shell cations
(Be+/Mg+ stuck at residual 0.02–0.07 from every start, while the unpolarised solve of the same cation
converged at once — the splitting channel isolated as the culprit). The shipped correction is
therefore spin-independent, built from the total density and added to both channels: the exact tail
is spin-independent (−1/r in each channel), so nothing physical is lost, and the splitting channel
carries no correction feedback. (The spin-scaled (ρ/2) form reduces to the total-density form
identically; PySCF 2.15.1's libxc has no LB94 to oracle against — the formula is pinned by
`xc/tests.rs` unit tests of the −1/r limit instead.)

The tail binds one ghost the physics alone does not refuse: over an asymptotically neutral atom the
−1/r potential holds a mesh-scale state, and the occupation search settles Kr/Xe/Rn anions there
(extra electron at ε ≈ −0.002…−0.005 Ha, totals 0.54–0.60 eV *above* the neutral — the seeded solve
from the neutral field refuses the same state `Unbound`). `ladder()` therefore reports any anion
solution not below its neutral as `Missing(Unbound{…})` at the ghost's shell: binding means below the
neutral, and a negative affinity is not a result. The field binding the ghost is not a solver defect —
on a finite mesh it is a true eigenstate of the tailed potential; only the total-energy test
separates it from a bound anion, which is why the rule lives in the ladder, not the solver.

Measured (production LB94, spin-polarised, per-element mesh): the three lost sentinels bind —
H EA 0.8258 eV (Δ +0.0716 vs tracked 0.7542), F 3.9765 (+0.5753 vs 3.4012), Cl 3.8592 (+0.2464 vs
3.6127) — and the previously-bound controls shift by +0.11…+0.48 eV (C/O/Si/S/Br/I all still bound,
all slightly overbound: the familiar LB94 halogen tendency, F worst at +0.58 eV, carried openly). The
eight unbound sentinels type `Missing(Unbound)` — He/Be/Ne/Mg/Ar from the solver, Kr/Xe/Rn via the
below-neutral rule. `FUNCTIONAL_LIMIT_ANIONS` is retired: `BOUND_ANION_SENTINELS` now asserts the
three bound within a 1.0 eV band, and the unbound assert tightened from `Missing(_)` to
`Missing(Unbound{..})`.

Curve A re-measured under the production LB94 method (release sweep, 263.21 s): **P1 118/118
finite-positive; P2 86/108 within 1.0 eV (band ≥ 75 — identical count to LSDA post-pair); P3 48/108
within 0.30 eV (≥ 35; LSDA was 54); P4 MAE 0.5979 eV (≤ 1.00; LSDA 0.5825)**. The tail correction
costs ~nothing on ionisation energies. Configuration mismatches at Z ≤ 92 are exactly the documented
24 (`LSDA_DISAGREES`, renamed `FUNCTIONAL_DISAGREES`): the LB94 potential flips no Z ≤ 92 minimum
against LSDA's. Lanthanide contraction intact (⟨r⟩ La 0.769 → Lu 0.629 bohr).

Promotion scope: LB94 is now the method in `ladder_curve` Curve A, `ionisation_ladder`,
`nist_ie_comparison` (primary column asserted; the RLDA-reported column stays LSDA+Dirac),
`nist_config_comparison`, and `nist_webbook_ea_comparison` (whose pre-registered 1.5 eV band the
measured deltas sit far inside; the harness needs its local capture to exercise it). Staying LSDA by
design: `atom_reference` (the dftatom pin of the LDA implementation itself), `atom_virial` (the
virial identity of the LSDA energy — a model-potential energy carries no such invariant), and Curve B
(the Dirac-LSDA column, passing as measured 2026-12-26; LB94+Dirac is unprobed and not chased).

### CI gates repaired; Rg and Tm/Lr residuals diagnosed (2026-12-27)

The three long-red CI jobs on this branch (red since 82cb9e2) are repaired and the full run is green:
the row-count gate (docs quoted 198 kernel files against the scanned 199), rustfmt at the pinned
width-100 (29 PR files cleared whole, formatting only), `atom_reference`'s disagreement set (Tc/Re
joined `LSDA_DISAGREES`, 22 → 24 — the neighbour-probe minima, same-field totals above), two
`periodic.rs` comment lines with literal backslash-n baked in at 307/397 columns (width gate), and
`check-m2-fidelity`'s self-test (its unsupported-row case mutated the O2 cell, which passes now; it
builds an unsupported cell synthetically). Each fix landed as its own commit.

**Rg (Z=111), diagnosed.** The 74.9486 eV from the tracked-reference run is a polarised-Dirac artifact:
the occupation search descends into 5f13 6d9 7s2 7p1, a stationary point 2.35 Ha *below* the sane
5f14 6d9 7s2 (the unpolarised Dirac ordering is sane: exotic +2.46 Ha above). It is seed-independent
(cross-seeded solves converge to the same two points), mesh-independent (identical totals at
h = 0.008/0.004/0.002), density-normalised (∫ρ = 111.000000), and its splitting field is tiny
(max |B| = 0.02 Ha) — so the radial startup, angular `spin_element` factors, Gram–Schmidt basis and
eigen-sort (all verified by reading) are not the seat; the consistent mechanism is the single-spinor
occupation of the contracted 7p1/2 channel against the unpolarised path's degeneracy-averaged
deposition, driving core relaxation. The exact assembly term is unpinpointed; the fix belongs to a
dedicated polarised-Dirac investigation, not a pre-merge change — Curve B passes through the same
machinery (45/49 genuine) and Rg is untracked (Z > 108), so no gate moves either way. Recorded as a
known defect at Z ≥ 111 in the 7p channel.

**Tm/Lr, re-probed.** Two failure components, measured on the production continuation: Tm's first
step reaches residual 3.8e-8 — below the 1e-7 tolerance — but the energy-stability clause
(1e-12 relative) rejects the Anderson energy jitter; a residual-persistence acceptance fixes those
steps. But later steps stall genuinely (residual 0.1–0.36; raising the iteration cap 320 → 1280
crawls to remaining 0.125 and still fails), and Lr stalls at residual 1e-3–1e-4 under every variant.
Both levers were reverted: they retune global acceptance without completing either endpoint, and the
gate tolerates both artifacts (2 ≤ 6). A real fix needs stiff-mode SCF acceleration — a separate
workstream, recorded here rather than smuggled into a merge.

Gold remains blocked on the missing relativistic periodic engine, unchanged.

### Rg polarised-Dirac defect pin-pointed and fixed (2026-12-27)

This supersedes the mechanism paragraph above ("the exact assembly term is unpinpointed… single-spinor
occupation of the contracted 7p1/2 channel"). The 7p level was always sane; the seat is the Ritz-state
selection in `second_variation` (`atom/kohn_sham.rs`), and it costs 6s and 6p, not 7p.

**Mechanism, measured in the converged exotic field.** Per κ, the second-variation basis is the spin-up
orbital plus the orthogonalised spin-down orbital — the normalised difference of the two. That difference
function is a derivative-direction function: it carries admixtures of the neighbouring radial states of
the same κ, so its Ritz value is a weighted average over those states (plus continuum), not the shell's
eigenvalue. The m_j blocks kept the lowest one (stretched) or two Ritz values as the shell's states, on
the assumption that the difference-function Ritz values sit above the physical ones. In the exotic
5f13 6d9 7s2 7p1 field they do not:

* 6s (κ = −1): difference-function diagonal Ritz **−6.756886 Ha** against the physical 6s first-function
  value −5.125255 Ha (m_j block eigenvalues −6.772/−6.742 spurious, −5.142/−5.108 physical; keep-1
  occupies the spurious). Overlaps of the difference function with the spin-up orbitals of the same κ:
  5s coefficient −0.6516 (42.5% weight, E = −27.284), 7s −0.4608 (21.2%, E = −0.435), the remainder
  continuum — a quotient of −6.76 Ha is exactly that mixture.
* 6p (κ = 1): difference Ritz **−2.645814 Ha** against p3/2 −2.157693 (5p1/2 overlap weight 22.6%,
  7p1/2 38.4%). The m = ±½ blocks keep-2, so the spurious −2.65 state (⟨r⟩ = 1.597 bohr in the converged
  levels) displaces the true p3/2 (−2.15); the m = ±3/2 blocks exclude κ = 1 and stay sane.

In the sane-B field the same difference functions sit at +1.154 Ha (6s) and +1.596 Ha (6p κ = 1) with no
5s/5p admixture above the 0.01-coefficient reporting floor — the B(r) transition integral into the
(n−1) state cancels there, which is why every sane solve was unaffected. The quotient is a property of
the continuum difference function, not quadrature noise: re-assembly at h = 0.004 reproduces the residual
(1.484e−7) and −6.756886 Ha to all printed digits. Occupying the spurious states deposits their densities
and the iteration converges to a stationary point of the truncated scheme: exotic total −46326.108856 Ha,
4.85 Ha below its unpolarised value — against a polarisation gain of 0.224 Ha once fixed.

**Fix.** Per m_j block, select the physical count of Ritz states by first-basis weight (Σ c² over the
first, spin-up-derived basis functions), energy breaking ties, instead of by lowest energy. In every
block examined the separation is clean (physical w = 1.0000, difference-function states w = 0.0000), and
the sane configurations are bitwise unchanged (saneA −46323.649890, saneB −46323.759757 Ha before and
after). A regression test (`polarised_dirac_keeps_the_physical_6s_state_at_rg`, inline in
`kohn_sham.rs`) asserts the exotic configuration sits above the sane one and its 6s levels above
−5.5 Ha.

**Rg after the fix.** The exotic configuration solves at −46321.480501 Ha, +2.279256 Ha above sane-B;
the occupation search returns 5f14 6d9 7s2 at −46323.759757 Ha and `ground_pair` gives IE = 11.0264 eV
(the artifact was 74.9486 eV).

Curve B rerun under the fix (release sweep, 409.00 s against 1434.88 s before): **51/52 genuine
tracked within 1.0 eV (band ≥ 40), MAE 0.2690 eV (was 0.3925), basin artifacts 0, unsolved 2** —
Ho (Z = 67, pair `NotConverged` at residual 5.5e−4) and Er (Z = 68, residual 7.4e−5) — against
45/49, artifacts Tm/Lr, unsolved Pm/Sm/Eu measured 2026-12-26. The selection defect was not Rg-only:
Pm/Sm/Eu now converge genuine (deltas +0.140/+0.128/+0.153 eV), Tm and Lr are genuine (IE 6.4625
and 5.1909 eV, deltas +0.278/+0.231; the spurious cation values were 38.0271 and 41.4653 eV), and the
untracked tail Z = 109…118 is finite and plausible throughout (Mt 9.4021, Ds 10.1725, Rg 11.0264,
Cn 12.0013, Nh 7.6507, Fl 8.9125, Mc 5.7081, Lv 6.8845, Ts 7.8626, Og 8.9929 eV). The only genuine
tracked miss beyond 1.0 eV is Hs108 (+1.1233 eV). Ho/Er move the other way: their pre-fix pair values
(4.6197 and 3.5113 eV) were spurious-contaminated — more than 1 eV from tracked in any case — and the
honest post-fix behaviour is the stiff-mode `NotConverged` stall, which joins the separate
SCF-acceleration workstream already recorded for Tm/Lr. The other Dirac hard gate is unchanged:
`atom_reference` (RLDA leg against the dftatom pin, Z = 1…92) passes, and the library suite passes
at 502 tests (the new regression included). Curve A is non-relativistic LB94 and does not traverse
`second_variation`; it is untouched.

### Ho/Er stalls pin-pointed to the Gram-Schmidt threshold; Curve B complete (2026-12-27)

This supersedes the two stall narratives above: the Tm/Lr probe verdict ("genuine Anderson stalls
remain; a real fix needs stiff-mode SCF acceleration") and the previous addendum's assignment of
Ho/Er to that workstream. Both were defects in the polarised-Dirac assembly in `second_variation`,
and both are fixed: the Ritz-state selection (previous addendum), and now the Gram-Schmidt
inclusion threshold for the orthogonalised opposite-spin difference function.

**Diagnosis.** Post-selection-fix Curve B left Ho (Z = 67, pair `NotConverged` at residual
5.5e−4) and Er (Z = 68, 7.4e−5) unsolved. A continuation replica showed the failure is the
*neutral cold solve* itself — the Madelung base 4f11 6s2 / 4f12 6s2 through `ground()` returns
exactly those residuals; the cation path is never reached (the cold Ho cation solves in 15
iterations; Dy, the 4f10 control, converges). Temporary trace instrumentation (reverted) showed
the signature: residual ~1e−3 by iteration 10, energy stable to ~1e−5 Ha, then a limit cycle
between 7e−5 and 2e−3 hartree through all 320 iterations (spikes to 8.6e−2), with the occupied
4f pattern constant (same eleven states, homo level jittering at 1e−5) — not occupation flipping.
Failure counters recorded zero orbital failures and zero salvage events: not radial-solver
failures either. The cycle persists under plain damping at β = 0.35, 0.1 and 0.02 out to 2000
iterations and under Anderson at MIX = 0.1: not a slow linear stiff mode, and not Anderson
overshoot alone.

Threshold experiments (temporary builds, trace panics) then isolated it in one variable. With
the production inclusion rule `residual > 1e-9` Ho/Er stall; at 1e−8 and 1e−7 they still stall;
always-include (threshold 0) stalls; **at 1e−6 both converge — Ho in 15 iterations, Er in 13**.
The culprit zone is residuals in (1e−7, 1e−6]: at the converged fields Ho's 3s/3p/3d/4s/4p
shells sit at 1.9e−7…5.6e−7 (Er similar), where the difference function is formed by amplifying
the tiny up/down difference by 1/√residual ≳ 1000 and injects an ill-conditioned soft direction
into the density response. Excluding the difference function when the spin pair differ by less
than ~1e−3 in amplitude removes the cycle.

**Fix.** Threshold 1e−9 → 1e−6 in `second_variation`, with the reasoning recorded at the site,
and a regression test (`polarised_dirac_converges_at_holmium_and_erbium`). Measured cost of the
exclusion: Dy total +2.5e−4 Ha against the 1e−9 value (−12160.474001 vs −12160.474247), Tm
+2.4e−5 Ha; no other Curve B ionisation energy moved by more than 0.005 eV.

**Curve B rerun under the fix** (release sweep, 327.15 s): **53/54 genuine tracked within
1.0 eV (band ≥ 40), MAE 0.2685 eV, unsolved rungs 0, basin artifacts 0.** The only genuine miss
beyond 1.0 eV remains Hs108 (+1.1233 eV). Ho now reads IE 6.2727 eV (Δ +0.2512) and Er 6.3688 eV
(Δ +0.2611) by the basin-consistent pair. Progression across the two assembly fixes: 45/49
(Tm/Lr artifacts, Pm/Sm/Eu unsolved) → 51/52 (Ho/Er unsolved) → 53/54 clean. `atom_reference`
passes unchanged and the library suite passes at 503 tests. There is no remaining stiff-mode
stall in the Curve B band; the SCF-acceleration workstream recorded earlier is closed by
removal of its cause, not by a new mixer.

**LB94+Dirac measured against the Dirac band (2026-12-27).** The production functional's potential
was run through the Dirac band machinery unchanged (release sweep, 399.41 s): `Functional::Lb94`
with Dirac kinematics, spin-polarised, `ground_pair` — i.e. the identical energy definition to
production Curve A (LSDA energy at the density the LB94-corrected potential settles), differing
from Curve B only in the potential. Results over Z = 55..=118: 63 of 64 rungs solve; the
exception is Dy (Z = 66), whose `ground_pair` returns `NotConverged` at residual 7.5e-4 Ha under
LB94+Dirac though it converges under LSDA+Dirac (IE 6.1739 eV, Δ +0.2348 eV) — the one regression,
recorded below. Of the 53 tracked solves, 52 sit within 1.0 eV, MAE 0.1575 eV, median |Δ|
0.0935 eV, 44 within 0.30 eV; the sole |Δ| > 1 eV miss is again Hs108 (+1.02 eV, against
+1.12 eV under LSDA+Dirac).

Head-to-head on the 53 tracked elements both methods solve, LB94+Dirac is closer on 44,
LSDA+Dirac on 9. The LSDA+Dirac errors in this band are systematically positive (48/53, mean
+0.242 eV, median +0.222 eV — the valence electron overbound); the van Leeuwen–Baerends tail
correction removes most of that bias (LB94+Dirac: mean +0.089 eV, median +0.065 eV, 40/53
positive) without introducing a compensating underbinding: the worst per-element regression is
Np93 (−0.396 eV against −0.228 eV, a 0.17 eV error increase), while Lu71 (+0.333 → +0.097 eV),
No102 (+0.372 → +0.174 eV), Fr87 (+0.230 → +0.017 eV) and Cs55 (+0.217 → +0.017 eV) all improve
by 0.2 eV or more. On accuracy the Dirac band should therefore run the production functional,
exactly as Curve A already does non-relativistically.

The blocker to promotion is Dy. Its stall under LB94+Dirac sits at the same ~1e-3 residual
plateau as the Ho/Er stalls the Gram–Schmidt threshold fix closed, and the working hypothesis is
the same mechanism with the potential shifted: the LB94 correction moves a 4f opposite-spin
difference function's Gram–Schmidt residual across the 1e-6 inclusion boundary. Not diagnosed in
this pass. Curve B as shipped remains Dirac/LSDA (its pre-registered definition, bands
untouched); promoting the band to Dirac/LB94 is measured-ready pending the Dy convergence fix,
and would read 52/54 within 1.0 eV counting Dy as a miss — comfortably inside the ≥40 band term
either way.

**Dy diagnosed and fixed; Curve B promoted to Dirac/LB94 (2026-12-27).** The Dy stall traced to
the Gram–Schmidt inclusion threshold, by per-shell-κ residual instrumentation over the four Dy
legs (LB94/LSDA × neutral/cation, cold): under LB94+Dirac the neutral 4p κ=−2 residual pins at
~1e-6 (median 1.01e-6, max 1.81e-6) and crosses a 1e-6 threshold 23 times in 320 iterations —
the difference function flips in and out of the basis and the SCF cycles at 7.5e-4 Ha for the
full cap; the 4d pair (residuals 4e-6..1e-5) stalls the LSDA cold cation by constant inclusion
(the leg `ground_pair` continuation exists to avoid, but the same mechanism). Raising the
threshold to 1e-5 (PR #409) fixes both (25 and 13 iterations, regression-tested) and sits in
the measured gap below the physical spin splittings (5s/5p/4f/6s at residuals ≥1.5e-4). The
shipped Dirac/LSDA gate revalidates at the new threshold unchanged in substance: 53/54 within
1.0 eV, MAE 0.2683 eV, zero unsolved rungs and artifacts, max per-element IE move 0.0068 eV
(Dy −0.0003 eV), Curve A identical.

Curve B therefore now runs the production functional under Dirac kinematics (`dirac()` in
`tests/ladder_curve.rs`; band terms untouched, ≥40/54). Re-measured at promotion (release sweep
of the gate binary, 311.60 s): **53/54 genuine within 1.0 eV, MAE 0.1560 eV, no unsolved rungs,
no basin artifacts**; Dy solves (IE 6.0140 eV, Δ +0.0749 eV — LSDA+Dirac read +0.2346 eV),
Ho/Er tighten to +0.0874/+0.0928 eV (from +0.251/+0.261 eV under LSDA+Dirac), and Hs108 remains
the sole miss at +1.0160 eV. Against the @1e-6 LB94 probe sweep no IE moved by more than
0.0344 eV (Ir77), so the threshold raise costs the promoted band nothing measurable. The
Dirac/LSDA numbers above stand as the comparison record; the gate's method is now Dirac/LB94.

**M2 exit met (2026-12-27).** The two fidelity ledgers M2-PLAN §4 requires are now both published
and CI-checked. Molecular: `docs/M2-FIDELITY-MATRIX.json`, 30/30 rows pass — the molecule ledger of
record per D17 (measured legs from open literature per D16; the tracked manifest's molecule section
stays enumerated-empty by design, each row carrying a `reference_ledger` pointer: one fact, one
ledger). Atomic: `docs/M2-ATOMIC-FIDELITY-MATRIX.json`, built by `tools/build-atomic-fidelity.mjs`
from the promotion sweep logs (SHA-256 recorded in its provenance) and validated by
`tools/check-atomic-fidelity.mjs` — per-element residuals for all 118 elements under production
LB94 (108 graded: 86 within 1.0 eV, 48 within 0.30 eV, MAE 0.5979 eV, RMS 0.8756 eV, worst Md101
at 2.5597 eV — the non-relativistic tail the Dirac band exists to repair), Z=55..118 under
Dirac/LB94 (54 graded: 53 within 1.0 eV, 45 within 0.30 eV, MAE 0.1560 eV, RMS 0.2444 eV, worst
Hs108 at 1.0160 eV), and the Dirac/LSDA comparison record beside them (MAE 0.2683 eV). Z=109–118
stand computed-ungraded with the reason recorded: no measured neutral first ionisation energy
exists for them anywhere, so there is nothing honest to grade against. Uncertainty-normalised
residuals are published per row (null only at Rn86, whose source publishes no uncertainty); they
run >>1 wherever the reference uncertainty is small, which is the correct statement that the
residuals are method error. The typed-refusal inventory (unbound anion sentinels, bound-sentinel
positive controls, unsupported charge/shell guards, non-converged rungs counted, never
substituted) is recorded in the matrix and gated in the same tests.

M2-PLAN §4 is therefore met and the plan's status flipped to complete; ROADMAP's M2 row records
the same. The manifest stays `partial` — deliberately, and for the two reasons D17 scopes: the
unmeasurable tail and the unassessed NIST licences. Hs108 remains the single tracked element
outside 1.0 eV in both curves, inside the pre-registered bands; closing it is frontier work on
the functional/relativity treatment, not an M2 exit term.
