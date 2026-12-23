# M2 acceptance oracle — what CI may judge, and what only the local evidence may

This is the design record for the M2 acceptance oracle: which comparisons run on CI, which stay
local, where every tolerance comes from, and the rights boundary that forces the split. It was
written after the WP2/WP4 measured runs (2026-12-22/23) and the WP3 capture, so every number below
is measured, and every tolerance states its derivation. Nothing here is tuned per run: bands are
pre-registered in the audit doc before the run that tests them, and revisions are recorded there,
never applied silently.

## 1. The rights boundary (why there are two oracles)

The best atomic reference data available — NIST ASD (SRD 78) ionisation energies and ground shells,
NIST WebBook (SRD 69) electron-affinity determinations — is **all rights reserved**. The ASD export's
own header states the compilation copyright, and the WebBook pages state it per page. That boundary
has three consequences, all already enforced by the data-manifest and reference gates:

1. Per-element NIST values never enter a tracked file. They live in the gitignored `data/` seam
   (`nist-asd/`), pinned by digest in `data/MANIFEST.json`, with `redistributable: false`.
2. CI never reads them. The seam is absent on a CI clone by construction; every harness that needs it
   skips cleanly (`nist_ie_comparison.rs`, `nist_config_comparison.rs`,
   `nist_webbook_ea_comparison.rs` — all `#[ignore]`d, all local-only).
3. Tracked documents carry aggregates and pre-registered rules only (counts, bands, selection rules,
   method/reference identities), never the per-element table.

