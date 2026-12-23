# Helicity — Data licensing: the shipping gate

**Status: binding. Nothing ships with data whose terms we have not read.**

This is a gate, not a footnote (`CREDIBILITY.md`, Appendix B). It exists because Helicity's entire
premise is "a real universe, never invented" — which means we depend on other people's catalogues, and
a commercial release (Steam, mobile, per `IMPORTANT-1.md`) changes what we are allowed to do with them.

The rule that follows from that: **licensing is an architecture problem, not a paperwork problem.** If
the catalogue is a swappable backend with a provenance manifest, then a licence surprise is a data
swap; if it is baked into the engine, a licence surprise is a rewrite.

---

## 1. The trap: "pre-Gaia is commercial-safe" is false

The intuitive move is *Gaia is CC BY-NC, so ship the pre-Gaia catalogues instead*. That is wrong, and
it is wrong in the most expensive way — it looks right until a lawyer reads it.

**Hipparcos and Tycho are distributed by ESA under the same CC BY-NC 3.0 IGO licence as Gaia.** From
ESA's own catalogue page:

> "The Hipparcos and Tycho Catalogues are distributed under the CC BY-NC 3.0 IGO licence and the Terms
> and Conditions for the use of these data require users to acknowledge ESA using 'Credit: ESA'."

So the hazard is **not "Gaia"**. The hazard is **"produced by ESA and distributed by ESA/CDS"**.

The escape is narrower and more interesting: the *same* Tycho-2 tables, as mirrored by **NASA ADC**,
are published by NASA as a US government work (data.nasa.gov lists the Tycho-2 catalogue under
`usa.gov/government-works`). One dataset, two distributors, two incompatible licences — and the rights
you have depend on **which door the bytes came through**. That distinction must be recorded per file, in
the manifest, with the URL, or we cannot defend it later.

> **Lesson, in one line: licence follows the distributor, not the telescope.**

---

## 2. The verified stack

Verified 2026-11-22 against the sources named. This is the *verified* column, not the *believed* column,
and it is deliberately paranoid.

### Tier 0 — commercial-safe, planned to ship

| Data | Source | Rights position | Evidence |
| --- | --- | --- | --- |
| Planetary & lunar ephemerides | JPL **DE440 / DE441** via NAIF | **Not "public domain".** NAIF's rules page permits commercial use, **no fees or licensing required**, classifies the software TSPA for export, and provides it AS-IS with the recipient indemnifying Caltech and NASA. Permissive for our use; the indemnity clause needs a legal read before a paid release. | `naif.jpl.nasa.gov/naif/rules.html` |
| Asteroids & comets (~1.3 M) | JPL **Small-Body Database** | NASA/JPL, US government work | `ssd.jpl.nasa.gov` |
| Exoplanets (~6,000) | **NASA Exoplanet Archive** (IPAC/Caltech) | Open access; confirm the exact terms page and record it | `exoplanetarchive.ipac.caltech.edu` |
| Deep infrared stars | **2MASS** (IPAC) | Public domain per the project's own statement; NASA Open Data lists the PSC under `government-works` | `data.nasa.gov` |
| Wide-field optical stars | **Pan-STARRS1** via MAST | STScI grants a non-exclusive, royalty-free, worldwide right to use, reproduce and publicly display PS1 data — i.e. commercial use permitted with attribution. Note the underlying survey is consortium-owned, so quote the STScI grant verbatim in the manifest. | `registry.opendata.aws/mast-panstarrs` |
| Planetary surfaces | **USGS Astrogeology** (LOLA, MOLA, MESSENGER) | US government work | `astrogeology.usgs.gov` |
| Atmosphere | **US Standard Atmosphere 1976** | US government work | — |
| Thermo data | **NASA CEA / Gordon & McBride** | US government work | — |
| Tycho-2 *if needed* | **NASA ADC mirror only** | US government work **as mirrored by NASA ADC** — *not* the CDS/ESA copy | `data.nasa.gov` |

### Tier 1 — **not redistributable in a commercial build**

| Data | Source | Rights position |
| --- | --- | --- |
| Gaia DR3 (and EDR3/DR4) | ESA / DPAC / CDS | CC BY-NC 3.0 IGO. **Commercial use requires a separate arrangement with ESA.** |
| Hipparcos, Tycho-1/2 | **ESA / CDS / VizieR** | CC BY-NC 3.0 IGO — same hazard, easy to miss |
| Anything else mirrored "for convenience" | CDS / VizieR | Assume CC BY-NC until proven otherwise |

