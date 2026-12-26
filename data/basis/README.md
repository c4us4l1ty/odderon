# Basis Set Exchange files (local only — do not commit)

Ten files: two restricted to H (`elements=1`) and O (`elements=8`), served **2026-12-16** (HTTP
`Date: Wed, 16 Dec 2026 15:13:56 GMT`) and re-fetched **2026-12-23** — both reproduce their original
digests byte for byte — plus two restricted to N (`elements=7`), served **2026-12-23**, for M2's
fifth molecule (N₂, the first diatomic of the fixed ten), two restricted to C (`elements=6`),
fetched **2026-12-24**, for the sixth (CO, the first heteronuclear one), and four restricted to
Cl (`elements=17`) and Na (`elements=11`), fetched by an earlier session whose capture date was
not recorded; their digests were added to this file and to `data/MANIFEST.json` from the local
bytes (no re-fetch; the seam cannot be re-verified from this workspace):

| File | Source URL | bytes | SHA-256 |
| --- | --- | --- | --- |
| `sto-3g.json` | `https://www.basissetexchange.org/api/basis/sto-3g/format/json/?elements=1,8` | 3329 | `79ae7d95e182cef5790183863c944e5aa8fb98739e779fea80e53e77def1f319` |
| `6-31g.json` | `https://www.basissetexchange.org/api/basis/6-31g/format/json/?elements=1,8` | 4685 | `3718fca408906bab94cc8efa10d8fb8eedf2d813bc572e0a1711c07d8eee4a87` |
| `sto-3g-n.json` | `https://www.basissetexchange.org/api/basis/sto-3g/format/json/?elements=7` | 2343 | `c2ff4888fab447ed7a1de64a89a287249e24de599499a1c5d3914939f3b4b920` |
| `6-31g-n.json` | `https://www.basissetexchange.org/api/basis/6-31g/format/json/?elements=7` | 3222 | `e83216df39497b46130065f6e6c0ed32fdb5f073c78da1ab44dc6e2ad3320559` |
| `sto-3g-c.json` | `https://www.basissetexchange.org/api/basis/sto-3g/format/json/?elements=6` | 2343 | `12172e55c15160ed36722e279e5451add50c1dd4a1576fd50db25918b0e73541` |
| `6-31g-c.json` | `https://www.basissetexchange.org/api/basis/6-31g/format/json/?elements=6` | 3222 | `4df5155ea48d6fba5c8dda5fd312cab7603e9a0ef63de8685dfb0afdb15d2248` |
| `sto-3g-cl.json` | `https://www.basissetexchange.org/api/basis/sto-3g/format/json/?elements=17` | 3218 | `0fb626ceb4223a703fb434d6faa53ead78bc281f5a91b336a85f5e94039fee84` |
| `6-31g-cl.json` | `https://www.basissetexchange.org/api/basis/6-31g/format/json/?elements=17` | 4735 | `fe63f949fd767e263d6d89ab8a25aab7fd246c96920cb6c2de1a15f8a3def880` |
| `sto-3g-na.json` | `https://www.basissetexchange.org/api/basis/sto-3g/format/json/?elements=11` | 3218 | `e3a4714dd4413d519377a81f531fb19f4bdef9ab7149f8ba03ead46b3afeb0db` |
| `6-31g-na.json` | `https://www.basissetexchange.org/api/basis/6-31g/format/json/?elements=11` | 4736 | `1b6730f2742fa18acdfca2ec8862c0ce1d901bfa80f99722d94a2c1d76382236` |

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
c2ff4888fab447ed7a1de64a89a287249e24de599499a1c5d3914939f3b4b920  sto-3g-n.json
e83216df39497b46130065f6e6c0ed32fdb5f073c78da1ab44dc6e2ad3320559  6-31g-n.json
12172e55c15160ed36722e279e5451add50c1dd4a1576fd50db25918b0e73541  sto-3g-c.json
4df5155ea48d6fba5c8dda5fd312cab7603e9a0ef63de8685dfb0afdb15d2248  6-31g-c.json
0fb626ceb4223a703fb434d6faa53ead78bc281f5a91b336a85f5e94039fee84  sto-3g-cl.json
fe63f949fd767e263d6d89ab8a25aab7fd246c96920cb6c2de1a15f8a3def880  6-31g-cl.json
e3a4714dd4413d519377a81f531fb19f4bdef9ab7149f8ba03ead46b3afeb0db  sto-3g-na.json
1b6730f2742fa18acdfca2ec8862c0ce1d901bfa80f99722d94a2c1d76382236  6-31g-na.json
EOF
```

The digests are also compiled into `crates/helicity-laws/tests/basis_offline.rs` (the N files') and
recorded in `src/classes.json`; a mismatch means the wrong bytes, not a stale hash. Every served
file ends without a trailing newline — a capture that adds one will not reproduce these digests.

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
