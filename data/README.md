# `data/` — local, non-redistributable inputs

This directory is a **workspace seam**, not a shipped-data directory. The files below are
`redistributable: false` and `needs-authorisation` in `src/classes.json`; they are fetched by a human,
verified against a recorded digest, and used by the offline gates. They live here so the workspace
snapshot carries them across a sandbox recreate, and they are excluded by `.gitignore` so they never
enter a commit or a release build.

- [`basis/`](basis/README.md) — the two Basis Set Exchange JSONs read by
  `helicity-laws/tests/basis_offline.rs` via `HELICITY_BASIS_DIR`.
- [`ame2020/`](ame2020/README.md) — the AME2020 atomic mass evaluation table.
- [`nist-asd/`](nist-asd/README.md) — session-retrieved NIST ASD ionisation export and query evidence; source bytes are local-only pending rights review.

The tracked READMEs in each subdirectory and `MANIFEST.json` are the part that survives a git clone; the bytes
do not.
If a sandbox is recreated, re-fetch from the exact URLs in those READMEs and check the digests before
using them. **Never regenerate, transcribe, or invent these files** — a gate against a file you wrote
yourself is not a gate. See `docs/DATA-LICENSING.md` §3.1, §6 and §7.