### Tier 2 — live queries, nothing redistributed

IVOA **TAP / VizieR / MAST** endpoints queried from the player's browser, with results held in session
memory and never baked into shipped content. This keeps Helicity a *client* rather than a
*redistributor*. It is a genuine legal distinction, but it is also **not load-bearing**: the offline
Tier-0 stack is sufficient for the game to exist, so a live-query feature is a garnish we can lose.

---

## 3. The architecture that makes this a non-event

Three commitments, all cheap, all worth doing before the first byte of catalogue data is fetched.

### 3.1 One manifest, one source of truth

`data/MANIFEST.json` — one row per dataset, and **no data file may exist without a row**:

```jsonc
{
  "id": "hipparcos-esa",
  "title": "Hipparcos Catalogue",
  "publisher": "ESA",
  "distributor": "ESA / CDS",
  "retrieved": "2026-11-22",
  "source_url": "https://www.cosmos.esa.int/web/hipparcos/catalogues",
  "licence_id": "CC-BY-NC-3.0-IGO",
  "licence_url": "https://creativecommons.org/licenses/by-nc/3.0/igo/",
  "commercial_ok": "needs-authorisation",
  "redistributable": false,
  "attribution": "Credit: ESA",
  "notes": "ESA distributes this under CC BY-NC 3.0 IGO. A NASA-ADC mirror of Tycho-2 is separately listed as a US government work; the mirror must be recorded explicitly if used."
}
```

`commercial_ok` is `yes` | `no` | `needs-authorisation`. `redistributable` is what the build reads.

**This gate is implemented, and the compiler of it is not the one you would guess.** `src/classes.json` is the
list, `tools/check-classes.mjs` is the checker, and it runs as a hard CI job on every push
(`docs/CLASSES.md`). It covers the case the manifest cannot: a record compiled into the kernel as a `const`,
which has no `data/` file for an orphan check to find. The manifest check below covers files the class gate
does not look at. Two gates, one question each.

### 3.2 CI enforcement, because a document is not a gate

Two checks are specified, and one of them has nothing yet to check. Saying which is which is the point of this
section:

1. **Orphan check** — every file under `data/` has a manifest row, and every row's `source_url` resolves
   to a recorded retrieval date. A data file with no provenance fails the build. **Written:**
   `data/MANIFEST.json` carries one row per dataset (basis sets, AME2020, the opacity table, the NIST
   export) and `tools/check-data-manifest.mjs` runs as a CI job on every push. The direction checked is
   file → row — a file present with no row fails — and every present byte is digest-checked against its
   row, so a changed file fails as loudly as a missing row. Rows may name files absent from a clone,
   because CI carries only the tracked READMEs.
2. **Release-profile check** — a `--release` build fails if any *loaded* dataset has
   `redistributable: false`. Development and non-commercial builds may load Tier 1; the release build
   physically cannot. This is the same shape as `GRAPHICS.md` R1 (the zero-bitmap law): a property we
   can *lose* is a property nobody can quietly violate. **The refusing half exists:**
   `admits(BuildProfile::Release, source)` in `helicity-laws::nuclear` returns an error for a
   non-redistributable source and is tested — but nothing loads a dataset yet, so no build has asked.

Attribution is **generated from the manifest** into the credits surface, so credit can never drift out
of sync with the data that requires it.

**Test vectors are not shipped files.** Real bytes compiled into a test —
`crates/helicity-laws/tests/fixtures/fe56-mt102.endf`, the ⁵⁶Fe capture section — live beside the test, outside
`data/`, so the orphan check cannot see them and they cannot arrive in a build by accident. They still carry
provenance, in a README beside them: source URL, the lines in the source file, the retrieval date, and the
SHA256 the section had there, which the transcription matches byte for byte. **That match is a gate**:
`tools/check-fixtures.mjs` recomputes every fixture's digest against a `sha256sum`-format sidecar on each push,
and refuses a fixture with no sidecar, a sidecar with no file, and a byte that has changed. A verification
artifact that cannot be checked against its source is a hand-written skeleton with a citation stapled to it.

### 3.3 The catalogue is a *survey backend*, not a table

