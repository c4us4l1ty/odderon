# NIST ASD ionisation-energy export — local only

These local source bytes were supplied for the M2 audit. They are intentionally excluded from Git and must not be
copied into releases: the saved NIST landing page/disclaimer states U.S. Department of Commerce copyright, “All
rights reserved,” and that NIST reserves the right to charge for the data in the future. This repository has not
established permission to redistribute the export.

## Files retained in this workspace

- `nist_asd_ionization_energies_Z1-110_full_unedited.csv` — primary unedited CSV export.
- `nist_asd_neutral_only_derived_Z1-110.csv` — convenience filter, verified byte-field-by-field against neutral
  rows in the primary export; do not use as the provenance root.
- `query_details.txt` — query URL, output settings, reported database version and retrieval timestamp.
- `ie_results_page_simple.html` — independent HTML rendering; its 108 neutral rows match the CSV values and
  reference IDs.
- `nist_database_disclaimer.html` — saved NIST data-use disclaimer.

The primary export SHA-256 is
`cda6e8fcb45f5d9fdd9b0963c45e2a6280d2dbef34fc7c692ebc69616d121d17`.

## Validated coverage and unresolved provenance

Run the export audit and self-test:

```sh
node tools/audit-nist-asd-ionization.mjs \
  data/nist-asd/nist_asd_ionization_energies_Z1-110_full_unedited.csv \
  data/nist-asd/nist_asd_neutral_only_derived_Z1-110.csv \
  data/nist-asd/query_details.txt \
  data/nist-asd/ie_results_page_simple.html
node tools/audit-nist-asd-ionization.mjs --selftest
```

The audit finds 6,019 numeric source rows plus 11 NIST note/footer rows; exactly one neutral row for each Z=1…108;
no neutral entries for Z=109–110 and no records above Z=110; and an exact match between the derived CSV and the
neutral filter of the full CSV. Neutral Z=86 has no uncertainty reported. The NIST table marks some values with
prefix/suffix delimiters; retain these markers and references rather than normalizing them away.

The query details report retrieval at `2026-12-22T05:15:01Z`, which is later than the current session date
`2026-12-19`. This timestamp must be reconciled before it is used as verified `retrieved_at` provenance. NIST ASD
is version 5.12, last data-content update November 2024, DOI `10.18434/T4W30F`. These facts do not resolve the
redistribution restriction. The current benchmark manifest therefore remains unpopulated from this source until
retrieval-date provenance and rights are resolved; missing NIST coverage above Z=108 must remain explicit rather
than fabricated.
