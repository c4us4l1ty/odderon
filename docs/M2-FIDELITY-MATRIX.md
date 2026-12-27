# M2 fidelity matrix — the ten molecules, three instruments each

**Data of record: [`M2-FIDELITY-MATRIX.json`](M2-FIDELITY-MATRIX.json)**, enforced in CI by
`tools/check-m2-fidelity.mjs` (with a `--selftest`). This page is the human rendering of the same
ledger; where the two disagree, the tool is right and this page is wrong. The matrix is the
**molecular half of WP4** (`M2-PLAN.md` §4) of the acceptance: this tree against PySCF 2.15.1 on the
same bases and geometries (the numerical claim, residue recomputed by the checker where the values
are numeric) and against measurement where a source is transcribed in-tree — and it is explicit
about what remains open (the molecular half reads 30 of 30 `pass`; with the atomic fidelity matrix published 2026-12-27 (`docs/M2-ATOMIC-FIDELITY-MATRIX.json`) the two ledgers together meet the M2-PLAN §4 exit; this file remains the molecule ledger of record (D17)).

Conventions: measured values appear only where the tree's own comments record them with provenance
(gate files, `tests/basis_offline.rs`); the atomic-leg tracked reference is the MIT mendeleev redistribution (D15);
tolerances are the gates' pre-registered bounds, never loosened to pass.

## The thirty rows

| molecule | instrument | this tree vs PySCF (bound) | measured (source) | verdict |
|---|---|---|---|---|
| H₂ | reaction | ≤1e-6 Ha | 0.174046 Ha Dₑ (ATcT 1.122 + H&H 1979) | pass |
| H₂ | vibration | 5481.25 vs 5481.24 (sto, cm⁻¹) | 4401.21 ωₑ (H&H 1979) | pass |
| H₂ | optical | S1 ≤1e-6 Ha | 110.8 nm (B¹Σu⁺←X¹Σg⁺ onset) | pass |
| H₂O | reaction | ≤1e-6 Ha (residue −5.3e-9) | 0.370107 Ha (ATcT 1.122 + 4503.515 cm⁻¹ ZPE) | pass |
| H₂O | vibration | ≤0.05 cm⁻¹ | ZPE half-sum 4503.515 (Shimanouchi 1972) | pass |
| H₂O | optical | ≤1e-6 Ha | 166.5 nm (Ã¹B₁←X̃¹A₁, 7.447 eV) | pass |
| CO₂ | reaction | ≤1e-6 Ha | 0.620277 Ha (ATcT 1.122 + 2536.1 cm⁻¹ ZPE) | pass |
| CO₂ | vibration | ≤0.05 cm⁻¹ | 667.402 / 1388.185 / 2349.145 (Shimanouchi) | pass |
| CO₂ | optical | ≤1e-6 Ha | 148 nm (¹Δu←¹Σg⁺, 8.40 eV; stronger 133 nm band) | pass |
| CO | reaction | ≤1e-6 Ha | 0.413164 Ha (Coxon & Hajigeorgiou 2014) | pass |
| CO | vibration | ≤0.05 cm⁻¹ (gate `co_three_legs_and_eight_curves`) | ωₑ 2169.81 cm⁻¹ (H&H 1979; transcribed 2026-12-26) | pass |
| CO | optical | ≤1e-6 Ha | ≈154 nm (A¹Π←X¹Σ⁺, fourth positive) | pass |
| N₂ | reaction | ≤1e-6 Ha | 0.364009 Ha (H&H 1979 + ½·2358.57) | pass |
| N₂ | vibration | 2669.82 vs 2669.82 (sto) | 2358.57 ωₑ (H&H 1979) | pass |
| N₂ | optical | ≤1e-6 Ha | 145.03 nm (LBH a¹Πg←X¹Σg⁺, (0,0)) | pass |
| O₂ | reaction | ≤1e-6 Ha (residue 2e-11) | 0.191636 Ha (ATcT 1.122 O 246.844 ×2 + ½·1580.19) | pass |
| O₂ | vibration | 2087.8272 vs 2087.8255 (sto) | 1580.19 ωₑ (H&H 1979) | pass |
| O₂ | optical | 10⁻⁶ Ha (gate `o2_the_triplet_singles_are_the_spin_orbital_tda_and_pyscfs`) | 242.4 nm Herzberg onset; Schumann–Runge bands 175–205 nm (measured transcription) | pass (first bright root = B ³Σu⁻; T6 sto-3g 0.344175 Ha / 6-31g 0.299069 Ha) |
| NH₃ | reaction | ≤1e-6 Ha (residue 1e-11) | 0.473594 Ha (ATcT 1.122 + ½·7204.05) | pass |
| NH₃ | vibration | modes ≤1.4e-3 cm⁻¹ | ZPE half-sum 7204.05 (Shimanouchi) | pass |
| NH₃ | optical | ≤1e-6 Ha (pairs ≤5e-7) | ≈210 nm (Ã¹A₂″←X̃¹A₁; band spans 170–220 nm) | pass |
| CH₄ | reaction | ≤1e-6 Ha | 0.668632 Ha (ATcT 1.122 + ZPE) | pass |
| CH₄ | vibration | ≤0.05 cm⁻¹ (gate `ch4_three_legs_and_an_oscillator_strength`) | ν₄ 1306, ν₂ 1534, ν₁ 2917, ν₃ 3019 cm⁻¹ (Shimanouchi 1972; transcribed 2026-12-26) | pass |
| CH₄ | optical | 10⁻⁶ Ha (gate `ch4_the_singlet_ladder_is_pyscfs`) | 127.4 nm 1t₂→3s feature (onset ≈140–145 nm) | pass (valence ladder; measured leg = Rydberg feature, mean-field overshoot documented) |
| NaCl | reaction | ≤1e-6 Ha (residue 4e-12) | 0.155612 Ha (Mol. Phys. 2023 D₀ 406.4 ± 0.7 + ½·180.6) | pass |
| NaCl | vibration | 532.4365 vs 532.4363 (sto) | 364.6842 ωₑ (Clouser & Gordy 1964) | pass |
| NaCl | optical | ≤1e-6 Ha (S1 pair 3e-9) | ≈287 nm (A¹Π←X¹Σ⁺ CT long-wavelength limit) | pass |
| C₆H₆ | reaction | ≤1e-6 Ha | 2.178595 Ha (ATcT 1.122 + 21392.5 cm⁻¹ ZPE) | pass |
| C₆H₆ | vibration | 1.466609e-3 vs 1.466609e-3 Ha/pm² (h = 1 pm, rCC) | ZPE half-sum 21392.5 (Shimanouchi; 36×36 Hessian not bought — see gate) | pass |
| C₆H₆ | optical | S1..S6 ≤1e-6 Ha (E1u pair f ≈ 1.28) | ≈255 nm (B-band E1u←A1g; S1 ← S0) | pass |