```rust
pub trait Survey {
    fn cone_search<'a>(
        &self,
        ra_rad: f64,
        dec_rad: f64,
        radius_rad: f64,
        out: &'a mut [Star],
    ) -> Result<StarTile<'a>, SurveyError>;
    fn dataset(&self) -> &'static str;   // which catalogue this is, so a backend can be matched to its class
    fn redistributable(&self) -> bool;   // the §3.2 rule, as data rather than as a comment
}
```

`Survey` is the seam. Tier-0 backends ship; Tier-1 backends are loadable by a player who obtains them
himself (that is his licence, not ours). The engine never knows which one it is talking to — and because
every field of `Star` carries a `Quantity { value, prov, sigma }` (`VISION.md` §3, law 2), **a star's
distance uncertainty is a game quantity, not a hidden metadata field.** Which is the point of §4.

Three details of this signature are deliberate, and each replaces something this section used to say:

- **There is no output buffer in the sketch this section previously carried, and there has to be.** The
  kernel is `#![no_std]`, so it has no allocator, so a backend cannot return a slice it just built. The
  caller owns the buffer and the tile borrows *it*. The lifetime parameter is what stops a second search
  overwriting stars the caller is still reading — the borrow checker enforces the rule rather than a
  comment asking for it.
- **Uncertainty is per field, not a `provenance()` accessor.** `fn provenance(&self) -> &Prov` forced one
  answer for a whole tile, when the true answer differs field by field: a star's direction may be
  measured to the arcsecond while its distance is unknown, and `Quantity::unknown()` says so without
  pretending the distance is zero. Zero would be a claim that the star does not move.
- **`redistributable()` makes §3.2 rule 2 testable.** `admits(BuildProfile::Release, backend)` refuses a
  non-redistributable backend, and because it is a function of an argument rather than of `cfg!`, both
  branches run in one test suite instead of one branch being dead at build time.

`Rad` is gone from the sketch: no such type exists in the workspace. Angles are `f64` radians, and the
seam refuses a cone wider than a hemisphere — the caller who wants the whole sky is asking a different
question, and intersecting a >½π cone would make the answer depend on the direction passed.

---

## 4. The best consequence: accuracy becomes a resource instead of a freebie

This is where the licence problem pays for itself.

If Gaia DR3 were the shipped default, the player would start with all 4,000 light-years mapped to
micro-arcsecond precision. They would never have to do astrometry, and — worse — **the game would have
handed them knowledge for free, which Pillar 1 forbids**: the player is supposed to *earn* knowledge by
measuring. A licence restriction and a design principle happen to agree.

So the shipped baseline is the US-PD stack: precise directions (RA/Dec to the arcsecond, which is
genuinely known), brightness, colour, proper motion where available — and **real, large, honest distance
uncertainty along the line of sight** for anything beyond a few hundred parsecs. Distant stars are not
fogged out of the map; they are *there, at a known bearing, at an uncertain range*. That is exactly what
humanity had before 2013, and it is a far better starting condition for a game about exploration than
omniscience.

### 4.1 One correction to the long-baseline interferometry idea

The proposed mechanic — put a telescope at Saturn/Jupiter to multiply the parallax baseline and collapse
distance errors — is **scientifically sound in principle and does not work for the stars that need it**.
The arithmetic, because this is the sort of thing the game must not fudge:

- At 2,000 ly (≈ 613 pc) a star's parallax is ≈ 1.6 mas.
- Gaia's parallax error at the bright end is of order 0.02–0.03 mas, i.e. **~1–2 % distance error.** That
  is already excellent.
- A 10 AU baseline is ~5× Earth's 2 AU, so it buys a factor of 5 in *angle for a given distance*. To beat
  Gaia's 1–2 % you would need per-plate astrometric precision around **0.1 mas** from a small telescope —
  which is one to two orders of magnitude beyond what a small optical instrument can do.

**Baseline is not the binding constraint. Photon noise and baseline metrology are.** (This is why every
real µas astrometry mission — Hipparcos, FAME, SIM — needed space, huge apertures, or laser metrology,
not merely distance from the Sun.) Encoding "bigger baseline = more science points" would teach a
plausible falsehood, which is the one thing the project forbids.

**What interferometry and deep-space astrometry are genuinely for**, and what the mechanic should be:

