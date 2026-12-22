# Test vectors — real bytes, not a skeleton

`fe56-mt102.endf` is the `MF=3 / MT=102` section of the ENDF/B-VIII.0 ⁵⁶Fe evaluation, and it is here because a
parser tested only against a hand-written skeleton has never met an evaluation. The MT=16 and MT=103–107 adapter
tests use a small hand-authored ENDF-format table in `rate.rs` solely to test mappings and source gates; it is
synthetic, not an evaluated-data fixture, and carries explicit synthetic provenance.

## Reaction semantics audited for the adapter

The adapter currently derives only neutron-induced MF=3/MT=16, MT=102, and MT=103–107 reactions. MT=16 is `(n,2n)`: the
reaction multiset is `n + (A,Z) → n + n + (A−1,Z)`. MT=102 is `(n,γ)`: for the tracked nuclides, it is
`n + (A,Z) → (A+1,Z)`; the emitted photon is not a nuclide in the reaction ledger. MT=103–107 emit, respectively,
a proton, deuteron, triton, helium-3 nucleus, or alpha particle, plus a residual when one exists. Their residual
`(A,Z)` follows by subtracting ejectile baryon number and charge from the incoming neutron-plus-target totals.
Products are stored as multisets, so repeated ejectiles remain explicit and each mapping's integer balance is
checked by `Reaction::new`; excited-state subranges are intentionally collapsed to the residual nuclide identity.

The semantics were checked against two independent references: the NNDC ENDF MT table
([MT values](https://www.nndc.bnl.gov/endf/help.html)) and the Cross Section Evaluation Working Group's
[ENDF-102, Data Formats and Procedures for the Evaluated Nuclear Data File](https://www.oecd-nea.org/dbdata/data/endf102.htm)
(Appendix B; PDF edition [2001](https://www.oecd-nea.org/dbdata/data/manual-endf/endf102_2001.pdf)). Both identify
MT=16 as production of two neutrons plus a residual, MT=102 as radiative capture, and MT=103–107 as proton,
deuteron, triton, helium-3, and alpha production with a residual. The OpenMC MT-name table is used as a secondary
implementation cross-check, not as the primary semantics authority.

The original ENDF/B-VIII.0 Fe-56 fixture below remains the real-data/provenance test for MT=102. No evaluated MT=16
file was copied into this repository in this step; the mapping test deliberately makes no evaluated-data claim.

| | |
| --- | --- |
| Source | `https://www.nndc.bnl.gov/endf-b8.0/zips/ENDF-B-VIII.0_neutrons.zip` |
| File in the archive | `ENDF-B-VIII.0_neutrons/n-026_Fe_056.endf`, lines **13265–13321** |
| Retrieved | 2026-12-16 |
| SHA256, this file | `da86fffc7bf81120411e7a7de1f965d4f51205e907e2cb2f9721d1e35bc457a4` |
| SHA256, section in the original | the same hash — the transcription is **byte-identical**, verified on arrival |
| SHA256, whole Fe-56 file | `b8bb897c76f85f7a22a989949c5c353e6b6541278b555b88be3a53102184bbae` |
| Class record | `endf-b-viii` in `src/classes.json`, **OPEN**, `US-GOVERNMENT-WORK` |

## Why this is not under `data/`

`DATA-LICENSING.md` §3.2 requires a manifest row for every file the **game** ships. This file is not shipped: it is
a test vector, compiled into the test binary only, and the game has no `data/` directory at all. Keeping it beside
the tests is what makes that distinction mechanical rather than a claim — but a test vector still carries
provenance, which is why this table exists, why the hash is the one the section had in the source file, and why
**the hash is in `fe56-mt102.endf.sha256` beside the file**: `tools/check-fixtures.mjs` recomputes it on every
push, so a single edited byte fails CI instead of quietly changing what the parser is tested against.

## What it contains, and the two things it taught the parser

57 cards: a `HEAD`, a `TAB1` head (`NR = 1`, `NP = 159`), one breakpoint card (`NBT = 159`, `INT = 2`), 53 data
cards of three `(E, σ)` pairs, and the `SEND`. Two structural facts that a summary would have got wrong:

1. **Breakpoints are packed three to a card**, like the points, and the data does not begin on the card after the
   head.
2. **850 keV appears twice** — 3.156 mbarn below the step and 5.510 711 mbarn above it. A table that demanded
   strictly increasing energies would refuse this evaluation; the step is real, so `Table` permits equal
   neighbours and reads a step from above.

## `b23-gs98-sf3.dat` — a standard solar model (M1)

The structure `star::read_model` burns: the B23/SF-III standard solar model with the GS98 composition, Y. Herrera &
A. Serenelli, *Standard Solar Models B23 / SF-III*, Zenodo, doi:10.5281/zenodo.10822316 (v1.2), **CC BY 4.0**,
built on Solar Fusion III (Acharya et al., Rev. Mod. Phys. 97, 035002, 2025) and Magg et al. (A&A 661, A140, 2022).
The licence is as stated by the PEANUTS copy's README; the Zenodo page itself was not reachable to confirm it, and
`src/classes.json` has no record for it yet (a verdict needs a human classifier).

| | |
| --- | --- |
| Retrieved | 2026-12-22, `michelelucente/PEANUTS` `Data/B23_SF3/struct+nu_SF3_GS98.dat` (unmodified copy) |
| SHA256, whole source file | `0b89c94221e6b0992f999a96032518ce0941cd65e30ea4b55946c65028ee9d2e` (2002 lines) |
| This file | the header line and, byte for byte, every 5th data row with `r ≤ 0.5 R☉`, plus the surface row |

The model's fluxes (same source, `fluxes_SF3_GS98.dat`) are quoted, with their uncertainties, in
`tests/star_surface_instruments.rs`.
