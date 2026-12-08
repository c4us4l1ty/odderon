# Helicity — one universe, many lives

**Status: binding for what a save is, what a new start means, and what may be shared. Nothing here is
implemented yet**; the current build has a single session with a single career in `web/index.html`, and
the archive already behaves as the save file (`GAME-DESIGN-BIBLE.md` §3.5). This document says what it
becomes when there are many.

Authority: this document owns **the shape of a saved game and the relationship between games**. The
block ladder is bible §17; data rights are `DATA-LICENSING.md` and `CLASSES.md`; reach and frames are
`SCALE.md`.

---

## 0. The word "world" was doing two jobs

The brief calls each playthrough a "world", by analogy with Minecraft: start one, start another, be a
company in one and a pirate in another. The analogy is right about the *experience* and wrong about the
*mechanism*, because Minecraft's worlds are generated from a seed and Helicity's universe is not —
Law 2 forbids it (`VISION.md` §3). Two seeds cannot give two skies here, because there is only one
sky.

Left unsplit, this is the same defect `DECISIONS.md` D2 punished: one word, two meanings, and every
schema, struct and check in the repo becomes ambiguous. So the two things get two names:

| Term | What it is | How many | Generated? |
| --- | --- | --- | --- |
| **The Universe** | the real sky: catalogue rows, ephemerides, physics | **one**, shared by every player | no — measured, or absent |
| **A Life** | one playthrough: an epoch, an action log, a company, a ledger, a set of open loops | many, per slot | yes — but only *events*, never objects |

> **One sky, many lives.**

This keeps every non-negotiable intact and delivers exactly what the analogy wanted: a company in one
life, a space pirate in the next, both under the same stars.

---

## 1. What a Life is

A Life is a **manifest plus an action log** — not a world state, because the world state is a function
of time (`VISION.md` §5.1: *time is a query, not a loop*).

```text
Life {
  id, created_at, seed,
  epoch:        the catalogue epoch pinned at birth (see §4)
  t_start:      TDB seconds past J2000
  role:         the path taken (IMPORTANT-2 §A–D) — a starting position, not a class
  tiles:        hashes of the catalogue tiles this life has observed
  log:          the ordered action log — every actuator input, timestamped
  archive:      missions, predictions, scores, anomalies, museums, protégés
  ledger:       Esse: E_cal, E_par, E_an (§5)
  open_loops:   the Zeigarnik budget, capped
}
```

Consequences worth stating because they are free:

- **A Life is kilobytes.** The action log plus pinned tile hashes reconstructs everything else. That is
  what makes it replayable, and replayability is `CREDIBILITY.md` rung 1 applied *per life*.
- **Divergence needs no generation.** Two lives differ because their logs differ, not because their
  skies do. A player who wants a genuinely different *universe* is asking for something the laws forbid
  — and `Prov::Speculative` is the honest way to label a counterfactual, not a second catalogue.
- **Proper motion makes lives visibly different anyway.** Real motion is in the catalogue: Barnard's
  Star moves 10.3″/yr. Two lives fifty years apart have *measurably* different skies — the same
  universe, aged. This is a feature no generated world can offer.
- **Cross-life continuity is nearly free**, because the archive is already global: a retired captain
  from life 1 can appear as a contact in life 3 (the protégé mechanic run backwards, bible §5.6), the
  museum is a museum *of lives* (bible §11.4), and causal mail crosses lives because it is already just
  delayed text (bible §11.2).

---

## 2. What a Life may never contain

The licensing gate is not a release-time formality (`CLASSES.md`). It has a direct consequence for this
document:

> **A Life is shareable if and only if its catalogue content is OPEN or referenced.**

- **OPEN** — the rows may travel inside the bundle. 2MASS, Pan-STARRS, Tycho-2 via NASA ADC, USGS
  planetary basemaps, JPL/NAIF ephemerides with attribution.
- **REFERENCED** — the bundle stores the *query* (cone, epoch, magnitude limit) and the result is
  re-fetched by a recipient with their own access. Gaia DR3, Hipparcos/Tycho-ESA, VizieR mirrors: all
  `GATED` in `src/classes.json`.