1. **Completeness.** Gaia is magnitude-limited and dust-extincted; its completeness collapses beyond
   ~1–3 kpc and it is blind behind the galactic plane's dust. The game's own doctrine
   (`VISION.md` §4) makes that darkness a feature: *funding a survey is a real activity.* Your
   instrument goes where Gaia is blind, not where Gaia is good.
2. **Astrometric binaries and planets.** Astrometric *wobble* — not parallax — is how you find a
   companion, and it is measurable from a long baseline at any distance. That is the real science of a
   deep-space astrometry mission.
3. **Proper-motion refinement** over decades of game time, which decides whether a star is coming toward
   you or merely looks like it is.
4. **Sub-percent distances for the nearby stars you intend to visit** at 0.8c, where a 1 % error is a
   lightspeed-scale navigation error.

So the loop survives, and it is better: **you do not beat Gaia on Gaia's stars — you go where Gaia cannot
see, and you measure what parallax alone cannot tell you.** The player still starts with uncertainty and
still collapses it with instruments; the instruments are just pointed at the right problem.

---

## 5. World-revision packs are releases, not patches

The world keeps being re-measured (`SCALE.md` §5a, `DECISIONS.md` D11) — deep space on mission cadence,
Earth on an as-measured train. Every one of those updates is a *release* under this document, and the
release path is the same gate this file already defines, re-run per revision; there is no "just live data"
firehose and never will be:

1. **Per-file manifest, per revision.** Each pack ships with (body, region, band, source mission, product
   id, version, hash) entries, exactly as §3.1 requires, and this document's tables are the first stop,
   not the last: NASA/USGS products cite mission and product ids in the manifest (patch notes cite papers);
   ESA/JAXA/CNSA products get their rights re-read per pack, and attribution lands in-game (`R7` in
   `check-classes.mjs` holds this true).
2. **The class gate re-runs per revision.** A pack containing a GATED row is refused present, whatever
   the mission was; an OPEN-bytes pack still carries attribution; indemnity remains an ephemeris-only
   question (`R8`), untouched by surface revisions.
3. **No photographic source, ever.** Earth's settlement fabric ships as per-district statistical priors
   (street graph, height/roof/materials distributions) re-derived from open data, with **no reference
   photograph in the provenance chain**. OSM-derived footprints carry the ODbL's share-alike obligation —
   settled per revision, displayed in the manifest, never assumed.
4. **Pinned saves never see a revision.** A Life is born pinned to a revision (§4 above); an update
   cannot touch it, and a taken-down region never propagates into an already-pinned Life. This is what
   makes the "takedown protocol" for an iconic district a content-pack change rather than a support
   ticket.
5. **What is still unmeasured is named in the release note.** Every revision's wire footer lists what is
   *not* measured (`"Det Kappa: still unmeasured"`). A revision that claims completeness has failed review.

---

## 6. Nuclear data: four datasets, read on 2026-12-16

`BLOCKS.md` B4 opens M1 with mass and rate ingestion, and until this section existed the entire nuclear-data
plan in the repository was **one line of B4's summary**. §6 states what the gate needs and why nuclear data asks
a different question from a star catalogue; §6.1 is what the reading found. The reading is done and it is
recorded in `src/classes.json` per record, with the URLs, the date, and the words — so this is no longer a list
of debts but a set of findings, one of which is *there is no terms page to read*.

| Dataset | Publisher | Distributor | Revision that matters | What B4 takes from it | Class today |
| --- | --- | --- | --- | --- | --- |
| **AME2020** atomic masses | AMDC (Huang, Wang, Kondev, Audi, Naimi; *Chin. Phys. C* 45, 030002 & 030003, 2021) | IAEA NDS mirror (AMDC unreachable) | 2020, which replaced AME2016 | masses → Q-values, separation energies | **GATED** — read, citation only |
| **NUBASE2020** | AMDC (Kondev, Wang, Huang, Naimi, Audi; *Chin. Phys. C* 45, 030001, 2021) | IAEA NDS mirror | 2020, which replaced 2016 | half-lives, decay modes, branching | **GATED** — read, citation only |
| **ENDF/B-VIII.0** | CSEWG (US) | NNDC, Brookhaven | VIII.0 | neutron cross-sections, i.e. the capture rates an s-process actually runs on | **OPEN** — US government work |
| **REACLIB** | JINA-CEE | JINA / NSCL, MSU | the compilation's own version | reaction rates | **GATED** — read, compilation |

