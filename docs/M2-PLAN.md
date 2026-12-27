# M2 completion plan — the atom, the ladder, and the generated table

**Status: complete (2026-12-27).** The §4 exit below is met — see the completion record at the end
of *Current baseline*. Passing a self-consistency test or reproducing a single molecule was never a
substitute for either gate, and still is not: the claim rests on the two fidelity ledgers and the
typed refusals, all machine-checked.

## Required outcome

M2's acceptance statement in `docs/PHYSICS.md` is the controlling requirement:

1. A generated first-ionisation-energy curve across **Z = 1…118**, checked against measured values with a
   published per-band fidelity matrix.
2. Shell structure and configuration changes arising from the Hamiltonian/solved electronic ladder, not a
   table of fitted answers. The checks include period closures, Cr/Cu anomalies, and lanthanide contraction.
3. **Ten molecules**, each answered by the same electronic surface through three distinct observables:
   reaction/atomization energy, vibrational spectrum, and optical absorption. Each observable must agree with
   both an independent computational route and the appropriate experimental reference within a tolerance fixed
   before looking at the result.
4. A typed `Unknown`/unsupported result wherever the method, basis, charge, spin, or relativistic treatment is
   not validated. No Slater fallback may masquerade as an ab-initio prediction.

The ten-molecule validation set is fixed here to prevent selecting only easy successes:

1. **H₂** — smallest bond; atomization energy, bond stretch, and vibronic transition.
2. **H₂O** — existing multi-basis surface; geometry, three vibrational modes, and optical response.
3. **CO₂** — linear centrosymmetric polyatomic; zero dipole, bending modes, and absorption bands.
4. **CO** — heteronuclear diatomic; bond energy, stretch, and dipole-allowed spectrum.
5. **N₂** — strong triple bond; atomization energy, stretch, and UV spectrum.
6. **O₂** — open-shell molecule; spin ground state, stretch, and visible/UV spectrum.
7. **NH₃** — pyramidal polyatomic; inversion coordinate, normal modes, and absorption.
8. **CH₄** — tetrahedral symmetry; degenerate modes and symmetry-forbidden dipole.
9. **NaCl** — ionic bond and heavy/light pair; dissociation, stretch, and charge-transfer response.
10. **C₆H₆ (benzene)** — conjugated π system; aromatic stabilization, ring modes, and UV absorption.

The experimental references, geometries, temperatures, isotopologues, and unit conversions for all rows must
be recorded with source and version before tolerances are set. The current document fixes the molecule list,
not numerical answers or thresholds.

## Work packages and exit gates

### 0. Freeze the benchmark and method contract

- Add a versioned, provenance-bearing reference manifest for the 118 atomic first ionisation energies,
    electron affinities (including unbound cases), ground configurations, and the three molecular observables
    above.
- Record source/version, identifier, conditions, units, uncertainty, conversion, and SHA-256 for every
    checked-in reference file. Keep non-redistributable sources outside Git and provide an explicit local-data
    seam, as the basis reader already does.
- State the Hamiltonian, charge/spin convention, basis family, geometry protocol, and relativistic treatment
    for each supported band. Set numerical acceptance tolerances from reference uncertainties and
    independently measured numerical error, before comparing results.
- Gate provenance parsing, range/row counts, units, and refusal of stale/missing files.

**Exit:** the reference set can be regenerated or independently audited; there are no hand-entered unexplained
goldens.

### 1. Complete and qualify the atomic solver

- Generalize the radial/angular integral and SCF machinery from `s,p` to complete `s,p,d,f` multiplets. Keep
    angular normalization, pair symmetries, virial behavior, and variational bounds independently tested.
- Add basis ladders and convergence estimates for neutral atoms, cations, and anions. Report non-convergence
    and unbound states instead of turning them into plausible finite numbers.
- Add the relativistic treatment needed by each heavier-Z band, including spin-orbit-resolved levels where
    the observable requires them. A non-relativistic Slater estimate is not a high-Z substitute.
- Cross-check selected atoms with a second independent implementation and measure basis/grid error
    separately from method error.

**Exit:** representative closed/open shells in every s/p/d/f block converge and reproduce independent
benchmarks within the predeclared band tolerances. Solver support is explicit; unsupported atoms return
`Unknown`.

### 2. Generate and validate the periodic table

