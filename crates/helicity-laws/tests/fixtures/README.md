# Test vectors — real bytes, not a skeleton

`fe56-mt102.endf` is the `MF=3 / MT=102` section of the ENDF/B-VIII.0 ⁵⁶Fe evaluation, and it is here because a
parser tested only against a hand-written skeleton has never met an evaluation.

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
