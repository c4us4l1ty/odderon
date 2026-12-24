# NIST ASD ionisation-energy export — local only

These local source bytes were supplied for the M2 audit. They are intentionally excluded from Git and must not be
copied into releases: the NIST landing page states U.S. Department of Commerce copyright, "All rights reserved,"
and that NIST reserves the right to charge for the data in the future. This repository has not established
permission to redistribute the export.

## Files retained in this workspace

The seam was re-captured on **2026-12-23T19:07Z** from the same query URL after the original local bytes
(2026-12-23T14:00Z, full CSV SHA-256 `39bf6b87eb1b09e426a69af3fa3f34a9aee6a81cf02e61849fe06f438eb2f901`,
21725 bytes) were lost with their workspace. The re-capture went through the same page-fetch tooling, so the
stored byte form is this capture's normalisation (plain CSV quoting) rather than a bit-copy of the lost file;
content integrity is established by `tools/audit-nist-asd-ionization.mjs` (PASS: 202 numeric rows, 108
neutrals Z=1..108 exactly, Rn's missing uncertainty preserved, derived parity) and by both consuming gates
reproducing the documented aggregates from the rebuilt files (`nist_ie_comparison`: LDA 108/108 solved, 79
within 1.0 eV, 50 within 0.30 eV; `nist_config_comparison`: 73/108 exact with the documented disagreement
set).

- `nist_asd_ionization_energies_Z1-110_full_unedited.csv` — primary export: 202 data rows (108 neutrals
  Z=1..108 plus 94 Ds ion-stage rows) and 11 NIST note/footer rows, 22,676 bytes.
  SHA-256 `48578cb73510957df39cac1c375706ff57b6aabe8e9c3ff10edafc2bf72c8256`.
- `nist_asd_neutral_only_derived_Z1-110.csv` — convenience filter of the 108 neutral rows; verified equal to
  the neutral filter of the primary export by the audit. Do not use as the provenance root.
  SHA-256 `606183d22ddb9843bae94d0481facdf34607813a2c3cd1ded203a5ec228bdb4f`.
- `query_details.txt` — query URL, output settings, reported database version and retrieval timestamp.

Format note: NIST's own `format=2` output wraps every field as `="…"` with `""` for embedded quotes. The stored
CSV keeps the field values byte-verbatim but quotes them plainly (equivalent CSV; the audit's `normalize()`
accepts both forms). The `_unedited` in the file name refers to the data values, which are unedited.

No HTML rendering file is retained: the page-fetch tooling available here renders HTML to Markdown, so the
audit's optional HTML parity argument is omitted (passed as `null`). Row-count parity was instead confirmed
against NIST's own "202 Data Rows Found" result header for the same query, and 18 individual rows — including
all four chunk-boundary rows — were re-queried from NIST and matched field-for-field.

## Validated coverage and provenance

Run the export audit and self-test:

```sh
node tools/audit-nist-asd-ionization.mjs \
  data/nist-asd/nist_asd_ionization_energies_Z1-110_full_unedited.csv \
  data/nist-asd/nist_asd_neutral_only_derived_Z1-110.csv \
  data/nist-asd/query_details.txt
node tools/audit-nist-asd-ionization.mjs --selftest
```

The audit finds 202 numeric source rows plus 11 NIST note/footer rows; exactly one neutral row for each
Z=1…108; no neutral entries for Z=109–110 and no records above Z=110; and an exact match between the derived
CSV and the neutral filter of the full CSV. Neutral Z=86 (Rn) has no uncertainty reported. The NIST table marks
some values with prefix/suffix delimiters; these markers and the reference IDs are retained rather than
normalised away.

Query scope: `spectra=H-Mt I;Ds` — neutrals for elements 1..108 (NIST has no Mt I or Ds I value, so neither
appears) plus Ds ion stages VI..CX with stages XXII..XXXII absent because NIST lists no values for them.
Re-capture at `2026-12-23T19:07:00Z` from
`https://physics.nist.gov/cgi-bin/ASD/ie.pl?spectra=H-Mt+I%3BDs&units=1&format=2&order=0&at_num_out=on&sp_name_out=on&ion_charge_out=on&el_name_out=on&seq_out=on&shells_out=on&level_out=on&ion_conf_out=on&e_out=0&unc_out=on&biblio=on`.
NIST ASD is Standard Reference Database 78, version 5.12, last data-content update November 2024,
DOI `10.18434/T4W30F`. These facts do not resolve the redistribution restriction. The current benchmark
manifest therefore remains unpopulated from this source; missing NIST coverage above Z=108 must remain
explicit rather than fabricated.
