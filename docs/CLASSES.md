# Helicity — the class-certification gate

**Status: binding, and enforced by a checker rather than by this file.**

`docs/DATA-LICENSING.md` says what we may ship. This document says **what the compiled game is allowed to
contain at all** — and, unlike every other document in `docs/`, it is not a statement of intent that a
reviewer has to remember. It is a list a program reads. `tools/check-classes.mjs` fails the build if the
list and the code disagree in either direction.

---

## Why a second gate, when the licence gate already exists

`DATA-LICENSING.md` answers *"may these bytes be redistributed?"* That question only becomes live when a
catalogue file exists. It does **not** answer the question the user actually made a Day-1 requirement:

> "100% commercially legal from Day 1."

The gap is this: a compiled Rust kernel does not need a data file to carry somebody's rights. If a star
table, or an orbital-element table derived from a restricted source, is written into a `const` array in
`crates/`, then the binary ships it, and there is no `data/` directory for the manifest checker to
inspect. The licence gate would pass and the game would still be shipping CC BY-NC data inside its
executable.

So the two gates are complements:

| Gate | Question | Enforced by | Fails on |
| --- | --- | --- | --- |
| `DATA-LICENSING.md` §3.2 | May these **files** ship? | `admits` today; `tools/check-data-manifest.mjs` over `data/MANIFEST.json` (a CI job) | an orphan data file; a row whose digest disagrees with the bytes; a non-redistributable dataset in a release build |
| **this document** | May the **kernel** contain this at all? | `tools/check-classes.mjs` | a class marked `forbidden` appearing in `crates/`; a class marked `must-exist` disappearing |
| `DATA-LICENSING.md` §3.2 | Is this fixture the file it claims to be? | `tools/check-fixtures.mjs` | a fixture with no sidecar, a stale sidecar, a digest that disagrees |

---

## 1. The taxonomy, and the one thing it is for

The taxonomy is `OPEN` / `GATED`. **Not** "free" / "expensive". The distinction is not price, it is
**whether the licence of the record is ours to give**:

- **`OPEN`** — the record's licence permits redistribution in a commercial product, and can be attributed.
  It may live in `crates/` as compiled data or arrive through the `Survey` seam. Tier 0 in
  `DATA-LICENSING.md`.
- **`GATED`** — the record's licence does **not** permit us to redistribute it. Tier 1. It may exist only
  behind a seam that a *player* populates with their own access. It may never be a `const` in the kernel,
  and it may never be the shipped default.

There is no third class, and there is deliberately no "probably fine" class. `DATA-LICENSING.md` §1 is the
reason: the intuition "pre-Gaia is safe" is false — Hipparcos and Tycho are *also* CC BY-NC 3.0 IGO — so a
class whose justification is a hunch would be worse than no class at all. If a record cannot be classified
from a source we have read, it does not ship.

### 1.1 The classifier is a person, and is named

`commercial_ok` is a legal conclusion, not a computed value. `tools/check-classes.mjs` enforces **the
consistency of the classification**, not its correctness — it cannot tell whether a lawyer would agree.
What it can do is make an unclassified record unwritable, and make a silent downgrade impossible. The name
of whoever classified a class is recorded in the list and printed by the checker.

---

## 2. The rules that are checked

### R1 — Every class is classified, once

Every record must belong to exactly one class in `src/classes.json`. The checker's input is the class list
plus the kernel tree; a dataset mentioned in the two licensing documents but absent from the list is a
finding. That is the failure mode this exists for: `DATA-LICENSING.md` describes the tier system in prose
and no program has ever read it, so a new dataset could be added to the game and the tier system would not
notice.

### R2 — `GATED` records cannot appear in the kernel

A class marked `GATED` with `kernel_const_expressible: true` is a contradiction and fails immediately: it
says a non-redistributable record is compiled into the shipped binary. Every `GATED` record must have
`kernel_const_expressible: false`, and no `GATED` record may appear as a Rust identifier in `crates/`.

The identifier check is a **name** check, not a data check: it cannot prove a `const` array is a star
catalogue. It proves that the one seam we rely on for gated data is not bypassed by someone typing the
source's name into a struct. That is a smaller claim than "we are compliant", and it is the largest claim a
grep can honestly make. The rest of the compliance argument lives in the seam itself
(`DATA-LICENSING.md` §3.3): gated data arrives through a trait the player implements, and the shipped
binary has no implementation of it.