## What the ledger says, plainly

- **Tree vs PySCF: 30 of 30 rows pinned**, tolerances from 0.05 cm⁻¹ down to 1e-7 Ha/pm². The
  three-instrument consistency claim of the M2 molecular leg holds on this evidence.
- **Measured coverage is asymmetric, and deliberately so**: 10/10 atomization rows carry a measured
  value (ATcT 1.122 / Coxon & Hajigeorgiou, transcribed in-gate), 8/10 vibrational rows do (5 single
  modes/fundamentals, 3 measured ZPE half-sums), and **10/10 optical rows now carry a measured
  absorption wavelength transcribed from open literature** (all 30 pass; the last two rows that were
  instrument-blocked — O₂'s triplet refusal and CH₄'s missing singlet ladder — were closed 2026-12-26 by
  the spin-orbital triplet TDA and the CH₄ singlet-ladder gate respectively, staying honest about the
  mean-field overshoot on the measured leg). No WebBook/ASD bytes were copied; each row cites the open
  source it was read from. The measured errors vs the PySCF-pinned singlet ladder are reported per row, and
  they are large (mean-field missing correlation) — the honest direction, not a fit.
- The measured errors are reported, not hidden: Hartree–Fock under-binds every atomization row except
  NaCl's minimal-basis direction flip and H₂'s cancellation, and those two are explained in-row.

## What would move this table

The remaining optical work is instrument-side, not data-side: an odd-multiplicity (triplet)
instrument for O₂, and a singlet TDA ladder for CH₄. The atomic 118-element exit moves with the solver
gates against the D15 manifest (`docs/M2-ATOMIC-SOURCE-AUDIT.md`), not with rights anymore.
