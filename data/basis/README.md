# Basis Set Exchange files (local only — do not commit)

Two files, exactly as the exchange served them on **2026-12-16** (HTTP `Date: Wed, 16 Dec 2026
15:13:56 GMT`), each restricted to H (`elements=1`) and O (`elements=8`):

| File | Source URL | bytes | SHA-256 |
| --- | --- | --- | --- |
| `sto-3g.json` | `https://www.basissetexchange.org/api/basis/sto-3g/format/json/?elements=1,8` | 3329 | `79ae7d95e182cef5790183863c944e5aa8fb98739e779fea80e53e77def1f319` |
| `6-31g.json` | `https://www.basissetexchange.org/api/basis/6-31g/format/json/?elements=1,8` | 4685 | `3718fca408906bab94cc8efa10d8fb8eedf2d813bc572e0a1711c07d8eee4a87` |

Both are `molssi_bse_schema` 0.1, revision `2018-06-19` ("Data from Gaussian09" / "Data from Gaussian
09/GAMESS"). Neither carries a licence field. Class `UNVERIFIED-ASSUME-NC`, `redistributable: false`,
`commercial_ok: needs-authorisation` — see `docs/DATA-LICENSING.md` §7 and the `basis` records in
`src/classes.json`. A development build may load them; a release build must not.

## Verify before use

```sh
cd data/basis
sha256sum -c <<'EOF'
79ae7d95e182cef5790183863c944e5aa8fb98739e779fea80e53e77def1f319  sto-3g.json
3718fca408906bab94cc8efa10d8fb8eedf2d813bc572e0a1711c07d8eee4a87  6-31g.json
EOF
```

The digests are also compiled into `crates/helicity-laws/tests/basis_offline.rs` and
`src/classes.json`; a mismatch means the wrong bytes, not a stale hash.

## Run the gate

```sh
HELICITY_BASIS_DIR=$PWD/data/basis \
  cargo test -p helicity-laws --test basis_offline -- --ignored
```

## If these files go missing

Re-fetch from the two URLs above and check both digests. `/tmp` is not captured in workspace
snapshots, so do not keep the only copy there. No other source is needed or authorised: a file that
does not reproduce these hashes is not this input.

When publishing results obtained from use of the Basis Set Exchange software, cite: Pritchard,
Altarawy, Didier, Gibson & Windus, *J. Chem. Inf. Model.* **2019**, 59(11), 4814–4820,
doi:10.1021/acs.jcim.9b00725 — plus the paper named in each file's `references` (`hehre1969a` for
STO-3G; `ditchfield1971a` and `hehre1972a` for 6-31G).
