# NIST ASD ionisation-energy export — local only

These local source bytes were supplied for the M2 audit. They are intentionally excluded from Git and must not be
copied into releases: the NIST landing page states U.S. Department of Commerce copyright, "All rights reserved,"
and that NIST reserves the right to charge for the data in the future. This repository has not established
permission to redistribute the export.

## Files retained in this workspace

- `nist_asd_ionization_energies_Z1-110_full_unedited.csv` — primary export: 202 data rows (108 neutrals
  Z=1..108 plus 94 Ds ion-stage rows) and 11 NIST note/footer rows, 22,680 bytes.
  SHA-256 `baccb5c96084a3b038f3effc4e7c390d0e72e11793c81706eefe3bbceb884827`.
- `nist_asd_neutral_only_derived_Z1-110.csv` — convenience filter of the 108 neutral rows; verified equal to
  the neutral filter of the primary export by the audit. Do not use as the provenance root.
  SHA-256 `f54c2103c04124cde73882b5300309371ac6e9951106132819062795b56190cd`.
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
Retrieval at `2026-12-22T17:28:30Z` from
`https://physics.nist.gov/cgi-bin/ASD/ie.pl?spectra=H-Mt+I%3BDs&units=1&format=2&order=0&at_num_out=on&sp_name_out=on&ion_charge_out=on&el_name_out=on&seq_out=on&shells_out=on&level_out=on&ion_conf_out=on&e_out=0&unc_out=on&biblio=on`.
NIST ASD is Standard Reference Database 78, version 5.12, last data-content update November 2024,
DOI `10.18434/T4W30F`. These facts do not resolve the redistribution restriction. The current benchmark
manifest therefore remains unpopulated from this source; missing NIST coverage above Z=108 must remain
explicit rather than fabricated.