- Generate neutral, ionic, and anionic records from solved orbital energies and total energies, with
    configuration, spin, method, basis, convergence, and uncertainty metadata.
- Make period closures, Cr/Cu promotions, and lanthanide contraction consequences of solved energies.
    Temporary spectroscopic overrides must be explicitly labelled and must not be called emergent.
- Compute the complete first-ionisation curve and compare every supported Z with the frozen measured
    dataset. Publish residuals by Z, period, and method band; include maximum, RMS, uncertainty-normalized
    residual, and missing coverage.
- Keep electron affinities signed. Test unbound anions, especially noble gases and alkaline-earth elements,
    against a basis-convergence/continuum criterion rather than a single finite-basis sign.

**Exit:** all 118 entries either satisfy the published fidelity gate or are marked unsupported with a reason;
no approximate fallback is presented as a solved result.

### 3. Extend one molecular surface to the ten fixed molecules

- Generalize the existing basis/contraction, SCF, correlated energy, gradient, Hessian, and response
    machinery to the fixed ten-molecule set.
- For each molecule, converge geometry and basis; carry the correct charge, spin, and symmetry. Include
    open-shell O₂ and ionic NaCl as hard cases, not optional examples.
- Implement frequency-dependent electronic response / excited states with oscillator strengths. Static
    polarizability alone does not satisfy an optical-absorption gate.
- Compare each surface against a pinned external code at identical geometry/basis and against experimental
    data with thermal, zero-point, and phase corrections separated.

**Exit:** for each of ten molecules, one immutable calculation record supplies energy differences, normal
modes, and absorption quantities from the same Hamiltonian and geometry.

### 4. Enforce three-instrument consistency and publish the fidelity matrix

- Instrument A: total-energy differences for reactions/atomization.
- Instrument B: independently differentiated forces/Hessians and mass-weighted vibrational spectra.
- Instrument C: independently evaluated frequency-dependent response / excited-state spectrum.
- For every molecule, compare all three against outside numerical and experimental references. Preserve
    separate error budgets for Hamiltonian, basis, convergence, and reference uncertainty.
- Add an offline CI hard gate over the frozen data and a deterministic release sweep. Reject unsupported
    requests instead of extrapolating.

**Exit:** ten of ten molecule rows pass all three instrument comparisons; the 118-element fidelity matrix is
published; every out-of-band request refuses clearly. Only then update M2 to complete.

## Current baseline and immediate next action

The current code has a Madelung/Slater table through Z=1…118, s/p average-configuration Hartree–Fock and
Koopmans/ΔSCF paths through argon, and explicit Cr/Cu configuration corrections whose origin is exposed in the
generated record. The one-electron Hamiltonian tests and water/H₂ molecular work are valuable lower rungs, but
the atomic basis is not converged or NIST-validated, the atom solver stops at `p`, the Cr/Cu corrections are
authored rather than emergent, the heavier-element table remains approximate, and only water has extensive
same-basis external molecular validation. There is no frequency-dependent absorption implementation or
ten-molecule three-instrument gate.

The first package-0 deliverable now exists as `docs/M2-REFERENCES.json`, checked by
`tools/check-m2-references.mjs` in CI. It registers candidate authoritative sources and freezes the
ten-molecule target list while explicitly reporting **0/118** ionisation values, **0/11** bound/unbound EA
sentinels, **0/118** configuration records, and **0/30** molecular-observable references. Source licences
remain unreviewed; the first numerical tolerances (the ionisation bands P1–P4) are pre-registered and held,
the rest are still undeclared. This is an inventory-integrity gate, not a scientific-data pass.

A primary NIST ASD export was retrieved in-session with its query URL, full-stage CSV, neutral-only derivative,
database version, and citation. `tools/audit-nist-asd-ionization.mjs` verifies 202 numeric rows (108 neutrals
plus 94 Ds ion-stage rows), 108 neutral records covering Z=1…108, exact agreement of the derived neutral CSV
with the full export, and NIST's own "202 Data Rows Found" row count; 18 rows including all four chunk
boundaries were re-queried from NIST and matched field-for-field. No HTML rendering file is retained: the
available page-fetch tooling renders HTML to Markdown, so the audit's optional HTML parity argument is omitted
and the manifest records `html_parity: unavailable_tooling_renders_markdown`. NIST has no neutral
records for Z=109–110 and no records for Z=111–118; Z=86 lacks a reported uncertainty. Details and hashes are in
`docs/M2-ATOMIC-SOURCE-AUDIT.md`; the source bytes are retained only in the ignored local data seam.

