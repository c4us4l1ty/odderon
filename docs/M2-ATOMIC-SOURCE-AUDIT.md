# M2 atomic reference source audit — NIST ASD export

**Disposition: primary-source export structurally verified; benchmark ingestion pending.** The user supplied the
unedited NIST Atomic Spectra Database (ASD) Ionization Energies export and its query evidence. The audit below
checks structure, coverage, and cross-file consistency. It does not grant redistribution rights or certify every
underlying evaluated value.

## Source and query

- Source page: <https://physics.nist.gov/PhysRefData/ASD/ionEnergy.html>
- Query endpoint and exact settings: retained in local-only `data/nist-asd/query_details.txt`.
- Reported database: NIST Standard Reference Database 78, v5.12; last data-content update November 2024.
- DOI: <https://dx.doi.org/10.18434/T4W30F>
- Source version and terms evidence: local-only NIST landing page, query result HTML, and database disclaimer.
- Primary CSV SHA-256: `cda6e8fcb45f5d9fdd9b0963c45e2a6280d2dbef34fc7c692ebc69616d121d17`.
- Derived neutral CSV SHA-256: `9f571497e2995fee1942a78264821bdf21d99c455b8ac5a0a1fffe2e664c0f2b`.

The full export contains **6,019 numeric atomic rows** and 11 trailing NIST note/footer rows. Selecting ion charge
0 yields exactly one neutral-atom record for each Z=1…108. There are no neutral rows for Z=109 (Mt) or Z=110
(Ds), and no rows for Z=111…118. The supplied derived CSV was compared field by field against the neutral rows
from the unedited export and matches exactly. An independent check of all 108 neutral entries against the saved
NIST HTML rendering also found matching species, energy, uncertainty, and reference identifiers.

The neutral row for **Z=86 (Rn)** has no uncertainty reported; the source HTML explicitly says that uncertainties
of some listed values are unknown. Seven neutral records carry square-bracket value delimiters, three carry
parentheses, and 98 have no delimiter. These NIST markers and per-row bibliography identifiers must be preserved;
they are not stripped or treated as a substitute for the separate uncertainty column.

Re-run the reproducible structure/coverage audit with:

```sh
node tools/audit-nist-asd-ionization.mjs \
  data/nist-asd/nist_asd_ionization_energies_Z1-110_full_unedited.csv \
  data/nist-asd/nist_asd_neutral_only_derived_Z1-110.csv \
  data/nist-asd/query_details.txt \
  data/nist-asd/ie_results_page_simple.html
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

1. **Retrieval-date conflict.** The supplied query details report `2026-12-22T05:15:01Z`, but the current session
date is `2026-12-19`. The export's actual retrieval date cannot be recorded as verified until that discrepancy is
resolved. The version/content date is internally consistent and is not affected by this conflict.
2. **Rights.** The saved NIST landing page says “All rights reserved” and that NIST reserves the right to charge
for these data in the future. No redistribution permission has been established. The user chose local-only
retention. The source bytes are retained only in the ignored, local `data/nist-asd/` workspace seam; they are
deliberately not checked into Git. Do not copy the numeric rows into a tracked manifest or fixture without rights
clearance. The NIST quality disclaimer also disclaims warranties for errors or omissions.

The user could not confirm the future-dated retrieval timestamp and asked us to choose the cautious treatment. It
remains exactly as reported in the query details but **unverified**; neither that date nor the current session date
is substituted as verified provenance.

The current checked-in reference manifest therefore still reports **0/118** accepted first-ionisation records.
This is not a rejection of the source values: it is the explicit boundary between a verified local source export
and benchmark data that is ready to distribute and use as an M2 acceptance oracle. NIST directly supports only
108 neutral atoms here. The remaining ten targets must stay missing/unsupported unless another traceable source
is approved; do not invent entries for them.