Six rules, and the first one is the whole gate.

**1. Unread is GATED.** The class vocabulary has no "probably fine" (`CLASSES.md` §1), and `vizier-mirrors` is
already the precedent: GATED, `UNVERIFIED-ASSUME-NC`, *"a record that cannot be classified does not ship."* The
four records for M1's data started that way — `absent`, `must_exist: false`, GATED because nobody had read them —
and all four were then read (§6.1). Three stayed GATED and one did not, which is the difference between a gate and
a rubber stamp.

**2. Flipping a record is an act with a date and a name.** GATED → OPEN requires the terms page **quoted
verbatim** into the record, the commercial answer recorded as `yes` / `no` / `needs-authorisation`, and the
classifier named — R1 already refuses a classifier that is not a person. The date is the retrieval date, because
terms change and a classification without one is a memory.

**3. The question nuclear data asks is not the question a star catalogue asks.** For a catalogue, the licence
governs *distributing a file*. AME's values are what we would bake into a `const`, and copyright does not
subsist in a fact — but two things sit on top of that fact, and both are real: the **terms of use of the
distributing site** (a contract, which can restrict use of numbers a copyright never could), and, in the EU, the
**sui generis database right** in extracting a substantial part of a table (Directive 96/9/EC). So "a mass is
just a number" is not an answer; it is the reason the recorder has to be a lawyer's sentence rather than ours.

**4. Two artifacts, one provenance chain.** The table is theirs; a Q-value computed from it is **ours**, and it
is `Derived` from a `Measured` table — never itself `Measured`. The closure battery already has the shape for
this: `matter.rs` rows carry `dataset` and `revision` per row (`pyscf-water-5s3p-1s`, `2.15.1`) because a number
means nothing without the table it came from. A nuclear row must carry AME's revision the same way, and a Q-value
that moves between AME2016 and AME2020 must move **visibly** — a revision pack (§5), never a silent improvement.

**5. The fallback, if the terms are unacceptable, is labelled as one.** A computed mass model (liquid drop plus
shell corrections) can stand in for the table, at an error two to three orders of magnitude worse — hundreds of
keV to MeV against AME's keV for well-measured nuclides. That is a legitimate fallback *because every field
carries `Prov`*: swapping a measured table for a model degrades provenance in the game's own readout instead of
quietly changing a number's meaning. What it cannot be is unlabelled.

**6. Not the whole table.** The nuclide set the network touches is derived **from the network**, not chosen by
convenience, and the manifest records the subset actually extracted. An ingestion that ships 3,000 rows to use
300 is a licence question nobody needed to ask — and, per §3, the extraction is itself the point the database
right attaches to.

**Where to read, in this order** (AMDC first: masses gate everything downstream): AMDC mass evaluation and
NUBASE, `https://amdc.in2p3.fr/`, with the IAEA Nuclear Data Services mirror at `https://www-nds.iaea.org/` as the
second door the bytes may come through; ENDF/B, `https://www.nndc.bnl.gov/endf/`; REACLIB,
`https://reaclib.jinaweb.org/`.

### 6.1 What the reading found, 2026-12-16

Four pages read, three of them finding **no terms text at all**. That is a result, not a gap in the reading, and
it is the one kind of result this document has no precedent for: every other record in `src/classes.json` is
classifiable because somebody published words.

**AMDC was unreachable.** `amdc.in2p3.fr` timed out on every attempt — root and the AME2020 file listing, three
fetchers plus `curl` at 15 s and 30 s. The bytes were read at the **IAEA mirror** and corroborated byte-for-byte
against the **IMP-CAS Lanzhou** mirror. So the door is IAEA NDS, and §1's rule applies *twice*: "licence follows
the distributor" means the distributor we would actually take bytes from is the UN agency's mirror, not the French
evaluation's homepage — and neither mirror publishes a legal, terms, copyright or disclaimer block. The strongest
sentence on either page is a *use instruction*:

> "Any work that will use these files should make reference to these papers and not to the electronic files."

That is a citation request, not a grant. It does say what the evaluators expect works to do — cite the papers —
which is worth having, and it is not permission to redistribute. The class stays **GATED** for a reason that has
nothing to do with the missing page: AMDC is established in **France**, so the sui generis database right
(96/9/EC) attaches to the table by the maker's jurisdiction whether or not a page mentions it. §6 rule 3 stops
being hypothetical here: it is the deciding reason.