- **A bundle that smuggles GATED rows is invalid**, and the loader refuses it — the same refusal a
  release build must apply at runtime (`CLASSES.md` §3.3 item 3, which says plainly that the loader
  does not exist yet).

This is not a limitation on the player so much as the reason sharing can exist at all: *you can email
someone your life; you cannot email them ESA's rows.*

---

## 3. Starting a new life

What carries over, and what does not — decided now, because it is cheap now and a balance disaster
later:

| Thing | New life | Why |
| --- | --- | --- |
| Catalogue / sky | **carried** (new epoch) | it is the Universe's, not the life's |
| Archive / museum | **carried** (read-only history) | the archive is the save file (§3.5) and the one thing that spans lives |
| Reputation, contacts, protégés | **carried, aged** | real careers do: your name outlives the company |
| Company balance | **not carried** | a new life is a new venture, not a transfer |
| Esse ratings | **not carried** — see §5 | otherwise easy lives farm ratings |
| Predictions, open loops | **not carried** | those belong to the closed life |
| Knowledge (Eidos tiers unlocked) | **not carried** | a new start means a new start; knowledge is learned, not inherited |

The rule underneath the table: **the Universe and its record persist; the life's state does not.**

---

## 4. Epochs: why the sky can change without being regenerated

The catalogue is not static — Gaia DR4, new ephemerides, new surveys. A Life pins an **epoch**, and an
epoch is a hash of the tile set it was born under.

- Old lives keep reproducing exactly, because their tiles are pinned. This is a determinism requirement,
  not a nicety (`DETERMINISM.md`).
- A new life may adopt a newer epoch, and is then a *different* universe at the record level while
  remaining the same universe physically. Both statements are true and neither needs a second engine.
- An epoch is how the game can grow to 8,000 ly or to the galaxy **without invalidating anyone's
  career**: new tiles arrive; old lives never learn about them unless the player chooses a new epoch.
- **Two drumbeats, one law.** Deep-space epochs change on mission cadence (Gaia DRn, a new ephemeris);
  **Earth changes on a human cadence** — glaciers, coastlines, urban growth, deforestation — so Earth
  carries its own as-measured *world-revision* train (`SCALE.md` §5a). A new Life may adopt the newer
  Earth while old Lives keep the one they were born under. Same pin, two rhythms.

That is also the answer to "will scaling break saves" — it cannot, because a save never stored the sky.

---

## 5. Esse across lives

`CREDIBILITY.md` argues at length that a rating must be proper-scored and recomputable. That argument
dies instantly if a player can start ten trivial lives and bank the scores. So:

> **Esse is per-life. The archive is global.**

| Where | What it means |
| --- | --- |
| **Per-life** (`E_cal`, `E_par`, `E_an`) | a rating, compared only within the life that earned it. A difficulty setting cannot inflate it, because it lives in the same bundle as the log that earned it |
| **Global** (the archive) | the record of every life: what was flown, what was predicted, what was found. Comparable as *history*, never summed as *score* |

Two lives are compared by reading their logs, not by adding their numbers. The museum holds all of them;
the leaderboard — if one ever exists — sorts lives, not accounts.

---

## 6. What is not built, stated plainly

- There is **one session and one career** today. `web/index.html` has a session restart
  (`session-restart`, Block 26) that begins a new arc *on top of the same career* — bible §3.5 — which is
  not a new Life.
- There is **no Life bundle format**, no `check-life.mjs`, no epoch pinning, and no cross-life archive
  indexing.
- The archive is serialised today with `BigInt` tagging (`web/index.html` around the save path); it is a
  single career's record, not a set of lives.

---

## 7. The tests that would make this true

| Test | Asserts |
| --- | --- |
| `tools/check-life.mjs` | a Life bundle round-trips byte-identically; its action log replays to the same state hash |
| the same check | a bundle whose tiles are `GATED` and whose log references observed rows is **refused**, with a typed reason |
| `tools/check-life.mjs` | starting a second life carries the archive and does not carry the ledger or the balance |
| `helicity-astro` (native) | two lives at different epochs produce identical output for identical action logs *within* an epoch |

Every one of these must be shown failing against today's single-career page before it is trusted.