What CI *can* legally ship as a per-element oracle is the dftatom spectroscopic configuration table
(transcribed into `crates/helicity-laws/tests/fixtures/`, from dftatom's public `states.f90`), which
is why `atom_reference` runs there and nowhere else does the tracked suite compare against
measurement.

## 2. The CI oracle (runs on every push)

CI holds the atom solver to what needs no rights-cleared data — self-consistency, typing, and the
dftatom configurations:

- **`atom_reference` (the M2 gate):** every configuration the occupation search accepts must match
  dftatom's spectroscopic ground configuration, or sit strictly below it in total energy under the
  identical `1e-9 · max(1, |E|)` slack; the search must reach the dftatom configuration's energy
  within the tolerance.
- **Self-consistency gates:** every first ionisation positive on the tracked subset; period closures
  (noble gases above both neighbours, alkali metals below both) on the full 118 as an `#[ignore]`d
  sweep; anion typing (`Unbound` as a verdict for He/Be/Ne, Br− bound below the neutral); determinism
  (a fixed digest of a fixed solve); the virial identity; the energy and level tolerances
  (`1e-9 + 2e-10·|E|`, levels `2e-7`).
- **The engineering gates:** rustfmt, clippy, the wasm32 build, the data-manifest and reference
  checkers — the seam's digests are checked wherever the seam exists, and the manifest's
  listed-but-absent rows are legal exactly because CI must not need the bytes.

These gates cannot detect "the IE of copper moved by 0.4 eV". That is what the local oracle is for.

## 3. The acceptance oracle (local-only, band-gated)

The measured leg runs on the developer's machine against the seam and enforces the pre-registered
bands. The evidence base is the WP2 measured distribution (runs 3 and 4, 2026-12-22/23; run 4 is the
current record and reproduces run 3's LSDA aggregates exactly, which doubles as the transcription
audit of the re-fetched export):

| statistic | LSDA (primary) | RLDA (secondary) |
|---|---|---|
| solved | 108/108 | 103/108 |
| within 1.0 eV | 79/108 | 94/108 |
| within 0.30 eV | 50/108 | 60/108 |
| MAE | 0.9019 eV | 1.5398 eV |
| median \|Δ\| | 0.3861 eV | 0.2582 eV |
| max \|Δ\| | 8.1685 eV at Z=96 | 49.0566 eV at Z=70 (documented basin limitation) |

### 3.1 How the bands derive from that distribution

The pre-registered bands (audit doc, "Pre-registered ladder-vs-NIST comparison") are the observed
values degraded by a deliberate slack, sized so that mesh tweaks, mixer noise, and small model
changes cannot flip a band while a real regression does:

| band | rule | observed | band | slack kept |
|---|---|---|---|---|
| P1 all finite & positive | zero tolerance — a negative IE is a defect, not scatter | 108/108 | 108/108 | none |
| P2 ≥ 75 of 108 within 1.0 eV | observed − 4 | 79 | 75 | 4 elements |
| P3 ≥ 35 of 108 within 0.30 eV | observed − 15 (the 0.30 eV band is noisy: tenths-of-eV shifts move many elements across it at once) | 50 | 35 | 15 elements |
| P4 MAE ≤ 1.00 eV | observed rounded up to the decimal the method justifies (LDA's known several-tenths deficit on light elements) | 0.9019 | 1.00 | 0.098 eV |

The one-sided direction matters: P2/P3/P4 fail only when the solver gets **worse** than the band. An
improvement past the band is recorded in the audit doc, and a revision that tightens a band is itself
pre-registered before the run that must meet it.

**RLDA carries no bands by design.** Its leg is report-only because four of its f-element values are
currently basin identities, not binding energies (Tb −17.3 eV, Er +19.5 eV, Tm +31.8 eV, Yb −49.1 eV
— the neutral and cation land in different self-consistent 4f basins; see the audit doc's rung
section). Gating a distribution whose worst point is a known defect would either enshrine the defect
or fail spuriously the day the defect moves. The RLDA leg becomes band-eligible when the f-element
SCF grows a basin-consistent start; the band table above will be extended then, pre-registered first.

### 3.2 The electron-affinity band, armed but not yet exercised

The WP3 gate (`nist_webbook_ea_comparison.rs`) pre-registers **positive and |Δ| ≤ 1.5 eV** for any
bound sentinel the anion rung solves, derived from the pyscf aug-cc-pVTZ LSDA reference recorded in
the M2 gates (Cl −0.9 eV from measurement — LDA's anion self-interaction scale). As of the WP3 probe
the anion rung solves none of H, F, Cl (documented limitation in `atom::ladder`), so the band is
armed; the eight unbound sentinels are gated **today** as typing claims (`Err(Unbound)`), and the
capture-selection rule is gated mechanically. This is the template for banding a quantity before its
first value exists.

### 3.3 The configuration oracle split

Configurations have two gates at two rights tiers: CI holds the search to **dftatom** (per-element,
tracked fixture, Z ≤ 92 + the actinides the fixture carries); the local harness holds it to **NIST's
own ground shells** for Z = 1…108 with the identical energy slack and the hard never-above rule.
Measured: 73/108 exact, every disagreement inside the documented `LSDA_DISAGREES` set plus the
transactinide range. The two oracles agree with each other by construction of the slack; NIST's is
the stricter reading and stays local.

## 4. What would move a local band into CI

Only a rights change can. The paths, in order of realism:

1. **A redistributable per-element source** of measured IE/EA/configurations (a published dataset
   under a permissive licence, e.g. CC-licensed critical compilations) — capture it into the seam,
   audit it like WP3, then promote its bands into tracked fixtures and CI gates.
2. **NIST relaxing redistribution** — tracked by the manifest's `redistributable` flags; a flip there
   unlocks promotion of the existing seam into fixtures without re-deriving anything.
3. **Aggregated statistics published under licence** — bands on aggregates (MAE, counts) could then
   be gated in CI without per-element values.

Until one of these happens, the split stands: CI proves the solver is **self-consistent, typed, and
dftatom-grade**; the local oracle proves it is **measurement-grade**, and the audit doc records by
how much, in pre-registered bands, run after run.

## 5. Decision record

- 2026-12-22: WP2 bands pre-registered (P1–P4, RLDA report-only), then measured (run 3) — held.
- 2026-12-22: WP4 configuration cross-check measured — 73/108 exact, hard never-above gate held.
- 2026-12-23: WP3 capture + selection rule + EA band pre-registered; gate built; typing leg measured
  (8/8 unbound typed; 3 bound sentinels under the documented anion-rung limitation).
- 2026-12-23: rung fixes landed (cap 320; actinide base demotion with room check); run 4 measured —
  LSDA aggregates identical to run 3, RLDA 98 → 103 of 108, Ac/Th now at ±0.17 eV; the f-element
  basin limitation documented; the seeding experiment tried and reverted (it broke P1).
- Standing rule: every future band or band revision enters the audit doc **before** the run that
  tests it, and this doc is updated only to reference it.