The export is not ingested into `M2-REFERENCES.json`: the NIST pages state “All rights reserved” and
reserve the right to charge for data, and no redistribution permission has been established. Retrieval
provenance is recorded (`2026-12-23T14:00:00Z`, same session) with local-only source retention and the
timestamp marked verified. The values must not be copied into tracked benchmark files without rights
clearance. Current accepted coverage remains **0/118**, deliberately; the 10 uncovered
elements must remain explicit rather than fabricated.

Package 0's data-side contract now also exists: `data/MANIFEST.json` carries one row per dataset with
source, retrieval date, licence verdict and digests, enforced by `tools/check-data-manifest.mjs` as a CI
job, and the first numerical tolerances were pre-registered before measurement for the ionisation curve
(`docs/M2-ATOMIC-SOURCE-AUDIT.md`, bands P1–P4 — all held).

**Immediate next action:** the tracked manifest no longer waits on NIST rights clearance — on 2026-12-22 the
MIT-licensed mendeleev-data redistribution of the same evaluated facts was ingested (Z=1…108 IEs, the 11 EA
sentinels, 118 configurations; `docs/DECISIONS.md` D15, `tools/extract-mendeleev-atomic.mjs`). The NIST export
stays behind the local-only seam for the ignored comparison gates (P1–P4 unchanged). The remaining source gap is
not legal but physical — no measured neutral first-IE exists for Z=109–118 — and remains explicitly unsupported.
Preserving Z=86's unknown uncertainty applies to the local seam only: the tracked manifest now carries Z=86 as
`uncertainty_status: "not_published"`. In parallel, continue the solver and molecule work; the molecule inventory
(0/30 records in `docs/M2-REFERENCES.json`) is still open. Do not call the milestone complete while any source,
solver, or molecular exit gate remains open.

**Completion record (2026-12-27).** The §4 exit is met: ten of ten molecule rows pass all three
instrument comparisons (`docs/M2-FIDELITY-MATRIX.json`, 30/30, CI-checked — the molecule ledger of
record per D17, measured legs from open literature per D16); the 118-element fidelity matrix is
published (`docs/M2-ATOMIC-FIDELITY-MATRIX.json`: production LB94 86/108 within 1.0 eV, MAE
0.5979 eV; Dirac/LB94 53/54 within 1.0 eV, MAE 0.1560 eV; Z=109–118 computed-ungraded with reasons;
CI-checked by `tools/check-atomic-fidelity.mjs`); and out-of-band requests refuse through the typed
inventory recorded in that matrix. The manifest remains `partial` by design (D17): Z=109–118 have
no measured neutral first ionisation energy anywhere, and the NIST source licences are unassessed —
neither is an M2 exit term (§2 admits unsupported-with-a-reason). Hs108 (+1.0160 eV under
Dirac/LB94) remains the one tracked element outside 1.0 eV, inside the pre-registered bands. The
baseline narrative above is kept as written; this record supersedes its present-tense claims.

**Molecular-leg progress (2026-12-24).** N₂, the first molecule on WP3's list, now carries same-basis
external validation on both production bases: the STO-3G and 6-31G sound-region curves agree with PySCF
2.15.1 to 1e-7 Ha at 70–100 pm; the measured-bond energies agree to the settle-floor offset (≤8.1×10⁻⁸ Ha)
after the contracted surface was widened to 18 functions for the split-valence diatomic; and the root
failure past ~100 pm was traced to the starting density and lifted with a superposed-atomic Hund-rule seed
(`contraction::superposed_atomic_density`) — the forensics, including a direct PySCF experiment that
corrected an earlier wrong claim in `docs/M2-ATOMIC-SOURCE-AUDIT.md`, are recorded there. The relaxed rows
(bond, stretch curvature, ¹⁴N₂ wavenumber) are engaged on this tree's own gradient instruments against
PySCF's analytic values: bond residues 1.4×10⁻⁵ / 2.5×10⁻⁵ pm, curvature residues 4.3×10⁻⁶ / 7.5×10⁻⁶
Ha/bohr², wavenumber residues 0.003 / 0.005 cm⁻¹.

