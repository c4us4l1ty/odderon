# AME2020 atomic mass table (local only — do not commit)

`mass.mas20` — the unrounded **AME2020 atomic mass evaluation**, A = 0 to 295, dated 3 Mar 2021.

| Field | Value |
| --- | --- |
| Source URL | `https://www-nds.iaea.org/amdc/ame2020/mass.mas20.txt` |
| Retrieved | 2026-12-17 |
| bytes | 476239 |
| SHA-256 | `05b054a0538f2c308d061b22096f94a944f1603a5b0948a62e5171657601c674` |

The file's own header names it `mass.mas20`; the IAEA mirror serves it with a `.txt` suffix. Probe
results, so nobody has to guess again:

- `https://www-nds.iaea.org/amdc/ame2020/mass.mas20` → **403**
- `https://www-nds.iaea.org/amdc/ame2020/mass.mas20.txt` → **200** (this is the door)
- `https://amdc.impcas.ac.cn/evaldata/mass/mass_2020/mass.mas20` → **404**
- `https://amdc.in2p3.fr/masstables/Ame2020/mass.mas20` → **000** (timed out)

Class `GATED`, `redistributable: false`, `commercial_ok: needs-authorisation` — the maker is in
France, so the sui generis database right (96/9/EC) attaches whether or not a terms page exists. See
`docs/DATA-LICENSING.md` §6 and the `ame2020-masses` record in `src/classes.json`. It stays behind the
`NuclideSource` seam; the shipped default is a computed mass model, labelled `Derived`.

## What it unblocks

`helicity-units::isotope` already carries five nuclides (¹H, ²H, ¹⁶O, ¹⁷O, ¹⁸O) from a public-domain
transcription — enough for H₂¹⁶O, D₂¹⁶O and H₂¹⁸O. This table is what extends the set past them: ³H,
¹³C, D₂¹⁸O, a second molecule, and the rest of the mass rung. Nothing in the current tree reads this
file yet; it is placed here ahead of that work.

## Verify before use

```sh
cd data/ame2020
sha256sum -c <<'EOF'
05b054a0538f2c308d061b22096f94a944f1603a5b0948a62e5171657601c674  mass.mas20
EOF
```

Cite the evaluations, not the electronic file: Huang, Wang, Kondev, Audi & Naimi, *Chin. Phys. C*
**45**, 030002 (2021), and Wang, Huang, Kondev, Audi & Naimi, *Chin. Phys. C* **45**, 030003 (2021).
The mirror's own instruction is "Any work that will use these files should make reference to these
papers and not to the electronic files."