**ENDF/B-VIII.0 is classed OPEN, and that is a judgement recorded as one.** NNDC's landing page carries no terms
text; its footer links "Disclaimer", and that link redirects to BNL's site-wide *Privacy and Security Notice*,
whose only use-relevant paragraph is the standard US warranty disclaimer — *"Neither the United States Government
nor any agency thereof … makes any warranty, express or implied…"*. A warranty disclaimer **restricts nothing**:
it is the posture of a US government work (17 U.S.C. §105), and there is no use grant to read because none is
needed. The per-file head of `a-002_He_004.endf` carries no disclaimer block — it opens with TPID records — and
the sublibrary `README` carries no terms. The residual question is named rather than assumed: VIII.0 includes
CIELO-project evaluations whose provenance is in the papers, and a per-evaluation restriction would be recorded
per file if one were ever found.

**REACLIB is GATED, and the reason is the compilation rather than the rates.** Its navigation has no Terms, Legal
or Licence page (Homepage, About, Status, Search, Libraries, Help, Links), the About page claims no rights over
the compilation, and what it does state is a citation request with its BibTeX and DOE support under Award
DE-SC0026204. The direct fetch returned only an Incapsula bot-challenge page, so the text was read through the
search index and corroborated against the 2021-06-20 archived snapshot. Individual rates are facts with journal
provenance; the *selection* is JINA's, the maker is a university rather than a national laboratory, and a DOE
grant to a university does not produce a government work in the way §105 produces one for BNL.

**Absence is not permission, and it is not refusal either.** A page with no terms publishes no restriction and
grants no right; what decides the class is the jurisdiction the maker is established in, which is exactly why two
of these three GATED records are GATED *and* why ENDF, which has a disclaimer instead of a terms page, is OPEN.

### 6.2 What this changes, and the route that needs nobody's reply

B4 is unblocked in the way the architecture intends, not by a licence.

1. **ENDF/B-VIII.0 ships.** Cross-sections are the one part of B4 with a clean provenance, and the s-process
   can be built on them now.
2. **AME2020 and NUBASE2020 go behind the seam** — the Tier-1 pattern §3.3 already defines for Gaia: the engine
   ships **no table**, and a player who wants AME-accurate masses points the loader at a file he obtained himself,
   *"that is his licence, not ours"* (§3.3). The shipped default is a computed mass model, which §6 rule 5 exists
   to keep honest: every value it feeds is `Derived` with a stated error, and the game's own readout shows the
   difference.
   **The seam now exists**, which is what makes this a decision rather than a sentence: `NuclideSource` in
   `helicity-laws::nuclear` is a trait the caller implements, `admits` refuses a non-redistributable source in a
   `Release` build, and `q_value_from` attaches the *source's* provenance, so a Q-value computed through the
   seam cannot be a mixture of tables at all. `DecaySource` carries NUBASE's half-lives and branches under the
   same `admits` rule. **The rate path carries it too**: `rate::CrossSectionSource` is `Licenced`, a `RateTable`
   has no constructor without a `Provenance`, and `rate_table_from` takes it from the source — so point 1's
   "ENDF/B-VIII.0 ships" is enforced where the data is used, not where it is described. There is no install
   function and no registry, and the crate is `no_std`, so a backend has nowhere to live except the caller's
   hands.
   When that model exists it gets a record of its own — OPEN, `PUBLIC-DOMAIN-PHYSICS`, `present`, with its
   assumptions named, the way `thermal-network` already does — because "we computed it ourselves" is a
   classification too, and an unclassified model inside the kernel is the exact case `CLASSES.md` exists for.
3. **REQUEST — a written permission is worth more than a reading.** Both publishers invite contact
   (`reaclib@nscl.msu.edu`, and AMDC's contact page), and one reply converts three GATED records into facts. If a
   reply arrives, this section is amended with its date and nothing else has to change.
4. **REACLIB starts behind the same seam** and per rate: a rate whose paper is permissive can ship with its
   citation; the compilation that bundled it does not travel with it.

What is **not** an option, and was tempting: shipping whichever subset looks small. §6 rule 6 already forbids the
convenience subset, and the database right attaches to *extraction*, so "we only took 300 of 3 000 rows" is a
defence about substance, not a permission.
