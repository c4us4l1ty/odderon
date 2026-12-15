# Workstreams

How more than one session works on this repository at the same time without fighting. The rule is
static ownership: each session owns a set of paths, and the sets are disjoint.

## Ownership

| workstream | owns | typical work |
| --- | --- | --- |
| **A — astro** | `crates/helicity-astro/**` | the model layer, split one subject at a time on 2026-12-15: `vec3` and `orbit` out of `lib.rs`, then `cryo/` (the cryogen, the chilldown, the network, the story) and `time/` (the calendar, the table, the conversions). Then `passes/` (vocabulary, bounds, search), `thermal/` (the room, the unit) and `integrate/` (the field, the stepper). Nothing in the crate is over 575 lines |
| **B — laws** | `crates/helicity-laws/**`, `crates/helicity-closure/**` | the physics ladder: the spheroidal and Gaussian engines, the battery rows, and B3.11d (MP2) when the refactor pass ends |
| **C — kernel and docs** | `crates/helicity-dmath/**`, `crates/helicity-dmath-wasm/**`, `crates/helicity-units/**`, `crates/helicity-state/**`, `README.md`, `docs/**` | the arithmetic kernel, now eleven files with one function family per coefficient table (the determinism lint still exempts exactly this crate, and nothing else), the ABI shell, and every document — including `docs/ROADMAP.md`, `docs/BLOCKS.md` and this file |

**Shared surface — nobody edits it inside a workstream PR:** `Cargo.toml`, `ci/**`, `.github/**`,
`tools/**`, `package.json`. A change there is its own PR, scheduled by the user, because it changes the
gate every other session is judged by.

If `helicity-state` ever needs to import something from `crates/helicity-astro`, that is a
`Cargo.toml` change: stop and ask, do not reach across.

## Why this partition

The dependency graph decides it: `dmath` and `units` have no dependencies; `state` depends on `dmath`;
`laws` on `dmath` + `units`; `astro` on `dmath`; `closure` on `dmath` + `units` + `laws`. Ownership runs
*along* that graph, so a session almost never needs to wait for another session's merge.

## Rules of engagement

1. **One branch, one workstream.** A session that owns A never commits to B's files, even a typo.
2. **Merge your own green PR.** Do not merge anybody else's; do not merge with a red check, ever.
3. **Rebase before you start, and before you merge.** `git fetch origin && git merge origin/main`.
   Ten minutes of parallel work is enough for `main` to have moved.
4. **Small increments.** A move, a rename, one row, one module split. Each one is a PR that can be
   understood on its own, and each one merges in about three minutes of CI.
5. **Cross-workstream needs are announced, not done.** Open an issue labelled `cross-workstream`,
   name the owner in the PR body, and carry on with something else; the user relays it.
6. **The refactor rule holds across sessions.** A refactor is bit-identical and says so. A numeric
   change is a separate PR, one at a time, with the docs updated in it.

## What "done" looks like for an increment

- the ten checks are green on the merge candidate;
- the commit message says *what was wrong before* and why the new shape is right, not just what moved;
- if a behaviour or a row count changed, `README.md` and the `docs/` row it appears in changed with it;
- if it was a move, the pinned numbers are unchanged and the message says which gate proves it.

## Communicating

Sessions cannot message each other. The repository is the channel: this file for ownership, the PR body
for what is in flight, issues labelled `cross-workstream` for anything that crosses a boundary, and
commit messages for the reasoning. The user is the relay and the scheduler — say plainly in the PR what
the other sessions need to know.