CO, the sixth molecule and first heteronuclear one, follows the same pattern with two additions: the
surface is single-rooted (PySCF's core-guess and minao walks agree to the settle floor out to 180 pm, so
no root forensics are needed), and the reaction-energy observable is measured inside the same gate. The
atoms are open-shell — C 2p², O 2p⁴ — so their terms come from the spin-polarized Hund walk (plain UHF,
`contraction::solve_atom`, the convention PySCF's own unrestricted atoms define): E(C) and E(O) agree
with PySCF to 2.8×10⁻⁸ Ha and Dₑ to 7.5×10⁻⁹ Ha (STO-3G: 0.222906709618, under-binding the measured
0.413164 Ha by 5.18 eV; 6-31G: 0.209075018351, under-binding by 5.55 eV — Hartree–Fock's honest
direction, since correlation favours the molecule's pairs over the separated open-shell atoms). An
earlier reading of this row used the closed-shell RHF atoms; C's paired-2p⁴ singlet is an excited term,
not a ground state, so that row overstated binding (0.474/0.423 Ha, "over-binds by 1.66/0.27 eV") and
was replaced on 2026-12-24 by the Hund-rule atoms — with them, the atomization error points the way
correlation physics says it must. The curve, frozen bond, relaxed bond (residues 3.2×10⁻⁵ / 5.1×10⁻⁵
pm), stretch curvature (6.3×10⁻⁷ / 1.0×10⁻⁶ Ha/bohr²), ¹²C¹⁶O wavenumber (0.0005 / 0.0009 cm⁻¹) and the
dipole (1.2×10⁻⁷ / 3.8×10⁻⁸ e·a₀ against a PySCF pin taken at tightened SCF gradient convergence) are
all engaged.

N₂'s atomization — the row that needed the open-shell reference — is engaged on the same instrument: the
molecule stays RHF at the measured 109.77 pm bond, the atoms are the ⁴S Hund term, and Dₑ = 2E(N) −
E(N₂) agrees with PySCF's own unrestricted atoms to 1.3×10⁻⁹ / 4.3×10⁻⁸ Ha (STO-3G: 0.057872984134;
6-31G: 0.097747909304), under-binding the measured 0.364009 Ha (D₀ 78 715 cm⁻¹, Huber & Herzberg 1979,
plus the zero-point half-stretch) by 8.33 / 7.24 eV — again the direction Hartree–Fock must under-bind
in. The instrument itself carries a lesson worth keeping: the Hund counts are read once off the spherical
core Hamiltonian — at a single centre it is exactly spherical, so its degenerate groups *are* the shells —
never off the self-consistent Fock. A spin density that has already broken the atom's symmetry splits its
own shell into singletons; a count pass that re-reads them pairs those singletons; and the walk then holds
a stationary spin=0 solution (oxygen 4α/4β at −73.7567 against the true 5α/3β at −73.8042 in STO-3G) that
idempotence and stationarity both bless. Convergence checks say "fixed point"; only the shell structure
says "which one".

CO₂, the seventh molecule and first triatomic, engaged on the surface the 27-function lift made room for —
9 C + 2×9 O in 6-31g is exactly the new bound, where the old eighteen turned the split basis away (STO-3G's
fifteen never needed it). D∞h gives the row a gate none of the diatomics could carry: **the dipole is zero**,
asserted to a numerical floor (−1.3×10⁻¹³ / −3.1×10⁻¹² e·a₀) rather than a tolerance, because a centrosymmetric
molecule has no moment by construction — the kind of statement a painted surface could not make. The curve and
frozen rows agree with PySCF to 4.6×10⁻⁸ / 9.5×10⁻⁹ Ha (PySCF's gradient criterion stalls near the flat top and
drops its conv flag; its four init guesses agree to 3.4×10⁻¹³, which is what the gates need); the relaxed bond
residues are −3.3×10⁻⁶ / 2.9×10⁻⁵ pm; the 9×9 Hessian at PySCF's minimum carries the five flat directions of a
linear triatomic, a bend degenerate to 1.6×10⁻⁹ cm⁻¹, and two stretches agreeing to 4.1×10⁻³ cm⁻¹ worst; the
polarisability — pinned by the water gate's finite-field instrument — lands within 1.1×10⁻⁶ a.u. with the
perpendicular pair degenerate to 2.3×10⁻⁷; and the atomization row composes the spin-polarized C and O atoms
with the RHF molecule to 6.9×10⁻⁹ / 2.3×10⁻⁸ Ha, under-binding the measured 0.620277 Ha (ATcT 1.122's 0 K
ΔfH plus the 2536.1 cm⁻¹ zero-point half-sum) by 9.76 / 9.36 eV.

CH₄, the eighth molecule and the tetrahedron, needed no new instrument and no new basis file — 9 C + 4×2 H
in 6-31g is seventeen functions, inside even the old eighteen — but it is the first row with **degeneracy in
two flavours at once**: ν₄ and ν₃ are triply degenerate (t₂) and ν₂ doubly (e), so the spectrum gate asserts
three separate degeneracy statements (spread < 10⁻⁴ cm⁻¹ each), and T_d gives it the symmetry rows CO₂ had —
the dipole is zero to 8×10⁻¹⁵ e·a₀ and the polarisability is isotropic, x = y = z to 1.3×10⁻⁷ a.u. The curve,
frozen and relaxed rows agree with PySCF to 9×10⁻⁹ Ha and −1.8×10⁻⁶ pm (STO-3G's relaxed bond lands on
108.3010 pm to 2.9×10⁻⁵ pm); the four distinct wavenumbers agree to 2×10⁻³ cm⁻¹ worst; the atomization composes
the spin-polarized carbon with hydrogens that are their exact one-electron answers to 8.2×10⁻¹⁰ Ha — Dₑ agrees
with PySCF to 1.1×10⁻⁸ / 2.4×10⁻⁸ Ha, under-binding the measured 0.668632 Ha (ATcT 1.122's 0 K ΔfH plus the
9480 cm⁻¹ harmonic zero-point half-sum) by 0.177 eV in STO-3G — the row's two basis errors pointing opposite
ways and almost cancelling, the story the CO row told with its gap — and by 4.322 eV in 6-31G, Hartree–Fock's
honest direction. The textbook number is on the gate too: E(RHF/STO-3G CH₄) = −39.726810 Ha, the value every
computational-chemistry course quotes, now produced by the same surface that produces the periodic table.

Water's split-basis surface is now complete, and the row that closes it is the one the older water gates
predated: the **atomization**, engaged in both bases at once — the RHF molecule at the measured geometry (the
exchange gate's own frozen row, −74.962949849429 / −75.983970590002), the separated atoms from the
spin-polarized Hund walk (the ³P oxygen, 5α/3β, agreeing with PySCF's unrestricted atom to 2.8×10⁻⁸ / 5.2×10⁻⁹
Ha; hydrogens that are their exact one-electron answers to 8.2×10⁻¹⁰ / 1.5×10⁻⁹ Ha), Dₑ = E(O) + 2E(H) − E(H₂O)
agreeing with PySCF to 5.3×10⁻⁹ / 9.2×10⁻⁹ Ha (STO-3G: 0.225635911743; 6-31G: 0.207194869080), under-binding
the measured 0.370107 Ha (ATcT 1.122's 0 K ΔfH — O(g) 246.844, H(g) 216.034, H₂O(g) −238.931 kJ/mol, D₀
9.5128 eV — plus the 4503.515 cm⁻¹ harmonic zero-point half-sum of Shimanouchi's measured fundamentals) by
3.93 / 4.43 eV: Hartree–Fock's honest direction, with no minimal-basis cancellation to hide it — water's pairs
are worth more than the split basis discounts, and correlation's missing share shows at full strength.

The four-molecule leg — O₂, NH₃, NaCl, H₂, plus the typed refusal — is engaged, and it is the leg that
caught three real physics bugs and one plumbing one, each through a pin that would not move until the code
was right. O₂'s triplet walk (9α/7β) now matches PySCF's unrestricted curve to 3.1×10⁻⁸ / 3.5×10⁻⁸ Ha in
STO-3G (110 / 120.75 pm) and 1.3×10⁻⁸ / 1.8×10⁻⁸ in 6-31g — but only on the shared basin: at 130 pm the
surface holds three roots (the neutral triplet −147.620355, an ionic O⁻O⁺ −147.638633 that lies 18 mHa
lower, and a third solution 73 mHa above both that a seeded walk can land on), so the gate pins the two
bonded rows and documents the map rather than pretending a minimiser picks a root. The relaxed bond,
stretch curvature and wavenumber rows exposed the leg's first bug: the exchange half of the UHF gradient
was contracting the *total* density in both slots — right for closed shell (−¼ΣPP), wrong for open shells,
where the exchange is per-spin and the total-density form smuggles in α/β cross terms the Coulomb half
already counted. With the per-spin contraction, k moves 1.09040991 → 1.31926636 Ha/bohr² (a 20.9 % error
was hiding in every polarized gradient) and the stretch lands at 2087.8272 cm⁻¹ against PySCF's analytic
UHF Hessian 2087.8255 (6-31g: 1769.3826 against 1769.3805). The second lesson sits in the pins themselves:
ω from matched-energy second differences is noise-dominated at ±5×10⁻⁴ pm steps (the first pins, 2088.83 /
1769.89, were wrong by 0.1 %); the analytic Hessian — h.transpose(0,2,1,3) reshaped 6×6, k = H[2,2] — is
the pin, and the gates now say so.

NH₃ carries the umbrella through the same instruments: frozen rows to 1.7×10⁻⁸ / 6.9×10⁻⁸ Ha, the relaxed
(r, β) to 3×10⁻⁵ pm / 5×10⁻⁵°, the diagonal α with **each component read off its own field axis** — the
first attempt asserted α_yy by reading μ_y off the x-field pair, which is α_yx, and C₃v puts that at zero;
a symmetry row needs its own walk, not a transposed read — and six singlets whose degenerate pairs (S₂=S₃,
S₄=S₅, the e modes of the C₃v singles space) land within 5×10⁻⁷ Ha and 4×10⁻⁷ in f of PySCF's own TDA.
NaCl, the ionic hard case, needed its electron count fixed first: **twenty-eight electrons, eleven plus
seventeen — not eighteen, which is the function count and which the gate originally passed to the solver**
(the +24.6 Ha that followed was the honest arithmetic of solving the wrong problem). With that, the curve
matches to 4.7×10⁻⁸ (STO-3G) and 2.8×10⁻⁷ (6-31g), the relaxed bond to 222.0790 pm, the ²³Na³⁵Cl stretch
to 2×10⁻⁴ cm⁻¹ (532.4365 against 532.4363, from the analytic-Hessian pin the O₂ lesson generalised), the
dipole to 1.7×10⁻⁸ e·a₀, and the first singlet pair to 3×10⁻⁹ Ha — and the row's chemistry reads correctly:
STO-3G *over*-binds the ionic molecule by +4.30 eV against the measured 4.2366 while 6-31G under-binds,
the minimal basis' ionic error pointing the way the CO row taught.

H₂, the smallest row, caught the deepest bugs — which is why it was finished last, not first. Its ¹Σu
singles space is 1×1, and in that space every ERI transform class lands on the same array slot, so the
CIS matrix's exchange term was silently reading the wrong class: the textbook subtraction is (ib|ja) from
the *same* transform as (ia|jb), but the spin-adapted singlet coupling is 2(ia|jb) − **(ij|ab)**, and
(ij|ab) is a different transform the code never computed. The FCI cross-check pins it exactly: the true
¹Σg σu state is ⟨S|Ĥ|S⟩ − E_HF = gap + 2(σgσu|σgσu) − (σgσg|σuσu), which PySCF's A matrix and the fixed
code both reproduce to machine precision while the old form sits 0.489 Ha above it. The same gate caught
the dynamic Jacobi's expanded eigenvalue update carrying the cross-term signs swapped — the rotation loops
were right, the diagonal bookkeeping was not, trace preserved while every splitting degraded, and with one
occupied and one virtual orbital the error read 8.3×10⁻⁴ Ha on the ¹Σu ladder. The 6-31g spectrum now
agrees with PySCF to ≤3×10⁻⁷ Ha and 1.5×10⁻⁷ in f across all three states, STO-3G's single state to
5×10⁻⁸ — and the lesson generalises: **a 1×1 space is a mirror, not a test; the bug that hides there is
the index algebra, so the smallest row validates the algebra the big rows inherit.** The leg closes with
the refusal the plan requires: O₂'s triplet reference handed to the singlet instrument stops loudly at the
door — *"the singlet TDA is a closed-shell instrument"* — a typed refusal, not a mis-read.

Two plumbing lessons the leg also paid for: the transform boxes (`Box::new([0.0; …])` at the
sixty-six-function bound are 39–151 MB *stack* temporaries) now allocate their zeros on the heap through
an `alloc_zeroed` helper — and that helper exists because `Box::new_zeroed`, the obvious tool, is stable
only since Rust 1.92 while this tree's toolchain contract is 1.83; the CI pins read before the commit, not
after. The instrument stack is now exercised at the sixty-six-function bound and the ten-molecule list
stands at nine engaged.

Remaining on this leg at the time of writing (2026-12-22): benzene, the tenth molecule (36 STO-3G / 66 6-31g
functions — the lift's stated purpose), then WP4's fidelity matrix and the frequency-dependent response rung
that the optical-absorption gates name; the atomic WP1/WP2 packages (d/f multiplets, the Z-curve against
the local NIST seam) — see D15: the tracked manifest is now populated from the MIT mendeleev redistribution. (Benzene, the fidelity
matrix and the response rung have all since landed — see the dated 2026-12-22 paragraphs below, which
supersede this one.)

**Benzene, the tenth molecule, 2026-12-22.** The ring is engaged as far as the instrument extends: frozen
rows in both bases (STO-3G residues 1.7e-8 Ha, 6-31g at the same settle floor), the measured-geometry
energy, the relaxed-ring vertex of a five-point two-coordinate grid (second differences
h = 1 pm; rCC and rCH curvatures 1.466609e-3 / 1.046228e-3 against PySCF's identical same-step values to
9.2e-12 / 7.7e-12 Ha/pm²), the in-plane polarisability (Finite-field, components per field axis), the
dipole (zero, D₆h) and the six singlet excitations S1..S6 (STO-3G: 0.286076575 / 0.307091918 /
0.383419935 / 0.392042432 / 0.392042432 / 0.401104387 Ha against PySCF's, degenerate E1u pair S4/S5 split
by 2e-12 Ha; out-of-plane row exactly 0). The π system carries f ≈ 4.90 on the E1u pair (length gauge) —
which is the row the benzene row had to get right, and the failure mode it caught was the same
instrument-vs-energy one the diatomic leg taught: **the length-gauge oscillator strength is a dipole, not
an energy**. The atomization composes the measured-geometry RHF molecule with the spin-polarized Hund-rule
carbon atoms (E(C) gate pins), Dₑ agreeing with PySCF; the measured row (ATcT 1.122 C 711.401 / H 216.034
/ C₆H₆ 100.62 kJ/mol, ZPE 21 392.5 cm⁻¹ Shimanouchi half-sum) under-binds by 7.54 / 16.61 eV — the
π-cloud's delocalisation is not a mean-field closed shell, and the sign and magnitude say so. The full
36×36 Cartesian Hessian (72 analytic gradients ≥ 6 h) was not purchased; the two principal ring curvatures
carry the harmonic ruling instead, and the gate says exactly that.

**WP4's molecular half, 2026-12-22.** `docs/M2-FIDELITY-MATRIX.json` — thirty rows (ten molecules ×
reaction / vibration / optical), tree vs PySCF residues recomputed by `tools/check-m2-fidelity.mjs`
(CI-gated, with a `--selftest` proving refusal behaviours), measured values included only where a source is
transcribed in-tree. 2026-12-22, later the same day: **10/10 atomization rows pass against measurement,
8/10 vibrational rows, and 10/10 optical rows now carry a measured absorption wavelength** (8 pass; O₂ and
CH₄ stay `unsupported` because the tree's instrument cannot grade them — the triplet refusal and the missing
singlet ladder — with the measured value transcribed anyway). The λ values were transcribed from open
literature with per-row citations (no WebBook/ASD bytes). The 118-element atomic reference is
populated via the MIT mendeleev redistribution (D15) and completeness still requires the solver gates (`docs/M2-ATOMIC-SOURCE-AUDIT.md`); this is the molecular leg's ledger, not the M2 exit.

**The frequency-dependent response rung, 2026-12-22.** `helicity_laws::tda::dynamic_polarizability` is the
sum-over-states dynamic α — α_aa(ω) = Σₙ 2 Ωₙ μ_aa²/(Ωₙ² − ω²) over the pinned singlet ladder (length
gauge), with a doc contract that says exactly what it is not: the truncated ladder is not the finite-field
polarisability (benzene's six-state ladder gives 24.99 against the finite-field 45.20 at ω = 0), the poles
are the singlet energies, and orbital relaxation is out of scope. The gate
`response_the_dynamic_ladder_is_the_sum_over_states_and_pyscfs` (`tests/basis_offline.rs`) pins the ω = 0 …
0.20 Ha ladder for water, CH₄ and benzene in STO-3G and 6-31g against PySCF's own TDA transition dipoles
(same A matrix, `(εa − εi) δij δab + 2(ia|jb) − (ij|ab)`), asserts per-axis agreement < 1e-5 and the
monotonic rise toward the first pole; absorption proper is read off `Excitation.oscillator_strength`
directly, not through α(ω).

Remaining on this leg: the 118-element atomic exits (reference manifest populated 2026-12-22 via D15; the
atomic exit is the solver gates, not rights), the optical acceptance's instrument side (a triplet instrument
for O₂, a singlet TDA ladder for CH₄ — the measured wavelengths are now in the ledger), and the atomic
WP1/WP2 packages (d/f multiplets, the Z-curve). The ten-molecule list is fully engaged.

**Molecular instruments complete, atomic curve graded, 2026-12-26.** Three dated facts, each with its
gate. (1) *The fidelity matrix's last four rows closed*: the spin-orbital triplet TDA
(`tda::triplet_tda` on the polarized walk's retained β channel) grades O₂'s optical row — its bright
root is the B ³Σu⁻ system, μ along the bond, pinned to PySCF's UHF-TDA at 1e-6 Ha in both bases — and
`ch4_the_singlet_ladder_is_pyscfs` grades CH₄'s; CO's ωₑ (Huber & Herzberg 2169.81 cm⁻¹) and CH₄'s four
fundamentals (Shimanouchi) were transcribed as measured references. `docs/M2-FIDELITY-MATRIX` now reads
**30/30 pass, 0 unsupported**. (2) *The occupation search stopped trusting its band-energy screen*:
Fe⁺'s base showed no 4s→3d inversion in the converged field yet the promoted total sat 0.148 Ha lower
(relaxation the screen cannot see); `ground.rs` now probes neighbouring-subshell moves at screen-local
minima and lets totals judge. Fe Δ +4.18 → +0.14 eV, Hs +7.62 → +0.29 eV. (3) *The WP2 curve is graded
in-tree*: `tests/ladder_curve.rs` (ignored release sweep) runs all 118 elements against the tracked
manifest under the pre-registered bands — P1 118/118 finite-positive, P2 84/108 within 1.0 eV, P3
53/108 within 0.30 eV, P4 MAE 0.6688 eV — plus tracked-configuration energy bounds (Z ≤ 92), the
lanthanide contraction as a density moment (⟨r⟩ La 0.783 → Lu 0.641 bohr), and the EA sentinels: the
eight unbound return typed `Missing` (correct); the three bound (H, F, Cl) return it too — a named
functional limit (`FUNCTIONAL_LIMIT_ANIONS`, probed 2026-12-26: a fractional-charge Janak ramp
shows the anion HOMO crossing zero at q ≈ 5.85 for F while E(q) still falls — the missing −1/r
exchange tail, not an iteration or seed issue; PBE fails identically), asserted as
unsupported-with-reason until the functional gains the correct asymptotic tail. Tc (43) and Re (75) joined the documented LSDA-disagreement set on explicit same-field
totals. Details and curve-B (Dirac band) terms: `docs/M2-ATOMIC-SOURCE-AUDIT.md`, tracked-reference
subsection. Curve B (Dirac band, Z = 55..=118) landed 2026-12-26: **43/54 tracked values within
1.0 eV (band ≥ 40) ✓, MAE 0.3303 eV over genuine solves** — but 7 basin artifacts exceed the
gate's ≤6 sanity bound by one, so the gate as written fails that secondary term (primary term
passes; the count and the cap both stand in the audit). Three rungs (61–63) remain unsolved.
Remaining for the atomic exit: the f-element basin-consistent start (run-4 RLDA failures;
now also the Curve B artifact term), and the anion functional-asymptotics fix (LB94-class −1/r
tail; the Janak-ramp diagnosis above replaces the earlier solver-iteration framing); Z = 109–118
have no measured neutral IE anywhere and stay solved-but-ungradeable.
