# M3 optical audit — the dielectric instrument, the diamond white gate, and the gold gate

The M3 gate (`docs/PHYSICS.md` §9): **gold yellow and a measured refractive index recovered from the
rendered image.** This doc records what was built to answer it, what the instrument was calibrated
against first (diamond — the white gate: a wide-gap insulator that must render colourless), and
precisely what stands between the calibration and gold.

## The instrument (`periodic.rs` §B3.25, `optics.rs`)

`bands_at_points` solves the Fock problem at each Monkhorst–Pack k-point of the converged Γ density:

- `F(k) = F_transfer(k) − h_Γ + Δh(k)`, where `F_transfer` is the existing transfer-Fock builder
  (Γ one-electron matrix, Γ Coulomb, k-dependent exchange) and `Δh(k)` is the direct-sum difference
  `Σ_R≠0 (e^{ik·R} − 1)(T_R + V_R)` — the part of the one-electron matrix that actually disperses.
  At Γ, Δh vanishes identically, so the Γ point *is* the real periodic solve (unit-tested against
  `periodic_fock`'s generalised levels to 1e−8).
- `S(k)` and the momentum `P(k)` are direct lattice sums over the same image shells;
  `P = ⟨χ|−i∇|χ⟩` is built from analytic Gaussian gradient overlaps (`gaussian::gradient_overlap`),
  never finite differences of wavefunctions. The k-point eigenproblem is solved by Cholesky
  orthonormalisation of `S(k)` in a real embedding of the complex problem, with the embedding's
  doubling collapsed by eigenvalue matching (tolerance 1e−9·max(1,|ε|)).

`dielectric_e2` sums `|⟨c|p|v⟩|² δ(ω − (εc − εv))` over occupied→virtual band pairs at every
k-point with the standard `(8π²/Vω²)` prefactor (Gaussian broadening σ), averaged over the three
cartesian axes; `kk_eps1` gets ε₁ by subtracted-singularity Kramers–Kronig. `optics.rs` reads the
pair (n, k), the normal-incidence Fresnel reflectance, its two-valued inversion back to n, and the
sRGB rendering under D65 through the CIE 1931 2° observer (tables from the colour-science dataset,
BSD-3; CIE's own tables).

**Stated approximations, so nobody has to guess them later:** the density is the Γ density (no
self-consistency at k ≠ 0); exchange is the Γ-Coulomb/k-exchange of the transfer builder;
electron–hole interaction (BSE/TDHF kernel) is absent — ε₂ is the independent-particle spectrum;
local-field effects are absent. These are the standard first rung, and the unit gates pin the
machinery (Γ reduction, S(k)-orthonormality, Hermitian momenta, f-sum bound, analytic KK limit)
independently of them.

## The diamond white gate

`crates/helicity-laws/tests/dielectric_offline.rs` (ignored; basis seam): diamond's primitive cell
(STO-3G carbon, a = 356.7 pm), SCF energy against PySCF 2.15.1's periodic RHF pin
(−37.416154309227736 Ha/atom, conventional cell, density-fitted), band gap and ε₂ onset against the
computed bands, ε₁(0) in the wide-gap bracket, and the rendered visible reflectance neutral — diamond
absorbs nothing in the visible, so it must render white/grey, which is the trivial-looking statement
the gold gate is measured against. Results:

<!-- DIAMOND-RESULTS -->

## The gold gate: scoping

Gold's yellow is a relativistic effect: contraction of the 6s shell and expansion of 5d pull the
5d→6s interband edge down to ≈2.3 eV, inside the blue, so blue is absorbed and the reflection is
warm (Pyykkö's explanation; measured edge ≈2.3–2.4 eV, Johnson & Christy n(589 nm) ≈ 0.27,
k ≈ 2.94 — fixture `au-johnson-christy.txt`; corrected 2026-12-26 from an earlier 0.47/2.4, which
is that table's ~550 nm neighbourhood). Against that target, three independent blockers stand in this tree today, measured rather
than asserted:

1. **Physics.** The periodic engine is non-relativistic Schrödinger–HF. Without scalar relativity
   the 5d→6s edge sits too high (in the ultraviolet) and the metal renders pale. The tree's Dirac
   solver exists only for the spherical atom, not for Bloch functions.
2. **Basis.** An all-electron Au basis needs ≥13 shells (reader cap: 8) and, in the conventional
   fcc cell the cubic engine requires, ≥40 functions/atom (cap: 66 per cell). PySCF's offer is
   ECP-valence sets (def2-SVP: 32 functions/atom; LANL2DZ: 22) — still over the cell cap, and the
   engine has no ECP: a site charge of 19 with valence exponents and no core-repulsion terms is a
   pseudoatom model, not the published Hamiltonians PySCF solves, so it could not be pinned against
   an oracle even if it ran.
3. **Metal.** `periodic_scf` is a closed-shell Γ solver; a metal's Fermi surface needs k-self-
   consistency (or smearing), which the mesh solver has in embryo but the Γ-density band builder
   does not use.

The instrument itself is what diamond calibrates; gold additionally needs a relativistic periodic
capability. Until then the gate's honest status is: instrument built and white-gate calibrated;
gold **not yet computed under a defensible model** — a pruned-basis pseudoatom run would be a fudge
that could land yellow for wrong reasons, which §13 of PHYSICS.md rules out. The measured index
targets for whenever it is attempted: n, k of Johnson & Christy (1972) across 380–780 nm, and the
rendered colour warm (blue channel decisively lowest).

## Invertibility ("recovered from the rendered image")

`optics::indices_from_reflectance` returns both n-branches of a measured (R, k) pair; at fixed k the
Fresnel reflectance cannot distinguish a metal's n < 1 from a dielectric's n > 1, so the branch
choice is part of the reading and is made by continuity with the computed index. The diamond gate
exercises the forward direction (computed ε → R → swatch); the inversion is unit-tested both ways
plus refusal of impossible (R, k) pairs (`Δ < 0` → NaNs, not a plausible number).
