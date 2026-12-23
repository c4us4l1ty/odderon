# M2 atomic reference source audit — NIST ASD export

**Disposition: primary-source export structurally verified; benchmark ingestion pending.** The NIST Atomic
Spectra Database (ASD) Ionization Energies export and its query evidence were retrieved for the M2 audit in this
workspace. The audit below checks structure, coverage, and cross-file consistency. It does not grant
redistribution rights or certify every underlying evaluated value.

## Source and query

- Source page: <https://physics.nist.gov/PhysRefData/ASD/ionEnergy.html>
- Query endpoint and exact settings: retained in local-only `data/nist-asd/query_details.txt`.
- Reported database: NIST Standard Reference Database 78, v5.12; last data-content update November 2024.
- DOI: <https://dx.doi.org/10.18434/T4W30F>
- Source version and terms evidence: NIST landing page and citation block fetched with the export; the
  copyright/charging notice is quoted in `data/nist-asd/README.md`.
- Primary CSV SHA-256: `39bf6b87eb1b09e426a69af3fa3f34a9aee6a81cf02e61849fe06f438eb2f901`.
- Derived neutral CSV SHA-256: `f54c2103c04124cde73882b5300309371ac6e9951106132819062795b56190cd`.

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
   deliberately not checked into Git. Do not copy the numeric rows into a tracked manifest or fixture without rights
   clearance. The NIST quality disclaimer also disclaims warranties for errors or omissions.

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

The deferred capture is done (fetched 2026-12-22): `data/nist-asd/nist_webbook_ea_bound_H_F_Cl.csv`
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
  Thomas-Fermi seeds all fail `Unbound` for H, F, Cl; the documented iteration limitation in
  `atom::ladder` covers chlorine and selenium, and the same tail blindness explains the rest), so the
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
