# Radiative opacity tables (local only — do not commit)

One file, the Opacity Project opacities for the Grevesse & Sauval (1998) mixture, as distributed with the Yale
Rotating Evolution Code:

| File | Source | bytes | SHA-256 |
| --- | --- | --- | --- |
| `GS98.OP17` | `github.com/yreclab/yrec` at commit `9568e136dc860f3d02d9e4539722ee09ce787e87`, `input/opacity/atomic/op05/GS98.OP17` | 1263936 | `8150f2f546cc963ec61d074e38c6ef3bd19c89266e1b8c8e455903ad1d30175b` |

Cite Badnell et al., MNRAS 360, 458 (2005). The repository that distributes it states no licence, so the table is
classed `GATED` (`op-opacity-gs98` in `src/classes.json`): never committed, never compiled in.

## Fetch and verify

```sh
cd data/opacity
curl -fsSLO https://raw.githubusercontent.com/yreclab/yrec/9568e136dc860f3d02d9e4539722ee09ce787e87/input/opacity/atomic/op05/GS98.OP17
echo "8150f2f546cc963ec61d074e38c6ef3bd19c89266e1b8c8e455903ad1d30175b  GS98.OP17" | sha256sum -c
```

## Run the gate

```sh
HELICITY_OPACITY_TABLE=$PWD/data/opacity/GS98.OP17 \
  cargo test --release -p helicity-laws --test solar_model -- --ignored --nocapture
```

CI does the same in the `solar model (M1 gate)` job.
