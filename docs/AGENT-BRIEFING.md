# Agent briefing

Orientation for a session that has no memory of the ones before it. Read this, then `docs/WORKSTREAMS.md`
(what you own), then `README.md` and `docs/ROADMAP.md` (what the project is).

## What this repository is

`odderon` is a deterministic space-flight game engine: seven Rust crates, a `no_std` numeric kernel
(`helicity-dmath`), an orbital/thermal/economy model layer (`helicity-astro`), a physics ladder
(`helicity-laws`, `helicity-closure` — the B3 particles-to-batteries blocks), a licence gate, and a
C-ABI shim so a browser can read numbers the kernel computes. The claim the project is organised
around is that the same inputs give the same bits on every platform, and that every published number
is recomputed from constants rather than pasted.

## Invariants — a change that breaks one of these is not a change, it is a regression

1. **Kernel crates are `no_std`.** No `std`, no allocation, no `f64` host methods (`.abs()`, `.min()`,
   `.max()`, `.sqrt()`, `.powf()`): the arithmetic lives in `helicity-dmath` so it is specified rather
   than inherited. `ci/kernel-policy.sh` enforces this and you can run it.
2. **Determinism.** The golden hash (`crates/helicity-dmath/tests/golden.txt`) is a gate. Do not
   reorder `note_op` calls, do not introduce host transcendentals, do not touch the release profile.
3. **Pinned numbers.** Every published value has a test that pins it. A refactor must reproduce them
   exactly — that is how a move is proved to be a move.
4. **Row counts are stated in prose.** 53 battery rows across six report tables. If you change a count,
   `README.md`, `docs/BLOCKS.md` and `docs/ROADMAP.md` change in the same PR.
5. **Licences.** `node tools/check-classes.mjs` (and its self-test) gate the compiled kernel.

## The loop

```
git switch -c <your-branch>            # one branch per session, always
# edit, then:                          # batch the whole increment — do not push twice for one idea
bash ci/kernel-policy.sh               # ~0.3 s, catches rule violations before CI does
git commit && git push
gh pr create --base main
gh pr checks <n>                       # poll ONCE per push; then sleep, do not poll in a loop
gh pr merge <n> --merge                # only when every check is green
```

- **The whole gate is under three minutes** as of 2026-12-15 (it was ten). Ten checks:
  `test (dmath)`, `test (laws)`, `test (astro)`, `battery (B0 metrology)`, `test (native)` (the
  aggregator that is green only when those four are), `build (wasm32)`, `kernel policy lint`,
  `class certification lint`, `clippy`, `rustfmt`.
- **Never push while your own run is in flight.** A second push to the same branch cancels the running
  jobs and you lose the diagnosis, not just the time.
- **Duplicate workflow runs are normal here** (push and `pull_request` both fire). Read the newest one.
- `gh pr edit` does not work in this sandbox; use `gh api -X PATCH repos/c4us4l1ty/odderon/pulls/<n>`.
- Check-run **annotations** are the readable channel: `gh api repos/.../check-runs/<id>/annotations`.
  `gh run view --log` is often empty while a job is in progress.

## What you can check locally, and what you cannot

There is **no Rust toolchain in the sandbox** (`static.rust-lang.org` and GitHub release assets are
blocked), so the compiler is CI. What you *can* run: `bash ci/kernel-policy.sh`,
`node tools/check-workflows.mjs`, `node tools/check-classes.mjs`, and Python scripts over the tree —
worth writing before a push, because they catch most of what reds a build:

- **rustfmt** wants ≤100 columns, and it sorts imports with **SCREAMING_CASE last**:
  `use crate::scene::{reference_state, A_KM, ECC};`. Single-item braces are removed
  (`use a::{b};` → `use a::b;`). Module declarations at a crate root are sorted **alphabetically**.
- **clippy runs with `-D warnings`**: an unused import or an unused variable fails the build.
  Regenerate import lists from the call sites, never from memory.
- **rustfmt reports one hunk group at a time** — budget two or three rounds for a large move.

## Traps learned the expensive way

- A file reached by `#[cfg(test)] mod tests;` is a module body: it must **not** keep its
  `mod tests { … }` wrapper, or `use super::*` resolves to itself and nothing is in scope.
- `ci/kernel-policy.sh` rule 6 greps for a `std` import anywhere above the first `#[cfg(test)]` **in
  the same file**. A separate `tests.rs` has no such marker, so it imports no `std` at all.
- Rule 1 rejects `.min(` / `.max(`; use `clamp`. Test modules must not `use std::vec::Vec` in a
  `no_std` crate.
- Slicing a large file by stored line numbers is unsafe — any earlier edit shifts them. Locate item
  starts programmatically from the current text.
- A general rotation cannot be tested in the spheroidal basis; the invariance gate is `z→x` plus
  translation.
- Numbers that were once written and later found false are recorded in `docs/`; do not restore them
  from an older commit without re-deriving them.

## Refactor versus change

Two kinds of PR, never mixed:

- **A move or a rename.** Bit-identical, proven by the pins. The commit message says so.
- **A number or a row.** One at a time, with the docs updated in the same PR and the gate named.

If a refactor needs a numeric change to pass, the refactor was wrong — stop and say so.