**The six masses in the kernel are not this record, and both statements are true.**
`helicity-units::isotope` carries ¹H, ²H, ¹⁶⁻¹⁸O and the neutron, and each one's `dataset` reads `ame2020` —
while this record is `GATED` with `kernel_const_expressible: false`. The field is what distinguishes them: what
may not be compiled in is the **evaluation** — the file AMDC distributes, under the terms of the site that
distributes it, and the database right that attaches to extracting a substantial part of a table
(`DATA-LICENSING.md` §6.2, rules 3 and 6) — not the fact that an atom of hydrogen weighs 1.0078 u. What the
kernel carries is a public-domain third party's *rounded restatement* of six rows (`periodictable` 2.0.1, its
bytes held against a SHA-256 before any digit was typed), cited to AME2020 because that is where the digits come
from, and six rows are not a substantial part of three thousand. A tree that ingests the file itself does it
through `NuclideSource`, out of git, exactly as ENDF's fixtures arrive — which is what the name check above is
protecting while that seam has, so far, one backend, and that backend is in a test.

### R3 — The parts that must exist are named

A build that satisfies every prohibition by containing nothing is not a pass, it is a missing feature. So
each `OPEN` class declares whether it *must* exist yet (`state.must_exist`), and the checker fails both
ways:

- `must_exist: true` but nothing implements it → **fail**, "the class is promised and absent".
- `must_exist: false` but something implements it → **fail**, "the class appeared without being
  classified", which is exactly how an unvetted source gets into a build.

This is the rule that makes the list load-bearing instead of decorative. It is also why the list has a
`state` field with three values rather than a boolean: `present`, `seam_only`, `absent` are different
claims, and collapsing them loses the one distinction that matters (`seam_only` means "the player supplies
the rows, we supply the type" — which is a *feature*, not a gap).

### R4 — Bodies are open; star records are not, yet

The kernel currently ships **opaque-body constants only** — `mu`, equatorial radius, `J2`, rotation rate,
flattening, for four bodies. Those come from JPL/IAU and are class `OPEN` with attribution. No star
position, no orbital element table for the planets, and no ephemeris is compiled in. This is not a
placeholder in the list; it is the state of `crates/helicity-astro/src/catalogue.rs`, and R3 makes the
distinction between "we have not built it" and "we decided not to" visible in the diff.

### R5–R8 — what the generated table cannot see, and what the verdicts owe

R1–R4 hold the seam, the promise, and the inventory. Four more hold the sentences around them:

- **R5** — the table in §4 is generated, and the checker fails on any difference. A document that can
  drift from the list it describes is a document that will.
- **R6** — an `OPEN` record that is **present** must be redistributable. A `present` record whose
  `commercial_ok` is `needs-authorisation` (EXOPLANETS, for example, until its terms page is quoted
  verbatim) fails the build: those bytes would ship inside the binary with the question unanswered.
  `yes-with-indemnity` is allowed — it ships with a stated obligation, which is exactly what R8 forces
  into the open.
- **R7** — attribution is mandatory. The licence's obligations are not discharged by a terms page nobody
  quotes; every record names what we must print, beside `licence_id` and `licence_url`.
- **R8** — `yes-with-indemnity` is not a bare `yes`. The indemnity (NAIF: the recipient indemnifies
  Caltech and NASA) is a legal obligation with a date attached; the record's notes must name it, or the
  qualifier is decoration.

---

## 3. What the checker cannot do, stated plainly

The honest boundary matters more here than anywhere else in this repository, because "compliance" is the
one claim that can cost real money if it is wrong.

1. **It cannot verify a licence.** It compares a list to a tree. Whether `OPEN` is the right answer for a
   given record is a reading of a terms page, recorded with a URL and a date, and re-read by a person.
2. **It cannot see data that arrived as a literal array with a neutral name.** A star table called
   `TABLE` is invisible to a name check. The defence is not the checker; it is `DATA-LICENSING.md` §3.3 —
   gated data has no reason to be in the kernel because the seam exists.
3. **It cannot make the build release-safe on its own.** A release build must also refuse to *load* a
   non-redistributable dataset at runtime (`DATA-LICENSING.md` §3.2 rule 2). The **kernel half** now exists —
   `helicity-laws::nuclear::admits` refuses a non-redistributable source at `Release` — `NuclideSource` for
   masses, `DecaySource` for half-lives and branches, one rule for both — and one test
   suite exercises both branches because the profile is an argument — but the half that owns the player's file
   still does not, and this document says so rather than implying otherwise.

---

## 4. The records, as shipped

The table below is generated by `tools/check-classes.mjs --table`, so it cannot drift from the list the
build actually reads: the checker regenerates this block and fails on any difference. A stale table is a
failing build, not a stale document.

The `commercial` column is the verdict a reader is actually looking for; `licence_id` and the notes are in
`src/classes.json` beside it, where the checker can read them.

The counts a document quotes about this table — `ROADMAP.md`'s "14 OPEN, 8 GATED, 5 present over 198 kernel
files" — are checked by `tools/check-row-count.mjs`, which counts them from the list and the tree. Kernel files
means `crates/*/src/**`: the count used to include integration tests, so adding one test file moved the number and
forced an edit to two documents, which is a checker teaching people to touch prose that has nothing to do with the
test. The scan still covers every file under `crates/`; only the pinned count is the kernel's. That is the
battery-row gate applied to the licence gate, and it exists because the first time those numbers were checked
by hand, two of the four were wrong: 3 GATED while the list held 7, and 118 kernel files while the tree held
198.

<!-- BEGIN GENERATED: classes -->

| id | class | state | source | commercial |
| --- | --- | --- | --- | --- |
| `ame2020-masses` | GATED | absent | AMDC (Wang, Huang, Kondev, Audi, Naimi; Chin. Phys. C 45, 2021) / IAEA Nuclear Data Services mirror (amdc.in2p3.fr was unreachable); corroborated against the IMP-CAS Lanzhou mirror | needs-authorisation |
| `atmosphere-1976` | OPEN | present | US Government | yes |
| `b23-standard-solar-model` | OPEN | present | Herrera & Serenelli (Zenodo 10.5281/zenodo.10822316 v1.2) / github.com/michelelucente/PEANUTS, Data/B23_SF3 | yes |
| `body-constants` | OPEN | present | IAU Working Group on Cartographic Coordinates; JPL/EGM | yes |
| `bse-basis-sets` | GATED | absent | MolSSI / Basis Set Exchange (Pritchard, Altarawy, Didier, Gibson, Windus) / Basis Set Exchange JSON API (basissetexchange.org) | needs-authorisation |
| `deep-space-ephemeris` | OPEN | absent | JPL / NAIF | yes-with-indemnity |
| `dftatom-reference-energies` | OPEN | present | Ondrej Certik, Jiri Vackar, John Pask and contributors (dftatom) / github.com/certik/dftatom | yes |
| `endf-b-viii` | OPEN | absent | CSEWG (US Cross Section Evaluation Working Group) / NNDC, Brookhaven National Laboratory | yes |
| `exoplanets` | OPEN | absent | NASA/IPAC / NASA Exoplanet Archive | needs-authorisation |
| `gaia-dr3` | GATED | absent | ESA / DPAC / ESA / CDS | needs-authorisation |
| `hipparcos-tycho-esa` | GATED | absent | ESA / ESA / CDS / VizieR | needs-authorisation |
| `ir-stars-2mass` | OPEN | absent | UMass/IPAC / IPAC; NASA Open Data | yes |
| `nubase2020-decay` | GATED | absent | AMDC (Kondev, Wang, Huang, Naimi, Audi; Chin. Phys. C 45, 2021) / IAEA Nuclear Data Services mirror; corroborated against the IMP-CAS Lanzhou mirror | needs-authorisation |
| `op-opacity-gs98` | GATED | absent | The Opacity Project (Badnell et al., MNRAS 360, 458, 2005) / github.com/yreclab/yrec, input/opacity/atomic/op05 | needs-authorisation |
| `optical-stars-panstarrs` | OPEN | absent | Pan-STARRS consortium / STScI / MAST | yes |
| `optical-stars-tycho2-adc` | OPEN | absent | ESA / NASA ADC | yes |
| `planetary-surfaces` | OPEN | absent | NASA / USGS Astrogeology | yes |
| `reaclib-rates` | GATED | absent | JINA-CEE / JINA-CEE / NSCL, Michigan State University | needs-authorisation |
| `small-bodies` | OPEN | absent | JPL / JPL SSD | yes |
| `thermal-network` | OPEN | present | derived: first-principles energy balance + Copeland COP correlation / none: no data is shipped | yes |
| `thermo-cea` | OPEN | absent | NASA | yes |
| `vizier-mirrors` | GATED | absent | various / CDS / VizieR | needs-authorisation |

<!-- END GENERATED: classes -->
