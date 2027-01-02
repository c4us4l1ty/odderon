# Blocks — the build order, and the eleven places the plan was wrong

> **Status: plan, 2026-12-13.** The Hercules pass applied to [`GENESIS.md`](GENESIS.md) and
> [`PHYSICS.md`](PHYSICS.md): every claim dismantled, every flaw recorded with its fix, then the build split
> into blocks that each end in a **measurement against the real world**. No code.

---

## Part A — the audit: what was wrong

### F1. The 33-number illusion

`GENESIS.md` says the authored kit is ~33 numbers and everything else is consequence. True, and misleading.
Nothing a player sees is computed *from* those numbers, because the path from a quark mass to a nuclear mass is
QCD, and to an opacity is atomic many-body physics. **Measured data layers, not our laws, carry most of the
fidelity** — exactly as they do in MESA, where opacity, equation of state and rate tables dominate the
calculation.

**Fix:** name the third category honestly — **measured caches of a computation we cannot perform** — and make
the fidelity claim about *them*: every row carries source, revision and σ, and the fidelity matrix (F5) reports
what the game is actually anchored to. A measured table is a cache of reality's own answer; a behaviour table is
a cache of somebody's intent. Same shape, different category, and only one of them is allowed.

### F2. An action is not a solver

Authoring the action gives a generating principle, not a number. Between the action and any observable sits an
approximation hierarchy. The plan implied otherwise.

**Fix:** the approximation ladder becomes a first-class authored object. Every regime declares its method, its
domain and its error. **Realism is a declared error, not a claim of exactness** — and a plan that cannot state
its error is not more honest, only less checkable.

### F3. "Mechanisms are computed" is false at every multi-scale boundary

Star formation efficiency, convection, turbulence, planetary differentiation, cloud microphysics: none is
derivable at this budget, and several are unsolved. Real codes close them with calibrated parameters — MESA
calibrates its mixing length to the Sun. Pretending otherwise would be the largest lie in the document.

**Fix:** three-way split for mechanisms — **derived** (from laws) · **closed** (a sub-grid model with a declared
parameter, a calibration target and a measured error) · **refused**. Closure parameters join the kit and are
published beside the constants, because a calibrated parameter that is not published is a fudge.

### F4. The tension test was gameable

"The world must reproduce the published disagreements" can be satisfied by engineering the gap.

**Fix:** two-part test. (a) Reproduce the **published calculation** at the **published inputs** — same η_b, same
neutron lifetime, same rate set — to its stated precision. (b) Report the observed value and the gap. Inputs come
from outside and are fixed; outputs are free to disagree. Matching then means the computation is right, not that
the universe was flattered.

### F5. Uniform chemical accuracy is impossible

Claiming 1 kcal/mol across Z = 1…118 is false: heavy elements need relativity, correlation and QED corrections
together, and the achievable error grows with Z.

**Fix:** a published **fidelity matrix** — method × Z-band × achieved error against reference. The gate is *no
worse than declared*, band by band. Harper's rule applies: a number that cannot meet its band is reported at the
band it does meet.

B3's band, as declared and as measured. *Achieved* is the relative deviation of the computed quantity from the
anchor named beside it; *gate* is the band the row in `helicity-closure` allows, which is the declaration F5 asks
for — where a row is gated, the two numbers are the same promise stated twice. Neon is the one system with no exact
anchor: no exact non-relativistic total for it has been located, so its rows are gated against the 83-term CI-Hy of
Clary and Handy, which is a lower bound on the residue and not the residue.

| method | anchor | systems | achieved | gate |
|---|---|---|---|---|
| one determinant, `h = 0.005` | HF limit | He, Li⁺, Be, Ne | 3.1×10⁻⁵ to 8.5×10⁻⁵ | 1×10⁻⁴ to 5×10⁻⁴ |
| one determinant, `h = 0.005` | HF limit | H⁻ | 9.7×10⁻⁴ | 2×10⁻³ |
| one determinant | exact total | He, Li⁺, Be | 6.1×10⁻³ to 1.45×10⁻² | not gated |
| + second order | exact total | He | 9.9×10⁻³ | 1.5×10⁻² |
| + second order | exact total | Li⁺, Be | 4.3×10⁻³, 5.5×10⁻³ | 1×10⁻² |
| + second order | CI-Hy (a bound) | Ne | 1.0×10⁻³ | 2×10⁻³ |
| + second order | exact total | H⁻ | 5.2×10⁻² | 8×10⁻² |

The determinant rows against the exact total carry no gate on purpose: the block's contract is that a one
determinant calculation reproduces the Hartree–Fock limit, and what it is short of the exact energy is reported as
the correlation the next rung has to find rather than gated as an error. He's 1.45×10⁻² is three per cent inside
the 1.5×10⁻² a naive band would have declared, which is exactly the sort of margin that should not have a pass or
fail attached to it.

The heavier bands are not declared because nothing here computes them: `l ≤ 3` is a longer Gaunt sum, and an
element past neon needs a reference that is not a truncated CI. Declaring a band in that direction would be the
failure F5 exists to prevent.

### F6. Pixel invertibility fails after tone mapping

`PHYSICS.md` M3 requires a rendered pixel to invert to its quantity. After tone mapping, display gamma and an
unknown monitor, it cannot.

**Fix:** invertibility applies to the **scene-referred radiance buffer**. The display transform is declared,
invertible and shipped; instruments read **pre-display**. Same discipline as the physics: the reading is taken
where the number still exists.

### F7. Chaos versus determinism

Weather, turbulence detail and star-formation outcomes are chaotic; a closure table of instance-level numbers
would be full of things that cannot be reproduced, and the temptation would be to make them deterministic and
wrong.

**Fix:** two observable classes. **Invariant** (periods, spectra, abundances, equations of state): tested
exactly. **Statistical** (a turbulent cascade, an ensemble of collapse outcomes): tested as a distribution.
Bit-determinism is required of the *simulation*; it is never claimed of the *world*.

### F8. "118 elements" is the wrong object

Elements are not a list. They are a **history**: BBN made H, He, Li; cosmic rays made Be and B; stars made C to
Fe; the s- and r-processes made the rest up to U; everything past U is human synthesis and exists for
milliseconds.

**Fix:** the periodic table is a **map of nucleosynthesis**. Natural abundance stops at uranium; Tc, Pm, Np and
Pu above it are synthetic, and superheavies are T2/T3. The player's table is then *earned* rather than listed —
and it explains why the galaxy's composition is what it is.

### F9. The energy ledger cannot close globally

In an expanding universe there is no global time-translation symmetry, so no globally conserved energy: photons
redshift. A ledger that claims otherwise fails its own first cosmological step, and the fix would be a fudge.

**Fix:** the ledger closes exactly **in local freely-falling frames**. Expansion enters as a declared transport
term — cosmological redshift, work done by expansion — and the books must *show* the non-conservation rather
than absorb it. This is real physics (`Noether` needs the symmetry), and it is the honest version of "conservation
always".

### F10. T3 as a hiding place

If labelling something speculative excuses it, then everything can be labelled and nothing is checked.

**Fix:** a published **T3 budget** — the fraction of player-visible content that is speculative, bounded and
reported in the closure table. Labelling must not become the new painting.

### F11. Revision drift

CODATA 2018 and 2022 disagree; PDG reissues yearly; D/H differs between published analyses (2.527×10⁻⁵ versus
2.44×10⁻⁵); Planck's likelihood version matters. **This turn produced its own evidence:** two sources returned
α⁻¹ = 137.035 999 084(21) and 137.035 999 177(21) — a 1.5σ spread, 2018 against 2022.

**Fix:** a **revision ledger**. Every measurement names dataset and revision; tests pin a revision; and the
battery is **ingested, never typed from memory**. The numbers below are sized for the plan — the gate uses the
ingested row.

---

## Part B — the blocks

Each block: what it builds, the flaw it closes, and the real-world measurements that decide it. Tolerances are
the published ones unless stated.

### Which ladder is which

Three documents state an order. They are not rivals, and reading them as rivals is how the last plan spent a
year building the wrong first thing.

| order | document | what it orders |
| --- | --- | --- |
| **M0–M6** | [`PHYSICS.md`](PHYSICS.md) §9 | **the project** — which physics exists before which, each milestone ending in something a player can falsify |
| **B0–B9** | this document, Part B | **the code** inside those milestones — what each crate gains, and the measurement that decides whether it gained it |
| **Blocks 1–27** | [`GAME-DESIGN-BIBLE.md`](GAME-DESIGN-BIBLE.md) §17 | **the player's experience** — what a life in the world meets, in order |

The mapping is nearly one-to-one, which is why nobody wrote it down until the room was deleted and the question
became unavoidable:

| block | milestone | status, measured | evidence |
| --- | --- | --- | --- |
| **B0** metrology, the kit, the revision ledger | **M0**, and inherited by every block after it | the 55-row battery is a CI job (`battery (B0 metrology)`, 2–3 min) | `helicity-closure` (six report tables), `helicity-units` |
| **B1** ledger and propagator | **M0** | books, clock, symplectic step and expanding frame landed and audited at 1e−15; both propagators book through the books, the integrator at every accepted step; nine gravity rows printed, GPB's geodetic precession among them at 1.0σ with its reason, frame dragging a printed refusal; **gated on energy only — the angular book has no mover** | `helicity-state::ledger`, `::dynamics`, `::expand`; `helicity-closure::gravity`; `helicity-astro/tests/conservation.rs`, `integrate_zonal_observed` |
| **B2** the quantum substrate | **M2** | B2.1 (spectrum: hydrogen, 21 cm, Planck), B2.2 (SplitMix64, Planck grid, ensembles with a KL gate) and B2.3 (the singlet, CHSH on it, the visibility threshold) landed | `helicity-laws`: `hydrogen.rs`, `hyperfine.rs`, `planck.rs`, `rng.rs`, `ensemble.rs`, `state.rs`, `bell.rs`, `two_slit.rs`; three rows in `helicity-closure::entanglement` |
| **B3** matter: the electronic ladder, the generated table | **M2** | rungs B3.1–B3.11d landed, the last of them gated at two centres against the in-basis exact answer; **B3.11e's reader and contraction layer landed** (the exchange's JSON, and a contracted basis the solver takes, both gated offline against the real files) with MP2 in a real basis and the class records still to come; the generated table and the fidelity matrix not started | `helicity-laws`: `gaussian/`, `rhf.rs`, `spheroid.rs`, `mp2.rs`; rows in `battery.rs` and `matter.rs` |
| **B4** nuclear data and networks | **M1** | ENDF/B-VIII.0 ingestion landed: the file's own table, the ⟨σv⟩ integral over it, a rate table that carries the dataset and revision it came from, and `λ = n·⟨σv⟩` — the constant a link carries. **`Q` is now computed**: six masses (¹H, ²H, ¹⁶⁻¹⁸O, n) from a public-domain AME2020 transcription, through a `NuclideSource` that lives in a *test* because the evaluated table is GATED — n + p → ²H at **2.224 566 MeV**, the neutron's β decay at **0.782 347 MeV**, oxygen's two capture steps at 4.143 080 and 8.045 370. **No evaluated decay/network data is bundled**, and ³H, ¹⁴C and ⁵⁶Fe are not in the mass table. The code now has a provenance-bearing first-order stoichiometric decay network with branching and cyclic support, but its rates remain caller-supplied rather than source-validated. **The source API requires an explicit build profile and refuses GATED inputs in Release before reading them**; no evaluated AME/NUBASE/REACLIB data ships | `helicity-laws::nuclear`: `endf.rs`, `rate.rs`, `Chain`, `Licenced`, `q_value_from` and its first backend; the `fe56-mt102` fixture, checked against its own SHA-256 sidecar |
| **B5** big-bang nucleosynthesis | **no milestone owns it** — see below | not started | — |
| **B6** recombination and the CMB | **no milestone owns it** — see below | source-tagged flat-cosmology inputs now feed hydrogen Saha→Peebles evolution and coupled H/He three-stage Saha composition in `helicity-laws::recombination`; helium remains equilibrium-only in the history and acoustic/anisotropy physics remains open | `helicity-laws::recombination` |
| **B7** gravity, structure, and the star | **M1** | Lane–Emden shape and conditional SI scaling; source-gated fully ionized ideal-gas temperature profiles and a gross single-channel nuclear-power kernel; analytic `n = 0`/`n = 1` gates; no stellar network, deposition/transport, collapse, or solar calibration yet | `helicity-laws::stellar` |
| **B8** bulk matter and surfaces | **M3** (bulk), then **M5** (the room's surfaces) | not started | — |
| **B9** instruments, the closure ledger, the player | **M6** | not started | — |

**B5 and B6 are recorded, not assigned.** BBN and recombination are not steps on the way to anything a player
touches: they are the boundary conditions the sky inherits — the CMB is a background reading, and BBN is what
makes the CMB's helium honest. B6 now has a first executable hydrogen thermal-history rung, but the block is not
complete and still has no milestone assignment. They belong to **M4** by subject and to nothing by sequence, so
this table says what is true rather than inventing a home. The next session that plans the sky decides whether M4
absorbs them or they become an M1b; until then they are two blocks with no milestone, which is a smaller error
than a milestone with no code.

**The one thing the three ladders genuinely disagree about** is the player's first hour: the bible opens with
Block 1 (the room, D13), and the room now returns at M5, after the star and the atom. That disagreement is
recorded as open in [`DECISIONS.md`](DECISIONS.md) §3 rather than resolved here, because it is a design
decision and this document is not the one that makes it.

### B0 — Metrology, the kit, the revision ledger

**Shipped.** `helicity-units` (dimension arithmetic, `Q`, the exact constants, the dataset ledger) and
`helicity-closure` (the battery that scores them against CODATA 2022). Six of six CI checks green.

Builds: units and dimensions, the exact SI constants, CODATA/PDG ingestion, `Prov`, the revision ledger.
Fixes: F11.
Decides it on: c = 299 792 458 m/s, h = 6.626 070 15×10⁻³⁴ J·s, e = 1.602 176 634×10⁻¹⁹ C, k_B = 1.380 649×10⁻²³
J/K, N_A = 6.022 140 76×10²³ — **exact by definition, bit-exact or fail**; α⁻¹ = 137.035 999 177(21);
R∞ = 10 973 731.568 160(21) m⁻¹; m_p/m_e = 1836.152 673 426(32); G = 6.674 30(15)×10⁻¹¹.
Exit: exact constants exact; measured constants within σ of their revision; twenty derived units reconstructed
from the seven base units.

Landed, with the numbers:

- Seven base dimensions as `i8` exponents; a `Q` value that carries its dimension and refuses arithmetic across
  mismatches at runtime; the twenty coherent SI derived units recomposed from the seven bases in a test, so an
  exponent typo fails the build instead of changing what a constant means.
- Seven exact constants (c, h, e, k_B, N_A, Δν_Cs, K_cd) compared bit for bit; α⁻¹, m_e, G, E_h and A_r(¹²C)
  carried with their uncertainty, dataset name and CODATA revision.
- A 17-row battery: eight exact-derived rows gate at 1×10⁻¹⁴, nine measured-derived rows at their propagated σ
  (gate 1.6×10⁻⁹), zero rows in the T3 budget. Every row prints its computed value, published value, deviation
  in σ and verdict; the example exits non-zero if any row leaves its gate.
- What the checks caught on the way in: k_B was entering Stefan–Boltzmann with the kelvin's dimension. The
  dimension check refused the formula before a single test ran, which is the whole point of building the kit
  before the physics.

Still open inside B0: PDG ingestion (only CODATA is wired), and the full `Prov` record — dataset plus revision
is the seed of the ledger, not the ledger.

### B1 — Ledger and propagator

**Done**, 2026-12-15, with one caveat named below. The five books and the clock (`helicity-state::ledger`, `::clock`), the
propagator (`::dynamics` — symplectic leapfrog, a law that must declare its books, bit-exact replay), and eight
gravity rows in `helicity-closure::gravity` (Mercury, limb deflection, Pound–Rebka, three GPS offsets, Cassini
γ, LLR Ġ/G), and the expanding frame (`::expand` — redshift as division, the energy it removes booked to the
open book under the cause "expansion", audit closes on energy + open).

**The rows are in the printed report** — `examples/battery-report.rs` calls `gravity::write_report`
alongside the battery's own table — so the earlier "outstanding: fold them in" is done, and the footer's
count over `all_rows` includes them.

**The astronomical propagators now book through the same five books** (`crates/helicity-astro/tests/
conservation.rs`, merged 2026-12-15): one full period of the closed-form solution across four orbits, gated at
`edge-cases.rs`' published absolute bound; three days of J2+J3+J4, gated at `zonal.rs`' 1e−9; and a failing case
behind each — a GM one ppm heavy, and the two-body energy booked as though oblateness did no work. So the
world's conservation claim no longer rests on the toy step alone.

**At every step, not every endpoint.** `integrate_zonal` returns a final state and nothing else, so the first
version of the gate could only compare endpoints — 24 points across three days, which is not what
`PHYSICS.md` §3.3 asks for. `integrate::integrate_zonal_observed` now takes a closure and calls it at each
accepted step (rejected steps are never shown: their state was discarded), and the gate audits inside it. The
observer is a closure rather than a ledger on purpose — `helicity-astro` moves a state, `helicity-state`
decides what it owes, and the integrator has no business knowing what a book is. The closed-form propagator has
no steps: one period is one closed evaluation, so its gate is a single audit and says so.

**Landed, 2026-12-15: the geodetic row.** `gravity::geodetic_precession_mas_per_year` — `Ω = (3/2) GM v/(c²r²)`
for a gyroscope in the 642 km orbit, inclination-independent because the precession lies in the orbital plane —
prints as `gpb-geodetic` against 6601.8 ± 18.3 mas/yr (Everitt et al. 2011) at **1.0σ**. That residual is the
input, not the physics: the model needs `r = 7026.5 km` to reproduce the paper's own 6606.1, so their "642 km
altitude" is measured from a radius ~6 km above the nominal equatorial one, and the sensitivity is 3 mas/yr per
km. The row's note and the derivation's doc both say so. Its **frame-dragging** sibling (37.2 ± 7.2) is not
outstanding, it is refused: `LAW-2` refuses Lense–Thirring permanently (`LAWS.md` §refusals, `relativity.rs`
header), so that measurement prints as a refusal in the same table as the successes, per Part C rule 6.

**The angular book was a declaration until 2026-12-15, and is now a book.** It had a getter and no mover: a law
claiming to conserve angular momentum was claiming something the ledger could not see. `move_angular` and
`audit_angular` close that, and `tests/conservation.rs` gates the vector on four orbits across a period
(1e−11, widening for the near-parabolic case) and `h_z` under the zonal field at **every accepted step**, with a
case that must fail: the J2 field is axially symmetric, not spherically so, and booking the full vector under it
is caught at 1e−5.

**Linear momentum, corrected 2026-12-19.** The fixed-primary *orbital propagator* does not conserve the
barycentric momentum book, and makes no such claim. But `helicity-state::NewtonianGravity` is not a fixed-primary
model: it advances every body and applies each pair's equal-and-opposite force. Its gate previously started with
zero total momentum, which could hide a constant offset; `dynamics.rs` now also evolves an asymmetric three-body
system with unequal masses and nonzero initial momentum for 10,000 steps, and bounds the vector residual relative
to the summed momentum scale at 1e−12. This closes the isolated N-body linear-momentum test without pretending
the separate fixed-primary approximation conserves a quantity it cannot. `System` now snapshots linear and angular
momentum at construction and exposes vector audits against its current state; a boosted Sun–Earth test gates the
maximum energy drift (1e−5), linear-momentum residual (1e−12), and angular-momentum residual (1e−10) at every step,
plus bit-identical replay across a complete 1,024-step period.

**Correction, 2026-12-15.** This block's deciding list named *Gravity Probe B 37.2 ± 7.2 mas/yr*, and 37.2 is
the frame-dragging result — the one number this project has refused to compute, twice, in `DECISIONS.md` §D12
and in `LAWS.md`. So the block was promising as its gate a measurement it had already ruled out, and the other
GPB result, the geodetic precession, was missing from the list. Both are now stated as what they are: geodetic
**6601.8 ± 18.3 mas/yr** is the row to build, and frame-dragging is a refusal row that prints beside it. Source
for both: Everitt et al., *Phys. Rev. Lett.* 106, 221101 (2011), the final GPB results — the same paper the
37.2 already came from, which is why its companion number should have been in the list. A
refusal that prints is not a gap; a promise that cannot be kept is.

Builds: state, five books, integrator with error control, determinism, local-frame conservation, the expansion
term.
Fixes: F9, F7.
Decides it on: Mercury 42.98″/century; Pound–Rebka 2.5×10⁻¹⁵; Gravity Probe B's geodetic precession
6601.8 ± 18.3 mas/yr (its 37.2 ± 7.2 mas/yr frame-dragging row is a *refusal*, per LAW-2 — printed, not promised);
GPS net
38.6 µs/day; light deflection 1.75″ at the solar limb; Cassini's γ = 1 + (2.1 ± 2.3)×10⁻⁵; lunar-laser
Ġ/G = (−5.0 ± 9.6)×10⁻¹⁵/yr (Biskupek et al. 2021, *Universe* 7, 34 — the 2018 Hofmann–Müller value was
(7.1 ± 7.6)×10⁻¹⁴/yr, and quoting the older one as current is exactly the revision drift F11 is about).
Internal: books close to 1×10⁻¹⁵ relative over 10⁴ orbits; redshift 1+z = a₀/a₁ to 10⁻¹².
Exit: every conserved quantity closes locally; the expanding frame shows its non-conservation as a named term.

### B2 — The quantum substrate

Builds: ensembles and density operators, decoherence, seeded sampling, statistical verification.
Fixes: the 2^N wall (never enumerate a state vector).
Decides it on: hydrogen Lyman-α 121.567 nm and Hα 656.28 nm from the Hamiltonian; sodium D2 588.995 / D1
589.592 nm; the 21 cm line at 1420.405 751 768 MHz; Planck spectrum against CMB 2.725 48 K; a Bell test reaching
S ≈ 2.70 (2015 loophole-free) with the ideal 2√2; single-photon two-slit fringes at λL/d.
Exit: spectra are *solved*, not looked up; distributions pass a KL gate against the analytic form.

**Landed so far — B2.1, the spectrum half.** `crates/helicity-laws` exists for one claim: a spectrum is something
the code computes. `hydrogen.rs` integrates the radial Coulomb equation in Hartree units, from a four-term series
start at x = 10⁻³ a₀ out to 80 a₀, RK4 at 6000 steps, and takes the bound states from the sign changes of the
decaying solution — nothing in it says where the levels are, and the closed form −1/(2n²) appears only as a test
oracle. The solved energies land within 5×10⁻⁸ of −0.5, −0.125 and −1/18; Lyman-α comes out at 121.568 nm against
the measured 121.567, Hα at 656.288 nm in air against 656.2725, with the reduced mass the only correction applied.
`hyperfine.rs` assembles the 21 cm line from measured magnetic moments, μ₀ and |ψ(0)|² with the reduced-mass Bohr
radius: **1420.485 MHz**, 80 kHz above the measured 1420.405 751 768 — 5.6×10⁻⁵, which is the scale of the recoil,
radiative and finite-proton-size terms it omits, so the row gates at 2×10⁻⁴ and dropping the anomalous moment
(1.65 MHz) fails it. The CMB row applies Stefan–Boltzmann to the measured 2.725 48 K: 0.2606 eV cm⁻³.

The constants all of this needed are now in `helicity-units`: m_p, μ₀, μ_B, μ_N, μ_e and μ_p, CODATA 2022, each with
its uncertainty and revision — measured, not derived, so no literals sneaked in (F11).

**B2.2 — the sampling half.** `rng.rs` is SplitMix64 with no clock and no entropy source, so every statistical
claim here is reproducible from its seed on any target — the property the determinism gate needs. `planck.rs` puts
the blackbody shape x³/(eˣ−1) on a 1000-step grid, holds the grid's total to π⁴/15 at 10⁻⁸, solves the mode by
bisection (x = 2.821 439 372…, the number behind 160.23 GHz) and inverts the cumulative distribution to draw.
`ensemble.rs` turns draws into a histogram and a KL divergence, with the gate set against the known floor for K
bins and N draws — (K−1)/2N — because a statistical gate set below its own noise fails correct code, and one with
no failing case is decoration. For 48 bins and 10⁵ draws the floor is 2.35×10⁻⁴ and the gate is three times it,
and the tests show both directions: the sampler is inside the gate, and a uniform histogram, scored on the same
gate, is rejected. The CMB peak row lands with it: 160.2289 GHz against the published 160.23.

**B2.3 — entanglement.** `state.rs` is the two-qubit density matrix and the Born rule as a trace against
projectors; the singlet's correlation comes out as −cos(a − b) to 10⁻¹⁴, and that closed form lives in the test,
never in the path. `bell.rs` evaluates CHSH on the state (2√2 at the optimal angles), samples 10⁵ coincidence counts
with the settings drawn uniformly — the fair-sampling assumption written down as code — and returns S with the
sample's own standard error; it also solves the visibility threshold by bisecting its own S(v) curve: 0.7071, the
point below which a Bell test is no longer a loophole-free one. `two_slit.rs` draws photons from the interference
pattern and recovers the fringe spacing from the counts by periodogram, which is a fit to the data rather than the
formula checked against itself.

Three rows: `bell-chsh-ideal` at the Tsirelson bound to 10⁻¹², `bell-chsh-sampled` with a 5σ gate whose σ is the
sample's, and `bell-threshold` at 1/√2 to 10⁻⁶. The 2015 loophole-free values (2.42–2.70) are deliberately *not*
claimed: those runs' visibilities were 0.86–0.95, and S = 2√2·v is how the model says what that costs without
borrowing their budget.

Outstanding: sodium's D doublet (it needs a multi-electron solve, which is B3's ladder and not B2's substrate), a
decoherence model that is a Lindblad equation rather than a visibility knob, and the same spectra with fine
structure and the Lamb shift — the 10⁻⁵ the current rows carry as a named residual.

**B3.1 — two-electron atoms, self-consistent.** `scf.rs` solves the radial Hartree–Fock equation for one doubly
occupied orbital: the Fock exchange cancels exactly half the direct term, so the potential is the full Hartree
potential of the orbital and the whole method is that one equation iterated to convergence. Helium comes out at
−2.861704 Ha against the analytic HF limit −2.86168 (8×10⁻⁶ relative, gated at 10⁻⁴), and Li⁺ at −7.23652 against
−7.23642 with the same code at Z = 3 (1.5×10⁻⁵).

This block took three attempts to get right in a way worth recording, because the first two failed in the same
place. The outward integration of a radial equation is a mixture of a decaying branch and a diverging one, and
bisecting the energy drives the diverging amplitude through zero; the *sign has to be read somewhere*, and the first
version read it at `2κr = 12`, where it stopped integrating. That is not a boundary condition, it is an infinite
wall at an arbitrary radius, and it displaced the hydrogen atom's exact −0.5 Ha by 2.6×10⁻³ — an order of magnitude
more than the error it was supposed to trade against. The version that shipped read the sign at the wall and got
helium 2.5×10⁻⁴ high, and its gate had quietly been widened to 5×10⁻⁴ to admit that number, which is what a gate
looks like when it has stopped measuring anything. The condition is now read at the outer edge of the grid, the
integration is sub-stepped four times per cell, and `the_hydrogen_atom_is_exact` — V_H off, −Z²/2 out — is the test
that makes a wall fail loudly instead of quietly.

What it cannot do is stated as a number, not an apology: one determinant gives helium 24.98 eV of ionisation against
24.587 measured, and the 0.39 eV is the correlation energy — −0.04202 Ha against a published −0.04204. Both rows are
in the table, the correlation row *measuring* the gap rather than naming it and moving on.

**B3.2 — several radial functions, and the coupling between them.** `rhf.rs` is a closed-shell Roothaan–Hartree–Fock
loop over a basis of spherical Slater functions: overlap, kinetic and nuclear matrices, the generalised eigenproblem
reduced with the Cholesky factor of `S`, $F = H + J - \tfrac12 K$ built from `Y_k`-functions of each pair, and the
density matrix iterated with linear mixing. The kinetic matrix uses the *analytic* second derivative of the basis
function: a central difference on a cusped function is only `O(h²)` where the cusp is, which is exactly where the
density is, and no gate in the block can absorb that.

Beryllium is the reason the block exists: four electrons in two shells, so each orbital feels the Coulomb field of
both occupied orbitals and exchanges with them. It comes out at −14.5721 Ha against the HF limit −14.5730 (6×10⁻⁵
relative), with the 1s pair at −4.7207 against a published −4.7327 and the 2s at −0.3053 against −0.3093 — the
valence orbital is the loosely determined one. The residue is the basis and nothing else: between the `h = 0.01` and
`h = 0.005` grids beryllium moves from 5×10⁻⁵ to 6×10⁻⁵, i.e. not at all, while running the outer edge in to 12 a₀
from 20 is worth 4×10⁻⁶ — a two-hundredth of its residue at the fine step. Helium from five functions lands at −2.8615 (5×10⁻⁵), so two methods with nothing in
common — bisected shooting and a Roothaan expansion — meet at the same limit. Li⁺ keeps its Z scaling at −7.2358, and
H⁻ comes out at −0.4875, *above* a proton plus a free electron: the single determinant cannot bind two electrons, and
the anion chemistry knows is entirely the correlation the determinant leaves out. Correlations: helium −0.0422 against
−0.04204 published, beryllium −0.0953 against −0.09433.

Two discretisation lessons are in the file rather than in a commit message, because both were found by a failing gate
and both are general. The kinetic element is the mean of the two orientations of `−½∫φφ''` — equal analytically,
unequal under a quadrature, and taking one orientation instead is worth 1.1×10⁻⁵ Ha on helium at `h = 0.01` and
6.9×10⁻⁷ at `h = 0.005`. And the nuclear attraction must integrate the first cell, where `φ²/r` behaves as `r`:
dropping it costs 4.3×10⁻³ Ha at `h = 0.01` and 1.1×10⁻³ at the finer step. Every energy in the table sits *above* the
HF limit, which is the direction a variational method has to err in.

The report also prints a fidelity table per system — energy against the exact non-relativistic value, the correlation,
and the virial residual `|E + T|/|E|`, which is zero for the exact HF solution and therefore measures basis
completeness directly rather than by assertion.

The target for neon was worth writing down correctly before it was coded, because the obvious one is wrong.
21.565 eV is the *measured* first ionisation energy of neon, and no single-determinant Hartree–Fock calculation
reaches it: the HF limit is −128.547098 Ha with ε(2s) = −1.930391 and ε(2p) = −0.850410 (Bunge, Barrientos &
Bunge 1993), so Koopmans' theorem gives 23.140 eV and the 1.58 eV below that is correlation — the same gap this
block already measures for helium, an order of magnitude larger. B3.3's gates are therefore the HF total energy and
the HF orbital energies; the distance to 21.565 eV is a row that prices what a single determinant costs, not a gate
it can pass.

**B3.3 — angular momentum, and the ceiling that moved.** The honest limit of B3.2 was that its functions were
`l = 0`, which puts neon's 1s²2s²2p⁶ out of reach whatever the exponents. A two-electron integral is `Σ_k A_k R^k`
over the four real spherical harmonics, summed over the multipoles the pair can actually carry — `k = 0` for
`s`–`s`, `k = 1` for `s`–`p`, `k = 0, 2` for `p`–`p` — with each `R^k` built from the
`Y_k(r) = ∫ f(s) r_<^k/r_>^{k+1} ds` kernel that the `k = 0` Hartree potential always was, and the kinetic matrix
carrying the `l(l+1)/2r²` the angular part of `∇²` leaves behind. One `p` radial function is three basis entries in
the code, one per `m`, so the self-consistent loop needs no special case at all: the angular bookkeeping lives
entirely in the integrals, and the density matrix, the orthonormaliser and the Jacobi solver are unchanged from
B3.2.

The three rules are `A₀ = 1` on a pair whose members agree in `(l, m)`, `A₁ = 1/3` between two `s`–`p` pairs of the
same direction, and `A₂ = (3δδ + 3δδ − 2δδ)/25` between two `p`–`p` pairs — the `4/25`, `−2/25` and `3/25` of
`(xx|xx)`, `(xx|yy)` and `(xy|xy)`. They were derived from independent angular quadrature over all 256 combinations
of `l ≤ 1` functions before any of them was typed into the crate, and the crate's own test holds the three numbers.

Neon is the gate that uses them. Fifteen functions — three ζ per shell, the tightest 19.2 — give −128.5431 Ha
against the HF limit −128.547098, 3×10⁻⁵ relative, with ε(1s) = −32.7755, ε(2s) = −1.9332 against −1.9304, and
the three `2p` components degenerate to the solver's precision. The degeneracy is the check that matters: `2p_x`,
`2p_y` and `2p_z` are one radial function, so an angular factor that broke the symmetry would split them and no
basis would put them back. Two ζ per shell is not nearly enough and the number says so — the same machinery at ten
functions gives −127.539 Ha, a full Hartree high, because the valence `p` shell is where neon's energy is decided.

The angular work also cost one measured constraint, and it is the kind of thing that is invisible until it has
already wasted a day. The coefficients were settled early; the *grid* was not. That same 15-function basis on
`h = 0.02` returns −128.846 Ha, *below* the HF limit, which no variational method can do: that number is not a
better basis, it is a discretised functional the mesh cannot resolve, and the tightest exponent (ζ = 19.2) is what
it cannot resolve. At `h = 0.005` it returns −128.543, above the limit by 3×10⁻⁵. So B3.3's grid is `h = 0.005`
(4000 points to 20 a₀, twice B3.2's), and "below the HF limit" is the diagnostic that says the mesh, not the basis,
is where the error lives — the one direction the variational theorem cannot forgive.

The ceiling is now `l ≤ 1`. Caesium's 6s valence needs `l ≤ 3` in the core–valence description, and the `d` and `f`
factors are the same Gaunt sums one rung further (`A₃`, `A₄`) rather than a different machine. Caesium additionally
needs the spin–orbit and core–valence treatment that a four-component or pseudopotential calculation supplies, and
that is a separate decision, not a longer exponent list.

**B3.4 — correlation, and the residue the determinant cannot name.** Everything above is one determinant, and one
determinant sits above the exact non-relativistic energy by an amount it cannot say: 0.042 Ha on helium, 0.094 on
beryllium, and 0.283 on neon before an 83-term CI stops finding more. That residue is *correlation* — the part of
the Coulomb repulsion a single product of orbitals cannot express — and B3.4's job is to name it with a number
instead of a shrug.

`mp2.rs` is second-order Rayleigh–Schrödinger theory about the converged Roothaan determinant, and it adds no
integral class at all. The amplitude is `(ia|jb)`, a four-index transform of the same pair-indexed table the Fock
matrix comes from; the denominators are differences of the orbital energies the SCF already returns. The transform
is two half-transforms over the pair table — `occ·vir × PAIRS²` then `(occ·vir)² × PAIRS`, about 1.3 million
operations for neon, less than one SCF iteration — and it holds 70 kB where the table it reads holds 150.

The index that matters is which slot of the pair is which. The Hamiltonian element between the reference
determinant and a doubly excited one is `(ia|jb)` — occupied, virtual, occupied, virtual — and writing `(ij|ab)`
instead is not a small error: on helium it inflates the answer by a factor of twenty-one, and it does so while
still returning a plausible negative number. So the crate offers no way to reach the integrals except through
`t[(i,a)][(j,b)]`, and the test that would catch a slip in it is the identity transform: with `C` the identity the
block must reproduce the atomic table entry for entry.

The five systems the crate carries, with the second-order correction beside the determinant:

| system | basis | `E_HF` | `E₂` | `E_HF + E₂` against the exact total |
|---|---|---|---|---|
| He | 5 `s` | −2.861 546 090 | −0.013 434 | 0.99 % (determinant leaves 1.45 %) |
| Li⁺ | 3 `s` | −7.235 801 932 | −0.013 067 | 0.43 % (0.61 %) |
| Be | 6 `s` | −14.572 082 921 | −0.015 215 | 0.55 % (0.65 %) |
| Ne | 15 `s`/`p` | −128.543 074 467 | −0.155 212 | 0.10 % of Clary–Handy's CI-Hy (0.22 %) |
| H⁻ | 4 `s` | −0.487 456 709 | −0.012 900 | 5.2 % (7.6 %) |

Two of those five say things the block has to keep. Beryllium recovers 16 per cent of its correlation against
helium's 32, and the difference is not the method: beryllium's basis has no `2p`, and the pair that carries
beryllium's correlation is `2s² → 2p²`. One `2p` set added to the same six functions takes `E₂` from −0.0152 to
−0.0365, 16 to 38 per cent, with the Hartree–Fock energy unchanged to nine digits — a `p` function cannot enter an
`s`-only occupied set, so the determinant does not move and only the correlation does. That is the measurement
which stops the share being read as an accuracy. H⁻ is the other: its determinant is *above* a proton and a free
electron at −0.4875, and its second-order total is below it at −0.5004. The anion one determinant cannot bind,
correlation binds — and 5 per cent of it is still missing, which is what the rung after this one is for.

The scale is fixed by an exact answer, not by the percentages. Three helium functions are small enough to
diagonalise with no approximation at all — six spin-orbitals, fifteen determinants, the same Jacobi the SCF uses —
and the in-basis answer is −2.8774 against `E_HF` = −2.8612. Second order recovers 78 per cent of that 0.0163 Ha
and lands 0.0035 Ha *above* it, which is the direction a non-variational theory may err in but is not obliged to.
That test is what separates "small because the basis is small" from "wrong", and it is why every share above is
quoted with its basis attached.

Neon's anchor is the one number here that is not an exact energy. No exact non-relativistic total for neon was
located, so that row is measured against Clary and Handy's 83-term CI-Hy (−128.8298 Ha, 73.5 per cent of the
correlation) and labelled a truncated calculation rather than the limit. A published number of a real calculation
is a bound worth gating; a number imagined to be the limit is not.

Not here: third order, coupled cluster, density fitting, integral-direct, and any molecule. The reference is a
single determinant, so a stretched bond or a strongly-correlated anion will be worse than the atoms above, and the
module reports the number rather than refusing to. The rung that fixes it is a different wavefunction ansatz, not a
longer sum.

**B3.5 — the second focus.** Every energy above, from B3.1's hydrogen to B3.4's neon, is a one-centre object:
spherical Slater functions on one nucleus and a two-electron integral expanded as `Σ_k A_k R^k` about it. A
molecule has two nuclei, and that ladder cannot reach the second one however many terms it takes. The coordinates
that fit a diatomic are prolate spheroidal — `λ = (r_A + r_B)/R ≥ 1`, `μ = (r_A − r_B)/R ∈ [−1, 1]`, foci at the
nuclei, volume element `(R/2)³(λ² − μ²) dλ dμ dφ`. A 1s function on either centre is pointwise trivial there.
`1/r₁₂` is not.

`spheroid.rs` is the engine, and three things in it are why it works rather than merely runs.

The addition theorem runs over `l` *and* `m`, but only `m = 0` survives a two-electron integral: both densities are
φ-independent and `∫∫ cos(m(φ₁ − φ₂)) dφ₁dφ₂ = 0` for every `m ≥ 1`. The kernel is therefore the φ-*average* of
`1/r₁₂`, `(2/R) Σ_l (2l+1) P_l(λ_<) Q_l(λ_>) P_l(μ₁) P_l(μ₂)`. It is not the pointwise distance — at `Δφ = 0` every
`m` contributes — and comparing the two at a point is a mistake this rung made and then had to find. Against a
Cartesian φ-average the series agrees to 1e−9, and that is the test.

`Q_l` needs a direction. Forward recurrence carries the growing `P_l` solution with it and is worthless by
`l ≈ 20`; the closed form `P_l L/2 − W_{l−1}` subtracts two numbers of order `λ^l` to leave one of order
`λ^(−l−1)`. `Q_l` is the *minimal* solution of the three-term recurrence for `λ > 1`, so the stable direction is
downward: Miller's algorithm, normalised on `Q₀`. Against the integral representation
`Q_l(x) = ∫₀^∞ (x + √(x²−1) cosh t)^(−l−1) dt` it is good to 1e−16 at every degree used here.

The quadrature is where the digits are. `P_l(λ_<)Q_l(λ_>)` has a kink along the diagonal and a logarithm at the
corner `λ = 1`; a square Gauss grid resolves those at O(n⁻²) and O(n⁻³), which is 1e−3 where the analytic answer is
known. Integrating each triangle of the `(λ₁, λ₂)` square with its own rule — measuring the pair from the corner as
`r = λ_> − 1`, `ρ = λ_> − λ_<`, then substituting `r = exp(t)` — makes the integrand analytic, and the same
measurement then comes back better than n⁻¹⁶ per doubling. The box has to follow the decay rate too,
`λ_max = 1 + 60/(ζ_min R)`: fixed at 14 it cost 8.7e−7 on the overlap, which is exactly the tail
`e^(−1.4·14)·2λ²/a` it was dropping.

Nothing here is trusted because it agrees with itself. The gates are closed forms that owe the engine nothing:

| quantity | closed form | agreement |
|---|---|---|
| two-centre overlap | `(π/ζ³)e^(−ζR)(1 + ζR + (ζR)²/3)` | 1e−9 (the λ rule's limit) |
| `T/S` and `V/S`, one centre | `ζ²/2` and `−ζ` | 1e−9 |
| `(χχ|χχ)`, four indices on one nucleus | `π²·5/(8ζ⁵)` | 5e−3 at the survey order — both clouds at a focus is the hardest geometry |
| `(aa|bb)`, two centres | `π²J(ζR)/ζ⁵`, `J` the textbook Coulomb integral | 1e−6 |
| kernel at a pair of points | the φ-average of `1/r₁₂` | 1e−9 |

`h2.rs` puts the smallest possible molecule on top: two 1s functions, one per proton. With equal exponents the σ_g
orbital is fixed by symmetry, so no SCF iteration is needed — and the closed form that follows and a Ritz solve of
the two-by-two problem agree to 4e−16 in the prototype, which is what pins the factor of four on the
one-electron term.

Measured, at the production order and `L_MAX = 24`:

| quantity | this code | reference | gap |
|---|---|---|---|
| `E(R = 1.4, ζ = 1.2)` | −1.128 077 09 Ha | −1.128 077 14, order raised to 80 × 80 | 5e−8 |
| scale optimum at `R = 1.4` | ζ = 1.19 | `∂E/∂ζ = 0` | — |
| `−V/T` there | 1.9909 | 2, required at the scale optimum | 0.5 % |
| bond length | 1.386 bohr = 73.4 pm | 74.14 pm (measured) | 1.0 %, 0.8 pm |
| `D_e` | 0.1282 Ha = 336.6 kJ/mol | 458.0 (exact, non-relativistic) | −26 % |
| `D_e` at the Hartree–Fock limit | — | 350.8 kJ/mol | the basis is worth 14 |

The bond length is what this rung gets; the binding energy is what it does not, and the arithmetic says why in two
named parts rather than one shrug. An s-only minimal basis is 14 kJ/mol above the Hartree–Fock limit — it has no
`σ_u` and no `p_σ` polarisation to spend — and correlation is another 107. Both gaps are gated in the direction a
variational method must err in: the energy is above the Hartree–Fock limit as well as above the exact one, which is
the statement that this is a subspace of a subspace rather than a mistake.

The anchor needs one warning, because skipping it is a category error. 435.99 kJ·mol⁻¹ is the 298 K atomization
enthalpy — twice hydrogen's 217.998 kJ·mol⁻¹ heat of formation — not `D_e`. It differs from `D_e` by the zero-point
energy (26 kJ/mol, lowering) and the thermal functions (a few kJ/mol, raising), and a calculation of this kind
produces `D_e`. Crossing that bridge needs a vibrational frequency from the curvature of `E(R)`, which this rung
does not compute; so the comparison above is made against `D_e` and labelled, rather than against a number a
different quantity happens to be near. The bond length needs no bridge: 74.14 pm is `r_e` on both sides.

Not here: `σ_u` functions and `p_σ` (so the Hartree–Fock limit is not reached — B3.6 adds the `p_σ` and closes
all but 0.6 mHa of that gap), correlation on two centres (so B3.4's second-order machinery has no molecular
counterpart yet), more than two nuclei, π symmetry, and any geometry beyond a 1D scan in `R`. One of the ten molecules B3's exit criterion asks for now exists, and it exists at 1 per
cent on the bond length and 26 per cent on the energy. The next rung is the basis, because 14 of those 26 points
are the basis and only the remainder is the method.

**B3.6 — the polarization, and thirteen of the fourteen.** B3.5 ended with an arithmetic split: 14 kJ/mol of the
binding energy is basis and 107 is correlation, and the basis part is the one an s-only space cannot reach because
it can put density *on* the protons but not *between* them. The cheapest function that can is a `2p_σ`,
`(z − z_C)e^(−ζ_p r_C)`, which is still φ-independent and so costs nothing in the two-electron kernel that B3.5
did not already pay. Both new pieces are local to the function:

```text
χ = r^q (z − z_C)^k e^(−ζ r_C)          ∇χ = A r̂_C + B ẑ,   A = f′P,  B = f P′
2T = ∫ [A_a A_b (r̂_a·r̂_b) + A_a B_b (r̂_a·ẑ) + B_a A_b (r̂_b·ẑ) + B_a B_b] dV
```

The `ẑ ẑ` and mixed terms are the whole content of the rung. They cannot be tested on an s function, where the axial
part vanishes: `T_ss/S_ss = ζ²/2` comes back right from the radial term alone, so an identity checked there proves
nothing about a `2p_σ`. Checked on the axial function it is decisive, because the three gradient terms have to
cancel against each other exactly: `T_pp/S_pp` is `ζ²/2` as well, not `5ζ²/6` and not `ζ²`. The one-centre
identities, all at `R = 1.4`, `ζ = 1.3`:

| quantity | closed form | largest relative error |
|---|---|---|
| `S_ss` | `π/ζ³` | 5e−11 |
| `S_pp` | `π/ζ⁵` | 1e−10 |
| `S_sp` | 0, parity about the centre | 3e−11 (absolute) |
| `T_ss/S_ss` | `ζ²/2` | 7e−16 |
| `T_pp/S_pp` | `ζ²/2` | 9e−11 |
| `V_ss/S_ss` | `−ζ` | 7e−11 |
| `V_pp/S_pp` | `−ζ/2` | 1e−10 |

`V` in that table is the attraction to the function's *own* nucleus. Adding the second one gives
`−ζ − ⟨χ|1/r_B|χ⟩` — at `R = 1.4` that is −1.961 for 1s against −1.3 — and comparing that sum to `−ζ` is a
different test, not a stricter one.

The adaptor is where the sign lives, and it is the one thing that fails silently. The reflection `z → −z` with
`A ↔ B` sends `(z − z_A)` to `−(z − z_B)`: `p_A`'s mirror image is **`−p_B`**, so the gerade polarization is
`p_A − p_B`. With a plus sign the second basis function is ungerade, its matrix elements with the occupied σ_g
vanish, the iteration converges to the s-only energy, and the only visible symptom is a polarization function that
did nothing. The prototype's second failure was of the same kind: folding the four centre terms of
`⟨g_i|g_j⟩` into `2(⟨AA⟩ + ⟨AB⟩)` assumes `⟨s_A|p_B⟩ = ⟨p_A|s_B⟩` when in fact they are negatives, and the overlap
matrix comes out non-symmetric, which the generalised eigenproblem then reports as a degenerate orbital energy.

Measured, at the production order, against the two limits B3.5 named:

| quantity | s only | with one `2p_σ` per centre | reference |
|---|---|---|---|
| `E(R = 1.4)` | −1.128 188 Ha | **−1.133 040 Ha** | −1.133 629 (HF limit) |
| gap to the HF limit | 5.4 mHa | **0.6 mHa** | — |
| `D_e` at `R = 1.4` | 336.6 kJ/mol | **349.3 kJ/mol** | 350.8 (HF limit) |
| bond length | 1.386 bohr = 73.4 pm | **1.379 bohr = 73.0 pm** | 74.14 pm |
| `D_e` at `r_e` | — | **349.6 kJ/mol** | 458.0 (exact) |

Optimised on this rung the exponents are `ζ_s = 1.19` and `ζ_p = 2.00`, and both are optima rather than guesses:
at `R = 1.38`, `ζ_s = 1.10` costs 6.4 mHa and `ζ_s = 1.28` costs 9.0, while `ζ_p = 1.9` and `2.1` each cost
0.01 mHa. The three-point parabola in `R` at `0.01` bohr gives −1.133 126, −1.133 148, −1.133 118 at 1.37, 1.38,
1.39, whose vertex is 1.379 bohr — so adding polarization **shortens** the bond, which is the direction a minimal s
basis misses in, and does not touch the 1 per cent agreement with the measurement.

So the polarization returns 13 of the 14 kJ/mol, and the residue is the 107 that was always correlation. That
arithmetic is now the whole story of hydrogen: 336.6 (s only) → 349.6 (with `p_σ`) → 458.0 (exact), the middle step
closed to a tenth of a kJ/mol, the last one untouched and named.

One prototype defect worth recording because it is invisible in a single run: the integral cache was keyed on the
canonical class of a quadruple and not on the geometry, so a scan in `R` silently reused the integrals of the first
separation and reported an energy below the Hartree–Fock limit. The cache in the crate lives inside one call to
`polarized`, where `R` cannot change; it also carries the pair-exchange symmetries only, never the centre
reflection, because that one is not sign-free.

Not here: `σ_u` functions (the same axial function in its odd combination, which needs a two-determinant space this
rung does not have), π symmetry, more than one exponent per shell, correlation on two centres, and any geometry
beyond the 1D scan.

**B3.7 — correlation on two centres, and the third of it a σ space reaches.** B3.5 and B3.6 both ended by
naming the same 107 kJ/mol — the Hartree–Fock limit to the exact energy — and both ended with the same admission:
B3.4's second-order machinery is one-centre and has no molecular counterpart. This rung supplies it, and the
arithmetic closes into a ladder rather than a list:

| rung | `D_e` at `r_e` | what it adds |
|---|---|---|
| B3.5, two 1s | 336.6 kJ/mol | nothing — the minimal basis |
| B3.6, plus `2p_σ` | 349.3 → 349.6 | the basis: density *between* the protons |
| **B3.7, plus MP2** | **386.8** | correlation: `σ_u(1s)`, `σ_u(2p)`, `σ_g(2p)` virtuals |
| exact (non-relativistic) | 458.0 | π correlation and the rest of the basis |

The correlated solve is deliberately *not* the adapted one: it is a plain 4 × 4 Roothaan problem over
`{1s, 2p_σ} ⊗ {A, B}` with no symmetry adaptors at all, and then the standard closed-shell sum over the three σ
virtuals,

```text
E₂ = Σ_ab^vir [2 (0a|0b) − (0b|0a)] (0a|0b) / (2ε₀ − ε_a − ε_b),
```

with the four-index transform of the two-centre integrals in place of `mp2.rs`'s pair table. It gives
**E₂ = −0.0143 Ha = 37.5 kJ/mol**, so `D_e` moves 349.3 → 386.8 and the total energy to −1.147 313 Ha.

| quantity | value | check |
|---|---|---|
| `E_HF`, 4 × 4 unadapted | −1.133 039 585 Ha | **= the 2 × 2 adapted answer to 1e−9** |
| `E₂` | −0.014 273 506 Ha | 37.5 kJ/mol |
| `E_HF + E₂` | −1.147 313 091 Ha | below the HF limit, above the exact one |
| `D_e` | 386.8 kJ/mol | of 458.0 |

The first row is the strongest internal check in the module and it is free: two codes, two different-looking
problems — a 2 × 2 generalised eigenproblem in the adapted functions against a 4 × 4 one in atomic functions —
sharing nothing but the integrals, agreeing to nine digits. It is what makes the adaptor signs and the integral
cache trustworthy rather than merely unrebutted.

The third row is the sentence B3.6 could not write. There the gate was *above* the Hartree–Fock limit, because no
space built from σ_g functions can be below it; with correlation the energy goes below, which is where the exact
answer sits and what the missing physics is supposed to do. (MP2 is not variational, so "below the limit" is a
measurement here, not a theorem — it is gated as one.)

What the remaining 71 kJ/mol needs is named rather than mysterious: a π virtual, and a π function carries an
`m ≠ 0` density that the `m = 0` Neumann kernel this whole file rests on cannot express. **B3.10c later measured
that claim and it was half wrong**: the π virtual is worth 24.8 of those 71 kJ/mol, not all of them. Nothing in B3.7's
machinery is wrong for that; the kernel itself has to grow a second index. Also absent: more than one exponent per
shell, coupled cluster, and any geometry beyond the 1D scan.

**B3.8 — the m ≠ 0 kernel, and the Fourier gate that says what it is.** Every two-electron integral in B3.5 to
B3.7 leaned on one sentence: the densities are φ-independent, so the `m = 0` term of the addition theorem is the
whole answer. A π function breaks the sentence. `x e^(−ζr)` has an `m = 1` density, `cos²φ = ½ + ½cos 2φ` has
`m = 0` and `m = ±2`, and an integral like `(σ_g π_x | σ_g π_x)` — which is what a π virtual contributes to MP2 —
exists *only* through the `m = ±1` terms, because the `m = 0` average annihilates both `cos φ` factors.

The component is the same theorem with a second index,

```text
K_m = (2/R) Σ_l c_m (2l + 1) [(l − m)!/(l + m)!]² P_l^m(λ_<) Q_l^m(λ_>) P_l^m(μ₁) P_l^m(μ₂),
```

`c₀ = 1`, `c₁ = 2`, and it needs three new tables. Two of them cost nothing, because
`(x² − 1) P_l′ = l(P_{l−1} − x P_l)` turns `P_l^1` and `Q_l^1` into one line each over the `P_l` and `Q_l` already
trusted. The third is a phase bookkeeping question with only two possible answers and no way to argue it out: the
λ axis is the continuation past `λ = 1` and takes **no** Condon–Shortley sign, while the μ axis is the `cos θ` of
the usual spherical harmonic and takes it. Which combination, and whether the coefficient carries a `(−1)^m`, is
settled by a gate that has never heard of a Legendre function:

| point pair (`λ₁,μ₁ \| λ₂,μ₂`) | `m` | kernel | φ-Fourier of the exact distance | gap |
|---|---|---|---|---|
| 1.02, 0.35 \| 2.40, −0.55 | 0 | 0.576 563 903 188 | 0.576 563 903 188 | 6e−16 |
| 1.02, 0.35 \| 2.40, −0.55 | 1 | 0.032 182 556 845 | 0.032 182 556 845 | 4e−16 |
| 1.10, 0.70 \| 3.00, 0.10 | 0 | 0.502 208 066 748 | 0.502 208 066 748 | 7e−16 |
| 1.10, 0.70 \| 3.00, 0.10 | 1 | 0.056 886 576 241 | 0.056 886 576 241 | 7e−15 |
| 1.08, 0.20 \| 2.60, −0.30 | 0 | 0.574 078 120 058 | 0.574 078 120 058 | 2e−15 |
| 1.08, 0.20 \| 2.60, −0.30 | 1 | 0.084 147 272 245 | 0.084 147 272 245 | 4e−15 |

The geometries are chosen, not picked: the series is truncated at `L_MAX = 24` and its terms go like
`(λ_</λ_>)^l`, so `λ = 1.7` against `2.4` is *not* converged there and looks like a kernel error of 3e−7 when it
is only truncation. `(1.08/2.60)^24 ≈ 1e−10` and the table above is at the last few bits.

The right-hand column is `(1/π)∫ dΔφ cos(mΔφ)/r₁₂` computed from Cartesian distances, which is the coefficient of
`cos(mΔφ)` in the Fourier series of `1/r₁₂` and involves no special function at all. Agreement to 1e−14
across three geometries and both `m` is what pins `P_l^1` on both axes, `Q_l^1`, and the coefficient — and it
answered the sign question: the `(−1)^m` is *not* in the coefficient once the two axes disagree about phase, and
the first version, which had it, was out by exactly that minus sign on every `m = 1` row.

One dead end, recorded because it looks so reasonable: `Q_l^1` was first computed by carrying `Q_l`, `Q_l′` and
`Q_l″` down Miller's recurrence together. The derivative components are *driven* by the value component, so
starting them at zero leaves a contamination that decays only like the subdominant solution — the table comes out
plausible and wrong by an `l`-dependent factor, which is exactly what the Fourier gate caught. The derivative
identity is exact and free; the recurrence is neither.

What this rung did **not** do is `m = 2`. It closed with the claim that `Q_l^2` is the one table with no one-line
identity behind it. **That claim was wrong**, and B3.9 is the correction.

**B3.9 — general `m`, and the identity that was there all along.** `m = 2` is not a curiosity: `cos²φ = ½ + ½cos 2φ`, so a π–π density — which B3.10 expected to be the
remaining 71 kJ/mol of H₂'s binding energy — couples through exactly the `m = 0`, `2` components. B3.8's `assert!(m <= 1)` said
that was out of reach.

It was not. The identity is derived, not recalled, in two lines. The derivative identity

```text
(x² − 1) dQ_l^m/dx = l x Q_l^m − (l + m) Q_{l−1}^m
```

holds for every `m`, and differentiating `Q_l^m = (−1)^m (x²−1)^{m/2} d^m Q_l` gives

```text
Q_l^{m+1} = [(l + m) Q_{l−1}^m − (l − m) x Q_l^m] / √(x² − 1).
```

At `m = 0` this *is* the `Q_l^1` line B3.8 shipped, which checks the derivation by construction; the check on
`m = 2` is the same Fourier gate, extended. Two guesses were tried first and both fail by 70 % on `m = 2` — the
`m = 1` form iterated in `m`, and the `μ`-upward recurrence of DLMF's shape (which fails on `P_l^m` too, where
ground truth exists, so the "recurrence" being misremembered was visible without the oracle). Guessing on
associated Legendre identities is not a method; deriving them is cheap.

The gate now runs `m ∈ {0, 1, 2, 3}` on the same three geometries:

| `m` | worst relative gap over the three geometries, at `L_MAX = 24` | truncation, `l = 24 → 96` |
|---|---|---|
| 0 | 2.5e−15 | — |
| 1 | 1.1e−14 | — |
| 2 | 2.5e−13 | 2.5e−13 |
| 3 | 6.2e−12 | 1.2e−12 |

The `m = 3` row is limited by the oracle, not the kernel: its midpoint quadrature at 512 samples carries 5e−13,
and raising the quadrature to 12 800 Gauss points makes the *oracle* the moving target rather than the series.
The kernel's own truncation error at `L_MAX = 24`, measured against `lmax = 96`, is ≤5e−13 for `m ≤ 3` on these
geometries — so the gate at 1e−7 is two orders looser than either error, and deliberately so: its subject is the
algebra, and a gate tight enough to fail on floating-point summation order would fail on nothing real.

What B3.9 changes for B3.10: `neumann_m` takes any `m` up to the degree clamp, `legendre_p_lambda_m`,
`legendre_p_mu_m` and `legendre_q_m` are general, and the three `_1`-suffixed routines are gone rather than kept
beside their generalisations — a second implementation of the same function is a second thing to be wrong. What it
does not change: there is still no π basis function, no `(πx πx|πx πx)`, and no number about MP2 that B3.7 did
not already produce.

**B3.9 also closes a gap that was not a rung: the two-centre numbers were never in the closure table.** B3.5 to
B3.8's results were gated inside `helicity-laws`' tests — a real gate, but not the table a player or a reviewer
reads, and the table is the product (part C, "the unknown is displayed"). Three rows now carry them
(`helicity-closure::hydrogen_molecule`), and all three are weak on purpose, because that is the truth:

| row | ours | published | gate | measured |
|---|---|---|---|---|
| `h2-total-energy` | −1.147 313 091 Ha | −1.174 475 6 (exact, same R) | 3e−2 | 2.3e−2 |
| `h2-binding-energy` | 386.8 kJ/mol | 458.0 (= `2E(H) − E_exact`) | 2e−1 | 1.6e−1 |
| `h2-r-e` | 1.379 3 a₀ | 1.400 9 a₀ | 3e−2 | 1.6e−2 |

The `r_e` row is the vertex of the parabola through three computed energies, which is exact for a quadratic and
costs three solves — that is why it is the one row in the table that is not a single evaluation. `D_0` is
deliberately absent: it needs a Hessian, and quoting `D_e` against the 435.99 kJ/mol atomisation enthalpy is the
comparison B3.5 exists to stop.

**Offline thermochemistry (not an additional battery row).** The contracted 6-31G RHF and MP2 minima are
1.379424 and 1.393713 bohr. Against PySCF 2.15.1 in the same basis at those geometries, the atomic ROHF reference
is −0.498232910729 Ha (residue 1.53e−9 Ha, gate 5e−9 Ha); the molecular totals differ by at most 3.60e−9 Ha
(gate 1.5e−8 Ha). RHF / MP2 give `D_e` 342.265402 / 387.720738 kJ/mol, harmonic ZPE 0.010584771 / 0.010328242 Ha,
`D_0` 0.119777236 / 0.137346788 Ha, and ΔH(298 K) **318.191654 / 364.320507 kJ/mol**. Maximum absolute residues
are 1.43e−6 kJ/mol, 5.13e−10 Ha, 1.54e−10 Ha, and 4.04e−7 kJ/mol, respectively (gates 8e−6 kJ/mol, 3e−9 Ha,
6e−9 Ha and 2e−5 kJ/mol). The thermal terms in kJ/mol are atomic translation +7.433130, molecular translation
−3.716565, rotation −2.477710, vibration smaller than 2e−8 in magnitude, and ideal-gas Δ(pV) +2.477710.
The MP2 result is still 71.669493 kJ/mol below 435.99 kJ/mol. A PySCF full-CI diagnostic, reoptimised in the same
basis and run through the same harmonic model, gives 385.157233 kJ/mol: omitted correlation recovers 20.836727
kJ/mol but leaves 50.832767 kJ/mol. That points to basis incompleteness as the larger remaining error, not the
thermal correction; the residual is not an independent measurement of the basis error alone.

The same commit made the footer honest. `summarise()` iterated `battery::ROWS` — the 17 metrology rows — while
`examples/battery-report.rs` counted the block rows by hand, so no single number described the whole table and B9's
one fraction had no definition anywhere in the code. There are two row types (`battery::Row` carries `Class` and
`Tier` for B0's bit-exactness; `rules::Row` carries a `Gate` for everything from B1 on), which is why the fix is
`block_rows()` plus two loops rather than one `chain`: **55 rows, one summary.**

That footer cost something worth recording. With every row scored in every context, `test (native)` went from
2 min 38 s to 10 min 45 s without computing a single new number: `write_table` called `measure` three times per
row (printed value, deviation, verdict), and the summary, the report and the example each walked all 33 block rows.
`rules::measured` now memoises each row's evaluation for the life of the process — a pure function of the law, a
slot written once and never reused, so a race can repeat a computation but never pair a key with a wrong value.
Back to 7 min 39 s; the residue is two processes (the test binary and the example) each scoring the table once,
which is the price of the table being a gate and not a newsletter.

**B3.10a — π functions, and the one-electron block they live in.** B3.9 made the `m = 2` kernel available; the
functions that need it are π functions, and there were none. This rung adds them to the spheroidal basis — and the
first decision in it is what a π function *is*.

**A transverse Cartesian power, not a `cos φ`.** The obvious ansatz is `exp(−ζr) cos φ`, and it is wrong in a way
that has nothing to do with taste: that function is direction-dependent on the axis, its `φ̂` gradient component goes
like `1/ρ`, and its kinetic energy diverges logarithmically. `x exp(−ζr)` is a `p_x` orbital — `χ = r^q (z − z_C)^k
ρ^w e^{−ζr}` with the azimuth carried by a table of `∫ az_a az_b dφ` — and its one-centre integrals have closed forms:

| integral | closed form | our value at ζ = 1.19 (a₀ units) |
|---|---|---|
| `S = ⟨π_x|π_x⟩` | `π/ζ⁵` | 1.316 31 |
| `T/S` | `ζ²/2` | 0.708 050 00 |
| `⟨1/r⟩/S` | `−ζ/2` | −0.595 000 00 |

Those three gates are the whole one-electron statement: `S` catches the transverse factor and the volume element,
`T/S` catches the gradient — including the sign of the `x̂·r̂` cross term, which gives `ζ² − ζ` instead of `ζ²/2` if
it is dropped — and `⟨1/r⟩/S` is what distinguishes π from σ (`−ζ/2` against `−ζ`). All three hold to 1e−9.

**The π block.** Orthogonality to σ is exact and tested as zeros, not as small numbers: ⟨s|π_x⟩, ⟨p_σ|π_x⟩ and
⟨π_x|π_y⟩ vanish in overlap, kinetic and attraction alike. The one-electron Hamiltonian in `{π_xA, π_xB}` then gives

```text
σ_g  −1.128 21      π_g  −0.417 82      π_u  +0.201 29      (normalised S_ππ = 0.772 0)
```

π_g below π_u, both far above σ_g — the ordering a π orbital must have, because it has no density on the axis to
bind with. Every number in that line was reproduced to six figures by a direct three-dimensional Cartesian
quadrature that knows nothing about the spheroidal machinery.

**Two mistakes this rung made, both caught by a gate rather than by review.** The first: the transverse cross terms
of the kinetic energy were added unconditionally, so a 1s pair gained a `ρ/r` contribution and every σ energy in the
battery moved — `the_battery_passes_on_this_machine` named it. The second: the π overlaps here are of *unnormalised*
Slater functions, so `S_ab = 1.016` is greater than one, and using it in `(H_aa ∓ H_ab)/(1 ∓ S_ab)` produced a π_u of
−3.7 Ha — a McDonald's-sign denominator, since the normalised overlap is 0.772. Both are recorded here because both
are the kind of thing a "plausible-looking" number would have hidden.

What this rung does **not** do is the two-electron half: `eri` still asserts that all four functions are σ, because
the `m = 0` kernel is only correct for axisymmetric pair densities. `(ππ|ππ)`, `(σ_gσ_g|π_gπ_g)` and the π virtual's
contribution to MP2 are **B3.10b**, and they need the m-summed ERI whose formula is settled — `Σ_m [A_m(ij)A_m(kl) +
B_m(ij)B_m(kl)] × K_m` with `A_m = ∫cos(mφ)·az_i·az_j dφ` — and whose m = 0 special case already reproduces the
existing σ ERIs to 1e−13.

**B3.10b — the m-summed two-electron integral.** B3.10a left `eri` asserting that all four functions were σ, which
is the honest state of an `m = 0` kernel and no way to compute a π Coulomb integral. The sum that replaces the
assertion is

```text
(ab|cd) = Σ_m [A_m(ab) A_m(cd) + B_m(ab) B_m(cd)] K_m(ab, cd),     m = 0, 1, 2
```

with `A_m = ∫cos(mφ) az_a az_b dφ` and `B_m = ∫sin(mφ) az_a az_b dφ` exact — **six entries in the cosine table and
two in the sine**, with `4π²` as the `m = 0, σσ` one — and `K_m` the kernel of `neumann_m` integrated against the two
pair densities, carrying `c_m = 2` above `m = 0` and the `[(l−m)!/(l+m)!]²` weight. `m` stops at two for a reason, not for
a budget: a π factor is a Cartesian power, so the highest frequency in any product of two basis factors is
`cos 2φ`.

**The `m = 0` half is checked against the ladder itself.** The coefficient there is `A_0(σσ)² = 4π²`, exactly the
constant the old code carried, so the σ ERIs must not move — and they do not, to 1e−9:
`(aa|aa) 2.584 907 407`, `(aa|ab) 1.537 889 364`, `(aa|bb) 1.937 740 470`, `(ab|ab) 1.057 056 588`. That is what makes
this a generalisation rather than a rewrite, and it is a gate over the four numbers every H₂ energy since B3.5 was
built from.

**The `m ≠ 0` half has no published value behind it, so it needed a second oracle.** The honest answer would be an
external table of π Coulomb integrals; there is none, so the second route is the *other* expansion of the same
physics. Put all four functions on one centre and expand in spherical harmonics about it: with
`1/r₁₂ = Σ_l r_<^l r_>^{−l−1} P_l(cos γ)`, each density touches only its own `l`, and for the three factors that
appear here (`1`, `sinθcosφ`, `sin²θcos²φ`) the angular content collapses to three numbers —

| pair of angular factors | channel | coefficient |
|---|---|---|
| `x e^{−2ζr}` against `x e^{−2ζr}` | `l = 1` | `16π²/9` |
| `x²` against `x²` | `l = 2` | `64π²/225` |
| `x²` against `y²` | `l = 2` | `−32π²/225` |

— with the radial factors 2-D quadratures split at `r₁ = r₂`, where the kernel has its kink. That oracle first
reproduces the one-centre **σ** element from `π²·5/(8ζ⁵)` to 1e−10, which is the only thing that makes it usable as
the other side of a comparison. It then gives

| integral | our series | channel sum | rel. |
|---|---|---|---|
| `(π_x π_x\|π_x π_x)` | 0.807 246 537 | 0.807 244 043 | 3.1e−6 |
| `(π_x π_x\|π_y π_y)` | 0.720 237 800 | 0.720 235 703 | 2.9e−6 |
| `(π_x π_y\|π_x π_y)` | 0.043 504 368 | 0.043 504 170 | 4.6e−6 |
| `(π_x σ\|π_x σ)` | 0.212 959 618 | 0.212 959 894 | 1.3e−6 |
| `(π_x π_x\|σσ)` | 1.277 758 573 | 1.277 759 366 | 6.2e−7 |
| `(σσ\|σσ)` | 2.584 907 407 | 2.584 907 197 | 8.1e−8 |

The rows are chosen to cover `m` exhaustively rather than conveniently: `(σπ|σπ)` has `A_0 = 0` and is *entirely*
`m = 1`; `(ππ|σσ)` is `m = 0` alone; `(π_xπ_x|π_xπ_x)` is `m = 0` and `m = 2` together; and `(π_xπ_y|π_xπ_y)` is the
only one of the six that is nonzero through the **sine** half of the theorem. The gate is 2e−5 because the
quadrature, not the formula, is what limits it: the σ row is already 8e−8 off with nothing π in it.

**The mistake this rung shipped, and the gate that caught it.** The cosine table got the `σ·π_x` entry —
`∫cos φ·cos φ dφ = π` — and the sine table got only the `x·y` one. But `σ·π_y` has *no* cosine content at all: its
whole `m = 1` value is `∫sin φ·sin φ dφ = π`, sitting in the sine half. So `(π_x σ|π_x σ)` was right and
`(π_y σ|π_y σ)` came back *exactly zero*, for a pair of integrals that a quarter turn of the molecule makes equal.
Every one-centre value in the test was π_x, so none of them could see it; the x→y symmetry gate on the two-centre
element failed by 0.12 Ha, which is precisely what a symmetry test is for and precisely why it is not decoration.
The tables are now the complete ones — six cosine entries, two sine — read off a 200-node azimuthal quadrature
rather than off the algebra, and the π_y version of `(π σ|π σ)` is a row in the one-centre test.

**A NaN that the prototype caught and the compiler would not.** The λ nodes are built as `1 + r − sr`, which
cancels to one *ulp below* one when `r` is small — and `(λ² − 1)^{m/2}`, which is exactly zero there, came out as
the square root of a negative number. In Python that is a `math domain error`; in Rust it is a NaN that only the
quadrature orders that happen to land on such a node would ever see. The clamp is `√max(λ² − 1, 0)`. This is the
one place in this rung where writing the prototype first paid for itself directly, and it is worth remembering that
the existing `m = 0` code was already carrying the same one-ulp-below-one nodes and surviving only because `P_l`'s
recurrence never takes that square root.

**What B3.10b does not do** is use the integrals. `(ππ|ππ)`, `(σ_gσ_g|π_gπ_g)` and the π virtual's contribution to
MP2 are the next rung — the functions exist, the one-electron block exists, and the ERI now exists; what is missing
is the orbital transformation and the MP2 sum over the π space.

**B3.10c — the π virtual, and the 71 kJ/mol it is not.** The three rungs before this one built the machinery a
π virtual needs — the functions (B3.10a), the one-electron block, the m-summed Coulomb kernel (B3.10b) — and this
one spends it. [`with_pi`] adds a 2 × 2 π block to B3.7's 4 × 4 σ solve and sums MP2 over the result.

**The split is exact, and that is a theorem here, not a convenience.** A σ/π element of the Hamiltonian vanishes
one-electron because the Hamiltonian is φ-free, and two-electron because every coefficient in B3.10b's sum is the
product of an `σ·σ` azimuthal integral (`2π` or `0`) with an `σ·π` one (nonzero only at `m = 1`) — one factor is
always zero. So the π block never sees the σ block: the σ orbitals come back untouched, which is asserted as an
identity to 1e−12, and the π orbitals are read off a 2 × 2 Fock block built on the frozen σ density.

At `R = 1.4`, `ζ_s = 1.19`, `ζ_p = 2.00`, `ζ_π = 1.80`:

| quantity | value |
|---|---|
| `ε(π_g)` | +1.0337 Ha |
| `ε(π_u)` | +2.1637 Ha |
| `(σ_g π_g\|σ_g π_g)` | 0.115 298 |
| `(σ_g π_u\|σ_g π_u)` | 0.059 031 |
| `E₂(π)`, both axes | −0.009 450 Ha = **24.8 kJ/mol** |
| total | −1.156 763 Ha |
| `D_e` | **411.6 kJ/mol** of 458.1 — 89.9 % |

**The prediction was wrong and the measurement is the point.** B3.7, B3.9 and B3.10a all say the residue *is* the
π channel, in those words. It is 24.8 kJ/mol of the 71. The other **46.5** is a σ-basis residue: one polarisation
function per centre cannot describe the left–right correlation that most of H₂'s 0.041 Ha of correlation energy
actually is. That is a statement about the basis, and a basis problem is B3.11's fork — the spheroidal two-centre
instrument is at the end of what more exponents inside it can buy. The ladder, honestly read:

```text
D_e   0.128 → 336.6 → 349.3 → 386.8 → 411.6 │ 458.1   kJ/mol   (89.9 % of exact)
```

**`ζ_π = 1.80` is a chosen parameter, disclosed as one.** It minimises the total at this separation: the scan at
`MEDIUM` gives 411.7 kJ/mol at 1.40, 414.7 at 1.80 and 412.8 at 2.20, so the curve is flat to 2 kJ/mol and the
minimum's third digit is not claimed. It sits beside `ζ_p = 2.00`, which B3.6 chose the same way.

**A latent bug that was found by reading rather than by failing.** The integral cache in `h2.rs` is keyed by a
`Class` of centre, exponent, `q` and `k` — and not by the transverse power `w`. A π integral and a σ integral of
the same centre, exponent and powers would have shared a key, and the π block would have been served σ numbers:
plausible-looking, wrong by a factor of a few, and invisible to anything but the anchors. `w` is in the key now.
The test anchors would in fact have caught it — they come from a prototype with no class cache at all — but the
honest order of events is that the key was read before the code that would have tripped it was written.

What the rung does **not** do: it does not move `h2-r-e`. A π function is non-bonding, so the bond length would not
change, and the row stays on the two-function solve B3.6's 1.379 bohr came from rather than costing three
correlated solves to report the same number.

**B3.11a — the basis that survives many centres.** Every two-centre number in this crate came from Slater
functions in prolate spheroidal coordinates, and the reason is honest: hydrogen has an exact `exp(−ζr)` answer to
compare against. Nothing else in chemistry does. Water has three nuclei and there is no prolate spheroidal frame
with three foci, so the instrument that carried B3.5–B3.10c cannot be extended — it has to be replaced. The basis
that replaces it is the Cartesian Gaussian, and it is replaced here rather than imported for the reason B3.11
records: `DETERMINISM.md` §2.3 forbids a kernel dependency, so PySCF is an offline oracle and the solver is
written in this repository.

[`gaussian`] is the first rung: `N (x−X)^i (y−Y)^j (z−Z)^k exp(−α|r−R|²)`, the product theorem
`exp(−α|r−A|²)exp(−β|r−B|²) = K exp(−γ|r−P|²)` that collapses every two-centre integral to one centre, the Hermite
coefficients `E_t^{ij}` that carry the polynomial factors, and the three one-electron integrals. Overlap and
kinetic are general in `i j k`; the nuclear attraction is `s`-only and asserts it. That boundary is deliberate — the
angular case needs the Hermite–Coulomb integrals, which are the same machinery the two-electron integral needs, and
they arrive with B3.11b rather than being derived twice.

**Four gates, and each one is an oracle rather than a restatement.**

| gate | what it checks | measured |
|---|---|---|
| Boys | `F_m(t) = ∫₀¹ u^{2m}e^{−tu²}du` against Gauss–Legendre, `m ≤ 6`, `t` from 1e−9 to 1e4 | worst **2.7e−13** relative, gate **5e−13** |
| overlaps | `⟨s\|s⟩ = 1` at any centre; the two-centre closed form `(π/γ)^{3/2}K N_aN_b`; `⟨s\|p⟩ = 0` by parity | 1e−13, and the parity zeros are exact |
| kinetic | `T_ss = 3α/2`, `T_pp = 5α/2`, `T_sp = 0` at one centre | 1e−13 for `T_ss`, 1e−12 for `T_pp`, and the `s`–`p` zero is exact to 1e−15 |
| nuclear | `−N²π/α` on the nucleus; `(2π/γ)F₀` displaced, against an `erf` series | 1e−13 at the nucleus, 1e−12 displaced |

Plus a quadrature of all three integrals for elements that have no closed form at all — the two-centre kinetic
element and the two-centre nuclear attraction — and a rotation/translation test, which is the one that catches a
centre coordinate used where a difference was meant.

**Three numbers in this rung were wrong before they were right, and each is recorded because the gate is what
fixed it.** The Boys reference by direct quadrature over `u` is worthless at large `t`: the integrand is a bump of
width `1/√t`, a fixed grid cannot see it, and the *reference* was 1e−2 wrong at `t = 10⁴` — the function was
right and the oracle was not. The substitution `u = v/√t` moves the bump to fixed width and the gate then holds
to 2.7e−13 over six decades of `t`. Second, `F₀`'s large-`t` remainder is *exponential* (`~ e^{−t}/2t√t`), not
the algebraic `1/2t` I first wrote down from the wrong expansion, so at `t = 10⁴` returning `½√(π/t)` is exact
rather than approximate — the gate now says so rather than allowing 2e−5 of slack. Third, a Cartesian quadrature
of the nuclear attraction is 1.5 % out: the integrand has a cusp at the nucleus. The gate integrates in
`C`-centred spherical coordinates, where `1/|r−C| dV = r dr dμ dφ` and the cusp has been divided away; it then
agrees with the closed form to 4e−15.

**This rung moves no physics number, and does not pretend to.** It adds no battery row: the first row a Gaussian
basis can carry is the one B3.11c closes, and a row fronted before then would be machinery quoted as a result. What
it does add is the thing every later rung is gated against — a basis whose integrals are checked against
quadratures that know nothing about the recursion they are checking.

**B3.11b — one series behind the angular integrals.** The nuclear attraction an electron feels and the repulsion
between two of them are the same operator. The Coulomb potential of a Gaussian pair is `(2π/γ)F₀(γ|P−C|²)`; the
angular nuclear attraction is a derivative of it against the pair's Hermite coefficients, and the two-electron
integral is the same derivative against the *other* pair,

```text
∫∫ Λ_t(r₁−P)Λ_τ(r₂−Q)/r₁₂ = 2π^{5/2}/(γρ√(γ+ρ)) · (∂/∂P)^t (∂/∂Q)^τ F₀(T),   T = γρ|P−Q|²/(γ+ρ),
```

with `∂/∂Q = −∂/∂P`. That single identity is why `(μν|λσ)` needs no formula per angular momentum: [`Series`] holds
one derivative as a list of `coef · F_m · W^p` terms, the angular order is data, and the ket's sign is the
convolution `Σ_τ E_{cd,τ}(−1)^τ`.

**The bug it had to fix, and why B3.11a's gates could not have found it.** The prototype folded `W_x` from the Boys
derivative into the coefficient *and* raised the power by one, double-counting it, and returned
`(p_x^A|1/r_C|s_B) = −0.1948` where two independent oracles said `−0.1091`. Every `s` gate in B3.11a passes with that
bug present, because at `s` the offending term is multiplied by zero. The gate that catches it is angular, and it is
now the first thing in this rung.

| gate | what it checks | measured |
|---|---|---|
| pinned angular | `(p_x^A|1/r_C|s_B) = −0.109 088 781 785 3`, the value two oracles agreed on in the prototype | 1e−11 |
| spherical quadrature | five angular nuclear elements, integrated about the nucleus where `1/\|r−C\| dV = r dr dμ dφ` | 1e−11 |
| `(ss\|ss)` | the closed form `2π^{5/2}/(γρ√(γ+ρ))K K N⁴F₀(T)`, plus the pinned `0.612 555 883 282 487 6` | 1e−13 |
| potential quadrature | angular `(ab\|cd)` against the `s`–`s` potential integrated on a Cartesian grid — **bra side and ket side separately**, because the two carry different signs — including a `d` function | 1e−10 |
| symmetry | eightfold permutation; the Schwarz bound `|(ab\|cd)| ≤ √(ab\|ab)√(cd\|cd)` over 1296 quadruples; `(ab\|ab) > 0`; translation of all four centres | 4e−16 |

**One gap, stated rather than papered over.** An element angular on *both* sides has no oracle here that does not
reuse the same machinery. The prototype's full six-dimensional quadrature — written in relative coordinates so the
`r₁₂` singularity never lands on a node — agrees with the Hermite value to 3e−5 on such a case, which is enough to
catch a sign or a factor and not enough to be a gate. Shipping it as a test would cost minutes of CI for a weak
number, so it is not shipped; the coverage is permutation, the Schwarz bound, positivity, and then **B3.11c**, where
an RHF energy on water is compared against a published limit and every `(pp|pp)` element has to be right at once.

Like B3.11a this rung moves no physics number. The first row a Gaussian basis can carry is still B3.11c's.

**B3.11c — the loop, and the first number a Gaussian basis can carry.** Roothaan's equations, `F C = S C ε` with
`F = H + J − ½K` and `P = 2C_occ C_occᵀ`, on the integrals B3.11a and B3.11b gated. The linear algebra is
[`rhf`]'s — the Cholesky orthonormaliser, the cyclic Jacobi eigensolver, the generalised solve — reused rather than
re-derived, so the spheroidal and the Gaussian engines share exactly the part that has no chemistry in it. There is
no DIIS and no claim of scale: plain 0.5 density mixing from a zero density, and every gated system below converges
in under sixty iterations, which is stated because a solver needing a good guess makes convergence part of the
physics. (The extrapolation arrived in a later rung and the numbers below are its: see **the loop's length**.)

**The loop's length, and what it is worth.** Pulay's extrapolation over six Fock matrices and their stationarity
residuals — the coefficients that make `Σ c_i e_i` shortest subject to `Σ c_i = 1`, applied to the Fock matrices and
not the densities — takes water from **71 to 12** iterations in STO-3G and from **78 to 18** in 6-31G, with the two
energies unchanged to every printed digit (−74.965 901 217 299 and −75.985 359 169 263 Ha). Three things about it are
measured rather than assumed. The first guess had to become the core Hamiltonian, because a zero density has a zero
error vector and an extrapolation cannot start from nothing. Convergence had to gain a second condition —
`max|F P S − S P F| < 1e−9` beside the density threshold — because an extrapolated step can leave a density that moved
less than the threshold while the residual is still large; the first version of this loop reported He at −2.7499 Ha
in two iterations for exactly that, which is the kind of failure a loop reports as success. And helium's
sixteen-function atom does **not** improve at all, **48 iterations either way**, because a one-orbital density makes
the stored error vectors nearly collinear and the small system nearly singular — so the win is a molecule's, and it
is gated on the molecule (twelve and eighteen, ceilings 20 and 30) rather than on the atom, where the gate only
catches a regression. What it does not buy is visible in the same file: a gradient costs about **twenty-five** solves,
so the offline suite's wall clock is unchanged at ~650 s and the next performance rung is integral reuse, not a
faster SCF.

**The three atoms whose limits are published and reachable with `s` functions alone.** The basis is hand-built and
even-tempered, `α_i = a·b^i` — no basis-set data, therefore no licence question at this rung. What is left over is
*basis incompleteness*, not solver error, and it is the number B3.11e has to shrink:

| system | basis | E (Ha) | HF limit | residue |
|---|---|---|---|---|
| He | 16 s, a = 0.10, b = 2.3 | −2.861 679 4520 | −2.861 680 0 | 5.5e−7 |
| Li⁺ | 16 s, a = 0.10, b = 2.3 | −7.236 412 0482 | −7.236 415 2 | 3.2e−6 |
| Be | 16 s, a = 0.03, b = 2.3 | −14.572 970 0956 | −14.573 023 | 5.3e−5 |

Each is checked twice: inside 1e−4 of the limit, and *never below it*. The second check is the one that costs
nothing and catches a sign, because the variational principle is a property of the exact functional and this code
could easily be reporting a number that is better than physics allows.

**Two gates that carry no published number, and are the stronger for it.**

* **Stationarity, as `F P S − S P F = 0`.** This is the non-orthonormal statement; `[F, P] = 0` is the orthonormal
  one and reads of order 0.3 for a perfect fixed point here. The prototype "fixed" the SCF twice for a residual
  that was the wrong residual, and the correct form settles at 7.9e−12 without any help. Idempotency,
  `P S P = 2P`, is 1.3e−15.
* **Parity.** Adding `p` functions to an atom whose occupied space is `s`-only cannot change the energy: every
  integral coupling `s` to `p` vanishes, so `F_sp` stays exactly zero and the two calculations agree to 3.6e−15 on
  seven functions — the last bits of two sums, not a physical residue. A wrong `(pp|pp)` sign, or a `p` overlap
  that is not `1/(2α)`, breaks it. The basis is small because the identity does not depend on its size and the
  angular integrals are what an unoptimised test build pays for; beryllium with four `s` functions is far from
  converged, and that is the point: the gate is an identity, not an accuracy claim.

**Two centres, where the limit is a band rather than a number.** H₂ at `R = 1.4` bohr, `s` functions only, two,
three and four per centre with `α_i = 0.10·2.3^i`: total energies `−0.892 892`, `−1.046 378` and `−1.097 664`
(with `1/R = 0.714 285 7`). Each basis is a subset of the next, so the sequence must fall; and none may go below
the Hartree–Fock limit at that separation, `−1.1336`. It is monotone and it stops short, which is what a coarse
even-tempered set on hydrogen should do. The four-function row is pinned at 1e−7 so a change in the two-centre
integrals shows up as a number rather than as drift inside a tolerance. Plus the invariance test a two-centre
system needs and a one-centre system cannot give: the energy under the axis permutation `z → x` and under an
arbitrary translation, both to 1e−10, with `p` functions on **both** centres. A general rotation is not
expressible here — a rotated `p` function is not an axis-aligned one — and the doc comment says so rather than
implying more coverage than there is.

**The bugs this rung had, both recorded because the gates are what fixed them.** The first was the stationarity
form above. The second was subtler and worse: the energy was computed from the Fock matrix that *produced* the
last density instead of one rebuilt from the density itself, so the reported `E` trailed `P` and the residuals
looked broken at a perfectly converged density. Both are one-line differences that a quadrature gate can never
see.

**What it does not do.** No contraction, so neon — which needs one — stays out and the even-tempered sets are cut
to `n ≤ 16` to fit `MAX_FUNCTIONS`. No DIIS. No water yet: B3.11d and B3.11e bring correlation and real basis
sets, and the O–H residue is what will show whether this loop is worth extending.

**The first three rows from the many-centre path.** `helium-gaussian-energy`, `lithium-plus-gaussian-energy` and
`beryllium-gaussian-energy` join the battery beside the shooting and Slater rows that already hold the same three
limits. They are the same limits a third time, from a basis water will need, and they are the rows that make the
Gaussian solver part of the published fraction rather than a private test.

**B3.11d — correlation, and the first row that is not a measurement of nature.** MP2 over the many-centre basis,
from the same integrals: the occupied–virtual block is transformed once and the amplitudes summed over it.
`solve` keeps its signature and delegates to a `reference` that also hands back the coefficients, the ERI tensor
and whether the RHF loop converged — and an MP2 correction on an **unconverged** reference is refused rather than
computed, because it is a number with no meaning.

| | |
|---|---|
| system | H₂O, O 5s3p / H 1s uncontracted, 16 functions, O–H 95.72 pm, H–O–H 104.45° |
| RHF reference | −75.690 578 011 469 Ha, 5 occupied, 11 virtual, 3 025 amplitudes |
| MP2 correction | **−0.126 831 750 952 Ha** |
| against | PySCF 2.15.1, same geometry, same basis, Cartesian all-electron |
| agreement | **8.8×10⁻¹¹** relative, in a row gated at 1e−7 |

**What that number is, and is not.** It is agreement between two programs at a fixed geometry in a fixed
sixteen-function basis. It validates the integrals, the transform and the sum; it says **nothing** about water —
there is no complete-basis limit here, no extrapolation, and no comparison with any measured property. The row's
id says `water-mp2-vs-pyscf` for exactly that reason: the printed table cannot print the paragraph, and a reader
of the table is the person the distinction matters to. Every other row in all six tables is a comparison with
nature; this one is a comparison with another program, and the count of 55 therefore contains 54 measurements and
one oracle.

**Why it still belongs in the battery.** A code-to-code comparison is the only test that can catch an error the
code's own tests share — the transform could be consistently wrong in both the integrals and the sum and pass
every internal check. It is the cheapest possible version of the "three instruments agree" rule B3's exit
criterion asks for, and it is the first time the Gaussian path carries a *molecular* system at all.

**What it changes for the ladder.** Nothing about the basis cap: B3.11e is still the rung that brings licensed
basis sets and a real comparison with the complete-basis limit, and the O–H residue is still the number that will
show whether this loop is worth extending.

**B3.11e, first half: the reader, and the files that stay out of the tree.** `helicity_laws::basis` reads the
exchange's schema `0.1` and answers with a `Basis` — shells, each with its exponents and one coefficient column per
angular momentum — and it does so **without a JSON dependency**, because the kernel is `no_std` and a parser is
something this crate can own (the same argument `nuclear::endf` made for section records). The format is small and
strange in three ways the reader has to get right: numbers arrive as *strings*, `sp` shells share one exponent set
between two columns, and a "contraction" may be a single primitive with a unit coefficient, which is what 6-31G's
hydrogen valence function really is — a no-op that a reader which dropped it would call a smaller basis and not an
error.

What it refuses, it refuses by name — thirteen `BasisError` variants, each with a message: a `function_type` that
is not `gto`; an angular momentum above `d` (an `f`, refused rather than narrowed); an exponent that is not
positive and finite, because a Gaussian of zero width is not a function; a column whose length disagrees with the
exponent list, or a `coefficients` block that disagrees with `angular_momentum`; a document with more than 8
primitives, 3 columns or 8 shells per element, reported as **the count it needed** rather than truncated; a schema major version that is not `0`; an element that is not in the file; a string escape, which
this reader does not implement and will not half-unescape; and plain syntax, at the byte offset where it stopped
believing. Unknown *members* are skipped structurally instead of refused — the exchange adds fields, and a reader
that failed on a new one would break on the day the file improved.

The gate has two halves. Four unit tests read a schema-`0.1` document **invented for the test** — the format is
what is being gated, and no basis set is in this repository. The fifth test is `tests/basis_offline.rs`, ignored
unless `HELICITY_BASIS_DIR` is set: against the two files the exchange served on 2026-12-16 (STO-3G, 3329 bytes,
and 6-31G, 4685 bytes, both with their SHA-256 recorded in the test), it reads back STO-3G oxygen as **5**
functions in 2 shells, 6-31G oxygen as **9** in 3, and 6-31G hydrogen as **2** — and reproduces an independent
count of the four element/name pairs' exponent and coefficient sums to 1e−9 relative. A misplaced decimal point is
a factor of ten; that bound is not a rounding difference.

**Why the files are not in the tree.** BSE's terms were read on 2026-12-16 as `redistributable: false`: the API
serves the tables, no page grants redistribution, and the "freely distributed for non-commercial, scientific and
educational purposes" wording is a permission to *use*, not to redistribute. So the tables stay behind the seam
that §6.2 already put AME2020, NUBASE2020 and REACLIB behind — the caller supplies the file, the reader parses it,
and the class record now says so. **`bse-basis-sets` in `src/classes.json`** is that record: GATED,
`UNVERIFIED-ASSUME-NC`, `needs-authorisation`, `absent`, `implements: []`, with the two verified files' sizes and
SHA-256 in its notes, the five 404s named, and the one sentence found — re3data's "may be freely distributed and
used for non-commercial, scientific and educational purposes" — quoted in place of a terms page that does not
exist. Its routes are §6.2's: player-supplied files behind the seam, with the hand-built even-tempered bases as
the shipped default.

**And the seam is a type, not a sentence.** `basis::BasisSource` is the trait a backend implements — `dataset`,
`revision` and the bytes — which is `nuclear::NuclideSource`'s shape, and for its reason: a reader that took a bare
`&str` said nothing about where the text came from, so a bond length computed from it was a number with no table
attached. `basis::read` returns an `Element` — the shells *and* the `Provenance` — and the caller cannot pass a
provenance in, so a basis and its table arrive together or not at all. Whether a source may be used is
`nuclear::admits`'s question, asked with a `BuildProfile` and answered by an argument rather than a `cfg!`, which
keeps `Release` and `Development` on the same test path. There is no install function and no registry, and the
crate is `no_std`: a backend has nowhere to live but the caller's hands — and the offline test now runs the real
files through exactly that seam, asserting that a `Release` build refuses them before using them anyway.
`tools/check-classes.mjs` R2 has a consequence worth naming: the record's id may not appear in kernel *code*, so
the test names a placeholder dataset and says the id in a comment, which the checker strips.

**B3.11e, second half begun: a contracted basis is a basis.** `helicity_laws::contraction` turns an element from
[`basis`] into the functions a solve takes — `φ_p = Σ_a c_{pa} N_a g_a`, one centre, one angular momentum — and
then assembles `S`, `T`, `V`, `H` and the ERI tensor as sums over the primitives inside each pair of functions.
The SCF loop did not change to make room for it: `gaussian_rhf` is now `assemble` (one primitive, one function)
and `roothaan` (matrices in, solution out), so the loop is handed the same six quantities either way, and the
contraction layer is a second assembler rather than a second solver.

The three shapes a real basis set has all come out of one function, `placement`: **segmentation** (6-31G's oxygen
is `6s`, `3s`, `1s` over one axis — three functions over ten shared primitives), the **`sp` shell** (two angular
momenta sharing one exponent set: one `s` function, and three `p` components that share it too), and the **no-op
contraction** (6-31G's hydrogen valence function, one primitive with a unit coefficient). Coefficients are divided
by `√Q` from the function's raw self-overlap, so every function has **unit self-overlap** — and a one-primitive
column with a unit coefficient is left *exactly* alone, because a normalised primitive is unit self-overlap by the
definition of its normalisation constant, and rescaling by the float dust of `overlap`'s own `pow` calls would
make the trivial case differ from the primitive path for no physical reason.

Seven gates, none of which quotes a published number, because there is not yet one to quote:

| gate | what it proves |
|---|---|
| bit-for-bit | an uncontracted basis through the contraction layer **is** the calculation the primitive path does — `to_bits`, three functions and six, `s` only and with `p` |
| variational ladder | three primitives in three functions, then two, then one: the energies climb strictly, because each spans a subspace of the one before it |
| the `sp` shell | its `s` column is bit-for-bit the same function as that column written as its own shell |
| three components | `pₓ`, `p_y`, `p_z` are equal in self-overlap, kinetic energy and attraction to 1e−14, and mutually orthogonal |
| unit diagonals | `S[i][i] = 1` to 1e−14 for every function of every case |
| scaling | doubling a column's coefficients changes no bit of the function it defines |
| the refusal | a placement that does not fit reports the size it needed, in the variant and in the message |

**And the real basis sets reach the solver.** The offline test now places water in both exchange files: STO-3G
gives **7** functions (oxygen 5, hydrogen 1 each) and 6-31G gives **13** (9 and 2), every function normalised, and
the ten-electron closed-shell loop converges on both — **12 and 18** iterations to a stationary, idempotent reference
(71 and 78 before the extrapolation),
at **−74.962 949 874 Ha** and **−75.983 970 583 Ha**. Those two energies were printed by the test and pinned by
nothing until 2026-12-18 — they were this tree's own output, and **no file in this repository said whether they
were right**. Now one does: PySCF 2.15.1, all-electron Cartesian RHF at the same geometry on the same exchange
files, gives **−74.962 949 849 429** and **−75.983 970 590 002 Ha**, and the residues are **2.4×10⁻⁸** and
**7×10⁻⁹ Ha** — 3×10⁻¹⁰ and 9×10⁻¹¹ relative.

**And MP2 runs on the contracted basis.** `mp2::contracted_correlation` takes the same functions and the same
Roothaan loop, and the correlation sum below it is the one that was already there — it does not know whether a
primitive or a contraction produced the tensor. The gate is the first one again: an uncontracted basis through it
is `gaussian_correlation` to the last bit, `E₂`, `E_HF` and the total. On water with the real bases it prints
**−0.035 502 828 Ha** (STO-3G, 100 amplitudes) and **−0.128 800 140 Ha** (6-31G, 1 600), totals −74.998 452 702
and −76.112 770 723 Ha. Those were pinned by nothing either, and now are: PySCF's correlation is
**−0.035 502 827 379** and **−0.128 800 145 307 Ha**, residues **8×10⁻¹⁰** and **5×10⁻⁹ Ha** — the tightest
agreement in the file, on the quantity that touches every transformed integral exactly once.
**B3.11a's ceiling moved from `p` to `d`, and the ceiling was real in two places.** `basis::MAX_COLUMNS` was 2, so
`sp` was the widest shell the reader would take; `contraction` emitted three components for anything angular, which
is `p` and only `p`. What changed is small and what it exposed is not.

*Six, not five — and the six is a claim, not a reading.* `gaussian::components(2)` is `6`, and
`gaussian::Primitive::component(centre, alpha, 2, c)` is the single place the order `xx, yy, zz, xy, xz, yz` lives —
`placement` asks it rather than re-deriving the axes, so a `d` shell cannot be built in an order the integrals were
not gated in. `6` is the Cartesian quadratics: the Pople convention (6-31G(d) is six `d` functions) and the only
thing this crate can integrate, the five *pure* functions needing a spherical transform it does not have.

**And the format does not say which.** `electron_shell` in schema `0.1` has exactly five members — `function_type`,
`region`, `angular_momentum`, `exponents`, `coefficients` — and none distinguishes six Cartesian functions from five
pure ones; the distinction lives in the basis set's `notes` and in its family's convention, and both files look
identical to a parser. (Read from the distributor's own schema in `basis_set_exchange` 0.12's wheel,
`common-definitions.json#electron_shell`, 2026-12-13: the word *harmonic* does not appear anywhere in it.) So
reading one as the other is a **different basis set that parses, integrates and converges** — the exact silent
substitution this file exists to prevent, and one this section claimed to have prevented before it had. The reader
now refuses: `basis` returns `BasisError::Harmonic(column)` for any `d` column, and `basis_cartesian` is the
caller's claim that these are six, carrying the same refusal for an `f`. An `s`-and-`p` document reads identically
through either entry point, which is itself one of the gates.

*The gate that had been passing on arithmetic that was never exercised.* Nothing in the integral layer needed to
change — `MAX_L` was already 6 and the Hermite tables already reached `t = 2` — and exactly one thing was broken:
[`Series`]'s capacity. It was `64`, guarded by `2·len ≤ MAX_TERMS`, and the comment above it justified the number
as `2^(l_a+l_b+l_c+l_d)` "with every angular momentum at `f`" — an expression that at `f` is 2¹², so the comment
and its own arithmetic never agreed with each other, and no gate could see it because nothing had ever asked for
more than 32 terms. The first `d`–`d` electron-repulsion integral asked, and the guard fired on an entirely ordinary
number. The capacity is now `256`, and the number is *measured* rather than argued: the widest list a `d` on all
four centres can produce is **70 terms — at eight orders in a single axis**, not the 48 the even `4·4·3` spread
predicted, because the parity spread of the derivative beats the even distribution. `2·70 = 140` is the
requirement, `256` is the next power of two above it, and `the_series_is_big_enough_for_every_d_it_can_be_asked`
pins the 70 so the constant fails loudly if it ever stops covering what it claims.

Six gates, none of which needs a published number:

| gate | what it proves |
|---|---|
| the cube | each of the six components has `∫d_c² = 1` to 1e−12 on a grid that knows nothing of the norm constant, and every off-diagonal element agrees with `overlap` — **and `⟨xx‖yy⟩ > 0.1`**, which is the line that says the set is Cartesian and not pure |
| the gradient | `T = ½∫∇g·∇h` over the same cube, for each component against an `s`, a `p` and a mixed `d`: the identity a wrong `(2α)^{(i+j+k)/2}` cannot satisfy |
| the cusp | `(d‖1/r‖…)` against a spherical quadrature about the nucleus, six components against three partners — the gate that matters most, because the Hermite index now reaches `t = 2` on each axis and B3.11a's double-counting bug becomes reachable at three `t` values at once |
| the parity | `⟨p‖d⟩` is zero to 1e−15 in `S`, `T` **and** `V` on a shared centre, while `⟨s‖d⟩` is *not* zero — both halves, because the plausible wrong test is the `p` one reused and it would pass while proving nothing about `d` |
| the ordering | the three axial components agree with each other in `T` and `V` to 1e−14, the three mixed ones agree with each other, and an axial element differs from a mixed one by more than 0.1 — a symmetry check that fails if `(2l+1)`-style components are emitted, or the order is transposed |
| the polarisation | adding a `d` function to a one-centre basis **lowers** the SCF energy strictly: the variational principle, with no published number anywhere, and the one gate a misplaced or mis-normalised `d` cannot pass |
| the silence | a `d` column is refused by column index until the caller states the convention, an `f` is refused by either entry point, and an `s`/`p` document reads identically through both — so the fix for a silent substitution changed nothing about a basis that was never ambiguous |

What has not moved: water's numbers. Both exchange files are `sp` sets and the reader's `d` path has no file to be
checked against — the gates above are the whole of the evidence, and they are all quadrature, symmetry and the
variational principle rather than a table. A `d` shell arrives the day a 6-31G(d) file does, through `BasisSource`,
as a battery row against a published polarisation exponent.

**And the dipole — the first observable B3 asks for that is not an energy.** `gaussian::dipole` is the first
moment, and it needs no new quadrature: multiplying by a coordinate is a *shift* of one power,
`x(x−A_x)^i = (x−A_x)^{i+1} + A_x(x−A_x)^i`, so

```text
⟨a|x|b⟩ = [√(2i+1) / (2√α)] ⟨a⁺|b⟩ + A_x ⟨a|b⟩,
```

an overlap and two numbers. That cheapness is exactly why it gets its own gate rather than inheriting B3.11a's:
`the_dipole_integral_agrees_with_a_cartesian_quadrature` integrates `r g_a g_b` on the same 64-per-axis grid as
the other one-electron integrals, over five bra/ket pairs chosen to separate the identity's terms — `s·s` (only
the `A_x` term), `s·p` and `p·s` off-centre with different exponents, `p·p` on different axes, and `p·p` on the
same axis at two centres, where the normalisation ratio is neither 1 nor the same centre.

`contraction::dipole` then sums it over the contractions and adds the nuclear half, and three gates do not need a
published number:

| gate | what it proves |
|---|---|
| an atom has no dipole | parity, in the observable rather than the energy: every component zero to 1e−13, with `p` functions in the basis |
| a symmetric molecule has no dipole | two identical three-primitive atoms at ±1.4 bohr: every component zero to 1e−12 |
| the origin does not matter | a neutral, lopsided pair — charges 1.5 and 0.5 — moved by (1.3, −2.1, 0.4): the nuclear half moves, the total does not, to 1e−9 |

On water it prints **−0.679 e·a₀** (STO-3G, 1.726 D) and **−1.035 e·a₀** (6-31G, 2.631 D) along the C₂ axis, the
perpendicular components zero to 1e−12 by the hydrogens' own symmetry and the sign pointing from the oxygen end
to the hydrogen end, which is the convention the physics uses. B3's declared target is 1.8546 D — the measured
moment — so STO-3G is 7 % low and 6-31G is 42 % high, and since 2026-12-18 those are statements about the *basis*:
PySCF 2.15.1 at the same geometry and basis says **1.726 253 575 D** and **2.631 294 441 D** against this tree's
1.726 254 and 2.631 295, residues **1.3×10⁻⁷** and **2.4×10⁻⁸ D**. The 7 % is the same in both programs to seven
digits, which is what makes it the basis's error rather than this tree's — before the pin, a 7 % disagreement with
an experiment could have been either. The momentum is in `e·a₀` on purpose: a kernel with no units table has no
business quoting a debye, so the conversion lives in the test that prints one, beside the constant that makes it.

**And the geometry, which is the third of water's targets.** `contraction::minimise` is a bracketed
golden-section search per coordinate, swept until neither coordinate moves — the smallest thing that finds a
geometry, and it says so: a gradient-based optimiser is what would scale, and a molecule with fifty internal
coordinates would want one. The bracketed search is deliberately *not* a finite-difference gradient, because an
SCF energy is not differentiable to the accuracy a difference quotient would need — the analytic one is, and
`minimise_by_gradient` now exists (its gate is with the force, below). It is not a different answer: seven
evaluations instead of thousands, to the same tenth of a picometre. The bracketed search's numbers stay the pinned
ones, because replacing them is a separate decision from being able to check them.

Five gates, four of them pure mathematics so that the fifth can be believed — and a sixth that turns the fifth
from a grid statement into a curvature one:

| gate | what it proves |
|---|---|
| an axis-aligned quadratic | the minimiser lands on `(0.3, −0.7)` to 1e−9 |
| a coupled quadratic | the same point when moving either coordinate alone overshoots — this is what found a cap of twelve sweeps stopping at 7e−6, because coordinate descent converges *linearly*, and the cap is `200` because of it |
| a curved valley | `(x² − 1)² + ½(y − x)²` found to 1e−6 at `x = y = ±1`, either branch |
| a monotone surface | **refused**, because a minimum on the bracket's edge is the caller's assumption failing rather than an answer |
| a real surface | the returned point beats all four of its neighbours, which is what "minimum" means when the surface is a numerical SCF |
| the curvature, and the sign of it | the second difference at the returned point is positive along both coordinates — the surface turns *upward*, which a neighbour comparison cannot show — **and** negative somewhere it must be: the linear geometry is a saddle, and 180° sits 5.507e−3 Ha (STO-3G) and 2.071e−3 Ha (6-31G) above 170°. A curvature that returned a positive number for any geometry would pass the first half and fail this one |

On the exchange bases, water's own surface — O–H length and H–O–H angle, everything else derived — gives:

| basis | found | measured (B3's target) | residue | `E` at the minimum |
|---|---|---|---|---|
| STO-3G | 98.93 pm, 100.02° | 95.72 pm, 104.45° | +3.21 pm, −4.43° | −74.965 901 194 Ha |
| 6-31G | 94.94 pm, 111.56° | 95.72 pm, 104.45° | −0.78 pm, +7.11° | −75.985 359 066 Ha |

STO-3G's bond comes out long and its angle narrow; 6-31G's bond short and its angle wide — the two classic
shapes of these two bases, and the reason a minimal basis is not a water model. The curvature at those points is
**4.460e−4 Ha/pm² and 9.045e−5 Ha/deg²** for STO-3G and **4.191e−4 and 5.354e−5** for 6-31G, all positive: both
are minima of the surface this tree computes, which is a different claim from "the search stopped here". That
claim is now graded from outside: PySCF 2.15.1 with geomeTRIC finds **98.9452 pm / 100.0191°** and **94.9628 /
111.5471°** on the same surface, at −74.965 901 186 377 and −75.985 359 176 294 Ha — 0.014 and 0.022 pm from the
searches' answers, 0.004° and 0.012° — so these two rows are minima of a surface two programs agree about. What
stays ungraded is the comparison to the *measured* geometry, and that is the basis's error stated as such: STO-3G
is 3 pm long and 4° narrow, 6-31G 0.8 pm short and 7° wide, and no basis here is a water model. The pins live in
the offline gate and not in the battery, because the battery is a kernel table and cannot read a file the tree
does not ship.

**And the force, which is the fourth of water's targets.** `contraction::gradient` returns `∂E/∂R` for every nucleus
from the reference `solve` converges, and hands that reference back so a caller can refuse an unconverged one. Five
terms, and the last of them is why this took two attempts:

| term | what it is |
|---|---|
| the basis derivative, one electron | `2 Σ_{p∈A,q} P_pq ∂h_pq`, where `∂` is the *shift identity* — `∂/∂A_x` takes a function's Hermite index down one and up one, `−(N_a/N_{a−1})g_{a−1x} + 2α(N_a/N_{a+1})g_{a+1x}`, with `N_a/N_{a−1} = 2√α/√(2i−1)` and `N_a/N_{a+1} = √(2i+1)/(2√α)`. No new integral: the same `overlap`, `kinetic`, `nuclear` and `eri` at neighbouring indices |
| the basis derivative, two electrons | the same again, twice: `(∂p q|r s)` with the Coulomb weight and `(∂p r|q s)` — the ket's indices arrive **swapped** — with `−½` |
| the Hellmann–Feynman term | `Σ_pq P_pq ∂_C V_pq` at `C = R_A`. Moving a nucleus moves the point the charge cloud is attracted to, which is a *different* integral from moving a function, and it is the one a gradient written from the energy expression alone is missing. `∂/∂C = −∂/∂P` on the same `Series`, so it is a sibling of `nuclear` in `potential.rs` rather than new machinery |
| the Pulay term | `−Tr(W Ṡ)`, `W_pq = 2 Σ_i ε_i C_pi C_qi` |
| the nuclear repulsion | `−Z_A Z_B (R_A − R_B)/|R_A − R_B|³`, sign and all |

The first version had the first, second and fifth. Gating it against a difference quotient of the energy *at a fixed
density* caught the missing Hellmann–Feynman term at once — that quotient sees every term but the last. It then
passed that gate and was still **0.31 Ha/bohr wrong on water**, where the whole oxygen force is 0.06: because the
frozen-density quotient *cannot* see the Pulay term. Its premise is that the density does not respond, and in a
moving basis it does. Differentiating `CᵀSC = 1` gives `2 C_iᵀ S Ċ_i = −C_iᵀ Ṡ C_i`, and with `F C_i = ε_i S C_i`
the orbital response `Σ_pq F_pq dP_pq` becomes exactly `−Tr(W Ṡ)` — not zero, and here five times the answer. So the
gate is a difference quotient of **`solve`'s own energy** with the functions moved to wherever the nuclei went, which
is the only oracle that sees all five terms, and it is what the earlier "the density response cancels" was worth.

| gate | what it proves |
|---|---|
| a difference quotient | every component of `∂E/∂R` against a central difference of `solve`'s energy at `h = 5e−4` bohr, on three molecules: an `s`-only pair, an `sp` centre, and an off-axis `sp` so no component is zero for a symmetry reason. **1e−6** Ha/bohr on gradients of order 1e−1 |
| water | nine components on the exchange basis at B3.11d's geometry, the analytic gradient against the same quotient: agreement to **5e−9** Ha/bohr |
| the sum rule | a rigid translation cannot change the energy, so the vectors sum to zero — **1e−15** on water, `1e−10` on the toy three-centre case. This is the gate that sees a derivative that is right in magnitude and credited to the wrong nucleus, which no per-centre quotient can |
| a rotation | the gradient vector at each nucleus rotates with the geometry, component for component, to **1e−10**; the derivative is taken along `x`, `y`, `z` separately, so nothing in the algebra guarantees it |
| an atom | a lone nucleus feels nothing, to **1e−12** — where a sign error in the repulsion term lands |
| a symmetric molecule | two nuclei, equal and opposite forces along the bond, outward rather than inward, with no perpendicular component |
| the shift identity alone | `derivative_terms` against a difference quotient of `overlap` for an `s`, a `p` and a contracted `s`: the one relation the rest of the file is bookkeeping around |
| the operator alone | `nuclear_centre_derivative` against a difference quotient of `nuclear`, for `s`/`s`, `p`/`p` and `d`/`s` — the `d` because the operator term is the one place the gradient meets the shell that has no basis file |
| the minimum found by following the force | the same surface searched by a method that only follows the gradient — BFGS from the geometry the descent was measured at, 95.72 pm / 104.45°, bracket `[[70,130],[80,150]]`, stopping at 0.01 — arrives at **98.94 pm / 100.03°** on STO-3G and **94.96 pm / 111.55°** on 6-31G in **seven** gradient evaluations each, inside the 0.15 the bracketing search itself stops at, and leaves **3.6e−9** and **2.0e−9** Ha/pm behind (1.9e−9 and 1.4e−9 Ha/deg): three orders below the 4.5e−6 the bracketing search leaves, because a search that can see the slope stops where the slope is zero. One instrument differentiates and never searches, one searches and never differentiates, one does both, and all three put the minimum in the same tenth of a picometre |
| a relaxed scan, from energies alone | the bend held at 92…104° in 2° steps with the stretch relaxed at each — every point seeded from the last, and the scanned coordinate never moving, asserted to the bit — and the curve's minimum found by a three-point parabola is **100.04°**, against the free searches' **100.02°**, at 98.94 pm and −74.965 901 Ha against 98.93 pm. The relaxed bend is **8.91e−5 Ha/deg²** against the frozen slice's **9.045e−5**: letting the stretch follow the bend can only soften a curvature, by `κ_rθ²/κ_rr`, and the sign of that difference is a gate on both second differences rather than a remark |
| the curvature, from the force | `contraction::curvature` differences the analytic gradient instead of the energy: **4.4641e−4** and **9.0446e−5** against the energies' **4.4597e−4** and **9.0447e−5** Ha per unit² (0.1 %), **4.1971e−4 / 5.3527e−5** against **4.1907e−4 / 5.3539e−5** on 6-31G, with a positive determinant at both minima. And the off-diagonal, **2.49e−5 Ha/(pm·deg)**, is not a decoration: `κ_θθ − κ_rθ²/κ_rr` predicts a relaxed bend of **8.906e−5** where the scan above *measured* **8.908e−5** — three instruments, three routes to one number, to 0.02 % — and the energies' columns are pinned too: PySCF 2.15.1 says **4.459 996e−4 / 9.045 088e−5** (STO-3G) and **4.190 868e−4 / 5.353 844e−5** (6-31G) for the same step at the same points, which this tree reproduces to **3.2e−8** and **4.3e−9**, and **1.4e−8** and **4.5e−10** |
| the curvature in Cartesian coordinates, where six directions are not shape | `contraction::curvature_cartesian` differences the analytic gradient over the `3N` displacements. Three **translations** cost at most **4.07e−14** and **1.37e−13** Ha/bohr² along a unit vector, three **rotations** **7.55e−4** and **8.44e−4**, against a stiffest curvature of **8.04e−1** and **8.28e−1**. The gap is the interesting part: a translation differences `Σ_b ∂E/∂R_b`, which is zero at *every* geometry, so truncation cancels and only the rounding of a zero survives; a rotation's nullity is a symmetry of the energy, not an algebraic cancellation, so it is only as exact as the central difference. Projected onto `dR/dq` the same matrix returns **4.4582e−4 Ha/pm²** and **9.0035e−5 Ha/deg²** against the internal matrix's **4.4641e−4** and **9.0446e−5** — 0.1 % and 0.5 %, on a 9×9 built from 18 independent solutions — and the 81 elements themselves are pinned to PySCF 2.15.1's **analytic** Hessian at the same geometry (CPHF response included), worst residue **1.4e−6 Ha/bohr²** against a gate of 5e−6. That residue is a truncation, not a disagreement: PySCF's own central difference of its analytic gradient at this step sits **5.4e−7** from PySCF's analytic second derivative (**1.7e−6** at twice the step), so the stencil's floor is half a micro-hartree per bohr² and this tree's is that floor plus its SCF's settling — which is why the gate grades structure (a misplaced element, a missing response term worth 0.3 Ha/bohr², a sign) and not the step size |
| the same bend walked to linearity | a relaxed path to 180° in six points, the stretch relaxed at each: the barrier is **1.134 205e−1 Ha** — **3.09 eV, 24 893 cm⁻¹** — against the frozen slice's **1.212 994e−1**, with the stretch tightening to **93.26 pm** at linearity. Both barriers and that length are pinned from outside: PySCF 2.15.1's own energies at the same three geometries give **1.134 205e−1** and **1.212 994e−1 Ha** (residues **1.9e−9** and **1.2e−9**), and a golden-section relaxation of its 180° branch puts the linear O–H at **93.2613 pm**. And the curvature turns over there: **+9.045e−5 Ha/deg²** at the minimum, **−9.311e−5** at 180°, while the stretch stays positive at both (**+4.464e−4**, **+5.547e−4**). One function, two geometries, opposite signs — that is the difference between a minimum and the saddle a search can walk into, and no single-point measurement can state it. The eV and cm⁻¹ conversions are the crate's own CODATA 2022 (`m_e c²α²` per hartree), checked against 27.211 386 245 988 and 219 474.631 363 604 in the same test rather than pasted beside them |
| three coordinates against two | the searches are generic in the number of coordinates, and water's third is the test of it: `water_open` has two independent O–H lengths and the angle, and its curvature at the same geometry is `[[2.3417e−4, −1.0945e−5, +1.2450e−5], [−1.0945e−5, 2.3417e−4, +1.2450e−5], [+1.2450e−5, +1.2450e−5, 9.0450e−5]]` Ha per unit². Along `(1, 1, 0)` — lengthen both bonds by a picometre, which is exactly the section's stretch — it gives **4.4645e−4**, and the section gives **4.4645e−4**; the bend is **9.0450e−5** on both. The asymmetric stretch, `(1, −1, 0)`, which no two-coordinate surface can express, is **4.9024e−4** — stiffer than the symmetric one, as antisymmetric stretches are. And the two r–θ couplings are equal to **1e−8** relative, because the two hydrogens are equivalent at this geometry and a machine that confused them would not say so |
| the molecule in a field | `solve_in_field` adds one term to the core Hamiltonian — `F_α⟨p\|x_α\|q⟩`, the moment integrals `dipole` already builds — and the nuclei's `−F·ΣZ R`. The polarisability then arrives by two routes that share no differencing: the **energy's** curvature in `F` and the **moment's** slope, agreeing to a few parts in a million (the residual is the cubic term each second-order scheme carries). STO-3G **α = [5.5059, 2.5656, 0.0400]** a.u., mean **2.7038** = **0.4007 Å³**; 6-31G **[7.2445, 5.1072, 1.3400]**, mean **4.5639** = **0.6763 Å³**. `μ_z` is zero to 1e−9 for every in-plane field and no field induces a moment on an axis it does not point along — C₂ᵥ makes the tensor diagonal, and the test is what says the frame is the molecule's. The out-of-plane component moving by a factor of **33** between the two bases is the basis speaking: STO-3G's occupied `1b₁` is its highest occupied orbital and there is no `b₁` virtual below the antibonding ones, so out-of-plane polarisation asks for a function the minimal basis does not have. All six components are **pinned** to PySCF 2.15.1's finite field — [5.505 859, 2.565 592, 0.040 047] and [7.244 539, 5.107 235, 1.339 992] a.u., residues **1.4×10⁻⁷ to 4.7×10⁻⁷**, gate 1e−5, the same instrument because this wheel ships no analytic CPHF — so the 0.0400 is a property of the basis and not a slip, which nothing had said before |
| the correlated minimum | `minimise` on the **MP2** total — a bracketed search needs no derivative, only a number per point, and MP2 supplies one — moves the geometry off the reference's: **101.35 pm / 97.27°** from 98.93 / 100.02° (STO-3G) and **97.46 / 109.28°** from 94.94 / 111.56° (6-31G), at −75.006 136 327 and −76.114 211 927 Ha. The bond lengthens by **+2.42** and **+2.52 pm**, the angle closes by **−2.75** and **−2.28°**. The gate is not the size but the *agreement*: two bases whose reference geometries differ by 4 pm and 11° put the correlated bond within half a picometre of each other, which makes the shift the correlation treatment's rather than the basis's. Both minima are **pinned from outside**: PySCF 2.15.1's MP2 analytic gradient with geomeTRIC finds **101.3459 pm / 97.2740°** at −75.006 136 310 920 Ha and **97.4469 / 109.3009°** at −76.114 211 937 415 — 0.004 and 0.013 pm away, 0.004° and 0.021° — and, more tellingly, this tree's `E_hf + E₂` **at PySCF's own point** lands within **2.6×10⁻⁸** and **1.2×10⁻⁸ Ha** of PySCF's minimum (gate 5e−7). The geometry gate is 1e−1 pm, which is `minimise`'s stopping rule and not the physics; the energy is the tight one |
| the minimum found without a derivative | at the geometry `minimise` returns — a search that brackets and compares energies and never differentiates — the analytic force along each of water's two internal coordinates is **4.46e−6 Ha/pm and 6.25e−7 Ha/deg** (STO-3G) and **9.08e−6 and 1.78e−7** (6-31G): 15× to 65× below the `curvature × tolerance` a 0.15-unit search is allowed to leave, and 30–50× below the same force half a step away, where it *restores* in both directions. Two machines that share no code agreeing about where a stationary point is |
| the harmonic problem | `contraction::modes` is the mass-weighted Hessian's spectrum, `H̃_ia,jb = H_ia,jb/√(m_i m_j)`, eigenvalues ascending and a negative one left negative. Gated where a molecule is not needed: the diatomic's closed form `ω² = k/μ` from three sides — the written-down Hessian (**1e−12** relative, five zeros below `1e−14` of it), the same bond with one mass doubled (the ratio is `μ/μ'` to **1e−12**, which a weighting by `1/(m_i m_j)` would miss by its square), and the same spring turned along `(1,1,1)/√3` so every block is populated and the index order cannot be right by accident. On water at its own minimum — relaxed by `minimise_by_gradient` to **98.9409 pm / 100.0269°**, `E = −74.965 901 217 299 Ha` — the 9×9 Cartesian matrix gives three translations at `2.6e−13, −7.8e−13, 9.4e−14`, three rotations at `+2.9e−7, +8.8e−8, −4.0e−7`, and the nine eigenvalues as **six below a ten-millionth** of the stiffest (`−4.0e−7, −5.5e−10, −7.8e−13, +3.9e−11, +8.8e−8, +2.9e−7`) and **three** at `2.700982e−1`, `1.158099`, `1.488683 Ha/bohr²`. The gate is `< 1e−5 × 1.4887` for all six, and what it costs to skip the relaxation is measured in the same row: at the reference geometry, a hundredth of a picometre away, the rotations read **7.6e−4**. Unit masses: this row is the spectrum's *shape*, which is geometry, and the wave numbers are the next row's |
| the isotope table, and the column it unblocks | `helicity-units::isotope` is five nuclides — ¹H, ²H, ¹⁶O, ¹⁷O, ¹⁸O — as `Measured` values tagged `ame2020` / `2020`, the **atomic** mass of the neutral atom in u with the published parentheses read as sigma (`(300)` on twelve decimals is 3.0e−10). A table rather than a constant, because CODATA fixes a dozen numbers to 1e−10 and an evaluated compilation carries one number per nuclide with its own revision. Its own gate is against a *different* table and closed form: `¹H = m_p + m_e − Ry` to **3e−11 u**, with `Ry = ½α²(m_e/u)` — 1.4608e−8 u — computed from α alone, so the sign and the size of the electron's binding are both checked; and the chain of nucleon steps is strictly decreasing (`1.0062767, 1.0042171, 1.0000279 u`) because a bound neutron is lighter than a free one and the deuteron's 2.22 MeV is less than ¹⁷O's 4.1 MeV is less than ¹⁸O's 8.7. The compositions come from the same rows and average back to the standard atomic weights the file prints in its fourth column — 1.00794(7) and 15.9994(3) — which is the only check that can see a digit move in an *oxygen* mass, and each element's fractions close on 100 %. With the table, `modes` on the same Hessian gives water's three modes in cm⁻¹: **H₂¹⁶O 2170.04 / 4140.00 / 4391.07**, **D₂¹⁶O 1584.83 / 2990.84 / 3211.19**, **H₂¹⁸O 2161.52 / 4130.34 / 4374.19**, zero-point energies **0.024379 / 0.017740 / 0.024299 Ha**. Gated by three things that need no frequency table: the **trace identity** `Σλ = Σ_i H_ii/m_i` to **1e−10** on all three isotopologues (nine eigenvalues from a Jacobi sweep against three diagonal entries and a division), the six rigid directions surviving the weighting (`< 1e−5 × 1.4887` once the masses are in), and the isotope ratios inside their physical bands — D/H **0.7224–0.7313**, ¹⁸O/¹⁶O **0.99607–0.99767** — which is `1/√2` for motion that belongs to the hydrogens and a fraction of a per cent for motion that does not. The assignment is the internal curvature's: the symmetric stretch is the softer of the two (4.4645e−4 against 4.9024e−4 Ha/pm², the three-coordinate row above), so 4140 is a₁ and 4391 is b₂. The frequencies are **pinned to PySCF 2.15.1** — handed this crate's masses at this tree's own minimum, `thermo.harmonic_analysis` agrees to **0.005 cm⁻¹** on all nine, a gate of 5e−2 — and the one convention that had to be got right is the masses: PySCF's default averages the atomic weights and would be **0.9 cm⁻¹** off in every mode |

On water at B3.11d's geometry the gradient — `Ha/bohr`, computed on the exchange basis with 7 functions, 12
iterations, `E = −74.962 949 874 Ha` — is:

| nucleus | `x` | `y` | `z` |
|---|---|---|---|
| O | 0.000 000 000 | −0.062 253 045 | 0.000 000 000 |
| H₁ | −0.024 359 998 | +0.031 126 522 | 0.000 000 000 |
| H₂ | +0.024 359 998 | +0.031 126 522 | 0.000 000 000 |

Oxygen is pulled along the C₂ axis, the hydrogens' sideways components are mirror images, nothing points out of the
plane, and the three vectors sum to zero. That geometry is not the minimum — the search finds 98.93 pm / 100.02° —
so these are forces with content rather than symmetry tidiness. Printed, not pinned: a gradient is a battery row the
day an external number for one exists, and none of these is cited from anywhere but this tree.

The last two rows are the ones worth the words. `minimise` predates the gradient by two rungs and was
written testable without one, so it is a genuinely independent instrument: it bracketed water's surface to
98.93 pm / 100.02° by comparing energies, and the force that had never been computed at that point is 4.5e−6 Ha/pm
out — not zero, and not a number chosen to pass, but the `curvature × tolerance` the search's own stopping rule
predicts, with the sign of a spring in both directions. A wrong gradient sign, a factor of two in the exchange term
or a misplaced Pulay term would all put a force of order 1e−1 there instead.

The row that closes that table is the one this whole section was for, and it needed no new instrument at all. Every MP2
number above is evaluated at the *reference* geometry, because `minimise` was written for the reference and there is no
gradient of the correlation energy to follow. But a bracketed search asks only for a number per point: point it at
`E_hf + E₂` and it finds the correlated minimum, which sits **2.4 pm longer and 2.3–2.8° narrower** than the
reference's. What makes that a result rather than a number is that two bases, whose reference geometries differ by 4 pm
and 11°, agree about the shift to half a picometre — so it is the method's property, and the one thing in this section
that would have been graded by an external number had the number existed.

The last row is a response rather than a derivative, and it is the cheapest kind of new instrument: one term added to a
Hamiltonian that already existed, with the integrals already computed for the dipole. What makes it worth a row is
that a polarisability can be measured from either end — the energy's second derivative in the field, or the moment's
first — and the two agree to a few parts in a million while disagreeing about what they are differencing. The numbers
also say something the molecule could not: water's out-of-plane response is **0.04** a.u. in STO-3G and **1.34** in
6-31G, a factor of thirty-three, because a minimal basis has an occupied `1b₁` lone pair and no `b₁` virtual beneath
the antibonding orbitals. An anisotropy that large is the basis's, not water's, and a table that printed only the mean
would hide it.

The row before that is the first *saddle* in this tree, and it is worth noticing that nothing new was built for
it: the scan held the bend, the force relaxed the stretch, the curvature said which side of the barrier the molecule
is on, and a conversion four lines long turned hartrees into electronvolts and wavenumbers out of constants this
repository already carries. A minimum is what a search finds; a maximum along one coordinate is what it walks into
when the surface stops being convex, and the sign change between the two is the oracle — not a second number from
outside, but the same function giving the opposite answer at the one geometry where a symmetry forces the gradient to
vanish, so that the projection of the curvature is exact rather than merely small.

The Cartesian row is the one that needs no answer key at all. Six of the nine coordinates of a three-atom molecule
describe where the molecule is, and no energy functional can depend on that: every rigid translation and rotation is
a direction of zero curvature, whatever the electrons are doing and whatever basis they are doing it in. A matrix
that put weight on a rotation would be wrong in a way no external number could catch sooner, and a matrix whose
*translations* were only as good as its rotations would have a differencing bug rather than a symmetry slip — which
is exactly the distinction the two numbers make, fourteen orders apart.

The curvature row is the one that closes the loop the scan opened. A second derivative is the derivative of a
derivative, so it can be reached from either end: twice through energies, or once through the force. Both are in the
table above and they agree to a tenth of a percent — and the number that neither of them alone could produce, the
*softening* of the bend when the stretch is allowed to follow, comes out of the force matrix's off-diagonal to two
parts in ten thousand of what the scan measured. That is what a second derivative is worth: it turns two searches
into one surface, and it is the ingredient a frequency needs, since a mass-weighted curvature matrix is the harmonic
problem.

The row before those is the fourth route to the same angle, and the one that makes the geometry a *curve* rather than
a point: seven full relaxations along the bend, each solving a one-dimensional problem from the previous answer, and
a parabola through the three lowest energies puts the minimum at 100.04° where the free searches said 100.02°. That
is a scan the painter's landscape will need — a reaction coordinate is exactly this, held and relaxed — so the
machinery arrived with a molecule's answer attached to it rather than as an API looking for a use.

And the second of them is what makes the first more than a curiosity. A force that is small where a search puts its
minimum is evidence; a *search* that follows that force from the under-optimised geometry and lands within two
hundredths of a picometre of where the derivative-free one landed is a second opinion, and it costs seven
evaluations where coordinate descent spends thousands — the arithmetic that justifies the derivative's algebra. It
also fails loudly in the direction the first instrument cannot check: a wrong slope sends the search *away* from the
minimum, and a search that reaches the edge of its bracket returns nothing rather than a clipped point, so a gradient
with a factor of two in it cannot quietly agree.

One rung of this section is structural rather than numerical and is worth naming as such. Every search above was
written for two coordinates — water's symmetric stretch and its bend — because that is what the programme needed and a
pair of numbers is easy to hold in one's head. The searches, the scan and the curvature are now generic in the number
of coordinates, and the evidence that the generalisation is the *same* instrument is that the two hundred and
twenty-five gates describing the two-coordinate surface were not edited: they compile against the new signature and
pass unchanged. The three-coordinate surface then confirms what the section only assumed — that one bond length was a
description of two bonds rather than a second variable in disguise.

What it does not do: nothing differentiates the MP2 correlation energy, so the search that follows the force
minimises the reference surface, and the correlation search still brackets. Switching that one would move water's
correlation numbers and every value pinned beside them, and a one-molecule geometry does not need the derivative the
painter's landscape will; when it does, the machinery is here and gated.

**The next rung is the one the curvature was for, and it is the first in this section that is two statements in one
function.** `contraction::modes` mass-weights the Cartesian Hessian — `H̃_ia,jb = H_ia,jb/√(m_i m_j)` — and hands the
eigenvalues back ascending as `λ = ω²`, with a negative one left negative, because at the saddle above the direction a
molecule falls off is a result and a magnitude would read as a minimum with a strange number beside it. What gates it
needs no molecule: the diatomic oscillator is `ω² = k/μ` in closed form, and three unit tests take that apart from
three sides — the written-down Hessian against the closed form, the same bond with one mass doubled (the ratio must be
`μ/μ'`, which a weighting by `1/(m_i m_j)` misses by *its square*, and a spectrum is read against a spectrum, so both
would look like frequencies), and the same spring turned to point along `(1,1,1)/√3`, where every block of the matrix
is populated and the order `[nucleus][component][nucleus][component]` cannot be right by accident. The third of those
has to be a spring rather than water: no molecule has a bond along all three axes at once. The same edit corrected a
doc comment that told callers to negate [`gradient`]'s output before handing it to `curvature_cartesian`; the field
test's field and the sign of a spring both say that output already *is* the gradient, and a caller who obeyed the
comment got a minimum's spectrum as imaginary frequencies.

Water's half of it begins with the *shape* of the spectrum, because the shape is the geometry. A hundredth
of a picometre from the minimum, where the searches above had left it, the three rigid rotations read `7.6e−4
Ha/bohr²`; relaxed with `minimise_by_gradient` — 98.9409 pm / 100.0269° from 98.93 / 100.02, `E = −74.965 901 217 Ha`
— they read `+2.9e−7`, `+8.8e−8` and `−4.0e−7` against a stiffest `1.49`, and the translations `2.6e−13`, `−7.8e−13`,
`9.4e−14`. The nine eigenvalues come back as six below a ten-millionth of the stiffest and three at `2.700982e−1`,
`1.158099`, `1.488683 Ha/bohr²` — three modes and not four, which is a statement about the geometry that no answer key
had to supply, and the reason the relaxation is not optional: a rotation sweeps each nucleus along the gradient, so its
curvature is `|∂E/∂R|/R` and not zero until the gradient is.

**The numbers needed one thing this tree did not have, and it is the first number here that arrives as a table rather
than as a constant.** `√(λ · u/m_e) × 219 474.631 363 604` is one line, and two of its three factors were already in
`helicity-units` — but the third is an isotope mass, and ¹H is not `M_P` and ¹⁶O is not eight protons and eight
neutrons. The distinction is not pedantic: CODATA fixes a dozen numbers to parts in 10¹⁰ and revises them every four
years, while a mass table is an *evaluation* of measurements that disagree, one number per nuclide, moving in the last
digits between AME2012, AME2016 and AME2020. So `helicity-units::isotope` holds five of them as [`Measured`] values
tagged with their dataset and revision, the **atomic** mass of the neutral atom (nucleus, electrons, and both binding
energies subtracted — which is what a chemistry calculation wants, since a nuclear mass would be 0.03 % low for
hydrogen, a frequency three parts in ten thousand wrong), and the published parentheses read as sigma.

Its gate is the kind that only a second table can supply. `¹H` must be `m_p + m_e` less exactly one Rydberg, where
`Ry = ½α²(m_e/u)` is 1.4608×10⁻⁸ u computed from α alone and the other side is CODATA: the two agree to **3e−11 u**,
eight digits, so the sign and the size of the electron's binding are both checked and neither side can drift alone. And
the chain of nucleon steps is strictly decreasing — 1.0062767, 1.0042171, 1.0000279 u — because a bound neutron is
lighter than a free one and the deuteron's 2.22 MeV is less than the ninth neutron of ¹⁷O's 4.1 MeV is less than the
tenth of ¹⁸O's 8.7; the gaps are milli-units, four thousand times the tolerance the digits are known to, which is why
inequalities are a gate here and not a decoration.

**With the table, the column exists.** The same Hessian, three isotopes of hydrogen and oxygen, with no new integral
computed: **H₂¹⁶O 2170.04 / 4140.00 / 4391.07 cm⁻¹**, **D₂¹⁶O 1584.83 / 2990.84 / 3211.19**, **H₂¹⁸O 2161.52 / 4130.34
/ 4374.19**, zero-point energies 0.024379, 0.017740 and 0.024299 Ha. What holds them without a published frequency is
three things. The **trace identity** — the sum of the eigenvalues of `M^{-1/2} H M^{-1/2}` is `Σ H_ii/m_i` — reached
from nine numbers by a Jacobi sweep and from three diagonal entries by a division, agreeing to 1e−10 on every
isotopologue. The six rigid directions, which survive the weighting because a congruence preserves a kernel. And the
shift itself: D/H lands in 0.722–0.731, which is `1/√2` for motion that belongs to the hydrogens, and ¹⁸O/¹⁶O in
0.9961–0.9977, a fraction of a per cent for the oxygen that barely moves in any of the three. Which mode is which is
not a guess either: the symmetric stretch is the softer of the two by the three-coordinate row above (4.4645e−4 against
4.9024e−4 Ha/pm²), so 4140 is a₁ and 4391 is b₂.

**And then the frequencies were pinned, by a program and not a paper.** PySCF 2.15.1, handed *this crate's* masses —
`thermo.harmonic_analysis(mol, mf.Hessian().kernel(), mass=[…])`, analytic Hessian, 1e−13 SCF, at this tree's own
minimum — gives **2170.0453 / 4140.0054 / 4391.0705**, **1584.8284 / 2990.8414 / 3211.1899** and **2161.5248 /
4130.3457 / 4374.1976 cm⁻¹**, zero points **0.024 378 948 / 0.017 739 772 / 0.024 299 091 Ha**. The nine residues are
**0.005 cm⁻¹ or less**, and the gate is 5×10⁻²: ten times the residue and still twenty times tighter than a
convention this rung had to get right. Handing the masses over is the whole exercise, because PySCF's default is
`atom_mass_list(isotope_avg=True)` — the **average atomic weights**, 1.00794 and 15.9994 — and with those the same
Hessian prints 2169.8507 / 4139.6390 / 4390.6770, a 0.9 cm⁻¹ difference that is a convention and not an error. So the
isotope table that arrived for a different reason is what makes this column checkable at all: a tree that had used
the standard atomic weights, which is the obvious thing to reach for, would have been 0.9 cm⁻¹ wrong in every mode and
would have agreed with no one.

**The split basis has its own column, re-derived rather than borrowed.** 6-31G's minimum is somewhere else —
**94.9631 pm / 111.5454°** at −75.985 359 169 Ha, which PySCF's geomeTRIC run puts 0.0003 pm and 0.0017° away and
whose energy at this test's own point it reproduces to **7.1e−9** — so the Hessian, the modes and the wavenumbers are
recomputed there, and pinned there. All 81 elements of that Cartesian matrix sit **4.9e−7 Ha/bohr²** from PySCF's
analytic Hessian (gate 5e−6, and a third of STO-3G's residue at its own minimum), and the column is **H₂¹⁶O
1737.01 / 3988.50 / 4145.43 cm⁻¹**, **D₂¹⁶O 1276.18 / 2864.21 / 3046.29**, **H₂¹⁸O 1729.04 / 3981.83 / 4127.09**,
zero points **0.022 488 / 0.016 373 / 0.022 413 Ha** — nine wavenumbers inside **2.6×10⁻³ cm⁻¹** (gate 5e−2) and
three zero points inside **3.5×10⁻¹⁰ Ha** (gate 1e−6). The number that moved is the one worth reading: the bend goes
from 2170 to **1737 cm⁻¹** between the bases while the two stretches move 3 % (4140 → 3988, 4391 → 4145), so the
twelve extra functions buy the bend — and the tree can now say which of its two answers is the basis's fault, because
both are pinned at their own geometries rather than one being borrowed from the other.

**And the saddle has a spectrum, which is where a sign becomes measurable.** At the relaxed linear geometry —
93.2613 pm, 180° — the same normal-mode machinery returns something the bent minimum cannot: **five** flat directions
instead of six, because the sixth rotation is about the molecular axis and moves every nucleus onto itself, and then
one **doubly degenerate imaginary bend**. The tree's own matrix gives the degeneracy to 3.8×10⁻¹⁵ relative — the two
transverse blocks are equal by the molecule's C∞v symmetry, so nothing has to be arranged — and the imaginary
wavenumbers are **−2412.29 cm⁻¹ twice** in H₂¹⁶O and **−1799.22 twice** in D₂¹⁶O, pinned to PySCF 2.15.1's analytic
Hessian at the same point to **1×10⁻³ cm⁻¹** (gate 5e−2), with its 81 elements held to **2.8×10⁻⁶ Ha/bohr²**. The two
stretches stiffen on the way to linearity — **4506.85 and 5055.66** against the minimum's 4140.00 and 4391.07 — which
is the same trade the barrier's row already priced in energy: the hydrogens pay for being put on a line, and the mode
that would carry them off it comes out imaginary rather than merely soft.

The conversion is still the arithmetic with a number behind it — 219 474.631 363 604 cm⁻¹ per hartree, which the
saddle's row already carried — and what the gate now covers is *both* halves: the arithmetic that turns a Hessian and
a mass table into a spectrum (closed forms, null space, the trace to 1e−10, the isotope shift's size) and the three
numbers per isotopologue against a program that shares no code with this one. What it still does not cover is
**anharmonicity**, which neither program computes here: these are harmonic frequencies of a harmonic surface, and
water's measured fundamentals are a few per cent away from them for reasons this rung does not model.

**B3.12, first slice — the cell, and the constants that grade it.** Everything above is a molecule in vacuum, and
the next rung of B3's own list is not: ice at 0.9167 g·cm⁻³, and NaCl's −787 kJ·mol⁻¹, are properties of an infinite
lattice. The arithmetic that makes them computable is one identity from 1921, and it has a trap in it that no amount
of care in the integrals can avoid.

A lattice of point charges **has no convergent Coulomb sum.** Count the ions inside a sphere and the number grows like
the surface while each contributes `1/r`, so the total depends on the order of summation — and a code that sums a
finite cluster gets a number that looks converged and is wrong by the shape of the cluster. Ewald's answer is to add
and subtract a Gaussian cloud at every site, which splits the impossible sum into a short-ranged real part, an
exponentially convergent Fourier part, and a constant self term:

```text
E = ½ Σ_n Σ_ij q_i q_j erfc(α r_nij)/r_nij  +  (2π/V) Σ_{G≠0} e^{−G²/4α²}/G² |Σ_j q_j e^{iG·r_j}|²  −  (α/√π) Σ_i q_i²
```

`α` is arbitrary, and that is the whole test design: changing it moves work between the two sums and must not move
the total. So `helicity_laws::periodic::ewald` takes it as an argument, returns the three pieces separately rather
than a number, and is graded four ways.

The first thing it needed was a function this kernel did not have: the complementary error function, which is what
"short-ranged" means. `helicity_dmath::erfc` is two branches — the alternating series below `x = 1.2` and a modified
Lentz continued fraction above — because neither works where the other does: measured against `math.erfc`, the series
is at 5.3×10⁻¹⁶ relative at `x = 1.0` and 6.0×10⁻¹⁰ at `x = 2.0`, while the fraction is at 1.4×10⁻¹⁵ from 1.0 upward.
The crossover is the point where the better branch changes hands, and it is held by three tests: a fourteen-point
table straddling it on both signs (2×10⁻¹⁵), the two branches compared **at the same argument** — the first version of
that test compared `1.2 − 10⁻¹²` with `1.2 + 10⁻¹²`, which measures the function's slope and fails for a reason that has
nothing to do with either branch — and complementarity, `erfc(−x) = 2 − erfc(x)`. It also joined the determinism
fingerprint, which is why the golden hash moved, and that move is recorded in `DETERMINISM.md` §1.4.

| gate | what it proves |
|---|---|
| the three Madelung constants | **rock salt 1.747 564 594 633** — residue **1.86×10⁻¹³** against the published twelve digits, gate 10⁻¹² relative — **caesium chloride 1.762 674 773 076** against 1.762 674 8 and **zincblende 1.638 055 053 388** against 1.638 055 0, residues 2.69×10⁻⁸ and 5.34×10⁻⁸, gates 10⁻⁷. Three structures with coordination 6, 8 and 4, one and four formula units per cell, and both interpenetrating and not, so agreement cannot come from one lattice matching by luck |
| the split does not matter | four `α` from 4 to 9, each with cutoffs chosen so both tails are under 10⁻³⁰ in the term that carries them, agree to **10⁻¹⁰ relative** — and the real and reciprocal parts separately move by more than **0.1 Ha** between them, so the agreement is between two sums that are not the same sum. A missing self term or a wrong `2π/V` fails this while possibly passing the table |
| the side is not baked in | the same lattice in a cell three times as large, with `α` scaled with it, gives the same Madelung constant to **10⁻¹²** relative — the gate for a unit that leaked into a prefactor |
| a charged cell is **refused** | `EwaldError::Charged { total }` carrying the charge it saw, because the conditionally convergent sum of a non-neutral cell depends on the shape of the region it is counted in, and the background term that would hide that is a convention nobody here has argued for. `Empty`, `Split` and `NoImages` are typed the same way |

**And the identity the periodic integrals will rest on is in, with no integral computed.** A Gaussian summed over cell
images is slow in real space and — by Poisson summation — *exactly* a sum over reciprocal lattice vectors that is
exponentially convergent in the other regime:

```text
Σ_n e^{−α|r+n·a|²} = (π/α)^{3/2}/V · Σ_m e^{−π²|m|²/(αa²)} e^{2πi m·r/a}
```

`gaussian_lattice_direct` and `gaussian_lattice_reciprocal` are the two sides of it, and the gate is that they agree:
four exponent/offset pairs chosen so both tails are under 10⁻³⁰ in the term that carries them come out **3.4×10⁻¹⁶,
6.4×10⁻¹⁶, 8.5×10⁻¹⁶ and 1.5×10⁻¹⁵ relative** apart — the last bit of each result, which is all that is left when two
exact formulas are evaluated in double precision, against a gate of 10⁻¹³. Two further gates make the same point from
outside the identity: shifting the offset by a whole cell changes the reciprocal sum by **exactly 0.0** (`e^{2πim} = 1`)
and the eight-image direct sum by **1.6×10⁻¹⁶**, while a two-image direct sum is not periodic at all — it moves by
**1.7×10⁻²**. That last number is the one worth keeping: a truncated lattice sum is not a slow lattice sum, it is a
wrong one, and the test prints the size of the wrongness rather than warning about it in a comment.

**And the three lattice sums a periodic Fock matrix is built from, two of them already numbers.** `lattice_overlap`
and `lattice_kinetic` sum a contracted pair against every image of the cell, and both have closed forms that share no
arithmetic with the integral layer: for normalised `s` functions `⟨g|g_R⟩ = e^{−μR²}` with `μ = α/2`, the product
theorem's `(π/p)^{3/2}` having been absorbed by the two normalisation constants, so the image sum *is* the Poisson
identity at `μ` with nothing left over — and at three exponents it agrees with the tree's own integrals to **1e−13
relative**, in the overlap and again in the kinetic, where the derivative's `μ(3 − 2μR²)` has to come out of a
different code path. The kinetic gate is absolute rather than relative for a reason worth recording: at `α = 0.7` the
home term is 1.05 and the images cancel it to 2.3e−5, so a relative bound there would be a bound on four digits of
cancellation instead of on the derivative. A whole cell of shift moves every element by less than **1e−13**, and the
image tails are Gaussian — measured, since each extra shell multiplies the increment by about `e^{−μa²}`.

The third is the one that costs. `V` sums the attraction of a pair to every nucleus in every cell, and a Gaussian's
potential is not confined: it falls off as `1/R`, so its tail is reached at `1/n` in the cutoff where the other two
are reached geometrically. It *does* converge, and the gate is a number nobody in this tree computed:

| cutoff (image shells) | environment term at a cation | `M/d = 3.495 129 189 3` | residue |
|---|---|---|---|
| 6 | +3.495 126 38 | | 2.8e−6 |
| 10 | +3.495 128 78 | | 4.1e−7 |

with the cloud's own ion subtracted analytically (`−2√(2ζ/π)` for a normalised `s` function) and the sign an electron
has at a cation — **positive**, because a cation's neighbours are anions and an electron there is repelled, which is
the sort of thing a sign error in a potential is very good at hiding. Two facts are in that table. The integral layer
reaches a twelve-digit published constant through a path that has nothing to do with `ewald`'s — that is the
cross-check the periodic rung needed. And it does so at a price: ten shells is a cube of `21³` cells with eight
nuclei each, **74 000 integral evaluations for a single matrix element**, against a twelve-digit overlap at six.
Splitting `1/r` the way `ewald` splits it — `erfc(αr)/r` in real space, the complement in Fourier space — is the next
rung, and the integral it needs is `∫ erfc(α|r−C|)/|r−C| · g_a g_b`, the same `Series` as the nuclear attraction with
an incomplete-gamma step at the front, gated by its own `α → 0` limit returning the function above.

**And the screen, which is what turns sixteen image shells into three.** `screened_pair` is the short-ranged half of
the split for a *Gaussian pair density* rather than a point: the unscreened integral is `erf(√γ β)/β`, not `1/β`,
and what the screen removes comes from `erf(αr)/r = (2/√π)∫_0^α e^{−r²t²}dt`, which collapses the three-dimensional
integral to one over `t`. `ewald_pair_potential` then puts the two halves together: the screened kernel in real space
and the same structure factors in reciprocal space, damped by the density's own transform `e^{−G²/4γ}` as well as the
split's — one of the two exponentials is supplied by the basis rather than the cutoff, which is why a diffuse pair
converges here when a point lattice does not.

| gate | what it proves |
|---|---|
| the rule is exact on polynomials | Gauss–Legendre at 24 nodes integrates all **47** degrees it promises, residues at the last bit (gate 1e−14), and the nodes are symmetric. This replaces a table: a transposed weight fails it, and there is no external data to be wrong |
| the order is measured | against an order-120 rule at the order the module uses (**40**): 1e−15 or better on four parameter sets inside the Ewald range, **5.4e−13** on a deliberately hard one (`α = 2.5`, `γ = 0.3`, `β = 3.0`), gate 1e−11 — and at twelve points that hard case is **7.3e−3** away, so the order is doing work rather than decorating a converged result |
| the split does not matter | `α` from 0.9 to 2.2, two densities (`γ = 20`, `γ = 120`): the same lattice potential to a spread of **4.8e−14** and **6.0e−14** on numbers of order 1.6 and 8.9. A missing `(γ/π)^{3/2}` — the factor that *was* missing in the first derivation, and is 3.4 at `γ = 1.4` — moves these in the first four places |
| the cutoff is converged at three shells | three image shells and six agree to **1.9e−13**, where the unscreened sum was 2.8e−6 from its limit at ten and still 6.8e−8 from it at sixteen. What the screen buys is not a better number but the same number at a cutoff that stops growing |
| and it is the same number | the screened value sits **2.8e−6** from the unscreened six-shell sum — which is that sum's own truncation, already measured against `M/d` |
| and its reach is a comparison of lengths | at `α = 12` a core-tight cloud at `β = 0.5` keeps **1.1e−8** of its unscreened potential while a valence-shell cloud keeps **3.4e−3** — because the second is wider (0.85 bohr) than the screening length (0.083) and its tail reaches in to where `erfc` has not bitten. A screen does not screen a cloud that is fatter than it is |

**And the ceiling the screen had is gone.** `screened_pair` takes exponents and a distance, so it can be called on
two `s` functions and on nothing else; a `p` or `d` pair is a product with polynomial factors, and that was the one
place the periodic ladder needed machinery the tree had not built. It does not need a recursion. The polynomial is
expanded about the merged centre in **monomials** — `(x−A)^i (x−B)^j = Σ_s a_s (x−P)^s`, two binomial expansions
multiplied together — the same `t`-representation then puts the Gaussian at `C` in the exponent, and with
`q = γ + t²`, `D = P − C` the per-axis integral is closed form:

```text
∫ e^{−γ|r−P|²} (x−P)^t e^{−t²(x−D)²} dx = √(π/q) Σ_{j even} C(t,j) (−D t²/q)^{t−j} (j−1)!!/(2q)^{j/2}
```

so the three axes separate, the Gaussian factor is `e^{−γ t² β²/q}`, and the whole moment is one quadrature over
`t ∈ [0, α]` — `screened_moment`, with `screened_nuclear = nuclear + charge·N_a N_b K·screened_moment` keeping
`nuclear`'s exact Boys function as the unscreened half instead of recomputing it.

| gate | what it proves |
|---|---|
| the expansion is the polynomial | both sides evaluated off the centres, eight shapes up to `f`, worst residue **4.8e−13** (`f`–`p`, where terms cancel by two orders), gate 1e−11. A wrong expansion produces a moment that is still a smooth function of `α`, so no limit test would see it |
| the `s` case is the one already gated | for two `s` functions the moment must be `(π/γ)^{3/2}` times the removed term of `screened_pair` — **3.8e−16, 1.3e−16, 3.6e−16** on three parameter sets, gate 1e−13. `screened_pair` was verified against a cylindrical-coordinate quadrature, so this is the composition checked against a different derivation rather than against itself |
| a `p` or `d` pair against a quadrature with no arithmetic in common | 3-D Gauss–Hermite in the cloud frame, at 24 and 30 nodes (agreeing to between **3e−15** and **1.4e−13**, so the numbers are the integral and not the rule): `s`–`p_x` **−0.276 037 924 455 356 46**, `p_x`–`p_x` **0.342 494 541 384 366 9**, `d_xx`–`d_xx` **0.254 850 146 920 926 4**, and two off-axis cases with different exponents on the two centres (**−0.006 945 708 570 278 394** and **0.014 250 944 499 666**). Residues 1.7e−14 to 3.0e−14, gate 1e−11 |
| the screen still vanishes with its parameter | `moment(α)/α` stops moving: at `α = 1e−4` and `1e−6` the quotients agree to **9.1e−10** (gate 1e−8), while at `1e−3` the drift is **9.1e−8**, a hundred times larger — the limit is approached quadratically, not fitted |
| a shift moves nothing | all three centres translated by `(0.37, −0.22, 0.61)`: the moment moves by at most **1.7e−16**. This is the gate for `D = P − C`, the one line of the derivation with a centre in it that can be the wrong centre |

**The first version of that table was wrong, and the way it was wrong is the point.** It was produced by combining
`gaussian::hermite`'s coefficients with the moment formula above, and an independent quadrature built the same way
agreed with it to 1e−14. But `hermite` returns coefficients of the *Hermite Gaussians* `Λ_t`, which carry a `1/2γ`
inside them; the moment is of plain monomials. Each side of that agreement was integrating the same wrong object, and
the residue being 1e−14 measured only that both were written correctly. Writing the expansion out as monomials moved
`s`–`p_x` from −0.2579 to −0.2760 and `p_xy`–`d_yz` from 0.0226 to 0.0143: 7 and 37 per cent. What caught it was
transcribing the Rust by hand and finding that it disagreed with the prototype — the two implementations were now
*different* implementations, which is the only arrangement in which agreement is evidence.

**And the two-electron half, which is the one that costs.** A periodic Coulomb interaction is `Σ_n (ab|1/r₁₂|cd_n)`,
and that sum converges like the point lattice's did — so it takes the same split, and the real-space term is the
*screened* four-centre integral. It needs no new special function: with `erf(αr)/r = (2/√π)∫_0^α e^{−r²t²}dt` the
six-dimensional integral collapses to one over `t`, and the two inner Gaussian integrations close. For pair
exponents `γ = α_a+α_b`, `ρ = α_c+α_d`, merged centres `P`, `Q`, `R = |P−Q|` and `σ² = ρt²/(ρ+t²)`:

```text
∫∫ e^{−γ|r₁−P|²} e^{−ρ|r₂−Q|²} e^{−t²|r₁−r₂|²} = (π/(ρ+t²))^{3/2} (π/(γ+σ²))^{3/2} e^{−γσ²R²/(γ+σ²)}
```

so `screened_eri` is `(ab|1/r₁₂|cd) − N_aN_bN_cN_dK₁K₂(2/√π)∫_0^α` of that, with the unscreened half left to `eri`,
which is exact. There is no Boys function in the screened half at all — the `t` quadrature replaces it.

| gate | what it proves |
|---|---|
| three routes to one number | each reference value was produced by three computations that share no arithmetic: the `t`-integral; a 3-D Gauss–Hermite over `r₁` against `screened_pair`, which eliminates the second centre analytically (48 nodes an axis, stable from 16 to 24); and a 1-D bipolar reduction with the inner integral closed — no `screened_pair`, no `t`, no cubature. They agree to **5.5e−15 … 3.0e−14** on three geometries, and the tree is held to 1e−11. This is the arrangement the previous slice's wrong table taught: a gate is only a gate when it does not share its questionable step |
| the four indices permute as the physics says | `(ab\|cd) = (cd\|ab)` swaps `γ` and `ρ` across the quadrature, and `(ba\|dc)` reverses both expansions: residues **9.6e−16, 4.3e−15, 5.1e−14**, gate 1e−12 |
| the order is measured here too | order 40 against a twelve-times-finer 120: **9.6e−16, 3.0e−14, 5.1e−14**, gate 1e−11. The `t` integrand of a four-centre integral is narrower than the 3-D one it replaces, so a coarse order would show here first |
| what the screen swallows | at `α = 8` a tight pair keeps **1.067e−4** of its unscreened integral and a diffuse one keeps **6.363e−3** — the same comparison of lengths as the `s`-pair gate, one dimension up — and the kept fraction falls at every step in `α` from 1 to 8 |
| a pair it cannot carry is refused | four `s` primitives only. A `p` or `d` puts a polynomial on each side of `r₁₂`, which is McMurchie–Davidson and not another quadrature; the assertion names the angular momentum it saw |

What this still is not: there is no basis here and no SCF, and no lattice — `screened_moment` and `screened_eri` are
two- and four-centre objects, so the image sum, the reciprocal half and the periodic Fock matrix are still the next
slice. What they are is both halves of the integral that slice is made of, each gated on a number it did not compute.

What this is not: there is no basis here and no SCF. These are point charges, which is enough to build and gate the
machinery and **not** enough for either of B3's numbers. Ice's density needs a density, so it needs periodic Gaussian
integrals — the lattice-summed two-electron integrals at `k = 0` — and NaCl's lattice energy needs the same before
the −787 kJ·mol⁻¹ row can be anything but a point-charge estimate with an ion-size assumption buried in it. The next
slice is that; this one is the arithmetic it will be checked against, and the reason it is worth landing separately
is that a lattice sum with a missing self term produces a plausible number for every structure at once.

**B3.14 — the lattice-summed two-electron integral, and the one term that is not a convention.** B3.13 closed the
four-centre integral for one image; a periodic Coulomb interaction is `Σ_n (ab|1/r₁₂|cd_n)`, so the slice after it is
the sum and nothing else. `ewald_eri` is that sum at `k = 0`: `screened_eri` over the cell's images, one Fourier sum
for the long-ranged half of every image at once, and a third piece that is the whole of the difficulty. With
`Ω = a³`, `γ = α_a+α_b`, `ρ = α_c+α_d` and `A_ab = N_aN_bK₁(π/γ)^{3/2}`:

```text
total = Σ_n (ab|erfc(α r₁₂)/r₁₂|cd_n)
      + (4π/Ω) Σ_{G≠0} e^{−G²/4α²}/G² · A_ab A_cd e^{−G²/4γ} e^{−G²/4ρ} cos(G·(P − Q))
      + background
```

**The `G = 0` term, which this slice had to argue for rather than choose.** The reciprocal summand carries `1/G²`, and
at `G = 0` that is the net charge of the two pair densities — which is one, for every pair product there is. Nothing
at the level of one element cancels it; the assembly does, where the elements are weighted by the density matrix
against the nuclei and the cell is neutral. What survives the cancellation is the rest of the summand at `G = 0`,
and it has a limit:

```text
(4π/Ω) A_ab A_cd · lim_{G→0} (e^{−G²/4α²} − 1)/G² = (4π/Ω) A_ab A_cd · (−1/(4α²)) = −π/(Ωα²) A_ab A_cd
```

So the term is derived, not fitted: `−π/(Ωα²)A_abA_cd`, and it is *identically* the expression `ewald_pair_potential`
already carried for a lattice of point charges — `−π/(Ωα²)·Σq`, written there as "the neutralising term at `G = 0`,
written out although it cancels identically for a neutral cell". Two unrelated formulas arriving at the same term is
what the lattice gate below measures, and it is not something either implementation could pass by construction. The
module's rule that a charged cell is *refused* rather than neutralised stands: this term is a named field, never folded
into a total, and `ewald` still refuses `Σq ≠ 0`.

**And the molecular limit this slice expected does not exist, which a failing test found.** The obvious gate was to
grow the box until the sum reached the molecular `eri`. It does not: at side 10, 20, 40 the prototype gave
0.208 / 0.275 / 0.310 against `eri`'s 0.345 249 771 523, converging like `1/side` and not at all in the limit. The
diagnosis was the gate, not the code. As `Ω → ∞` the real half vanishes and the reciprocal half does not: the `G`-sum
becomes an integral over a continuum of vectors that does not thin out with the box, so the total tends to the
molecular integral *plus a constant*. A pair product has net charge one, so a repeat of one is not neutral, and the
periodic Coulomb interaction of a non-neutral repeat genuinely depends on the shape of the region it is counted in.
The quantity with a limit is the charge-weighted sum over a neutral cell — an assembly's job, and the next slice's.
The gate was replaced by one that does not need a limit: a lattice that is neutral, and two routes to its potential.

**The cutoffs are derived too, and that is what fixed the α-independence.** The reciprocal summand is damped by
`e^{−G²/4α²}e^{−G²/4γ}e^{−G²/4ρ}`, so the width that governs it is `α_eff = (1/α² + 1/γ + 1/ρ)^{−1/2}` and `G` must
reach `2α_eff√(ln 1/ε)`; in real space `erfc(αr)` dies at `√(ln 1/ε)/α` and the pair densities add a couple of their
own widths. The prototype's first rule — `8α` and `8/α`, chosen by eye — left the splits 3.99e−10 apart, because at
`G = 8α/2` the factor `e^{−G²/4α²}` is only `e^{−4}`. The derived rule closes it to 4.5e−14 and, because
`α_eff → (1/γ + 1/ρ)^{−1/2}` as `α → ∞`, it does not grow with `α` the way the eyeballed one did.

**A ceiling found in a function that was already merged.** `screened_eri`'s quadrature is fixed order 40 on `[0, α]`,
so its resolution is per-split and not per-bohr: at `α = 1.6` order 40 is 7e−11 from the converged value, at 2.2 it is
1.8e−8, at 4.0 2.3e−5. Order 80 recovers all of them to 3e−14. Nothing landed is wrong — every caller so far uses
`α ≤ 2.5` — but the rule is now written down: `≈ 40` nodes per bohr of `α`, and the split gate below uses a fixed 160
so that the invariance it measures is the split's and not the quadrature's.

| gate | what it proves |
|---|---|
| the split does not matter | six splits from `α = 0.6` to `3.0` move 0.17 of the integral between the sums; the totals span **4.5e−14** on 0.0175, gate 1e−12. The exponents were derived from the cutoff rule above, not tuned until the spread closed |
| and the `G = 0` term is what makes it true | with `background` dropped the same six runs span **1.4e−1**. A function that lost the term could not pass the first row, which is what stops the first row being a coincidence |
| the same number from an arithmetic that shares nothing | the `α → ∞` end is a plain Fourier sum: no `erfc`, no quadrature, no image sum, no background. It gives **0.017 532 547 028 616 6**, unmoved between six and twelve harmonics, and all six splits sit within **3.0e−14** of it |
| the real half is not new arithmetic | it is `screened_eri` summed over the images, bit for bit: `to_bits` agrees, so the only unproven arithmetic in `ewald_eri` is the reciprocal sum — which the row above anchors from outside |
| the lattice acceptance test, two routes, no shared step | a pair of exponent 3000 at `(0.15, 0.05, 0.05)` in rock salt, 0.166 bohr from the nearest of eight sites: route A sums `ewald_eri` over the sites weighted by charge — four-centre integrals, a `t` quadrature, a background; route B is `ewald_pair_potential`, which never builds a four-centre integral and integrates the point charge out analytically. Agreement **9.3e−15** on 2.5166, gate 1e−13, and the value is stable to **2.7e−14** across `α = 1.6, 2.4, 3.0, 6.0` |
| and the unscreened sum for contrast | sixteen shells give 2.516 625 444 710, **1.7e−8** away — the width of the probing pair, the same order as the 6.8e−8 this module already records for sixteen shells against a point lattice |
| a pair it cannot carry is refused | four `s` primitives only, with `screened_eri`'s own words; a `p` on either side is McMurchie–Davidson and not another quadrature. *(Taken off by B3.15: `screened_eri` now hands a `p` or a `d` to `screened_eri_general`, so this row is a record of what the gate said, not of what the code does.)* |

What this still is not: there is no charge weighting and no neutrality check here — `ewald_eri` hands back three named
pieces and the weighting is the caller's, so the refusal for a charged cell still lives in `ewald` and
`ewald_pair_potential` where there are charges to sum. There is no angular momentum on either pair, and no SCF —
*(both taken off: angular momentum by B3.15 on the screen and B3.16 in the reciprocal half, the SCF by B3.18)*. The
next slice is the assembly this one is the arithmetic of: the `k = 0` periodic Fock matrix, the Roothaan/DIIS loop
reused untouched, and the molecular limit — which exists there, because a molecule *is* neutral — held against
−74.965 901 217 299 and −75.985 359 169 263 Ha. *(The limit was not reached: B3.17 measured the residue, named its
cause, and the two numbers above are still unclaimed. They are also this tree's own B3.11c energies and not the external
ones `tests/basis_offline.rs` gates — the two differ in the eighth decimal, and a periodic build should be compared
against the code path it shares.)*

**B3.15 — angular momentum on both pairs, and the six-dimensional integral that turned out to be three
two-dimensional ones.** B3.13 gated the screened four-centre integral for four `s` primitives and said where the
ceiling was: a `p` or `d` on either pair puts a polynomial on each side of `r₁₂`, and that was thought to be
McMurchie–Davidson machinery of its own. It is one more moment. The pair products expand in monomials about their
merged centres by `pair_monomials`, which B3.12 already had; the screen turns the six-dimensional integral into
`(2/√π)∫_0^α dt` of one; and with both pair densities Gaussian the rest separates axis by axis. Per axis, with
`ξ = x₁−P`, `η = x₂−Q`, `Δ = P−Q` and `c = t²`:

```text
J(t,u) = ∫∫ ξ^t η^u e^{−γξ²−ρη²−c(ξ−η+Δ)²} dξ dη
```

**That is a bivariate Gaussian moment, and completing the square is the whole of it.** With
`A = [[γ+c, −c], [−c, ρ+c]]`, `w = (−2cΔ, 2cΔ)` and `μ = ½A⁻¹w`:

```text
J(t,u) = e^{μᵀAμ − cΔ²} Σ_{i≤t, j≤u} C(t,i)C(u,j) μ₁^{t−i} μ₂^{u−j} M_{i,j},
        M_{i+1,j} = i·C₁₁M_{i−1,j} + j·C₁₂M_{i,j−1},   C = ½A⁻¹,   M₀₀ = π/√det A
```

which is the recursion that gives a one-dimensional Gaussian its double factorial, one dimension up. The `s` case has
to come back out of it, and it does: `det A = γρ + c(γ+ρ) = (ρ+c)(γ+σ²)` and `γρcΔ²/det A = γσ²Δ²/(γ+σ²)` — the
closed form's `σ² = ρt²/(ρ+t²)` and the general path's `det` are the same quantity written twice, and
`the_s_case_is_the_closed_form` holds the two to `1e−15`. Four `s` primitives keep the closed form, because it is
cheaper and because it is bit for bit what B3.13's frozen rows were measured against.

**The cost is the reason this is affordable, and the reason a cubature is not.** The three per-axis sums multiply
rather than compose, so each quadrature node costs three small double sums and not their product. The alternative was
tried and measured: a 6-D product rule over the two electron coordinates reaches **1.4e−2** at 0.3 M points and is
still **6.9e−3** out at 7.5 M — the rule has to resolve two Gaussian widths and their coupling at once, and the
coupling lives on the scale `1/α`, not on the scale of either cloud. (Its first version was worse for a reason worth
recording: the second electron's grid was centred on the *first* pair's merged centre, so the `cd` density sat
off-grid. A quadrature that is wrong by construction converges to the wrong number, and it converges.) Eliminating
one centre analytically with `screened_moment` leaves 3-D, where 32 nodes an axis are enough — and that is the route
the gate uses.

| gate | what it proves |
|---|---|
| `J(t,u)` is a two-dimensional integral | Gauss–Legendre on a finite box, every `(t,u)` to `(2,2)` on three parameter sets: worst **9.6e−15** relative, gate 1e−12. This is the new arithmetic itself, against a rule that shares nothing with it |
| the screen carries `p` and `d` on either pair | eleven rows, `s/s` through `s/d_yy`, each the monomial path against a 3-D Gauss–Legendre of the pair density with the second centre eliminated by `screened_moment` — a moment about a *point* rather than in the *separation*, which is the step under test. Agreement **1.1e−13 … 1.2e−12**, gate 1e−11. The last four rows put an exponent of 2 on one pair only, because that is the first count that reads `M₂₀` or `M₀₂` and therefore the first that exercises the normalisation's `(2n−1)!!` |
| a `p` is the derivative of an `s` | `(a_p b|cd) = (1/√α)∂/∂A(a b|cd)`, differentiating the closed form B3.13 gated: **4.1e−13**, gate 1e−10, all three axes |
| a `d` is a second derivative | the same route once more, with the `2α` term a second derivative of a Gaussian brings and `N_d/N_s = 4α/√(odd double factorials)`: **2.0e−8** for `d_xx`, **7.6e−11** for `d_xy` at step `3e−4`. A second difference is worth about eight digits, which is what sets that gate and not the machinery |
| the two pairs may be swapped | `(ab|cd) = (cd|ab)` with the angular momentum anywhere. The monomial expansion runs over both pairs and is symmetric under the exchange with `Δ → −Δ`, and nothing in the code enforces it: **1e−12** relative |
| translating every centre changes nothing | the invariance a monomial expansion about a merged centre is easiest to get wrong — the coefficients move, the centre moves, only differences may survive: **1e−12** relative |
| `α = 0` is `eri` exactly | bit for bit, for every row, at `α = 0` and `α < 0`: the general path returns the unscreened half untouched |

**What a gate is worth when the two routes share a piece.** These rows arrived wrong the first time, and the way
they were wrong is the useful part. The route that produced them shares no *arithmetic* with this file — but it shares
the normalisation of a `d` primitive, and that transcription had read `(2n−1)!!` as "the odd numbers up to `n`", which
gives 1 where the answer is 3. Both routes were therefore wrong by the same `√3` on exactly the components with an
exponent of 2 in one axis, and they agreed with each other to `1e−12` while disagreeing with the repo by 73 %. What
broke the tie was the pattern: every row whose exponents are all at most 1 reproduced to the last digit, and every row
carrying `xx` or `yy` was off by `1/√3 = 0.577 350 269` — six rows, one ratio. A gate is only as independent as the
pieces the two routes do not share, and a normalisation is a piece. The frozen rows in the tree are the corrected ones;
the four isolating rows (`d_xx/s`, `s/d_xx`, `d_yy/s`, `s/d_yy`) exist because a count of 3 on one pair is the smallest
configuration that can exhibit the difference at all.

**What the derivative routes cannot do, measured rather than assumed.** The route is limited by `ε/h^k`: first
derivatives converge to `4e−13` with Richardson, second to `2e−8`, and a *nested* pair of second derivatives — both
pairs angular at once — is worth nothing at all, returning **5607** against `0.0415` at `h = 1e−5` because the noise
scales as `ε/h⁴`. That is why the gate for mixed `d`–`p` rows is the 3-D route and not this one; the derivative routes
are kept for what they are good at, the single-centre components, where they are the sharpest thing available.

What this still is not: the *lattice* sum still takes four `s` primitives, and for a new reason — `ewald_eri`'s
reciprocal half is written with the `s` pair's transform `A_ab e^{−G²/4γ}`, and an angular pair's transform carries
that pair's own Hermite coefficients in `G`. The real-space half now has no ceiling; the reciprocal one is the next
rung's arithmetic, and after it the periodic Fock matrix has everything it needs. *(The reciprocal ceiling went in
B3.16, where the `s` numbers came back bit for bit through the general path.)*

**B3.16 — the reciprocal half carries angular momentum, and B3.14 is its degenerate case.** B3.15 took the ceiling off
the real-space half; [`ewald_eri`] still asserted four `s` primitives, because its reciprocal sum was written with the
`s` pair's transform `A_ab e^{−G²/4γ}`. The missing piece is one line of algebra per axis. A pair product's monomial
expansion about its merged centre, the same one the screen uses, transforms term by term:

```text
∫ xⁿ e^{−γx²} e^{iGx} dx = iⁿ (2√γ)⁻ⁿ H_n(G/(2√γ)) · √(π/γ) e^{−G²/4γ}
```

so each axis of each pair contributes a Hermite polynomial in `G` and the transform is

```text
T_ab(G) = e^{iG·P} · A_ab · e^{−G²/4γ} · Π_ax Σ_n c_n iⁿ (2√γ)⁻ⁿ H_n(G_ax/(2√γ))
```

and the three-line Ewald expression of B3.14 becomes the *general* one, with `Re[T_ab(G)T_cd(−G)]` in place of the
scalar product and the `G = 0` term generalising with it:

```text
total = Σ_n (ab|erfc(α r₁₂)/r₁₂|cd_n) + (4π/Ω) Σ_{G≠0} e^{−G²/4α²}/G² Re[T_ab(G) T_cd(−G)]
      + background,      background = −π/(Ωα²) · T_ab(0) T_cd(0)
```

`T(0)` is real because `H_n(0)` vanishes for every odd `n`, so an odd monomial contributes nothing at `G = 0` and what
survives is the pair's net charge against the even part of its expansion. Four `s` primitives are the case where every
expansion is a single degree-zero monomial: every bracket is `(1, 0)`, `1·cos φ − 0·sin φ` is `cos φ` in IEEE
arithmetic, and `T(0) = A_ab`. **The `s` numbers of B3.14 come back bit for bit through the general path**, which is
why one set of frozen values still gates the code and why this rung needed no new constants.

The design lesson is the same one B3.15 recorded from the other end: the two halves of the split must stay
complements. Here that is enforced by a gate that only the general `background` can pass —
`the_split_does_not_matter_for_an_angular_pair`. The real and reciprocal halves are each `α`-dependent; only the total
is not, and the `G = 0` term is the one place where the angular structure enters the total *without* a compensating
`G`-space factor.

| gate | what it proves |
|---|---|
| the per-axis transform is an integral | [`pair_shape`] against Gauss–Legendre over the same monomial sum, four `G` values including `0` and a negative: **3.3e−14** in the prototype that derived it, gate 1e−12 in the tree |
| a `p` is a centre derivative in the cell | the periodic integral is a function of the centres, so `(1/√α)∂/∂A` of the four-`s` value must be the `p` value — seven components on all four primitives, Richardson at `h = 1e−5`. Both sides see the *same* `G` vectors, so the reciprocal discretisation cancels; the residue lands just above **1e−10** and the gate is 1e−9, because a `1e−5` difference of a cell total of order `1e−2` carries that much in the difference itself (the prototype measured 3.3e−10 on the same route). The value is ~0.015, so the gate is 7e−8 of it |
| a `d` is a second derivative in the cell | the same route once more with the `2α` term and `N_d/N_s`: **5.3e−8** in the prototype, gate 1e−7 — a second difference is worth six or seven digits and sets that gate, not the machinery |
| the split does not matter with `p` and `d` on both pairs | four splits from the derived cutoff rule for *this* geometry's exponents: gate 1e−11. This is the gate on `background`: carry the `s` case's `A_ab A_cd` over unchanged and it fails while nothing else does |
| the pairs may be exchanged, and everything translated | `(ab|cd) = (cd|ab)` with the angular momentum anywhere, and invariance under moving all four centres — the shapes are built from differences but the real half sums images of the second electron while the reciprocal half carries `e^{iG·(P−Q)}`, and nothing enforces the cancellation: 1e−12 relative |

**The molecular limit is not a gate, and B3.14 was right about that for a second reason.** Growing the cell does not
produce the molecular integral at any usable rate: at `side = 12` the total is still **3e−2** away for four `s`
primitives, because the reciprocal sum's step `2π/side` stays coarse against the `G`-space width and the discretisation
error does not thin out with the box. B3.14 argued that a pair product of net charge one has no molecular limit; the
sharper statement is that even the numerics of *approaching* one is too slow to test against. What replaces it is the
**periodic derivative route**: the cell's integral is differentiable like any other function of the centres, the
derivative is computed by finite differences of a value that is already gated, and both sides share the same `G`
vectors. The gate is then a statement about the new Hermite factor alone rather than about the sum's convergence —
and at 7e−8 of the value, it is a statement about the Hermite factor and not about `h`.

What this still is not: there is still no assembly. One element of the periodic integral at any angular momentum, with
the `G = 0` term named and never folded in; no density matrix weighting the elements, so no neutrality, and no Fock
matrix. That is the next rung, and it is the one that makes the periodic RHF of water a question about this tree rather
than about a table. *(Written in B3.17 as `periodic_fock`. The water question is still open: see B3.17's residue and
B3.19's inherited gap.)*

**B3.17 — the `k = 0` Fock matrix, and the price of one `k` point.** B3.16 ended with a ceiling: the periodic
integral existed at any angular momentum, but nothing weighted its elements into a Fock matrix, and the `G = 0` term
was still named and never folded in. This rung folds it in — and its first version folded it in wrongly, in a way the
`α`-freedom gate caught at 1e−2 rather than at the last digit.

The wrong version added the number every piece was missing: `−πQ²/(2Ωα²)` with `Q = N_e − Z`. Three of the four
`G = 0` terms do telescope into exactly that, but the fourth does not. The exchange's is `−π/(Ωα²)(S D S)_μν`, no
one-electron term has that shape, and it survives the trace as `+π tr[(DS)²]/(4Ωα²)`. Dropping it instead — the other
temptation, since it *is* an artefact of one `k` point — leaves that much `α`-dependence uncancelled, which the same
gate reports at 1e−2. So each term goes where it belongs, and the cell's `G = 0` bookkeeping is a *matrix*, not a
number:

| `G = 0` term | its shape | where the assembly puts it |
|---|---|---|
| the direct term's | `−κ N_e S_μν` | inside [`ewald_eri`]'s `background`, which [`lattice_eri`] takes whole |
| the attraction's | `+κ Z S_μν` | into `one`, element by element — so the attraction stays a function of the density and not of the cell |
| the lattice's | `−½κ Z²` | into `nuclear` |
| the exchange's | `−κ (S D S)_μν` | nowhere on its own: it survives as `+¼κ tr[(DS)²]` in the energy, and is reported rather than hidden |

with `κ = π/(Ωα²)`, `S` the home-cell overlap, `N_e = tr[DS]`. `PeriodicFock::charge_term` is their sum,
`−½κ(N_e − Z)² + ¼κ tr[(DS)²]`, derived from the four shapes above and never measured into place.

The assembly itself is *not* new arithmetic, and that is the point of the rung. `rhf::fock` and `rhf::total` were
already shared between two engines — the Slater atom solve and the Gaussian molecule solve — with the comment that
"the two engines differ in where their integrals come from and agree on what to do with them". A crystal is the third:
`H + J − ½K` and `½ tr[D(H + F)]` are the same two loops, fed from [`lattice_eri`] instead of `gaussian::eri`.

Two pieces cannot be the gated functions themselves, because those refuse the cell this rung needs most: a helium atom
in a box is one nucleus of charge `+2` and nothing else, so the point charges do not sum to zero, and both [`ewald`]
and [`ewald_pair_potential`] refuse a lattice like that — correctly, because for one lattice alone the missing term
*is* the answer's divergence. An assembly is the one place it is not, because the electron density brings the other
half. So the refusal stays where it belongs, the two pieces are the same sums without their `G = 0` term, and on a
**neutral** lattice — rock salt — they must therefore *be* the gated functions:

| gate | what it proves |
|---|---|
| the pieces are the gated sums minus one term | rock salt at `side = 2`, two densities and the lattice: **1e−15** relative, i.e. the same arithmetic rather than a second opinion. This is what licenses the two omissions above |
| a cell is `α`-free | helium in a box, four `α` from 1.0 to 2.6 with the derived cutoffs, at two densities — a neutral one holding two electrons and a deliberately charged one holding 1.4: the assembled total spans less than **1e−9** while each of its pieces spans of order `1/α²`. This is the gate that only the correct four-way bookkeeping can pass, and the one that rejected both wrong versions |
| the charge term is the derived divergence | the two densities and two splits: `charge_term` against `−½κQ² + ¼κ tr[(DS)²]` computed from the *measured* `N_e` and `tr[(DS)²]`, to **1e−12** absolute. Nothing is fitted — `Q` comes from the density and the home-cell overlap, and the coefficient is the `G → 0` limit of `(e^{−G²/4α²} − 1)/G²` that B3.14 derived for one element |
| the kinetic sum reaches the molecular kinetic | `lattice_kinetic` at `side = 8` against `kinetic` on the same primitive: **1e−9** — the one piece of the assembly with no Ewald convention in it, and the control that makes the residue below a statement about the attraction rather than about the total |
| the matrix is symmetric and the indices are the physics | `(μν\|λσ)` invariant under `μν → νμ`, `λσ → σλ` and the pair exchange, and *not* invariant under the middle exchange that `K` is built on: 1e−12, and the non-invariance is asserted as a difference rather than hoped for |
| a basis too large is refused | `MAX_FUNCTIONS = 16` shells is a fixed array, so a seventeenth is `EwaldError::Basis` and not a write past the end |

**The molecular limit was tried again and it is still not there — but this time the residue has a cause and a number.**
B3.16 concluded that the limit is not a gate after failing to see it in one element of a charged pair density. A helium
cell is the friendly case: neutral, spherically symmetric, images reaching only the Gaussian tails. Its kinetic sum does
reach the molecular kinetic, to 1e−9. Its attraction does not: at `side = 8` the one-electron matrix is 0.5–1.0 hartree
from `T + V`, and **raising the image count from two shells to sixteen moves the residue by less than a thousandth** —
an `erf`-part tail would fall like `1/β` and move by most of its value there, and the test measures that too. Truncation
is therefore out, the charge term is a separate number gated to 1e−12, and what is left is [`ewald_pair_potential`]'s
convention: a `+πQ/(Ωα²)` background and an `erf`-part real-space kernel, which defines a potential for a neutral
*lattice* and does not reduce, element by element, to the attraction of one pair density to one nucleus.

So the ceiling is stated with its measurement rather than deferred in silence: what this rung produces is a `k = 0`
energy per cell under a background convention, `α`-free and with a derived charge term, and the molecular limit is the
`k` mesh's business — the same wall B3.16 hit, now with the piece that owns it identified. The gates above stand
without it.

What this still is not, stated here rather than implied:

- **One `k` point.** `k = 0` only. That is the insulator's approximation and not a metal's: a system whose bands cross
  the Fermi level needs a mesh, and the exchange here is the `k = 0` density against the full periodic interaction,
  which is not exact exchange for a periodic system at any `k`. *(The *integral* at a wavevector exists since B3.20 —
  `ewald_eri_at` — but the assembly this bullet describes is still one point, so the bullet stands for this rung.)*
- **No self-consistency.** The density is given, the matrix comes out. There is no orbital solve, no occupation, no
  DIIS, no stationarity test — those are `rhf`'s and `gaussian_rhf`'s, and wiring a periodic `Eri` into them is the
  next rung, not this one. *(Taken off by B3.18: `periodic_scf` is that wiring, with the same orthonormaliser, jacobi,
  generalised solve and DIIS.)*
- **The nuclear attraction is the `s` pair's.** [`attraction_piece`] is `screened_pair`'s kernel; a `p` or `d` pair
  needs B3.15's monomial expansion applied to *that* kernel, which is a rung's work and not a line's. The two-electron
  half is already general, so a `p` basis would compute `J` and `K` and the wrong `V`. *(Taken off by B3.19 — and
  note what happened to the symbol meanwhile: the `s`-only kernel is now the private `s_attraction_piece`, and
  `attraction_piece` is the general entry point that dispatches to it, so this sentence points at the wrong function as
  well as at an overtaken claim.)*
- **No geometry, no forces, no symmetry reduction.** Every sum runs over the full cube of images and harmonics, and
  `16` shells is the matrix.

**B3.18 — the cell's Hartree–Fock equations, and the loop that was already written.** B3.17 ended with a Fock matrix and a
note that the density was still an input. This rung closes that: [`periodic_scf`] iterates the assembly to a fixed point.
Almost nothing in it is new. The orthonormaliser, the Jacobi diagonalisation, the generalised eigenproblem, Aufbau
occupation, damped mixing and Pulay's extrapolation are `rhf`'s and `gaussian_rhf`'s, and the loop body is
`gaussian_rhf::roothaan`'s **with one line replaced** — `fock(tensor, h, …)` becomes [`periodic_fock`]. What the periodic
side adds to the loop is an argument list (`sites`, `side`, `split`) and a number to carry along: the `charge_term`, which
[`PeriodicScf`] reports and never folds into the energy.

The guess is an argument (`periodic_scf_from`) because it is a gate. A self-consistent solution is a fixed point, and the
cheapest statement that a loop found one rather than stopped moving is that it finds the same one from everywhere.

| gate | what it proves |
|---|---|
| the loop lands on a fixed point | two `s` functions on a helium nucleus, `side = 5`: `max\|F D S − S D F\|` and `max\|D S D − 2D\|` **recomputed from the returned matrices** against 1e−9 and 1e−10, `N_e = 2` to 1e−12, and the energy equal to a fresh assembly at the density that came out to 1e−12 — a loop that broke on a stale matrix fails its own check and passes this one only if it did not |
| the fixed point does not depend on the guess | three guesses — zero, a scaled identity and a deliberately lopsided density — reach the same energy to **1e−10** relative |
| the energy has no first-order term | Brillouin's theorem, with its own control: the density is rotated between the occupied and the virtual orbital — the direction the energy *is* stationary along — and the centred difference gives a gradient **below 1e−6** at the converged density, while a finite rotation of the same curve moves it by more than 1e−6. The first version of this gate perturbed a general symmetric direction and failed, which is the finding: the unconstrained gradient is `F`, and only its projection onto the tangent space of the density manifold vanishes |
| the converged energy is `α`-free | two splits, each with its own derived cutoffs: **1e−9**. B3.17 gated one matrix; this says the freedom survived a fixed point and not just an evaluation |
| a bigger basis is a lower energy | the second basis *contains* the first, which is what makes this the variational principle and not a comparison of two unrelated exponents: strict decrease |
| an impossible occupation is refused | an odd electron count, and more orbitals than the basis has functions: `EwaldError::Occupation`, not a bottom-up fill reported as the answer |

**This rung does nothing about B3.17's ceiling, and that is the honest way to put it.** The converged energy is a `k = 0`
energy per cell under a background convention: the loop makes the *equations* self-consistent, it does not make the
*limit* correct. Convergence is damping plus extrapolation with a fixed iteration cap and no guarantee; the gates are
statements at the parameters they use.

**B3.19 — Cartesian nuclear attraction in the `k = 0` assembly.** The real sum uses `screened_nuclear`
for each site image; the reciprocal sum uses the same monomial Fourier factors as `ewald_eri`, with one
Gaussian pair envelope and the point-site phase. The envelope is not the pair's net charge. An `s–p`
pair can have zero overlap but a nonzero finite-`G` transform; multiplying the latter by its overlap
would remove a real coupling. The true home-cell overlap still enters `+κ Z S` element by element,
and the lattice and exchange background terms are unchanged. The `s–s` branch retains the old arithmetic,
including the contraction's multiplication order.

| gate | what it proves |
|---|---|
| `s_attraction_preserves_the_old_arithmetic` | three splits: `attraction_piece` on four `s` primitives is `charge × s_attraction_piece` **bit for bit** (`to_bits`), with the value asserted nonzero first so the agreement is not two zeros |
| `cubic_attraction_has_the_expected_parity_and_axis_symmetry` | on a cubic site the `p` diagonal is above 0.1, the three axes agree to **1e−12**, and `p·s` and every `p·p` cross component vanish to 1e−12 — parity as a measurement, not as a remark |
| `angular_attraction_matches_the_s_centre_derivative` | `(p s\|V\|s s)` against `(1/√α)∂/∂A` of the old `s` sum at `h = 1e−4`, with the overlap asserted **exactly 0** while the integral is above 0.1 — the zero monopole with a nonzero transform, at **1e−7**. The same test puts the angular primitive in the *second* slot and demands the same value to **1e−12**: that is the Hermiticity this section used to wave at, now a line |
| `angular_fock_is_split_independent` | the assembled `sp` energy spans below **1e−9** across three derived splits, the corrected `s–d` element below 1e−9, and the bare `p–p` attraction's span matches its predicted `1/α²` movement to 1e−9 — the split gate and the arithmetic that says the span is a cancellation |
| `sp_scf_is_stationary_and_lowers_the_energy` | with the basis moved off the site, `s` and `p` mix: the larger basis converges, `stationarity` recomputed from the returned matrices is below **1e−9**, and the energy is strictly lower |
| `angular_assembly_preserves_input_refusals` | five refusals still refuse through the general assembly — enlarging the kernel did not quietly accept what the `s` path rejected |

The table is what this section had in prose, and the prose was the weak part: it named no test, quoted no number, and
called one assertion "Hermiticity" without saying which line was doing the work.

This is not a molecular-limit gate. The one-`k` attraction inherits B3.17's background convention; a larger
image cutoff does not resolve the documented 0.5–1.0 Ha gap at side 8.

**B3.20 — the integral at a wavevector, and the day the background becomes a footnote.** Every rung since B3.16 has had to
write down the same sentence — the `G = 0` term, its derivation, and the background convention it forces — and this rung
is where that sentence turns out to be about one point of the Brillouin zone. `ewald_eri_at` takes a wavevector and
returns a complex integral: the real half carries a Bloch phase `e^{ik·R_n}` on the image sum, and the reciprocal half
takes `G → G + k` in the damping, the `1/G²`, every Hermite polynomial and the phase `(G + k)·(P − Q)`. `ewald_eri` is now
that function at `k = 0` — one path with a degenerate case, not two opinions.

The background is not a property of the molecule, of the split, or of the wavevector. It is the limit of the summand
where `|G + k| = 0`, the one place the reciprocal sum has no `1/g²` to carry, and that point is in the window **exactly at
the reciprocal lattice vectors** — every one of which is the same point as the zone centre. At any other wavevector the
smallest `|G + k|` is `|k|`, the summand is finite there, and `background` is exactly zero: absent, not small, at `k =
10⁻⁶` as much as at `k = 1`. The apparatus B3.17 derived and then had to defend is the finite part of one point of the
zone, and it belongs to the point rather than to the parameter — a distinction the periodicity gate *forced*, because
attaching the term to `k == 0` makes `I(k + G) = I(k)` fail by exactly the background.

Two claims from the first draft died on their own gates, and both are worth the ink. The background was first tied to
`k == 0`; `a_reciprocal_lattice_vector_changes_nothing` failed, and the cause was that the alias `k = G` has the same
`g = 0` point and therefore needs the same term. And the pair transpose was first written with a conjugation in it —
`I_k(ab, cd) = conj I_{−k}(cd, ab)` — which is a contradiction: the swap and the wavevector change *cancel* exactly, and
the conjugation lives in time reversal, `I_{−k} = conj I_k`. The gate had been written to the wrong theory and the numbers
said so before the rung could claim it.

| gate | what it proves |
|---|---|
| `the_zero_wavevector_is_the_old_integral` | three `α`, a `p` on the first pair and three distinct centres: the three halves are real (imaginary parts below 1e−15) and are `ewald_eri`'s. B3.16's frozen numbers are gated by its own tests, which now run through this path |
| `time_reversal_conjugates_the_integral` | `I(−k) = conj I(k)` at three wavevectors to **1e−13**: the real sum's phases invert and the reciprocal sum's index is relabelled by the same shift. This is what a basis of real functions buys, and the first thing a mis-signed phase breaks |
| `a_reciprocal_lattice_vector_changes_nothing` | `I(k + G) = I(k)` to **1e−11** across two reciprocal lattice vectors — Bloch periodicity, which tests both halves at once and is what pins the background to `|G + k| = 0` rather than to `k == 0` |
| `the_integral_is_alpha_free_at_nonzero_k` | two splits at `k ≠ 0`, magnitudes equal to **1e−9**: a phase that mixed `k` into one half and not the other would leave an `α`-dependence with nowhere to cancel |
| `the_background_belongs_to_the_point_where_g_vanishes` | nonzero at the zone centre (above 1e−6, so the gate is not vacuous), the **same number** at a reciprocal lattice vector to 1e−15, and **exactly 0.0** at `k = (0.3, 0.2, 0.1)` and at `k = 10⁻⁶` |
| `the_two_pairs_and_the_wavevector_transpose` | `I_k(ab, cd) = I_{−k}(cd, ab)` to 1e−13 in both components, with no conjugation — the statement the first draft got wrong |
| `a_wavevector_that_is_not_finite_is_refused` | `EwaldError::Wavevector`, not a matrix of NaNs |

**What this still is not.** One wavevector in, one integral out: there is no mesh, no `D(k)`, no occupation and no summed
energy, so the water comparison at −74.965 901 217 299 Ha — this tree's B3.11c number, not the external one
`tests/basis_offline.rs` gates, which differs in the eighth decimal — remains unclaimable, and every ceiling in B3.17–B3.19
stands exactly where it was. Nor is this the four-index object a Fock build needs — momentum conservation between two
wavevectors is the next rung's arithmetic, and the transpose gate above is about the one-wavevector definition, not about
a Fock matrix. What has changed is that the *reason* for those ceilings is now a fact about a single point of the zone
rather than a property of the method, which is what makes the next rung a mesh instead of a reconciliation.

**B3.21 — home-cell pair-density mesh, geometry landed and the interaction hardened.** The cubic Monkhorst–Pack
geometry produces 1, 8, 27 or 64 uniformly weighted points. The exchange transfer is the difference of the integer grid
coordinates, reduced before it is multiplied by the reciprocal scale: the offsets cancel even on an even mesh, and
self-transfer is exactly zero in bits, which is a gate rather than a remark. `home_cell_pair_kernel` is the one
interface to the two-electron interaction at a transfer and keeps the background separate, so the diagonal-in-transfer
term can be audited without subtracting totals.

The first version of the fixed-density interaction had two arithmetic defects and one shape defect, all of them found by
review rather than by a failing gate, and all three are the kind that stay quiet:

- the direct term was contracted with a **real-only** `Σ_q D(q)`, while the exchange loop kept both components. A mesh
  at nonzero transfer has a complex density, and its sum over the mesh has no reason to be real;
- an `if summed[l][s] != 0.0` guard **skipped** the direct term whenever the real parts cancelled, which turns a
  cancellation into an omission;
- `Ok(None)` reported a density of the wrong length, a destination outside the mesh and a side disagreeing with the
  mesh's scale as "nothing to do" — and the side was compared with an exact float equality. Those are now
  `EwaldError::Mesh`, with a band on the scale that is 1e−12 of it.

The direct term also does not depend on the destination, so it is now `home_cell_direct`, which takes no destination and
is built once per Fock matrix; `home_cell_exchange` carries the transfer. The first version recomputed the direct term
inside a per-destination loop: 64 identical `n⁴` convolutions per Fock build at order 4. `home_cell_interaction` remains
as the composition for a caller that wants one point, and documents that a mesh build should call the halves itself.

| gate | what it proves |
|---|---|
| `mesh_weights_and_inversion` | weights sum to one to **1e−14** at every order, the point set is inversion-symmetric, and self-transfer is **exactly** zero (`== 0.0`) |
| `mesh_background_support_has_one_source_per_destination` | the exchange background's weighted sum over the mesh recovers the Γ background to **1e−14** at orders 1–4, so the support is one source per destination and not a smear |
| `the_one_point_mesh_is_the_k_zero_assembly` | at `order = 1` the interaction equals the Fock contraction of `lattice_eri` — B3.20's `k = 0` entry, a different function on the same kernel — to **1e−12** including the background, with a complex non-symmetric density, and the reference is asserted above 1e−3 so the agreement is not two zeros |
| `the_direct_term_does_not_know_the_destination` | the direct matrix is one matrix; the exchange is asserted non-empty at the first point and to move by above **1e−9** between points |
| `a_mesh_the_density_does_not_match_is_refused` | wrong density length, out-of-range destination and a side 0.1% away from the mesh's scale all return `EwaldError::Mesh` |

This is **not the periodic Hartree–Fock energy**, and the rung is not finished. The home-cell model omits the orbital
images of both pairs and momentum conservation between two independent wavevectors — B3.22 measures exactly what that
omits, and its size is the ceiling on this section. There is no mesh orbital solve, no occupation, and no measured
He/water ladder at two box sizes yet; the fixed-density interaction is what those will be built on.

**B3.22 — the four-index integral, and the day nine sums became two.** The plan on #335 wrote the object as
`Σ_{R,S} e^{ik·R} e^{iq·S} (μ₀ν_R|λ₀σ_S)`: one phase per pair, each pair carrying its own image sum. That formula is wrong,
and the gate that kills it was already in the file. Two relative cells cannot carry the interaction vector's phase, and the
interaction vector is where momentum conservation lives; phase-weighting a whole pair density puts its Fourier transform at
a *single* reciprocal vector, so interacting two of them is not a lattice sum at all but a product of two Bloch densities.

The correct object has three relative cells, not two: `(μk₁νk₂|λk₃σk₄) = Σ_a Σ_d e^{−ik₂·a + ik₄·d}
(μ₀ν_a|λ₀σ_d)`, with the middle cell summed out exactly. That sum is not new arithmetic. `ewald_eri_at(μ, ν_a, λ, σ_d,
side, split, K)` already *is* `Σ_b e^{iK·b} (μ₀ν_a|λ_bσ_{b+d})` — B3.20's function, with the second pair translated by
`b`. So the whole rung is a phase-weighted double sum:

```text
(μk₁νk₂|λk₃σk₄) = Σ_a Σ_d e^{−ik₂·a + ik₄·d} · ewald_eri_at(μ, ν_a, λ, σ_d, side, split, K)
```

which is why `lattice_four` calls B3.20's function nine hundred times at `offsets = 1` and no Ewald code at all. The
home-cell model every rung since B3.16 has built is the single term `a = d = 0`; `α`-freedom is inherited from the terms
instead of re-proved for the sum; and the interaction vector `K = k₁ + k₃ − k₂ − k₄` appears once, in the phase and in
the one function that knows what to do with it.

`lattice_four_real` came first, as the independent route: it loops cells and calls `screened_eri` itself, knowing nothing
of the Ewald split or the phase bookkeeping. It exists to disagree with the composed form if the composition is wrong, and
it is the reason the collapse can be claimed rather than asserted.

| gate | what it proves |
|---|---|
| `the_home_cell_limit_is_the_bloch_integral` | at `offsets = 0` the cell sum is `ewald_eri_at`'s own number — **1e−13** on a cell sum that carries a `p` and a nonzero interaction vector, so the agreement is not a symmetry of `s` functions |
| `the_absolute_and_relative_cell_sums_agree` | the two ways of counting cells (`a, b, d` and `a, c, d`) agree to **1e−12**, which is the statement `c = b + d` and the reason the middle sum can be summed out |
| `each_wavevector_is_periodic` | every wavevector shifts the integral by a reciprocal lattice vector and nothing happens, to **1e−11** — the Bloch phases are the right phases and not merely some phases |
| `the_internal_offsets_are_what_the_home_cell_model_drops` | diffuse primitives in a 2.5-bohr cell: the dropped internal offsets move the real half by a reported number above **1e−8** — the omission measured, not disclaimed |
| `the_offsets_off_are_the_bloch_integral` | in the composed form `offsets = 0` is one call and a zero phase, so all six numbers — real, reciprocal and background, both components — equal `ewald_eri_at`'s exactly, `==` and not a tolerance, at two wavevector sets including Γ |
| `the_real_half_is_the_independent_cell_sum` | the composed real half against the independent cell loop at **1e−12** for both offset bounds: two routes over a shared kernel and nothing else |
| `the_object_is_alpha_free_at_two_wavevectors` | two splits differing in `α`, harmonic count and quadrature order agree to **1e−9** — the phases do not depend on the split, which is the only thing this rung adds to B3.20's argument |
| `the_full_object_moves_with_the_internal_offsets` | the full object, not only its real half, moves by above **1e−8** when the internal offsets are switched on |

The cost is `(2·offsets + 1)⁶` single-transfer integrals — 729 calls at the first offset shell. The first draft of these
gates ran `test (laws)` at 10m40s against a 4m04s baseline, because each of those calls rebuilds its Legendre nodes
(#338); quadrature order 20 where both sides of a comparison share the nodes, and a converged one-bohr cell where
`images = 1` suffices, brought it to 4m40s. What remains is the honest floor of a `(2o+1)⁶` sum over a per-call node
solve, and it is the argument for a cached node table and for offset-pair symmetry in any production version.

This is not an assembly. `FourCentre` is a number: nothing contracts it with a density, no Fock matrix consumes it, and no
orbital is solved. It is not periodic Hartree–Fock, not a Bloch-orbital integral — the four wavevectors are attached to
four pair-density translations, not to four orbitals — and it does not touch the SCF of B3.21. The reciprocal half and the
density contraction are the next rung's arithmetic.

**B3.23 — the spectrum on the mesh, and the day the operator turned out to be complex.** B3.21 gave a gated
interaction; this rung puts its eigenproblem on the mesh. The Fock matrix at a wavevector is

```text
F(k) = h + J − ½ K(k)
```

and the sentence that makes it a rung rather than a resummation is that **only the exchange knows `k`**: the
one-electron matrix `h` and the direct term `J` do not know where the electron is going, so they are the `k = 0` ones
and the wavevector rides entirely in the exchange. The density is held fixed at the closed-shell `k = 0` one, which
makes these bands in a gated operator and not a converged band structure — occupation, damping and the mesh energy
are the next rung, and they reuse both pieces of this one.

The first thing the rung established is that the operator is **Hermitian, not real**. The exchange carries a real-space
sum over lattice vectors `Σ_b e^{iK·b}(…)`, so its imaginary part vanishes only where the summand is even in `b`, and
a basis with a displaced centre is not even. A real solve with the imaginary part dropped would be an approximation
with no gate on its size. The spectrum therefore comes from the real embedding

```text
[[Re F, −Im F], [Im F, Re F]]   under the metric   diag(S, S)
```

which is `solve_generalised` on twice the matrix: the orthonormaliser is block-diagonal because `S` is real, and every
level comes back twice. The doubling is a *measured* number in the run rather than a fact to be assumed, and the gate
that measures it is also the gate that would catch a wrong `−Im` sign, since a mis-signed off-diagonal block leaves the
embedding non-Hermitian and the doubling fails.

`periodic_fock`'s one-electron block was lifted out into `home_one_electron` (`h`, `S`, and the cell's ionic charge) so
that the `k = 0` assembly and the band assembly cannot drift apart — one function, two callers. The `k = 0` gates are
pinned to published energies and not to that function, so they are what proves the lift changed nothing.

| gate | what it proves |
|---|---|
| `the_gamma_levels_are_the_real_solution` | at `order = 1` the mesh has one point and the bands must be the eigenvalues of `periodic_fock`'s matrix under the same orthonormaliser, each twice, to **1e−9**; the level separation is asserted above **1e−3** so the agreement is not two zeros, and the imaginary part at Γ is below **1e−14** |
| `the_exchange_is_complex_off_gamma` | at `k = (0.37, 0, 0)` on a basis with a displaced centre the largest imaginary element is asserted above **1e−4** with a real part above **1e−2**: the reason the solve is Hermitian rather than real, as a number. It fails if a lost phase makes the exchange real again |
| `time_reversal_pairs_the_bands` | `F(k)` and `F(−k)` have the same spectrum to **1e−10** in all four levels: a symmetry of the phases, the transfers and the metric at once, which a dropped or doubled transfer breaks |
| `the_embedding_doubles_every_level` | over an eight-point mesh the largest gap between an embedded level and its pair is below **1e−11**, while the levels themselves are further apart than **1e−3** and the mesh's largest imaginary part is above **1e−4** — so the mesh is genuinely leaving Γ |
| `the_ceilings_are_refusals` | nine shells return `EwaldError::Complex` (the embedding needs `2n ≤ 16`), and a one-slot buffer for an eight-point mesh returns `EwaldError::Levels` |

**What this is not.** Fixed density: nothing here is self-consistent, so there is no occupation of the mesh, no Fermi
level and therefore **no metal** — a single density at every point cannot describe a partly filled band, and the rung
says so instead of hiding it behind a convergence band. It is the home-cell model of B3.21, so it inherits that
ceiling: the orbital images of both pairs and momentum conservation between two independent wavevectors are still
absent, and B3.22's measured offset size is the size of that omission. The embedding halves the usable basis to eight
functions, which is plenty for a cell and not enough for a molecule. And no energy is quoted: a band structure at a
density that has not been converged has levels worth comparing and no total worth publishing.

**B3.24 — the mesh solve, and the two things a loop can fake.** B3.23's bands were drawn in a gated operator at a
density that did not depend on the point. This rung makes the density consistent. One pass is the whole algorithm:

```text
J      = Σ_q w_q D(q)        against the zero-transfer kernel        (no destination, so once per pass)
K_d    = Σ_q w_q D(q)        at transfer k_d − k_q                    (the wavevector, so once per point)
F_d    = h + J − ½K_d        diagonalised by the Hermitian embedding of B3.23
D_d    = 2 Σ_{i<N_e/2} c_i c_i†     the same occupation count at every point
```

then damping and mixing. The energy, the electron count and the stationarity defect are **not carried out of the
loop**: `mesh_report` recomputes all three from whatever density it is handed, and the solve calls it on the density
it returns. That is the same rule `the_loop_reaches_a_stationary_point` holds the molecular loop to, and for the same
reason — a loop that converges against a stale matrix passes its own check.

**The trap this rung had to think about.** The Hermitian embedding returns every level **twice**, so the occupied
orbitals of the wide problem are columns `0, 2, 4, …`, not `0, 1, 2, …`. Taking the first `occupied` columns fills
one level twice, and in any cell with one occupied level the two readings are identical, so no gate written on a
one-orbital cell can see it. The gate that can is a cell with two helium sites and four electrons, where
`tr[(DS)²]` is `2N_e = 8` for two filled levels and **16** for one level holding four electrons.

**And the trap the gate found.** The variation gate — the converged density must not be the same matrix at every
point — failed at `1e-6` and below on its first run, and the cause was the test's basis rather than the solve: with
every function on one centre the exchange's wavevector dependence comes out as a scalar multiplying one fixed matrix,
the orbitals cannot turn, and the converged density really is the same at every point. That is a true statement
about a one-centre cell and a useless test of a mesh, so the second centre is displaced — and there the exchange is
complex off Γ, as B3.23 measured, so `D(−k) = D(k)*` puts the difference in the imaginary part by construction.

| gate | what it proves |
|---|---|
| `the_single_point_mesh_is_the_zero_wavevector_solve` | at `order = 1` the mesh loop lands on `periodic_scf`'s fixed point — DIIS, molecular mixing, a real eigensolver, one point — to **1e−8** on the energy, with the energy asserted above `1e−2` first so the agreement is not two zeros, and `tr[DS] = 2` to **1e−10** |
| `the_eight_point_mesh_is_not_the_zone_centre` | the eight-point energy differs from the zone-centre energy by more than **1e−6**, and the gap is printed: a mesh that reproduces Γ is a mesh that is not carrying the wavevector |
| `the_converged_density_is_stationary_and_point_dependent` | `mesh_report` on the **returned** density agrees with the loop's own report to **1e−15** and is stationary below **1e−8**; and the density's largest difference between point 0 and the rest is above **1e−6**, so the matrices are not one matrix eight times |
| `two_sites_occupy_two_levels` | two helium sites, four electrons: two occupied levels, `tr[DS] = 4` to **1e−10**, and `tr[(DS)²] = 8` to **1e−8** — the occupancy gate that a one-level cell cannot provide |
| `the_ceilings_are_refusals` | three electrons, three orbitals in two shells, a one-matrix slice for an eight-point mesh, and nine shells each return the error that names them |

**Ceilings, as refusals and as fields.** One occupation for the whole mesh: every point fills `N_e/2` levels, so no
band can be partly filled and this cell cannot be described as a metal — a `k`-dependent occupation is a different
solve, not a flag. The home-cell model of B3.21 is inherited whole, so the missing orbital images and the missing
momentum conservation between two independent wavevectors are the size B3.22 measured. Eight functions, because the
embedding doubles the matrix. `charge_term` is reported and never folded into the energy, exactly as at one point.
And there is no molecular limit claim: a cell converged at one side has a number, and comparing it with an atom needs
a ladder of sides, which this rung does not run.

The four gates cost about a minute of `test (laws)`. The first version of them cost five, because the occupation gate
ran on an eight-point mesh and the tests' split used the production quadrature order: a pass is a thousand
`ewald_eri_at` calls, and each one rebuilds its Legendre nodes (#338). Moving the occupation gate to Γ and dropping
the tests' order to eight is what the difference was.

**B3.25 — the two ladders, and a prediction the gate refuted.** B3.24 produces one number for one cell on one
mesh, and a number alone cannot say whether it is converged. This model has two independent axes: the `k`-mesh, which
is a quadrature of the zone, and the box, which is a physical change of the cell. The rung ran both — orders 1, 2, 3
at a fixed side, and sides 3, 4, 5 bohr at a fixed mesh — and then asserted a comparison between them.

The comparison was wrong, and that is the rung's result. The claim on #330 was that the box step between consecutive
sides would be the *larger* error, on the reasoning that a box is a physical change and a mesh is a quadrature. The
gate printed both numbers and rejected it: between orders two and three the mesh moves this cell's energy by more
than sides four to five do. So for a later rung that wants one number worth quoting, **the mesh is the thing to
refine first**, and the section says that instead of what was planned. Writing the comparison as an assertion rather
than as a remark is what made it possible for the plan to be the thing that failed.

The second gate is about the *number* rather than the trend. Two splits derived from B3.14's rule at `α = 1.0` and
`α = 0.8` differ in every count — reciprocal shells, real-space images, quadrature order — and the converged mesh
energy has to agree, because `α` is a way of writing one sum and not a property of the cell. It is the gate that
would catch a background term in the wrong place, a missing `κZS`, or the `charge_term` folded into the energy: each
of those leaves an `α`-dependence with nothing to cancel it.

| gate | what it proves |
|---|---|
| `the_mesh_step_is_the_larger_error` | three mesh orders at a fixed side and three sides at a fixed mesh all settle (`converged`, stationary below **1e−8**, `tr[DS] = 2` to **1e−10**); every consecutive `k` step and every pair of sides differs by more than **1e−8**, so neither axis is inert; and the mesh step between orders two and three is **larger** than the box step between sides four and five — the assertion this rung planned the other way round |
| `the_converged_energy_does_not_depend_on_the_split` | the two derived splits differ in images, harmonics and order (asserted first, so the comparison is not two identical runs), the energy is above `1e−2` in magnitude, and the two agree to **1e−6** |

Every rung of a ladder uses one `s` shell, and that is not a shortcut: with one shell the density is fixed by `S`
alone, so the self-consistent part settles in a single pass and the numbers carry no mixing history. A density that
actually moves is B3.24's gate, and this rung does not repeat it. The two ladders run on the tests' cheap split —
what they measure is a comparison between rungs, not the convergence of a lattice sum — and only the `α` gate uses
the derived split, because that gate is about the split. The difference is not cosmetic: the first version of these
two gates ran everything on derived splits and added six and a half minutes to `test (laws)`, because a derived
`α = 1.0` is eleven reciprocal shells, three images and the full forty-node quadrature against the cheap split's two,
one and eight, and a pass at mesh order three is 729 calls.

**Ceilings, unchanged and not lifted by a ladder.** One occupation for every point, so no partly filled band and no
metal. The home-cell model of B3.21, whose omission B3.22 measured. Eight functions, because the Hermitian embedding
doubles the matrix. No molecular limit: a box ladder is what such a limit would eventually need, and this rung is the
ladder rather than the limit — three sides converging towards a value is evidence about the model, and a measured
lattice constant would need the momentum-conserving term that B3.22 priced.

**B3.26 — the mesh error does not close at a power-law rate.** B3.25 measured that the `k`-mesh is the tighter
constraint on this cell's energy, so the question is not whether to refine it but whether refining it converges, and
how fast. The plan was the standard estimator: three mesh orders, one exponent in `E(n) = E∞ + A n^{−p}`, and an
extrapolated limit quoted with a bar.

The gate refuted the model. Orders 2, 3 and 4 at one box settle, are distinct, and the step from three to four *is*
smaller than the step from two to three — the quadrature converges. What fails is the rate: the ratio of the two steps
is at or below

```text
(4^{−p} − 3^{−p}) / (3^{−p} − 2^{−p})  →  ln(4/3)/ln(3/2) ≈ 0.7095   as p → 0⁺
```

which is the smallest value that family takes for any `p ≥ 0`. A factor below the floor admits no exponent at all, so
the estimator has no root and the section quotes no limit. That is the whole finding: a Richardson extrapolation built
from three differences that do not close algebraically would be a number with a reach nobody had measured.

Three points cannot say *why*. Two causes land below the same floor — oscillation across Monkhorst–Pack's even/odd
split (odd orders contain Γ, even orders are shifted by half a grid spacing) and a decay genuinely faster than
algebraic, which is what a quadrature on an analytic integrand does — and the rung says so instead of choosing.
Separating them needs either a fifth mesh order, which would also need a larger stack buffer than `MAX_MESH_POINTS` allows,
or a hierarchy with a controllable shift, which `MonkhorstPack` does not offer: it builds orders one to four and
chooses the shift by parity.

| gate | what it proves |
|---|---|
| `the_mesh_ladder_closes_faster_than_a_power_law` | orders 2, 3, 4 settle (`converged`, stationary below **1e−8**, `tr[DS] = 2` to **1e−10**), are pairwise distinct above **1e−8**, the finest step is smaller than the coarse one, and their ratio is at or below **0.7095** — the assertion that kills the algebraic fit, paired with the one that says the estimator returns nothing where it cannot fit |

This is the second consecutive rung whose prediction the gate overturned — B3.25 expected the box to be the larger
error and it was the mesh, this one expected a rate and there is none — and in both cases what made the *plan* the
thing that failed was writing the expectation as an assertion with a printed number rather than as a remark in a
paragraph. The ladder's own conclusion is unchanged in direction and sharper in content: the mesh is the axis to
refine, the reason to stop refining at order four is that the error is already below the algebraic floor rather than
that it is small, and quoting a converged number with a bar now needs a different tool than Richardson.

**B3.27 — the occupation is a Fermi function, and the ceiling that said "no metal" is retired.** Every rung from
B3.23 to B3.26 filled the lowest `N_e/2` levels at every point of the mesh, and every one of them restated the same
ceiling in the same words: one occupation for every point, so no partly filled band and no metal. That ceiling was not
a property of the model, it was a property of the rule, and the rule is a small thing to replace.

The rung replaces it with a Fermi–Dirac filling of the same spectrum: level `ε` holds

```text
f(ε) = 1 / (1 + exp((ε − μ)/σ))
```

with a single chemical potential `μ` for the whole mesh, solved by bisection on `Σ_d w_d Σ_o 2 f_o = N_e` — two
electrons per state, because the Hermitian embedding still returns every level twice and the distinct spectrum is the
even columns. The fixed occupation is untouched: `mesh_scf` keeps its eight arguments and its exact B3.24 behaviour and
now calls one shared loop with `σ = 0`, and the smeared entry point is additive — `mesh_scf_smeared` with a ninth
argument, the width. A width that is zero, negative or infinite is refused by name (`EwaldError::Width`), which is the
gate that says the additive entry point cannot be used to smuggle in the old rule.

The pass had to be rebuilt to do this, and the first two attempts failed inside a gate rather than in a design review.

The first attempt solved `μ` from each pass's spectrum and used it in the *next* pass. The density chases the
spectrum, the potential chases the density, and the pair rings for longer than any budget a test can afford. The pass
is now two phases: phase one collects every point's Fock matrix, its distinct spectrum and the coefficients of each
level; `μ` is solved exactly from that whole spectrum; phase two builds the densities from those fillings. A pass still
costs one Fock build per point, because the coefficients are kept rather than the matrices rebuilt — 131 KB of stack
for sixty-four points and eight functions.

The second attempt bracketed the bisection the wrong way round, and the way it failed is the interesting part. The
count of electrons **increases** with the potential; the bracket treated the low end as the full side, so it had no
invariant to maintain and converged to the end it was handed, which was the empty one. Every filling came out zero, the
density came out zero, a zero density is trivially stationary, and an energy that does not move is an energy that has
converged. The loop therefore reported `converged` **in two passes with no electrons in the cell at all** — and the
single-point energy was the nuclear repulsion, a finite and entirely plausible number. This is the third rung running
where the thing that failed was the rung's own expectation, and here it failed the way this ladder keeps failing: a
loop that settles is not a loop that settles *somewhere*.

What caught it was the electron count, before any physics: `|tr[DS] − N_e| < 1e−6` on the returned density. Finding it
took a mechanism rather than a reading, because a CI annotation carries a line number and never a printed value and
the job log lives on a host this sandbox cannot reach. So the gate temporarily bucketed `(count error, distance from a
closed shell)` in one test and `(count error, stationarity defect)` in the other as sixteen `panic!` arms on sixteen
lines, one bucket per line: the reported line named the bucket. Both tests landed on the same bucket — count off by
more than one and a half, every filling within `1e−9` of an integer — which is a saturated, empty cell and nothing
else. The ladder was removed in the next commit; it is diagnosis, not a gate.

| gate | what it proves |
|---|---|
| `a_width_that_matters_fills_more_than_one_level` | the fixed-occupation loop settles on this cell first (**converged**, and its own assertion, so the comparison has a reference); then `σ = 2` hartree: the energy is finite, `tr[DS] = 2` to **1e−6** and then to **1e−8**, the returned density is stationary below **1e−8**, some filling is more than **0.05** from a closed shell, the chemical potential is finite, and the smeared energy differs from the fixed occupation's by more than **1e−6** — a smearing that changed nothing would satisfy the electron count alone |
| `a_width_below_the_gap_returns_the_closed_shell` | the same reference, then `σ = 1e−6` hartree: every filling is within **1e−9** of 0 or 1, `tr[DS] = 2` to **1e−10**, the density is stationary below **1e−8**, and the energy agrees with the fixed occupation's to **1e−8** |
| `a_width_that_is_not_a_width_is_refused` | widths `0.0`, `−0.1` and `∞` are refused as `EwaldError::Width` carrying the width back, so the refusal is by name and not by accident |

The second gate is the one that makes the first meaningful, and it is the honest way to state this rung without
external data. There is no measured Fermi surface in this repository and none is quoted: what the gate says is that the
smeared energy has the right *limit*, and the limit is B3.24's answer to 1e−8 on the same cell and the same split. The
band `1e−8` is not a physical accuracy claim, it is what the difference between one route and another comes to when
the occupations are saturated.

Two things this rung deliberately does not do, both stated because a partly filled band invites both.

There is **no Mermin free energy**: the loop minimises `Σ_d w_d ½tr[P_d(h + F_d)] + nuclear` and not `E − σS`, so the
energies at two different widths are not two values of one functional and are not comparable with each other. That is
why the first gate asserts only that the two *differ* and why the section quotes no energy at any width. Adding the
`−σS` term is what would make a width a physical temperature rather than a numerical convenience, and it is the next
question this rung raises rather than answers.

And there is **no Fermi surface measurement**: `fractional` is reported, which is the largest distance of any filling
from an integer, and a Fermi surface needs a momentum-resolved occupation and a mesh fine enough to resolve a crossing
— which B3.26 measured to be the axis this model has the least of.

**Ceilings, after this rung.** Retired: one occupation for every point, so no partly filled band and no metal — a
partly filled band is now representable and gated. Unchanged: the home-cell model of B3.21, whose omission B3.22
measured and whose repair needs the momentum-conserving term of B3.22's price; eight functions, because the embedding
doubles the matrix; and no molecular limit, for the reason B3.25–B3.26 gave. The new ceiling that replaces the old one
is sharper and is not about occupations at all: this model can now hold a fraction of an electron in a level, but it
cannot yet say what temperature that fraction is, because the entropy term is the one piece of the finite-temperature
functional that is missing.

**B3.28 — the loop was already minimising a free energy.** B3.27 gave the occupations a width and then refused to
say what the width was, and the refusal was the honest half of a bigger observation: the loop it built had, since that
commit, been solving the stationarity conditions of

```text
F = E − σS,     S = −Σ_d w_d Σ_o 2 [f_o ln f_o + (1 − f_o) ln(1 − f_o)]
```

and not of `E`. Occupations from the Fermi function at a solved potential, orbitals from the Fock eigenvectors, one
potential for the mesh: that is the Mermin functional's first-order conditions, term for term. So this rung does not
change the loop at all — it reports the two numbers that make the observation checkable, `MeshScf::entropy` and
`MeshScf::free_energy`, and then gates them as a thermodynamic potential rather than as a subtraction.

Three details are the whole implementation. The factor of two is the same factor of two as the electron count: the
embedding returns every level twice and each state holds two electrons, so a level's entropy is `2` times the
one-electron bracket. A filling of exactly 0 or 1 contributes nothing, `0 ln 0` being zero by the limit, so a cell that
saturates has zero entropy and not a tiny one. And both numbers are the **returned** density's, following the rule
B3.24 set for the energy: the fills are re-solved from that density's spectrum rather than carried out of the last
pass, which costs one extra Fock build and diagonalisation per point, and only when the width is not zero.

| gate | what it proves |
|---|---|
| `the_entropy_is_the_slope_of_the_free_energy` | at `σ = 1.9`, `2.0` and `2.1` hartree every solve settles; the entropy at `σ = 2` is above **1e−3** and below the **4 ln 2** a one-point two-level cell can hold; the free energy sits strictly below the energy; it rises as the width falls, compared between the two outer widths so that the assertion does not rest on the size of the smeared energy's difference from the closed shell; and the secant `(F(2.1) − F(1.9))/0.2` is minus the entropy at `σ = 2` to **1e−2** — the Gibbs–Helmholtz relation `dF/dσ = −S`. The fixed occupation is checked in the same test and **exactly**: `entropy == 0` and `free_energy == energy`, because a term that did not vanish at zero temperature would be a term with the wrong sign somewhere |

The gate is written this way because the alternative is worthless. Any number computed as `energy − σ·entropy` passes
every arithmetic check on itself; the only assertions that can fail are the ones about how the three numbers move
together. A slope is the cheapest of those, and it is a strong one: a free energy with the wrong sign, a missing factor
of two, or an entropy taken from the wrong pass all move the slope away from `−S` at the middle width, where the signal
is largest — at `σ = 2` this cell's entropy is of order one hartree and the secant is measurable to three digits.

What the gate does not say is that the loop found the *global* minimum of the functional. Nothing here searches: the
loop's fixed point is a stationary point, as it was for `E` before B3.27, and a Mermin functional has as many stationary
points as its zero-temperature ancestor had. The claim is narrower and stated in the field's own documentation — the
reported functional is the one the loop's conditions belong to.

The width is now a temperature in the functional, and the section does not convert it to kelvin. A conversion is one
defined constant away, but the constant is not in this tree and a number in this document is a number that is checked;
quoting `σ = 2` hartree as a temperature would put an ungated figure in a gated table. What can be said without one is
that the width enters exactly as `k_B T` enters the Fermi–Dirac distribution, that the entropy term vanishes at
`σ = 0` as the gate asserts, and that the model's Hamiltonian is unchanged by it — this is a Mermin functional on a
fixed basis, not a finite-temperature density functional with thermally excited nuclei.

**Ceilings, after this rung.** Retired: the one B3.27 raised, which was that the model could hold a fraction of an
electron in a level but could not say what temperature the fraction was. Retired earlier, same section: one occupation
for every point, so no partly filled band. Unchanged and now the whole list: the home-cell model of B3.21, whose
omission B3.22 measured and whose repair needs the momentum-conserving term B3.22 priced; eight functions, because the
embedding doubles the matrix; and no molecular limit, for the reason B3.25–B3.26 gave. The ladder's next rung is now
the first one whose subject is not an occupation rule at all — the occupations are done, the spectrum is not, and the
term missing from the spectrum is the one B3.22 measured the size of.

**B3.29 — the invariant under the matrix, and a transfer convention nobody has tested.** The rung planned as the
momentum-conserving term turned out to need one thing first: `lattice_four` is primitive-level and the Fock build is
shell-level, so the assembly needs a contraction wrapper that does not exist — and before that wrapper is written, two
invariants it must preserve had never been asserted. This rung lands those and records one thing it found while
looking.

The first gate is **Hermiticity**. `complex_eigen` diagonalises the home-cell matrix through a Hermitian embedding, and
every spectrum this ladder has quoted — every band, every doubling, every stationarity defect — rests on that being
legitimate. Nothing said the matrix was Hermitian. A dropped conjugate, a transposed contraction of the density, or a
background term taken from the wrong pair all give a matrix that every gate above this one accepts, because those gates
ask about levels and energies and an asymmetric matrix still has both.

The gate splits the claim by density, and the split is the honest part. The **direct** half is asserted for a complex
Hermitian density to `1e−12`: at zero transfer the integrals are real and symmetric, so a complex density exercises the
contraction and nothing else. The **exchange** half is asserted for a **real symmetric** density to `1e−10`: every
transfer is non-zero, so the kernel is complex and the assertion is about the arrangement of the four indices. The
complex-density exchange is deliberately *not* asserted, and §B3.30's first job is the reason — its transfer convention
has to be settled before a tight band on it would mean anything.

The second gate puts a convention in code rather than in a comment: a density with one non-zero entry at one source
point, and the single term the exchange loop is supposed to contribute reassembled by hand — which kernel, at which
transfer, with which factor of `−½` — compared to `1e−12`, background half included because the background is contracted
without the conjugation the regular half is given. The doc comment above `home_cell_exchange` had named a gate that
was never written; it now names the two that are.

| gate | what it proves |
|---|---|
| `the_home_cell_matrix_is_hermitian` | the direct half is Hermitian to **1e−12** for a complex Hermitian density (and is asserted non-vacuous first), the exchange half is Hermitian to **1e−10** for a real symmetric density at all eight points of a mesh with every transfer non-zero, and the exchange's largest imaginary entry is above **1e−6** so that the comparison is not real matrices agreeing with themselves |
| `the_exchange_is_the_kernel_at_the_transfer_to_its_source` | one non-zero density entry at one source point, and the loop's single contributing term reassembled by hand to **1e−12** in both the regular and the background halves — the term asserted above **1e−9** first, so that the agreement is on something |
| `the_transfer_convention_is_a_gauge_choice` | an inversion-symmetric density gives the same exchange whether the sum is taken against `D` or against `D` mirrored through the mesh, to **1e−12** — the blindness, and the reason the question has survived nine rungs; a complex density that is *not* inversion-symmetric moves the two by more than **1e−6**, reported, so the transfer is carrying the phases and not standing in for them |

**What the second gate did not settle, and the number it left open.** The exchange passes `destination − source` to the
kernel as the interaction vector. B3.22's derivation says the interaction vector of the four-index object is
`K = k₁ + k₃ − k₂ − k₄`; for an exchange term whose four orbital wavevectors are `(k, k′, k, k′)` that is `2(k − k′)`.
So the code is one of two things: either its four wavevectors are not in B3.22's slots, in which case the number is
right and the naming is not, or it passes half the interaction vector and every non-Γ exchange number in this ladder
carries that error. Nothing above this rung can tell the two apart. The one-point gates have every transfer zero, so
they cannot see a factor of two on a vanishing quantity, and the mesh gate
`the_direct_term_does_not_know_the_destination` asserts only that the exchange *moves* between points — which a factor
of two preserves.

**The gauge, read off the derivation rather than guessed.** `lattice_four.rs`'s own module documentation writes the
exact object as

```text
(μk₁νk₂|λk₃σk₄) = Σ_a Σ_d e^{−ik₂·a + ik₄·d} · ewald_eri_at(μ, ν_a, λ, σ_d, side, split, K),   k₁ + k₂ = k₃ + k₄ = K
```

so the **pair** carries the sum of its two wavevectors and the difference lives in the internal-offset phases. The
home-cell model is the single term `a = d = 0`: with the phases gone there is nothing left to fix `K`, and the transfer
the code passes is then a *choice*, not a consequence. Because the mesh is closed under inversion, summing
`destination − source` against a density `D` is the same arithmetic as summing it against `D` composed with the
inversion — the second is the first with `q` renamed — so the two conventions agree bit for bit whenever the density is
inversion-symmetric and disagree otherwise.

That is exactly why no gate has ever seen it. The one-point gates have every transfer zero; B3.24–B3.28 run on
densities that are inversion-symmetric; and the one place in the tree that is not, B3.23's complex bands, asks about
levels and never about the exchange's arrangement. The third gate below measures both halves of that statement — the
blindness at `1e−12`, and the size of what it hides on a complex density — and reports the second as a number. It still
does not say which convention is right, because that needs the phases, and the phases are the term this model drops.

**Ceilings, after this rung.** Unchanged: the home-cell model of B3.21 (the dropped relative-cell offsets, measured
above `1e−8` by B3.22), eight functions, no molecular limit. Added, and new in kind — it is the first ceiling in this
ladder that is about the model's *bookkeeping* rather than its physics: **the exchange's transfer convention is stated
and not derived**. The next rung costs what B3.22 cost, in a new place: a shell-level contraction wrapper over
`lattice_four`, `(2·offsets + 1)⁶` primitive integrals per four-index term per mesh-point pair, so an eight-point mesh
with one offset shell is `64 × 729` primitive calls a pass against today's `8 × 16` — the reason the wrapper lands with
a collapse gate on a one-shell, one-offset cell before any energy is quoted.

**B3.30 — the two layers meet, and the meeting is an equality rather than a tolerance.** B3.22's four-index object
is primitive-level, because its gates are about cells and phases and an `s` primitive keeps those cheap; a Fock matrix
is shell-level, because it is indexed by basis functions. An assembly needs the two to meet, and where they meet is the
only place in this rung that could be got wrong quietly: a wrapper that contracts over primitives in a different order,
or that renormalises a translated contraction, is a *second implementation* of B3.22's object and would agree with it
only to whatever tolerance the gate happened to use.

So the contract is exactness. `lattice_four_shells` is the same four nested primitive sums
`home_cell_pair_kernel` does over `ewald_eri_at`, with `lattice_four` in place of the primitive call. At
`offsets = 0` the phase is `e^0 = 1`, `times` against `(1, 0)` is exact, the primitive loops run in the same order and
every term is the same call — so the wrapper must reproduce `home_cell_pair_kernel` **to the last bit** on all five
numbers, and the gate asserts `==` rather than a band. The two nonzero wavevectors are passed deliberately: at zero
offsets they multiply a zero cell index and cannot matter, which is the statement that the collapse is a collapse and
not an approximation.

| gate | what it proves |
|---|---|
| `the_shell_wrapper_is_the_home_cell_kernel_at_zero_offsets` | two-primitive shells on four different centres, `offsets = 0`, both wavevectors nonzero and the interaction vector nonzero: the real half, the reciprocal half and the background all **`==`** the home-cell kernel's own numbers, the object asserted above **1e−6** first so the equality is on something. A wrapper that disagreed here would be a reimplementation, and the next two rungs would be measuring it instead of B3.22's object |
| `the_internal_offsets_move_the_shell_object` | one offset shell at a two-point mesh's own wavevector, one primitive per shell, the two wavevectors passed apart as `K = k₁ + k₂` requires: the internal cells move the real half by a reported number above **1e−8** — B3.22's measurement at the primitive level, repeated one layer up through the function the assembly will call |

**What this rung does not do**, and the order is deliberate. It does not touch an assembly, so no converged energy
moves and nothing in B3.24–B3.29b changes. It does not decide the gauge question either, and it is built so that it
does not have to: the wrapper takes `k₂`, `k₄` and the interaction vector as three separate arguments and applies no
convention of its own, which turns the question §B3.29b recorded into a call-site decision. The exchange's transfer is
now something a caller passes, not something a loop folds in.

**Cost, and the two steps left.** One offset shell is `729` `ewald_eri_at` calls per four-index term, and the assembly
that consumes it is `O(points²)` per pass — an eight-point mesh at one offset shell is `64 × 729` calls against today's
`8 × 16`, which is why the two remaining steps are a single term and a measurement before any energy. Step three
computes one exchange term at a non-zero transfer both ways, with the phases in, and reports both numbers; step four
assembles. Issue #352 carries the sequence, and the exchange's convention is the only open question in the ladder that
is not about the model's physics but about its bookkeeping — which is why it is written down twice, in §B3.29b and
there.

**Ceilings, after this rung.** Unchanged: the home-cell model of B3.21, eight functions, no molecular limit. Still open:
the exchange's transfer convention (stated, argued to be invisible to every existing gate, and now a parameter). The
next rung either closes that or records why the phases do not close it — and for the first time in six rungs, the
expected outcome is a *number going up* rather than a prediction going down: the whole point of the cells is that the
home-cell energy is not the exact one.

**B3.31 — one exchange term with the cells in, and a number that is not the number anyone expected.** Issue #352's
third step: the phases are applied to a real exchange term rather than to an isolated integral, and the interaction
vector is an argument of that term instead of a constant inside a loop. `exchange_term` is one term of the contraction
written with B3.22's object — the source's wavevector in both internal-offset phases, `offsets` a parameter, and a flag
that selects `k₁ + k₂` (what the derivation says) or `destination − source` (what the home-cell loop has always
passed).

The first gate is the anchor, and it is what makes the second gate a measurement rather than a comparison of two
guesses. At `Γ` every wavevector is zero, so every phase is one and every interaction vector is zero, and the exact
term must be the home-cell loop's term **to the last bit** — the same `−½`, the same complex product, the background
included — and the two conventions must be the *same number*, asserted `==`. That is B3.24's one-point collapse one
term at a time.

| gate | what it proves |
|---|---|
| `the_exchange_term_is_the_home_cell_term_at_gamma` | at `Γ`, with four two-primitive shells on four centres, `offsets = 0` and a complex density: the exact term equals the home-cell loop's term `==` on both components, the term asserted above **1e−6** first, and the two conventions give the same number `==` — the anchor for everything the phases do |
| `the_two_conventions_differ_away_from_gamma` | at `source = (0.3,0,0)`, `destination = (0,0.3,0)`, `offsets = 0` and `1`: the two interaction vectors give terms **0.16–0.20** apart, and one shell of cells moves the pair-sum term by **3.2–4.0** — both held as intervals, and their ratio **12–30**, which is the number the block is about |

**The measurement, and what it overturns.** The rung went in expecting two effects of comparable size — the guess the
first version of that gate asserted, and which failed: the upper bound was set at `1e−2` and the term is larger than
that. Because a panicking assertion's message does not survive into a check-run annotation, the magnitudes were then
bracketed by a temporary ladder of tests whose *names are their bounds*, so that the set of failures in one run reports
a decade, and a second run at quarter-decades reported the intervals above. The ladder was removed in the commit after
the one that added it; what it found is the rung's result.

It found the opposite of the guess. The two conventions differ by about **0.18**; one shell of cells moves the same
term by about **3.5**. The truncation is not a correction of the convention's size — it is roughly **twenty times**
larger. Three consequences, in the order they matter:

1. **The home-cell model's error is not small at these parameters.** Whether the cell sum has converged after one shell
   is not something this rung may assume, and it is the next question in the ladder rather than a footnote to this one.
   A block that reported the exact exchange while its shell sum was unconverged would be reporting a truncation error
   with a physics calculation attached.
2. **The transfer convention cannot be settled by an energy measurement yet, for the opposite reason to the one
   expected.** Not because the two effects are entangled in size, but because the convention's effect is a five-per-cent
   contribution on top of a much larger one: a converged number would have to have the cells right *first*, and then
   the convention is a small, separately measurable increment.
3. **The ladder's order changes.** The next rung is not "run the assembly four ways and report four numbers"; it is
   "converge the cell sum, and only then vary the interaction vector once."

**Cost, recorded because the next rung has to pay it.** A mesh assembly with the cells in is
`points × points × shells⁴ × (2·offsets+1)⁶` `ewald_eri_at` calls per pass: an eight-point mesh, two shells and one
offset shell is `8 × 8 × 16 × 729 ≈ 7.5e5` calls against the home-cell loop's `8 × 16 = 128`. And `screened_eri`
rebuilds its Gauss–Legendre nodes on **every** call (#338), which is why the two quantitative tests above, at order 8
and one primitive per shell, already take minutes. #338 is on the critical path of the exact exchange, not merely on its
schedule.

**Ceilings, after this rung.** Unchanged in the model: the home-cell assembly of B3.21 is still what every converged
number in B3.24–B3.30 uses, eight functions, no molecular limit. Sharpened: the home-cell truncation is now a measured
quantity rather than an assumption, and it is large at this cell's parameters — so "the home-cell model is the exact
model" is a statement the ladder can no longer make without a convergence study behind it. And added: the exchange's
transfer convention is a small effect relative to that truncation, which makes it *later* in the ladder, not earlier.

**B3.32 — the truncation has two halves, and only one of them is the overlap.** B3.31 left the obvious question: is
the cell sum's correction — twenty times the transfer convention — the physics of a diffuse function in a small cell,
or a defect? This rung does not settle that either, but it takes the correction apart, and the split changes how the
home-cell model may be argued for.

The object `lattice_four_shells` returns already separates the real-space sum (short-ranged, `erfc(β r)/r`) from the
reciprocal sum (long-ranged, weights at `|G + K|`). The correction is the difference between `offsets = 1` and
`offsets = 0` in each half, at two exponents:

| exponent | real half | reciprocal half |
|---|---|---|
| `α = 0.8` | 0.1 – 1 | 0.1 – 1 |
| `α = 8.0` (nearest image overlap `e^{−25}`) | 1e−6 – 1e−5 | **1e−4 – 1e−3** |

The real half is the overlap, and it collapses by five decades when the functions stop touching their images. The
reciprocal half also falls — the primitive's Fourier weight shrinks with `α` — but far more slowly, and at `α = 8` it is
**fifty times** the real half. So at any basis a calculation would actually use, the home cell's error is
**long-ranged**: the part that looks like a nearest-image overlap is the smaller part, and it is the part that goes away
first.

The gates that hold this are also the record of a wrong guess. The rung first asserted the expected thing — that at
`α = 8` one shell would move the term by less than `1e−6` — and that gate **failed**. The decomposition above came from a
temporary ladder of tests two exponents wide and six decades deep, whose names are their bounds; it was removed in the
following commit, and the two gates now hold the measured brackets instead. This is the second time in two rungs that
the ladder's expectation was wrong in the direction of its own model being better than it is, and both times the fix
was to measure before writing the sentence.

**What this does to the model's standing.** §B3.21's home cell was justified as "the interaction of one cell with
itself, the images being far". That justification survives only for the real-space half. For the reciprocal half it is
not available: the reciprocal sum's convergence is set by the wavevector and the cell size, not by the basis's reach, so
"tight functions make the images irrelevant" is a sentence the ladder can no longer write. What replaces it is a
measured error, per exponent, with the split above — a ceiling rather than a derivation.

**Ceilings, after this rung.** Unchanged in the model, and unchanged in every converged number of §B3.24–B3.31, which
still use the home cell. Sharpened twice over: the truncation is large at the exponents the ladder tests with (B3.31),
and it is dominated by the half that tightening the basis does not remove (this rung). What the ladder still cannot say
is whether the cell sum, run far enough, converges to something finite at these parameters — the `(2·offsets+1)⁶` cost
is what stops it, and #338's node cache is what would stop the cost.

**B3.33 — the truncation is the cell, and the ladder's periodic tests live in the worst cell there is.** B3.31 and
B3.32 measured the home cell's truncation and guessed twice about what controls it — first that the two effects were
comparable, then that it was a long-ranged leftover of the reciprocal half that a tighter basis would not remove. This
rung measures it against all three axes at once, and the answer is simpler and worse.

Relative correction — one shell of cells over the home term, same four centres, same wavevectors:

| primitives | `side = 1` | `side = 1.5` | `side = 2.5` | `side = 4` | `side = 8` |
|---|---|---|---|---|---|
| `α = 0.8` (diffuse) | **1.7e2** | 3.8e1 | 1.7 | 2.0e−2 | 1.7e−11 |
| `α = 2.5` | 2.4e1 | — | — | — | — |
| `α = 12` (tight) | **2.2** | — | 5.5e−10 | 0 | — |

Two things fall out, and both are gates.

1. **The split's `β` does not enter.** At `side = 1` and `α = 0.8` the correction is `9.33e3` at `β = 1`, `9.48e3` at
   `β = 4` and `9.47e3` at `β = 8` — the same to within two per cent. That is Ewald's split-invariance showing through:
   the real and reciprocal halves rebalance exactly as `β` moves, so the error is a truncation of the *lattice sum*, not
   an artifact of the screening. No choice of split can hide it, and the exact object is split-independent — which is
   worth having as a gate in its own right.
2. **No basis rescues a small cell.** Even `α = 12`, whose function is a quarter of a bohr wide, reports a correction
   *twice* the term in a one-bohr cell. The home cell is legitimate where `cell ≫ function`, and there is no exponent
   that makes it legitimate in the cell the ladder has been using.

**The ceiling this adds.** A one-bohr cell with diffuse functions is a regime where the images are not far and
contribute a hundred times as much as the home cell does — and a cell of that size appears in the ladder's earlier
single-integral gates, which are statements about the lattice sum and include the images by construction rather than
truncating them. **An earlier version of this paragraph said the same of the home-cell exchange gates of §B3.21–B3.30;
that was wrong, and §B3.37 is the audit that corrects it:** those gates run at `side = 4.0`, where the pair basis they
use carries a fifth of a per cent and four per cent. The model's justification is a *measured condition* — `cell` large
compared with the functions it holds — rather than a sentence, and the numbers of §B3.24–B3.30 carry it as a stated
error of that size, not as an unstated assumption.

**What remains open.** The size of the error at a cell the assembly would actually use, at the exponents that assembly
would actually have: the table above is one geometry, one wavevector triple, four exponents and five cells, and the
crossing point (where the correction falls below a per cent) sits between `side = 2.5` and `side = 4` for a diffuse
function. Locating that crossing at the assembly's own parameters is the next rung, and it is cheap now that the
measurement path exists.

**Method, worth recording.** The numbers above were read from a single failing CI job: PR #354 landed this session, and
with it a Rust panic's message survives into the check-run annotation. Before that, a magnitude had to be recovered from
which *tests* failed; §B3.31 and §B3.32 both did that with ladders of tests whose names were their bounds. The ladder is
no longer needed for a single quantity, only for a set, and the two rungs that paid for it are the reason the technique
is documented rather than assumed.

**B3.34 — where the cell stops being the problem.** B3.33 established that the home cell's truncation is a property of
the cell rather than of the split or the basis, and left the operational question: how large must a cell be for the
home-cell model to be a per-cent approximation? This rung answers it by bracketing the one-per-cent crossing at three
exponents, the same four centres and wavevectors throughout.

| primitives | relative correction at the bracket | crossing |
|---|---|---|
| `α = 0.8` (diffuse) | `2.0e−2` at 4.0 bohr, `3.2e−3` at 4.5 | **4.0 – 4.5 bohr** |
| `α = 2.5` | `1.7e−2` at 2.5, `7.8e−4` at 3.0 | **2.5 – 3.0 bohr** |
| `α = 12` (tight) | `2.6e−2` at 1.5, `5.5e−10` at 2.5 | **1.5 – 2.5 bohr** |

The tail beyond the crossing keeps falling fast — `4.2e−4` at five bohr, `3.7e−6` at six, `1.7e−11` at eight for the
diffuse primitive — so a cell past the crossing does not need to be past it by much. The brackets are disjoint and
ordered, which is how the rung states that the crossing moves in as the basis tightens: no comparison of two values at
two cells is needed, and the first version of that assertion made exactly that mistake and failed.

**What the ladder now knows, in one sentence per line.** The home cell is a truncation of the lattice exchange; the
truncation is a property of the cell (B3.33); its size at a one-bohr cell is a hundred times the term for a diffuse
primitive and still twice the term for a tight one; and it falls below a per cent for the diffuse end of a real basis at
about four and a half bohr. So a periodic calculation that wants the home cell to be its model has to be run in a cell of
that size, and one run in a one-bohr cell has to report the truncation as its dominant error.

**Ceilings, after this rung.** Unchanged in the model, and unchanged in every number of §B3.24–B3.33. Sharpened: a
per-cent claim at the diffuse end needs a cell of about four and a half bohr, and the block can say what cell would be
enough (§B3.37 later measures the pair basis the periodic gates actually use, at the cell they actually use). Added: the crossing was measured on one four-centre geometry at one
wavevector triple and `s` functions only — a real basis's `p` and `d` shells and the assembly's own geometry are the next
rung's business, and the number to expect is larger, not smaller, because a higher angular momentum spreads the same
function further.

**B3.35 — past the crossing, the convention is the only difference left.** B3.31 opened this stretch with a ratio: at
`side = 2.5` the cells move an exchange term by eighteen times the difference between the two transfer conventions, which
is why §B3.32–B3.34 went after the cells rather than the convention. This rung measures the same pair at three cells, and
the ratio crosses over in between.

| `side` | conventions' gap | cells' move | move / gap | the term |
|---|---|---|---|---|
| 2.5 | 1.90e−1 | 3.53 | **1.85e1** | 1.10 |
| 4.0 | 4.04e−2 | 1.79e−2 | 4.4e−1 | 3.27e−1 |
| 6.0 | 1.05e−2 | 7.09e−6 | **6.7e−4** | 1.86e−1 |

So "the cells are twenty times the convention" is a statement about a cell, not about the exchange. At six bohr — past
B3.34's per-cent crossing for this exponent — the cells contribute less than a thousandth of the convention's gap, and
the convention is a 5.7-per-cent difference on the term itself: measurable, and the first-order question at a converged
cell.

The gap also **falls** with the cell, `1.9e−1 → 4.0e−2 → 1.05e−2`. That is the passing of a gauge choice as the cell
grows: the phases `e^{−ik·a}` a convention accumulates over the internal cells have less to accumulate, so the two
conventions agree better the further apart the images are. It is worth stating because it means the convention is not
merely out-shouted at a large cell — it shrinks — and because it predicts that a converged assembly's convention gap is
a property of its density and mesh rather than a constant of the model.

**What the ladder can now say.** §B3.31's ordering ("cells first, convention second") was right for the cell it used and
wrong for a converged one. At a cell past B3.34's crossing the two questions come apart cleanly: the cells are `6.7e−4`
of the gap, so a change of interaction vector moves the assembly's exchange by something the cells cannot mask. That is
the condition §B3.31 said did not yet exist, and it exists at a cell four and a half bohr wide or more.

**Ceilings, after this rung.** Unchanged in the model. Sharpened: the convention is measurable *at a converged cell*, so
an assembly that wants to report which convention it used has to be run there — and at a one-bohr cell it cannot, for the
same reason nothing else can (B3.33). Added: the numbers above are `s` functions at one geometry; the crossing cell for
`p` and `d` shells is expected to be larger, and that measurement is the one an independent agent can take without
touching this file, since `lattice_four_shells` and `exchange_term` are public and an integration test can reach them.

**B3.36 — the worst wavevector is a small transfer, and the per-cent cell survives it.** Every gate from §B3.32 to
§B3.35 used one wavevector triple, `|K| = 0.42`. The objection worth meeting is that a mesh weights the zone boundary
too, where the transfer is `π/side`, and that a larger wavevector might truncate worse. It does not — it truncates
*better* — and the reason is the one this stretch keeps finding: convergence comes from the phases `e^{−ik·a}` over the
internal cells, so a larger `K` makes them oscillate faster and the sum converge sooner.

| `side` | relative correction at `|K| = π/side` | at `|K| = 0.42` |
|---|---|---|
| 2.5 | 8.98e−1 | 1.7 |
| 4.0 | 9.63e−3 | 2.0e−2 |
| 4.5 | 1.58e−3 | — |
| 6.0 | 2.15e−6 | — |

So the cells a mesh weights most heavily — those near `Γ` — are the ones this truncation cares about, and §B3.34's
per-cent cell for a small transfer satisfies the zone-boundary case with room to spare. The conclusion does not depend on
which wavevector the assembly happens to weight.

**The five measurement rungs, in one sentence.** The home cell truncates the lattice exchange (B3.31); the truncation is
the cell, not the Ewald split and not the basis (B3.32, B3.33); the split's `β` is invariant to two per cent, so no choice
of split hides it (B3.33); a cell of four and a half bohr buys a per-cent model for the diffuse end of a real basis, and
for a one-bohr cell no basis does (B3.34); the worst wavevector is the smallest one, so the per-cent cell holds for every
point a mesh weights (this rung); and past that cell the transfer convention is the only difference left, at `6.7e−4` of
the cells' contribution (B3.35).

**Ceilings, after this rung.** Unchanged in the model. Sharpened: the ladder can now state, for any periodic assembly it
has run, which of its two approximations dominates — the cell, below four and a half bohr, or the convention, above it —
and it can say that neither is a matter of taste. Added: all six rungs are `s` functions at one geometry; the `p` and `d`
case was measured in an integration test by a parallel agent and this block cites it in §B3.38 rather than assuming
it.

**B3.37 — the audit: the ladder's own numbers carry a few parts in a thousand, and the block's own headline was too
big.** Six rungs of measurement have been correcting this stretch's expectations; this one corrects the largest claim in
them. §B3.33 said the periodic gates of §B3.21–B3.30 "were computed outside the regime in which the home-cell model is a
truncation of anything small". They were not.

Those gates run at `side = 4.0` on a pair of `s` primitives, exponents 1.1 and 0.7. Measured at the same cells:

| primitives | four bohr | five bohr | eight bohr |
|---|---|---|---|
| `α = 1.1` | **2.2e−3** | 1.4e−5 | — |
| `α = 0.7` | **4.2e−2** | 1.4e−3 | 3.9e−10 |

A fifth of a per cent for the tight primitive and four per cent for the diffuse one: inside the per-cent-to-few-per-cent
band, not the hundred-fold one. §B3.31's figure was measured at `side = 2.5` with a diffuse primitive, and the block
generalised from that geometry to gates at a cell of four. That is the error this rung fixes, and it is the third in this
stretch to be caught only by measuring: the first two were expectations about the physics, this one was a claim about the
block's own numbers.

**Where the ladder's numbers actually stand.** Nothing is retracted. The home-cell exchange gates of §B3.24–B3.30 carry
an error of `2e−3` to `4e−2` depending on which primitive dominates the term, and their anchors are exact collapses at
`Γ` which no truncation touches. What the block can now say, per gate, is which approximation dominates: the cell at
these parameters, the convention at a converged one (§B3.35), and neither at `Γ`.

**And the cheap improvement, which nobody should take without knowing the price.** One bohr more — `side = 5` — takes the
same basis three orders down: `1.4e−3` and `1.4e−5`. The `laws` suite does not pay that cost today, and this rung does
not propose it; it records that the ladder's cell is one bohr away from being three orders better, so a future assembly
that needs the digits knows where they are.

**Ceilings, after this rung.** Unchanged in the model, unchanged in every number of §B3.24–B3.36, and now stated with a
measured error bar rather than a warning. Added: all seven of these rungs are `s` functions at one geometry; the
`p`/`d` audit is an integration test by a parallel agent, and `docs/BLOCKS.md` cites it when it lands.

**B3.38 — six bohr covers `s`, `p` and `d` at once, and the angular-momentum table is the integration test's.**
§B3.36 recorded a debt: six rungs of measurement, all `s` functions at one geometry, with the higher angular momenta
promised to a parallel agent rather than assumed. That agent's work landed as `crates/helicity-laws/tests/cell_crossing.rs`
(PR #365, merge `eb60dc8`): the one-per-cent crossing bracketed between **4.5 and 6.5 bohr** for all three `p` axes and
all six Cartesian `d` components, with `s`, `p-x` and `d-xx` at **2.5003e−7**, **6.4668e−6** and **6.9287e−5** at
6.5 bohr — ordered the way the physics says, each angular momentum buying its own order of magnitude.

This rung is the join between that file and this one, and it is a gate rather than a citation. At **six bohr** — the cell
§B3.35 used to make the transfer convention measurable — the same four centres give corrections ordered strictly
`s < p < d` with the largest under a per cent. So one table covers all three angular momenta, and a cell that satisfies
the converged-convention measurement also satisfies the basis an assembly would carry. No second per-basis crossing study
is needed before an assembly can be run there, and `docs/BLOCKS.md` did not have to take the agent's numbers on trust:
the ordering and the per-cent line are asserted in this crate's own suite.

**The ceiling, in its useful form.** Not "`s` functions only, unverified elsewhere", but: at six bohr the lattice
truncation is below a per cent for `s`, `p` and `d` at exponent `0.8`; at four and a half it is below a per cent for `s`
only; and the angular momentum adds roughly a decade per step, so a basis with `f` functions would need more. That last
sentence is an extrapolation from three points and is labelled as one — the `f` case is `Primitive::component`'s
`angular = 3`, which the crate does not implement, so it is beyond this ladder's ceiling rather than inside it.

**Where this stretch ends.** Nine rungs, one subject: what the periodic ladder's home-cell model actually computes, and
how far the numbers in §B3.21–§B3.30 can be trusted. The answer, with every step gated: the truncation is a property of
the cell and of the function's reach, not of the Ewald split or the wavevector; it is a hundred times the term in a
one-bohr cell and four per cent for the pair basis the ladder actually uses; four and a half bohr buys a per cent for `s`
and six bohr buys it for `s`, `p` and `d`; and past that cell the transfer convention is the only difference left, at
`6.7e−4` of the cells' contribution. Three of the nine corrected an earlier assertion of the same stretch, which is the
part worth keeping.

**B3.39 — the assembly's own exchange, at the home cell and with the cells in.** Nine rungs measured terms. This rung
measures the object a mesh solve would read. `exact_exchange` is `home_cell_exchange`'s loops — the four basis indices,
the mesh's density matrices, the `−½` and the complex product — with two changes that are the whole point: every term is
`lattice_four_shells` at the given `offsets`, and the interaction vector is built from the pair's *two* wavevectors as
`k_destination ± k_source`, so the transfer convention is a parameter and nothing else.

| configuration | the exchange element `regular[0][0]` |
|---|---|
| `Γ`-only mesh, `offsets = 0`, either convention | equal to `home_cell_exchange` **to the last bit** |
| pair sum, `side = 2.5`, cells in | `−2.0918e−1 → −2.2074e−1`, a move of **5.5e−2** |
| difference, `side = 2.5`, cells in | a move of **2.7e−2** |
| pair sum, `side = 6.0`, cells in | a move of **1.1e−7** |
| difference, `side = 6.0`, cells in | a move of **4.8e−8** |

The per-term picture survives the contraction. At the ladder's own cell the assembly's exchange element moves by five per
cent when the cells come in; at six bohr it moves by a hundred-billionth. And a sharper fact than §B3.35 had: the two
conventions do not even see the *same* truncation — `5.5e−2` against `2.7e−2` at the same cell — so varying the convention
at a cell where the cells are still moving would have measured a property of the truncation, not of the gauge. That is the
argument for the ladder's order, made on the assembly's own object instead of on a term.

**The cost of the assembly, which is what sets the ceiling.** The probe and the gates use a density that is nonzero at
exactly one mesh point, so each configuration is *one* four-index term: `1.1e−7` at six bohr is one `lattice_four_shells`
call with 19 683 screened integrals. A real assembly has `n⁴ × mesh` terms — sixteen functions on a four-point mesh is
`16² × 16² × 64 = 4.2e6` of them — and the arithmetic is why §B3.36's debt (`offsets ≥ 2`, and #338's node cache) is the
thing standing between this rung and a converged number rather than a converged term.

**Ceilings, after this rung.** Unchanged in the model. Lifted: the truncation and the convention are now measured on the
assembly's return value, so a mesh solve built on `exact_exchange` inherits every number above rather than an analogy.
Added: the assembly-level measurement is one function and one nonzero density entry; the contraction is `home_cell_exchange`'s
and is gated term for term at `Γ`, but a real `n` and a real mesh are unmeasured at these cells — the cost, not the
physics, is the reason.

**B3.40 — the internal sum converges, and two shells are enough.** Nine rungs measured a truncation and could not say
whether what they were truncating converges. The obstacle was never physics but cost: `offsets` bounds *both* internal
sums, so the next shell is `(2n+1)⁶` integrals — `offsets = 2` was about an hour of CI for one configuration, `offsets = 3`
an afternoon. But the two sums are structurally the same sum — `Σ_a e^{−ik₂·a}(μ₀ν_a|f|…)` and `Σ_d e^{ik₄·d}(…|λ₀σ_d)` —
so bounding one at a time costs `(2n+1)³`: at `n = 3`, **9300** integrals against **3.2e6**.

`lattice_four_split` and `lattice_four_shells_split` take the two bounds separately; `lattice_four` and
`lattice_four_shells` delegate to them with `offsets_a == offsets_d`, so nothing earlier changes. At `side = 2.5` with
`α = 0.8`, first sum only, second sum held at zero:

| shell | increment, relative to the term |
|---|---|
| 1 | **+6.7e−1** |
| 2 | +6.5e−4 |
| 3 | +3.5e−9 |

The increments fall by about three orders per shell: the sum converges, and `offsets = 2` is converged to nine digits. So
every truncation number in §B3.31–§B3.39 is a truncation and not a divergence — the assurance those rungs had to do
without. And the first row is the finding: one shell is a **67 %** correction in this cell, which is why §B3.31's "twenty
times the convention" was never a small correction to leave unstated.

**The cross-check that the path is the same object.** At `offsets = (1, 1)` the separate-bound entry point moves the term
by **1.70** of itself, which is the figure §B3.33 reported as `1.7` from the joint path. A separate implementation that
merely resembled the old one would pass every convergence assertion above and fail this one, so it is a gate.

**What this changes about the ladder's remaining questions.** Two of them were cost-blocked and are now not: the
convergence of each internal sum is a five-second measurement, and the *pair* of them can be checked by the product
structure rather than by `(2n+1)⁶`. What remains expensive is the assembly — `n⁴ × mesh` four-index terms — and that is a
different kind of cost, not one a smarter bound removes. §B3.39 measured one assembly term; a converged assembly is now
the only thing between this block and a number with no stated error.

**Ceilings, after this rung.** Unchanged in the model. Lifted: the truncation is measured, and the thing it truncates is
shown to converge with a stated rate. Added: the convergence was measured for one exponent, one cell and one geometry —
`α = 0.8` at `side = 2.5` — and the rate is expected to be *faster* at larger cells for the same reason §B3.34's crossing
exists, though that is an expectation and not a gate.

**B3 in one table — the mechanical block, summarized.** Ten rungs (B3.31–B3.40) on one question: how far out and how
exactly does the home cell have to sum the lattice exchange, and what does it cost to know. Read top to bottom, the
block's claims are these, each with the gate that carries it.

| what B3 settled | the number | where |
|---|---|---|
| the home cell truncates the exchange | per cent corrections, not rounding | §B3.31, §B3.35 |
| the truncation is the **cell**, not the split or the wavevector | β-invariant to 2 %; worst at *small* transfer | §B3.32, §B3.34, §B3.36 |
| four and a half bohr buys a per cent for `s`, six for `s`/`p`/`d` | 2.5003e−7, 6.4668e−6, 6.9287e−5 at 6.5 | §B3.37, §B3.38 |
| a **six**-bohr cell covers all three angular momenta at once | `s < p < d`, largest under 1e−2 | §B3.38 |
| the internal sum **converges**, ~3 orders per shell | 6.7e−1, 6.5e−4, 3.5e−9 | §B3.40 |
| so two shells are enough | offsets 2 converged to nine digits | §B3.40 |
| past that cell the transfer convention is the only difference left | 5.5e−2 vs 2.7e−2 at 2.5 bohr, 1.1e−7 at 6 | §B3.35, §B3.39 |
| the two conventions see **different** truncations | 5.5e−2 against 2.7e−2 at one cell | §B3.39 |
| the assembly's own object is measured, not a proxy | `exact_exchange`, bit-equal at Γ | §B3.39 |
| bounding one internal sum at a time is 340× cheaper | 9300 against 3.2e6 integrals | §B3.40 |

**What the table does not claim.** The truncation figures are for one exponent, one cell geometry and one density per
mesh point; the convergence rate is measured at `α = 0.8`, `side = 2.5` and expected to be faster when larger (which is
an expectation, not a gate); the assembly has been measured at one four-index term, never converged; and the choice of
transfer convention is still a choice — nothing in the ladder says which one a mesh solve should have been using, which
is §B3.31's open edge and not something these ten rungs closed.

**B3.41 — the assembly's correction is a two-sum sector, and it is converged.** §B3.39 published the exchange element
moving by 5.5e−2 when the cells came in, measured with one bound over both internal sums, and could not say whether that
bracket was truncation. §B3.40's split bounds make the question cost seconds, so `exact_exchange_split` takes `offsets_a`
and `offsets_d` and `exact_exchange` delegates with them equal — nothing earlier moves. The B3.39 inputs, `side = 2.5`,
pair sum, `regular[0][0]`:

| bounds | element |
|---|---|
| `(0, 0)` | −2.0918e−1 |
| `(2, 0)` | −2.092024e−1 |
| `(0, 2)` | −2.092024e−1 |
| `(1, 1)` | −2.207429e−1 |
| `(2, 2)` | −2.207827e−1 |

**One sum two shells deep moves nothing** — 1.2e−4, and `(2, 0)` equals `(0, 2)` to every digit printed, which is the
transpose symmetry showing up as an equality. So the correction is not two one-sided corrections added together; it is a
**two-cell sector** that needs a shift in each pair at once. That is a structural statement about the assembly rather than
a number, and it was invisible while both sums shared a bound.

**And a second shell of each moves the element by 1.8e−4**, so §B3.39's five per cent was converged to two parts in ten
thousand: the published bracket is the number it claimed to be. The difference convention behaves identically — its
element is `−3.59e−1` against the pair sum's `−2.21e−1`, one-sided bounds do nothing there either, and its two-shell drift
is 1.9e−4. That second gate is not decoration: had the difference convention converged differently, §B3.39's convention gap
would have been an artefact of truncation rather than a statement about the gauge.

**What this closes and what it does not.** The ladder's assembly figures no longer carry an unstated truncation error, and
the per-cell energy path (§B3.31's subject) is consistent with the assembly's own object. It does not close §B3.31's open
edge — nothing here says which convention a mesh solve should use, only that the choice is not a numerical artefact. Nor is
the assembly converged as a *quantity*: one four-index term at one mesh point, still, and `n⁴ × mesh` terms remain the cost
of a real one.

**B3.42 — the assembly's convention comparison is measured, but not inferred from a different term.** §B3.39 measured
assembly-level corrections of `5.5e−2` and `2.7e−2`, a ratio near `2.05`. The term-level integration test is a separate
probe: one `lattice_four_shells_split` term at fixed equal wavevectors and the four-centre geometry. Its one-shell ratio
is `0.0060217`, not `2.05`; at two shells it is `0.0060257`. The test also checks that each convention's term settles
from one to two shells. Thus the *term's* correction ratio is stable under this refinement, but that result cannot be
substituted for or used to explain the assembly ratio. The different ratios are a warning against transferring a
convention claim between observables. The test is
`crates/helicity-laws/tests/convention_under_convergence.rs`.

*Assembly level, the moves relative to `Γ`, measured side by side (PR #376, superseded but kept as the source of this
table)* — the shared `Γ` references are `−0.1614972881` at `side = 2.5` and `−0.2705313971` at `6.0`:

| side | convention | `(2, 0)` | `(0, 2)` | `(1, 1)` | `(1,1)/(2,0)` |
|---:|---|---:|---:|---:|---:|
| 2.5 | pair sum | 0.2953928451 | 0.2953928451 | 0.3668521297 | 1.2419 |
| 2.5 | difference | 1.1614038607 | 1.1614038607 | 1.2207569241 | 1.0511 |
| 6.0 | pair sum | 0.3241835697 | 0.3241835697 | 0.3241834978 | 0.99999978 |
| 6.0 | difference | 0.5589763522 | 0.5589763522 | 0.5589763899 | 1.00000007 |

Three readings. `(2, 0)` equals `(0, 2)` to ten digits in every row — §B3.41's transpose symmetry, now at the assembly and on
both sides of the crossing. The two-cell sector is **not** saturated at `2.5` bohr (one bound alone reaches 80 % of the joint
move in the pair-sum convention and 95 % in the difference) but it is **fully** saturated at `6.0`, where the ratios are one
to seven digits: past the crossing the sector is a two-cell object and nothing else. And the difference convention's moves are
four times the pair sum's at `2.5` and 1.7 times at `6.0` — the transfer convention is not a small perturbation of the
answer at either cell, which is why §B3.31 declined to choose between them on numerical grounds.

**Ceiling, restated.** Both files measure one four-index term. A converged *assembly* — `n⁴ × mesh` terms — is still the
thing this block cannot afford, and no bound trick removes that cost.

**B3.43 — the first complete assembly, and the matrix is Hermitian.** Every number in §B3.31–§B3.42 is *one* four-index
term: one density entry, one mesh point, one element. This rung computes a whole exchange matrix — two `s` functions
(α 0.8 and 1.3), a mesh of order two (eight points, so `MAX_MESH_POINTS` is not the constraint) with the density nonzero at
**two** of them, both destinations, all four density entries, `side = 6.0`, `offsets = (2, 2)` — 32 four-index terms and
`15 625` cell pairs each, about five minutes, and asks the two questions an element cannot answer. The cell count is the
point of the arithmetic: `(2n+1)³` for one sum at `n = 2` is `125`, and both sums together is `15 625`, which is why
§B3.40's split bounds are what made this reachable at all.

*The anchor.* At `Γ` with one point and no cells, every element of the matrix equals `home_cell_exchange`'s **bit for bit** —
B3.39's anchor lifted from one element to a matrix, which is also the statement that the contraction's bookkeeping (the
transposed `[μ][λ]` indexing, the `−½`, the background's sign) is the home cell's.

*The question that mattered.* An exchange matrix built from a Hermitian density through integrals obeying
`I_k(ab, cd) = I_{−k}(cd, ab)` has to be Hermitian. Every gate in this block until now compares an element against *itself*,
so a sign error in the transfer convention or a transposed index could pass all of them. The matrix is Hermitian to
`1e−8` of its diagonal scale at both destinations: **the convention's sign is right**, and that is a statement no earlier
rung could make.

**Fixture correction, 2026-12-19.** The original test data described as Hermitian had imaginary diagonal entries, and the
Γ anchor compared a sparse density against a different, denser one. Both are invalid comparisons, not kernel physics.
The fixture now uses real diagonals and conjugate off-diagonal pairs at each mesh point, and the anchor uses the same
one-entry density on both paths. The two-destination Hermiticity test and the bit-exact Γ anchor both pass with those
inputs; the full-matrix test no longer relies on a non-Hermitian state to claim a Hermitian result.

**Ceiling, unchanged and now measured rather than estimated.** One assembly of two functions with two occupied mesh points
is 32 terms; a converged assembly at four functions and four occupied points is `256 × 2` of them — hours, not minutes. So the block's honest
endpoint is an exchange matrix whose *element* is converged and whose *assembly* is the smallest that exhibits the
contraction's structure. Growing it is a matter of machine time, not of physics; what remains unclear is not the answer but
who pays for it.

**B3.44 — a heavy cell converges: effective core potentials, Au+H, and the subspace the overlap allows.**
Three increments landed 2026-12-28/29 (PRs #412–#418): the semilocal ECP projector, the Au+H periodic cell
gated at a fixed density, and canonical orthogonalisation carrying the Γ loop, the mesh paths, and the
first self-consistent heavy-element solve. B3.43's ceiling — "growing it is a matter of machine time" —
turned out to be payable, and what it bought was a list of defects no elementwise gate could see.

*The ECP.* Gold in a 42-function valence basis is possible only with the def2-ECP60MDF semilocal projector
(*l* ≤ 3, unit-normalised unscaled basis, ΔZ = 19 absorbed in the Au site charge rather than in the
operator). Two adaptive-radius gates pin it against PySCF: the worst Fock element differs by 2.25e-4 Ha
against a 1e-3 tolerance — PySCF's own screening floor, so the residual is the reference's, not the
kernel's — and the halfwidth gate passes at 1e-8 against the library's own `image_radius`/`ecp_halfwidth`.

*The cell and its reference.* Primitive fcc Au (a = 4.078 Å) with H at (½, ½, ½); def2-SVP Cartesian
(42 functions) on both centres, def2-ECP on Au, 20 electrons. The reference's provenance matters because
two engines disagreed: the analytic incore path OOMs outright, density fitting sits −9.2e-6 Ha off, and
the FFT engine at a certified mesh (75³ ≡ 105³ to <1e-12) gives **E_ref = −136.36800011781244 Ha**
(E_nuc = −110.37263201545997, gap 1.01602607 Ha). That number, the FFT density and Fock matrix, and the
basis JSON are the committed fixtures.

*What the fixed-density gate found.* Two assembly defects, neither visible below 42 functions. The
unsplit screened moment returns β-growing noise at far images — ported the geometric-piece splitting
from `screened_pair_ruled`. And the mbar per-pair G² cutoff sat at 30γ: at 70γ the subset gate's ΔE fell
from 5.260e-4 to 2.198e-6 Ha and max|ΔF| from 2.241e-3 to 6.189e-6. At the full basis the gate then
reads **ΔE = 4.957e-6 Ha, max|ΔF| = 3.016e-5 at (0,0), N_e = 20.000000000** (PR #414).

*The blind spot.* The gate landed in the library tests, and `slow-tests.yml` named only
`--test assembly_matrix --test exchange_energy` — so main's post-merge "success" in 3m31s never executed
it. A gate in a file the workflow does not name is not a gate; the test moved to an integration test the
workflow runs (PR #415), where it belongs with the other convergence studies.

*Canonical orthogonalisation (PRs #416–#417).* Converging the cell failed before iteration one: the
truncated Bloch overlap is indefinite (smallest eigenvalue −0.354, −0.117, −0.0055, −6.2e-5 at image
radii 1–4; Cholesky pivot −0.46387 at function 5), because a diffuse shell's tail is cut at the image
box. The exact spectrum has four eigenvalues at ~1e-7 absolute (relative ~4e-9 against λmax ≈ 29) with
the smallest genuine one at 3.1e-4 — a gap the relative cutoff 1e-6 sits in with margin on both sides.
The Γ loop and both mesh paths now solve in the kept subspace (38 of 42 for Au+H; refused as
`Occupation` when the subspace cannot hold the occupation), and where directions were dropped the DIIS
errors and the stationarity certificates are projected onto that subspace: at a subspace solution the
full-space commutator is the leakage to the dropped directions and does not vanish, which the first
measurement showed as an exact energy with `converged` never firing in 200 iterations (stationarity
plateaued at 3.016e-5). A packing bug in the mesh embedding — the bottom metric block parked at column
`shells` instead of `kept`, handing the subspace solve a zero column — was caught by the bands-doubling
gate at 0.313 wide before it shipped. Cheap witnesses (a diffuse-ladder toy cell, kept 2 of 3) gate all
three entry points in the library suite.

*The converged cell (PR #418).* From a zero density at the gate split, `periodic_scf` converges Au+H in
**33 iterations**: E = −136.367995444864 (**ΔE = +4.673e-6** against the certified reference), N_e = 20
exact, projected stationarity 3.5e-11, idempotency 1.3e-14, exactly 38 nonzero eigenvalues. The loop is
now a slow-tests gate beside the density-fixed one, rerun locally in workflow form in 3368.50 s.

**Ceiling, restated.** The assembly build is ~55 minutes of that hour (167 extra iterations cost 48 s —
contractions are ~0.3 s), and each gate pays its own build because the public API exposes no assembly to
share. Au+H bands on a mesh remain toy-gated only, unmeasured at scale. The next rung is the build cost
itself; until it falls, every heavy-cell question costs an hour to ask.


**B3.45 — the build, profiled: the ECP series and the Boys table were the hour.** B3.44 closed on a
ceiling: "the assembly build is ~55 minutes of that hour … until it falls, every heavy-cell question
costs an hour to ask." This rung (PR #420) profiles the build before touching it, and the tensor was
never the problem. Measured on the Au+H cell (42 functions, split α = 0.6, images 1, harmonics 8,
order 12): `home_one_electron` is **2293 s** of the build, and inside it 257,683 attraction pieces
survive the envelope screen — each carrying ~447 screened-nuclear evaluations, ~32 ECP elements (all
but ~1 on the off-centre harmonic-series path) and one 4912-point reciprocal sum. The mbar fill behind
that (~700M `pair_fourier_shape` calls at ~200 ns) is ~2 minutes, the Bloch contractions seconds.
The hour was the one-electron terms.

*What was slow.* Three hotspots, measured per call: `ecp::matrix_element` at 0.17–1.46 ms — a harmonic
series built from heap polynomials (a sort and two allocations per operation, dozens of terms per
channel) feeding a K² sphere-inner-product sum that scanned term lists per pair; `gaussian::nuclear`
re-deriving a Boys value per series term at a fixed *t* (a continued fraction each) and rebuilding its
differentiation series from the seed for every Hermite triple, on a 24 KiB workspace initialised per
call; and `Rule::build` — a 37 µs Gauss–Legendre tabulation — executed inside every attraction piece.

*The fixes.* Boys values are tabulated once per integral evaluation: below `t = 6` each entry is a
direct `boys` call, at and above it the table steps from `boys(0, t)` with `boys`' own recurrence, so
no entry differs from the corresponding call by a rounding. The differentiation chains in `nuclear`,
`nuclear_centre_derivative` and `eri` are walked once each instead of rebuilt per triple (a triple's
list is the seed differentiated *tx*, then *ty*, then *tz* times either way), and `Series::Term` is
packed from 32 to 16 bytes (`m` and the powers as bytes; no reader differentiates past seventy-five).
The ECP series now returns only its [`sphere_row`]s — six doubles a term instead of a polynomial —
with the `(u·d)^m` factors built once per series, the homogeneous parts `[Ŝ_k]_t` bucketed in one
pass, and the piece, the *l* = 2 projection and the Ŝ recurrence each built by a single merge instead
of a merge per operation. One quadrature rule is built in `home_one_electron` and threaded through
every piece. Every change is value-preserving by construction except the fused merges, whose sole
difference is the grouping of like-term sums (rounding level, ~1e-9 relative on the assembled matrix
checksum); no window, cutoff or tolerance moved anywhere.

*Measured.* `matrix_element` on a tight *s* pair: **1.46 ms → 0.39 ms**; on diffuse pairs
**0.17–0.25 ms → 0.10–0.15 ms**. `home_one_electron`: **2293 s → 1565 s**. The density-fixed gate
re-runs green end to end in **1566.57 s** against the same asserts (ΔE < 2e-5 Ha, worst Fock element
< 1e-4 Ha), and the self-consistent gate follows in **1519.63 s** against its previous 3368.50 s
recording; the library suite and the ECP/Gaussian gates pass unchanged.

*Deliberately not done.* Raising `SERIES_SKIP` from 1e-12 (which would skip most far-image series
builds, whose bounds sit between 1e-12 and 1e-9) was rejected: with AU_DEF2 coefficients to
427 and the Fock gate's margins at 3–4×, the accrued skip error would be bought out of the gate's own
margin. The reciprocal structure-factor precompute in `attraction_piece` (~1 ms of the ~6 ms piece)
was likewise left in place — its reassociation buys about a minute against the same discipline. The
next rung is whatever the profile indicts next; a heavy-cell question now costs about half an hour to
ask, and the remaining build time is split between the ECP series, the screened moments and that
reciprocal sum.


**B3.46 — Au+H bands on a mesh: the kernel walk was the wall, twice over.** B3.44 closed the periodic
engine with "Au+H bands on a mesh remain toy-gated only, unmeasured at scale", and B3.45 halved the
assembly build without touching that sentence. Measured before this rung moved: the mesh's per-quartet
kernel walk cost ~15 ms (three million quartets, two kernels each — ≈25 hours a k-point), screening
survived 94–97% of quartets at every threshold tried, and — behind the cost — the real-embedding
eigensolver doubled every level into a twice-wide matrix, so `mesh_bands` refused any basis past
thirty-three shells and Au+H (forty-two) could not be asked at all. Both walls fell this rung (PR #421).

*The factorisation.* The B3.21 kernel's Poisson dual is a finite reciprocal sum over home-cell pair
transforms, `K_k(μν|λσ) = (4π/Ω)·Σ_G T_μν(G+k)·conj(T_λσ(G+k))/|G+k|²` — the same sum the kernel itself
evaluates, with the image-summed transforms deliberately excluded (they differ from the kernel by
1.5e-3…3.8e-2: the kernel's Poisson dual sees home primitives only). `mesh_bands` now contracts the
density once against the direct grid and hoists it across all non-Γ points; exchange is `T·D` against
the shifted grid per point. The identity is gated against a permanent per-quartet kernel oracle
(`the_poisson_sum_is_the_kernel`, worst toy difference 1.8e-14, ladder against a boosted-split oracle).

*The solver.* The embedding is retired. `hermitian_eigen` diagonalises `XᵀFX` in the kept subspace
directly — cyclic Jacobi with a diagonal phase, then a real rotation — where the embedding doubled
every level into a 2×-width matrix. `MeshBands.levels` is now the kept count (each level once;
the `doubling` field is gone) and the shell ceiling rises from thirty-three to the buffer's
sixty-six. The oracles hold: against the rebuilt embedding, levels agree to 2.2e-16 (ladder) and
1.8e-15 (toy); residuals and orthonormality to the same floor. `mesh_solve` keeps its thirty-three-
shell cap — its coefficient storage is the embedding's shape, and lifting it is separate work.

*Measured.* The Au+H mesh gate (2×2×2 Monkhorst–Pack, certified density, split α = 0.6, images 1,
harmonics 8, order 12) runs end to end in **1508.68 s** against the ~200 h the kernel walk
extrapolated to: 8 points, 38 levels each — the assembly's canonical subspace, the same 38 of 42 the
certified Γ Fock carries — asserted finite, ascending, untouched past the kept count, time-reversal
paired to 1e-9, imaginary Fock elements past 1e-3 off Γ, and a spectrum checksum of **−1551.2394204493**
pinned as the regression anchor. The Γ point of the mesh reuses the one assembly build, so the hour
inside the 1509 s is still `home_one_electron`; the Poisson assembly itself is minutes.

**B3.47 — close-out: `bands_at_points` hoists its direct term too, and the record is corrected.**
B3.46 flagged one asymmetry: `mesh_bands` contracts the direct term `J` once and shares it, while
`bands_at_points` recomputed it per point through `fock_at_transfer`. Closed in PR #422: the assembly
tail is extracted as `fock_from_direct`, `J` is contracted once — lazily, at the first off-Γ point, so
an all-Γ mesh never pays for it — and `fock_at_transfer` becomes test-only. A new gate pins the off-Γ
energies to the per-point assembly the hoist replaced; the arithmetic is unchanged bit for bit. Two
record corrections ride along: B3.46's "(PR #422)" now reads #421 — the number this close-out actually
took — and `bloch_eigen`'s doc no longer claims the mesh solves by embedding. What B3.46 left standing
stands: `mesh_solve`'s thirty-three-shell cap, and the `home_one_electron` hour inside every Γ
assembly build.


**B3.48 — the mesh loop uncapped and factorised: gold-gate rung 1.** B3.47 left two things standing:
`mesh_solve`'s thirty-three-shell cap and the `home_one_electron` hour. This rung (PR #423) removes
the cap — the first step of the M3 gold campaign (PHYSICS §9: gold yellow, made rather than matched):
a metal's mesh self-consistency cannot start below forty shells.

*The cap.* `MAX_COMPLEX_FUNCTIONS` and `EwaldError::Complex` are deleted. The coefficient storage is
`MAX_FUNCTIONS`-wide like every other fixed buffer (the embedding's half-width was its last fossil),
and every mesh entry point answers only to `MAX_FUNCTIONS`; the ceilings gate refuses at
`MAX_FUNCTIONS + 1` → `Basis`, and a 34-shell/68-electron toy passes the loop's admission and closing
report.

*The assembly.* The loop's per-point Fock matrices leave the B3.21 kernel walk for the complex-density
Poisson form B3.46 built for real densities: direct contracted once per pass from the mesh-summed
density, exchange per destination grouped by folded transfer (sources sharing a folded grid sweep it
once, transforms computed once for the group), pairs prepared once per solve. The order and
representability refusals move to the entry points, in the kernel's order.

*Measured.* Against the kernel walk on Hermitian toy densities with genuine imaginary parts: the
complex contractions and `point_fock` at every destination agree to <1e-9; folds are integral on
cubic and skewed lattices alike. The audit also reversed one old gate cleanly: under the folded
equations the point-independent density is an *exact* fixed point (the mesh sum is
translation-covariant and folding identifies the transfers), so the former point-dependence assertion
was measuring cheap-split kernel truncation breaking covariance, not physics. The reworked gate pins
the symmetric solution from a zero guess and, from a perturbed guess, one-pass point-dependence plus
rejoining at the same energy. A `round_bounded` defect (small negatives rounding to −1) was fixed on
the way. Full lib suite 536 passed.

*Next.* Metallic mesh self-consistency on primitive Au — 19 valence electrons, no closed shell —
under Fermi smearing, against a PySCF mesh reference; then band points from the mesh density, the Au
dielectric edge against its measured 2.3 eV, and Johnson & Christy.

**B3.50 — nineteen electrons enter the smeared mesh, and the mesh loop learns DIIS: gold-gate rung 2,
first step.** Two things stood between rung 1 and a metal's mesh self-consistency: the occupation refusal
and the convergence. This rung removes both at the one-point mesh, and stops the Γ mesh paying for its
one-electron integrals twice.

*Admission.* An odd electron count under smearing fills fractionally to a chemical potential the kept
subspace can cap (`electrons ≤ 2·kept`); the fixed occupation still refuses odd and zero counts, and a
smeared count past capacity refuses at the subspace check. Primitive Au's nineteen valence electrons are
the case that matters; the toy gate is `an_odd_electron_count_enters_smeared` beside B3.27's.

*The assembly, shared.* `LatticeAssembly::build` splits into `build_with_parts` behind a shared
`validate`, and `gamma_assembly_for_parts` takes prepaid one-electron pieces: a mesh containing Γ builds
its Bloch assembly from the pieces `mesh_solve` already holds instead of recomputing
`home_one_electron` inside the assembly. The post-loop `mesh_report` still recomputes its own — that
recomputation is the honesty of the reported numbers, and stays.

*DIIS.* The mesh loop mirrors the Γ loop: six true per-point Focks and their `FDS − SDF` errors
(projected over the kept subspace where directions were dropped, as `share_defect_projected` projects)
kept, extrapolated from the third pass, `MIX` until then and never on an extrapolated step; coefficients
minimise the error summed over every point at once (`extrapolate_mesh`), under the Γ loop's refusal
(singular system, or Σ|c| past eight). One `point_fock` set per pass as ever — it moves to the end of
the pass, where the convergence defect is taken on the new density's true Focks, as the Γ loop takes
its stationarity on `built`. Convergence keeps that strict pair, with one smeared-only plateau path:
three consecutive extrapolated passes whose energy is flat to `CONVERGED` and whose defect stays within
100×`STATIONARY` also converge. The Au Γ trajectory limit-cycles at fixed energy — E constant to 1e-12
while the defect bounces between 1e-8 and 3e-8 — so the strict sub-`STATIONARY` dip is trajectory luck
when it occurs, and the plateau path is the deterministic form of the same certificate when it does not.
(Record corrected 2026-12-26: the post-merge 1.83 slow-lane failures that motivated this were in fact
stack overflows — `slow-tests.yml` lacked the `RUST_MIN_STACK=67108864` export `ci.yml` already had for
the periodic shard, and the 37-shell Γ solve overflowed libtest's default 2 MiB thread stack inside the
pass, silently, before any convergence question arose. With the export mirrored, the lane's first green
run (52878564246) reproduces the local trajectory bit-for-bit: 14 passes, strict dip, stationarity
1.549e-10. The plateau path stands on the probe measurement, not on the lane.)

*Measured.* Primitive Au at Γ, σ = 0.01: plain mixing was unconverged at 200 passes (E = −135.631 Ha
still drifting, stationarity 1.6e-4); DIIS converges in 14 — E = −135.558022391342 Ha, 19.000000000000
electrons, stationarity recomputed by `mesh_report` on the returned density (1.549e-10 on the
strict-dip trajectory; 2.160e-9 under plateau acceptance in a perturbed-density probe), top levels at
f = 0.75/0.25 (ζ = 0.25, entropy 2.24934060, μ = 0.49538703). Full lib suite 537 passed. The Γ energy
is pinned in the slow gate `au_gamma_smeared`. The cross-code gap it once deferred is arbitrated
(2026-12-26): PySCF's Γ-only GDF hand-rolled loop (−135.157170042298 Ha, cleanly half-filled level)
diagonalised against `get_ovlp`'s screened overlap — diffuse-s Bloch norm 1.94 against the converged
12.739 (analytic lattice sum; `lattice_overlap` reproduces it and the diffuse-p triplet's 1e-5
cancellation to four decimals) — so its density holds 23.57 electrons in the converged metric and sits
11 Ha from stationarity there: a truncated-metric fixed point, not a Bloch Γ density. The 0.401 Ha
gap is that truncation. Ours is the converged Bloch Γ energy, from the assembly gated against the
kernel walk (<1e-9, B3.48) and against PySCF FFTDF on Au+H (5e-6 Ha, `au_h_fock`).

*Next.* The MP2+ mesh: the per-pass Poisson contraction at 37 shells (an MP2 probe did not finish
four passes in 66 CPU-minutes) is the blocker here; FFTDF arbitration is no longer needed for the Γ
energy (above). Then bands from the mesh density, the Au dielectric edge against its measured 2.3 eV,
and Johnson & Christy.

**B3.51 — the Bloch eigensolve learns the canonical filter: gold-gate rung 2, second step (2026-12-26).**
`bands_at_points` could not take a diffuse basis to the zone centre at all: its Γ eigensolve demanded a
positive-definite Bloch overlap by Cholesky, and a truncated Bloch sum is indefinite on Au's
`α ≈ 0.05` s shell — at one image shell the spectrum runs from −9.11e-3 of the largest eigenvalue (21.08)
upward, against +4.93e-6 at four shells, the sign being the truncation's rather than the function's (the
same refusal `canonical_orthonormaliser` documents for the solves). Both `bloch_eigen` paths now filter
canonically instead: the real Γ path diagonalises `S` and solves `F C = S C ε` in the
`CANONICAL_TOL`-kept subspace (36 of 37 levels on Au at one shell), and the complex path filters the
embedded overlap the same way, its eigenvalues doubling with the subspace. The same measurement then
exposed a second, older bug on the complex path: its tolerance-grouping fused genuinely degenerate
bands into single levels (36 kept levels collapsed to 24 grouped energies at Au's half-grid points,
tripping the function's own debug assert in debug builds). The undoing of the embedding doubling is
now pair-taking — one representative per consecutive pair of the sorted spectrum — so a cubic triplet
yields three levels at one energy, as the band count requires. The Cholesky helper
is deleted — nothing else called it. The five dielectric/bands unit tests pass unchanged: on a
well-conditioned overlap the filter keeps everything and the spectra are the old ones.

*Measured (Γ only).* From the B3.50 converged density (19.0000000000 e⁻ in the converged metric,
occupation spectrum 2.41/1.90/1.49/0.24…, μ = 0.49538703): 36 levels, the 5d-like manifold at −0.28 eV
against μ and the next level +17.1 eV above it — the Γ-point direct gap of this model.
Momentum matrix elements between the manifold and the virtuals are O(1) (|⟨c|P|v⟩|² up to 0.81), and the
independent-particle ε₂ at Γ alone is nevertheless ~0 across 0–21.8 eV (max 0.015 at the collapsed count,
0.000 at the Fermi count): at Γ the strong lines either sit at the 17 eV gap or are parity-suppressed,
and gold's 2.3 eV edge is a Brillouin-zone-integrated quantity (5d band top against 6sp states at the
Fermi level, away from Γ), so a one-point ε₂ cannot show it — as it should not.

*The 2×2×2 attempt, and why it cannot work.* `bands_at_points` from the Γ density over eight mesh
points (per-point Fermi counting against the Γ μ) returns displaced off-Γ spectra — at the
body-diagonal point no level falls within ±9.5 eV of μ — and no interband gap at or below 0.44 Ha
anywhere on the mesh: the Γ density simply is not the density at those points, and its Fock there is
not a band structure. (The probe also exposed the pair-taking bug above; with grouping, the first
off-Γ point tripped the eigensolve's own debug assert.) The consistent instrument is `mesh_solve`'s
own: converge the mesh density, then read each point's spectrum from its `point_fock` — note that
model carries no Δh(k) correction, so its bands are the `point_fock` spectra, not
`bands_at_points`'. That convergence (chunked, warm-restarted) is running as the next probe; the full
Johnson & Christy comparison additionally needs the Drude intraband term this instrument does not carry.

*Scout (before that convergence lands).* The same guess density through `point_fock` +
`hermitian_eigen` (the mesh loop's own spectrum, μ re-solved on it: 0.708, against Γ's 0.495) gives
all eight points identical spectra — a cubic-symmetric guess through a cubic-symmetric assembly —
with a 3.9 eV gap straddling μ (occupied triplet at −0.44 eV, empty doublet at +3.46 eV) and ε₂
onset at 3.54 eV peaking at 2.93 near 3.81 eV: a transparent insulator's reading, n = 1.16, k = 0 at
589 nm. So neither Γ-density instrument works off-Γ (with Δh the spectra displace by ~10 eV; without
it they gap), and the edge measurement waits on the converged mesh density, whose k-dependent phases
are what brings the 6sp band to the Fermi level at those points.

*The mesh convergence, and its collapse (2026-12-26).* The chunked MP2 smeared solve (30-pass
chunks from the Γ-replicated guess) returned its first chunk diverged: `converged=false`, 30 passes
in 23,568 s (~786 s/pass), E = −347067.567 Ha, μ = −95.90 Ha — yet stationarity 3.8e-6 and exactly
19.0000000000 electrons: a spurious fixed point, the density (entries to 440) collapsed onto the
near-null directions the scout spectrum already showed (levels −10.47 and +320.7 Ha at the guess,
against Γ's −4.00 and ~+2. Filling at σ = 0.01 seeds the deep spurious level, and the loop amplifies
it). The discriminator then measured the mechanism at one MP2 point: primitive Au's home-overlap
spectrum runs 4.15e-8 (×3), 7.61e-6, 2.05e-5, 9.19e-5, 5.66e-4 (×3)… relative, so the Γ loop's 1e-6
keeps 34 functions including the 7.61e-6 direction that carries the −10.47 Ha level off-Γ; Δh(k)
added to `point_fock` is catastrophic in every subspace tried (−130765 Ha at one image shell, 420 Ha
elements — benign only inside `bands_at_points`' own bounded readings, and not the fix); and at
1e-4 (31 kept) the deep level is gone (guess-spectrum minimum −4.78 Ha) and the loop's first five
passes run physical (E = −140.94 Ha mid-flight, μ = 0.4626, largest density entry 2.85, ~1,280 s/pass).
The Γ assembly Fock is bounded in the 1e-6-kept directions — which is why B3.50's Γ solve never saw
this — and the off-Γ home-pair Fock is not; the mesh paths therefore filter at their own
`MESH_CANONICAL_TOL` = 1e-4 (`mesh_solve`, `mesh_bands`, `mesh_report`), the Γ loop and
`bloch_eigen` keeping 1e-6. Consequence recorded honestly: the B3.50 Γ pin (a one-point *mesh*
solve) re-measured under the mesh cutoff: −135.549245268653 Ha in 13 passes, μ = 0.49469702,
stationarity 5.7e-10 — 8.8 mHa above the 1e-6-subspace value, occupation structure unchanged; the
gate `au_gamma_smeared` carries the new pin. The MP2 convergence itself (chunked, at 1e-4) is
running; its earlier blocker was this collapse, not only the per-pass Poisson cost.

*The symmetric trap, and the off-Γ operator map (2026-12-26, scouts 3–5).* Chunk 1 (30 passes,
unconverged: E = −141.800 Ha, μ = −0.0608, stationarity 0.125, frac 0.475) then chunk 2 was killed
once its destination was clear. The chunk-1 density is *totally symmetric*: all eight per-point
densities identical to ~1e-5, imaginary parts ~1e-11. That is an invariant subspace of the
iteration — identical sources give identical folded-transfer Focks, whose eigenvectors rebuild
identical densities — so from the symmetric Γ-replicated guess the loop can never develop the
k-dependent phases of the true mesh solution. Its spectrum (mesh_solve's own, home-X at 1e-4) is
the symmetric fixed point's: top occupied pair at −0.67/−0.09 eV against μ, first empty level at
+11.77 eV — an 11.9 eV gap, ε₂ = 0 across the visible, and with Rakic's Drude term a grey mirror
(R = 0.988 at 589 nm), not gold. The same measurement mapped every off-Γ operator at one MP2
point: `fock_from_direct` (Γ density) is toxic in both subspaces (−166…+5463 eV home-X,
−500…+5883 eV bloch); `point_fock` + Δh(k) is catastrophic and *diverges with image shells*
(−1895…+53257 eV at one shell, −5974…+997172 eV at two — the direct Δh sums are unconverged for
α ≈ 0.05 shells, whatever their tight-basis gates say); `point_fock` alone is toxic under S(k)
filtering (−470…+5679 eV) and tame only under home-X at 1e-4. Whether the symmetric fixed point
is an attractor of the full map or a saddle is the seed experiment now running (chunk-1 density +
3% random Hermitian per-point perturbation, zero-sum across points; five passes read the
asymmetry's growth or decay). *It grew*: asymmetry 0.126 → 2.737 in five passes (≈ dmax —
fully broken), energy falling through the symmetric point (−142.014 Ha < −141.800 Ha), the
resulting per-point densities machine-precision Hermitian with imaginary parts to 0.1. The
symmetric fixed point is a saddle of the mesh map, and the mesh solution is genuinely
k-dependent. Convergence now proceeds warm from that seed (chunked 30-pass runs, same
collapse guards; σ = 0.01 retained while the iteration is far out). If the converged solution
still gaps, the gold edge is blocked on a symmetry-broken
*initial guess with the right basin* (the sp band sits ~10 eV too high in every Γ-seeded
construction tried) — a harder problem than convergence, and the honest current state of the
MP2+ rung. *Bands at the seed density* (scout6, through the mesh's own `point_fock` + home-X
operator, μ re-solved to the solver's 0.08347745 Ha exactly): the gap is closed — one
partially filled level per point within ±0.2 eV of μ (f = 0.42–0.66), the sp band crossing the
Fermi level as a metal should — but the interband edge sits high: minimum particle–hole gap
3.96 eV, ε₂ onset 3.9 eV, strongest peak 5.5 eV (η = 0.05 eV, eight-point mesh), against the
2.3 eV edge. The 5d bands lie ~4 eV below μ at this density (stationarity 0.97, five passes
past the perturbation); whether convergence pulls them to ~2.3 eV is what the warm chunked
run (mesh3) measures next, chunk by chunk.

*Drude instrument (landed ahead of the measurement).* `optics::drude_eps_delta` /
`with_drude` add the intraband term `Δε₁ = −ω_p²/(ω²+γ²)`, `ε₂ = ω_p²γ/(ω(ω²+γ²))` after the
interband KK transform — never through it: the conducting KK relation carries the free-carrier pole
separately, as exactly this term, so transforming the Drude ε₂ on the instrument's finite grid would
double-count its reactive part. Gated on the conductivity-route identity, the f-sum rule
`(2/π)∫ωε₂dω = ω_p²` (trapezoid + analytic tail), and the high-frequency asymptote; a pure-Drude
reading at Rakic's gold-fit parameters (ω_p = 9.03 eV, ℏγ = 0.053 eV) gives n < 0.2, k ≈ 4.15 at
589 nm against J&C's 0.27/2.94 (fixture `au-johnson-christy.txt`, interpolated; the 0.47/2.4 pair
earlier notes quoted is that table's ~550 nm neighbourhood) — the unscreened overshoot the
interband background exists to absorb. The fixture also gates the colour chain itself: J&C's visible
reflectance renders (1.00, 0.87, 0.64) through `cie_srgb`.
How ω_p is *computed* from the converged bands (Fermi-surface velocity sum) rather than fitted is
the rung after the edge lands; `omega_p_from_density` is the free-electron reading for when every
counted carrier is free.

### B3 — Matter: the electronic ladder, the generated table

**Generated-table / open-shell rung, 2026-12-19 — not an M2 completion claim.** `helicity-laws::generated_table` fills a bounded 1s…7p Madelung sequence to generate neutral configurations for Z=1…118, with explicit observed 3d promotions for Cr and Cu, and retains a Slater-screened hydrogenic first-ionisation baseline. `koopmans_ie_through_argon` now takes Z=1…18 through the Slater-integral RHF engine: unrestricted alpha/beta Fock matrices, Hund filling, and equal occupation across degenerate `m` components keep a partially occupied `p` shell spherical. H–Ne use a Z-scaled neon basis; Na–Ar use generated 1s/2s/3s and 2p/3p Slater functions. `delta_scf_ie_through_argon` also computes cation-minus-neutral total-energy differences in the same basis, and `delta_scf_ea_through_argon` computes neutral-minus-anion affinity without clamping negative values. Ne's negative HF affinity is gated to ensure an unbound noble-gas result is not hidden by a nonnegative clamp. Be is deliberately not sign-gated: this finite basis spuriously binds its anion (about +6.97 eV), a clear basis artifact, and its slow SCF convergence does not turn that result into a physical prediction. These give a first-three-period ΔSCF path as well as Koopmans' frozen-orbital estimate. The open-shell result is an average-of-configuration Hartree–Fock state, not a spin multiplet; it does not produce term energies or spin–orbit splitting. Neither basis family is converged or correlated. Tests cover exact one-electron H, open-shell carbon `2p²`, and the Na-to-Ar broad rise in addition to electron counts, capacities, and period lengths. Z=19…118 still use the explicitly labelled Slater baseline; no NIST-wide curve comparison has been made, other configuration exceptions remain, and the sodium D doublet plus the ten-molecule three-instrument criterion remain open.

Builds: solver stack, basis sets, relativistic treatment, the fidelity matrix, isotope handling.
Fixes: F5, F2.
Offline water optics: at 25 °C, using the rounded measured density 0.997 g/cm³ and sodium D-line index 1.333
([NBS J. Res. 19, p. 347](https://nvlpubs.nist.gov/nistpubs/jres/19/jresv19n3p347_A1b.pdf), consulted 2026-12-15),
Lorentz–Lorenz gives dimensionless indices **1.085262022 / 1.145801717** for STO-3G / 6-31G. PySCF 2.15.1
at the same geometry (98.93 pm, 100.02°) gives mean static polarizabilities **2.703832616 / 4.563921976 a.u.**
and indices **1.085262017 / 1.145801721**, within **5.32e−9** of the tree (gate **3e−8**). An independent Python
SI conversion agrees within **5.62e−12** (gate **1e−10**). The measured index would require **9.940632370 a.u.**
in this model. Adding only diffuse functions in the PySCF 6-31++G diagnostic raises the mean to **5.934817305 a.u.**
and the index to **1.191635173**: missing diffuse response explains part of the gap, not all of it. The finite-field
calculation is static and isolated-molecule RHF; it does not model optical dispersion or liquid-phase interactions.

Decides it on: H₂ at 74.14 pm and 435.99 kJ·mol⁻¹ (a 298 K atomization enthalpy, not `D_e` — see B3.5); water 104.45°, 1.8546 D, O–H 95.72 pm; ice at 0.9167 g·cm⁻³
floating on water whose density peaks at 3.98 °C; benzene C–C 139.7 pm; NaCl lattice energy −787 kJ·mol⁻¹;
ionisation energies H 13.598 / He 24.587 / Ne 21.565 / Cs 3.894 eV; Cl electron affinity 3.613 eV; **gold's
interband edge at ~2.3 eV with silver's above 3.5 eV**; mercury melting at −38.83 °C; n(water) = 1.333.
Exit: fidelity matrix published for every Z-band; three-instrument consistency on ten molecules; no element
outside its declared band.

### B4 — Nuclear data and networks

Builds: mass and rate ingestion (AME/NUBASE, ENDF, REACLIB), Q-values, decay chains, stiff network integrator.
Fixes: F1, F8.

**Landed first, because it needs no data: `helicity-state::reaction`.** A nuclide is `(A, Z)`; a reaction is a
multiset of each, and `Reaction::new` refuses one that moves either integer book, reporting which and by how much.
`Z` is signed and the electron is a nuclide `(0, −1)` for the reason a decay table gets typed wrong: `¹⁴C → ¹⁴N`
balances in nucleons and is one unit short in charge until the emitted electron is in the sum. Every ingested
rate will pass through this, so the balancing is structural rather than a test that exists to prove a table was
typed correctly. What it does not have is masses, so no `Q` of its own — that is the AME table, which is a dataset with a
licence and a revision, and therefore the next thing this block needs rather than the next thing it writes.
(It has since been computed, through the seam, at the end of this block.)

**The network followed: `helicity-laws::nuclear`.** A mass is a value with its table attached; a Q-value
computed across two tables is refused rather than averaged. `Chain` remains the reduced two-species transfer
helper for a reaction on a fixed bath. The new `ReactionNetwork` is the more complete first-order decay engine:
each owned channel retains its provenance and a full product multiset, the parent must match the single reactant
in a balanced `Reaction`, and every product must be present in the inventory. It evolves number abundances per
baryon and applies all products—including repeated products and leptons—instead of silently dropping coproducts.
Branching and cycles are assembled into `(I − dt·A)Y′ = Y` and solved by partial-pivot Gaussian elimination in
bounded 64-species/64-channel workspaces. Every accepted step checks baryon and charge conservation; an invalid
or numerically unsafe step leaves state untouched. `beta_minus_channels_from` now connects the existing
`DecaySource` seam: it applies the Release licence gate before reading source values, validates the half-life and
branch ratios, and retains dataset/revision on each generated channel. It infers only the unambiguous `A`-fixed,
`Z → Z+1` β⁻ signature; β⁺ and electron capture are not guessed from daughter identity. Gates cover full product
multiplicity, source provenance, Release refusal, atomic output-buffer refusal, synthetic branches/cycles, and
stiffness at `dt·λ = 10⁹`. Multi-reactant channels and unsupported decay modes are refused.
This completes the **closed first-order one-zone network rung**, not B4 as a whole: nonlinear multi-reactant
kinetics, temperature evolution, spatial transport, and evaluated AME/NUBASE/REACLIB network data remain open.

**And ENDF's own arithmetic, which is the first real evaluation in the tree's path.** `nuclear::endf` parses the
eleven-character float (`±1.234567±e`, the `E` implied, applied by repeated multiplication by ten so the bits do
not depend on a platform's `pow`) and implements all five interpolation laws the standard defines, keeping the
file's region table as structure rather than flattening it, because flattening would silently pick one law for
points the evaluator gave another. Three refusals: a number in any other form — **including `1.0E+5`, which is a
fine number and not the format**, so accepting it would mean the file had been rewritten on the way; energies
that **decrease**; and a log axis over a non-positive point, because `ln 0` is undefined and a threshold
reaction's first point is exactly where a log-log region begins. **Equal neighbours are permitted**, and that is
not laxity: the real ⁵⁶Fe capture section carries 850 keV twice — 3.156 mbarn below the step and 5.510 711 mbarn
above it — so a table demanding strictly increasing energies refused the evaluation as published. A step is read
from above, which is the side a rate integral wants.

**And the section walker, written against those bytes rather than a skeleton.** `identity` reads the MAT/MF/MT
record number from the nine columns at the end of every line, by fixed width, because the data columns' own sign
columns sit next to it and a whitespace split of a real card finds the wrong fields. `section` returns the
`MF=3` bytes between the head card and the `SEND`, refusing a section that runs into the next one instead of
reading a neighbour's data as its own. `cross_section` then walks the cards: `HEAD`, the `TAB1` head carrying
`NR` and `NP`, the breakpoint pairs **packed three to a card**, then `NP` `(E, σ)` pairs three to a card — and it
refuses a short section or a caller's buffer that is too small, never truncating, because a truncated table is a
wrong one that parses. The `SEND` card's six zeros cannot become a point: it is not inside the section at all.
Both packings were learned from the file; a summary would have put the data on the card after the head and given
the breakpoint card one pair.

The test fixture is the evaluation's own 57 cards
(`crates/helicity-laws/tests/fixtures/fe56-mt102.endf`), and **its SHA256 is the section's hash in the source
file** — so the tests run on the real bytes, not a transcription that merely looks right: 159 points, zero at
100 keV, the step at 850 keV, the last point at 1.5×10⁸ eV.

**And what that table is worth at a temperature.** `nuclear::rate` averages σ(E) over a Maxwellian —
⟨σv⟩ = √(8kT/πμ)·∫₀^∞ σ(x·kT)·x·e⁻ˣ dx, with x = E/kT — because a network asks for a rate and a beam asks for a
cross-section. Three things there are decisions rather than arithmetic. **The units are the file's**: ENDF writes
`MF=3` in electronvolts and barns, so `kt_ev` is in electronvolts and the answer is in m³ s⁻¹, because a table read
as MeV by a function that believes it is in eV is a silent factor of 10⁶ inside the exponent. **The integral is
taken in u = √x**, not in x: a `1/v` cross-section, which is what capture is near a threshold, makes σ·x behave as
√x at the origin, where Simpson's error falls as √h rather than h⁴ and the refinement stalls a long way from any
useful tolerance; in u the integrand is 2·σ(u²kT)·u³·e^{−u²}, smooth wherever the table is. And **the partition is
the table's own, with one-sided ends**: Simpson runs between consecutive tabulated energies, so the 850 keV step
lands on a boundary — and each piece takes its endpoint cross-sections from the table's *points* rather than from
`xs`, because at a repeated energy `xs` returns the value above the step, and using that as the left-hand piece's
right end would put the discontinuity back inside a panel, where it never converges. The returned `Average`
carries the *measured* relative change between refinements rather than an error formula that assumes a smooth
integrand and data without steps. The finite integral stops at x = 40, but no longer treats the omitted contribution
as zero: it reports a relative upper bound using the maximum tabulated cross-section at/above 40 kT and the analytic
Maxwellian tail weight `41·e⁻⁴⁰`, conditional on a constant extension above the last point.

**Two closed forms anchor the arithmetic, and both are tests**, because neither needs a table from outside the
tree: a constant cross-section must average to σ·√(8kT/πμ), and a `1/v` cross-section — which `LogLog`
interpolation reproduces exactly, so the table adds no error of its own — must average to a **constant,
independent of temperature**, checked at 1 keV and at 100 keV. The real ⁵⁶Fe table is then averaged at 30 keV,
the s-process thermal energy, with the reduced mass taken from A = 1 and 56; and the number is accepted because a
second, deliberately dumb midpoint rule over the same range agrees with it to the tolerance the test names. Two
schemes that agree are evidence. One scheme agreeing with itself is not.

**And the table a network actually reads.** `RateTable` is a `Table` with its units stamped on the outside — `kT`
in electronvolts, ⟨σv⟩ in m³ s⁻¹ — and one deliberate difference in behaviour: asking outside its range is
**refused**, where a cross-section table clamps, because a clamped rate changes a luminosity and says nothing
about it. `rate_nodes` fills a caller's buffer and writes nothing when it refuses; it also refuses a node whose
quadrature did not converge, above 1e-9 relative, so a table never contains a number with no quoted error behind
it. The interpolation law is the file's own `Interp`, so there is one implementation of what log-log means, and
the check that matters is that a `1/v` table's nodes are all the same number and interpolation *between* them
stays that number — which is the flatness a network leans on. The honest limit is measured too: ⁵⁶Fe capture
peaks between 10 and 30 keV, so a two-node table over that span stays inside its bracket and misses the directly
computed value by percent, and the test asserts the miss rather than the illusion that two nodes suffice.

**And the provenance is structural, not a convention.** `RateTable` has no constructor without a `Provenance`, and
`rate_table_from` takes it from a `CrossSectionSource` — `dataset`, `revision`, `redistributable`, and the section
itself, the same three fields `NuclideSource` carries — so the caller cannot attach the table to the wrong paper,
for the reason `mass_from` gives: a value and its table arrive together or not at all. The seam is also where the
licence decision lands: `admits(BuildProfile::Release, &source)` gates the rate path exactly as it gates a mass,
so `§6.2`'s "ENDF/B-VIII.0 ships" is enforced at the point the data is *used* rather than restated in a document.
The nodes' refusals are `EndfError`, carried inside `RateError::BadTable`, because a rate table and a
cross-section table should not be able to disagree about what a log axis may contain.

**And the multiplication that gets a rate into a network.** ⟨σv⟩ is a volume rate — m³ s⁻¹ — and a `Link` carries
λ in s⁻¹, so a table can compute a reaction rate and still not be able to fill one. `rate_constant` is that
bridge and nothing more: `λ = n·⟨σv⟩`, one multiplication, with the table's provenance attached. What it buys is
stated rather than hidden — the bath is a **reservoir**, not a species in the inventory, so the constant is exact
only while the reaction does not deplete it. For `n + ⁵⁶Fe → ⁵⁷Fe + γ` the neutron is that reservoir, and
`Chain`'s books close because the fraction that leaves the iron is the fraction that arrives at the capture
product. The error is honest in both directions: from an `Average` it is the average's own relative error,
unchanged by a positive density, and from a `RateTable` it is `None` — a table answers *between* its nodes, and
quoting a node's quadrature error there would be quoting an error for an interval nobody integrated. The test runs
the whole path: the real ⁵⁶Fe section at 30 keV, a neutron bath, the link it builds, and one backward-Euler step
against its closed form `X/(1 + dt·λ)` — with the explicit step the same link would have taken asserted *not* to
be what the chain did.

**And the rates that follow from a half-life.** `decay_constant` is `ln2/t½` from the crate's own `LN_2`, a
definition rather than a fit; `HalfLife::Stable` is a state, not a missing value, so asking a stable nuclide for
a rate is refused by name instead of returning zero — a zero rate would make a stable species merely slow, and a
model that wanted a slow decay would never find out. `link_rate` splits the rate by branch ratio and **refuses
ratios that do not sum to one** rather than normalising them, because normalising would silently rewrite somebody's
evaluation: the bound is 1e−6, loose enough for published percentages and tight enough that a dropped mode is not
a rounding. A caller's buffer too small for the branch list is refused, never truncated.

**And the seam they arrive through.** `NuclideSource` is the trait a player's dataset implements — `dataset`,
`revision`, `redistributable`, `mass_u` — with `admits(profile, source)` refusing a non-redistributable source
in a `Release` build and `q_value_from` attaching the *source's* provenance, so a Q-value through the seam
cannot be a mixture of tables even in principle. No install function, no registry, `no_std`: a backend has
nowhere to live but the caller's hands.

**And the first masses through that seam, which is where a Q-value stops being arithmetic and becomes a
nucleus.** The source is a test's, not the kernel's — `helicity-units::isotope`'s six masses, ¹H, ²H, ¹⁶⁻¹⁸O and
the neutron — because §6.2 says the evaluated table may not ship and the kernel's whole argument is that it
contains no table. What a player's own AME file would do, a `NuclideSource` in `nuclear.rs`'s test module does
first, and the seam cannot tell the difference: same trait, same provenance, same refusals. Four numbers come out,
each held by something that needs no published MeV.

- **n + p → ²H is 2.224 566 236 MeV**, and the same value computed the other way — as the deuteron's mass defect,
  `M(¹H) + m_n − M(²H)` — agrees to **1e−12 MeV**. Two roads, one arithmetic written twice, and a factor of two, a
  dropped electron (0.511) or a nuclear-for-atomic substitution (0.03 %) each show up as a violation. Per nucleon
  it is **1.112 MeV** against ¹⁶O's **7.976**: the deuteron is the loosest nucleus in this table by a factor of
  seven, which is why the first step of a star is the slow one, and ¹⁶O is the tightest of the three oxygens
  because it is doubly magic.
- **The reversal is the same number with the other sign**, to 1e−15 u rather than to the bit: the two sums add
  three terms in different orders, so IEEE does not promise the same bits and a test that demanded them would be
  testing a `for` loop.
- **A chain adds up.** ¹⁶O + 2n → ¹⁸O is **12.188 450 377 MeV**, which is ¹⁷O's two capture steps (4.143 080 and
  8.045 370) to 1e−12, the intermediate cancelling because both runs read the same digits for it. That is the
  property a network leans on: a path that arrives in two links must release what one link releases.
- **And the electron weighs nothing.** n → ¹H + e + ν̄ comes out at **0.782 347 MeV**, which is `m_n − M(¹H)` with
  the emitted lepton at zero in the sum — because an atomic mass already carries its Z electrons, and ¹H's
  electron *is* the one the reaction emits. The bracket around it needs no reference at all: a decay must release
  more than an electron costs (0.511 MeV) and less than two of them, and the wrong convention — counting the
  electron at `m_e` — gives **0.271 MeV**, below the electron's own rest energy, so it would report an allowed
  decay as forbidden. The test asserts that wrong number rather than describing it, which is the difference
  between a doc comment and a gate.

**What this is not.** ³H is not in the table, so D–T's 17.59 MeV is still out of reach; neither is ¹⁴C, so the β
decay every earlier test used as a plausible stranger is refused by name (`MassError::Missing`) rather than
answered; and no s-process Q-value can be computed, because ⁵⁶Fe is not there either. The six values are one
evaluation's, restated by a third party, and they are **pinned by nothing but themselves** — the deuteron's
2.2246 MeV is printed, not graded, and grading it needs a second source the tree does not have, which is what the
PySCF-style offline gate does for energies and what the AME file itself would do here. The numbers print under
`cargo test -p helicity-laws --lib nuclear -- --nocapture`, beside the arithmetic that produced them.

The four datasets it needs — **AME2020**, **NUBASE2020**, **ENDF/B-VIII.0**, **REACLIB** — are classed in
`src/classes.json` and were **read on 2026-12-16** (`DATA-LICENSING.md` §6.1). **ENDF/B-VIII.0 is OPEN** on a US
government-work basis, so the s-process half of this block can be built on it now. The other three are GATED on the
reading, not on the absence of one: AME and NUBASE publish no terms and their maker is in France, where the
database right does not need a page to exist; REACLIB is a compilation whose maker is a university. Those three
therefore arrive **through the seam** — a player-supplied dataset, the pattern §3.3 already defines — with a
computed mass model as the shipped default and every value it feeds marked `Derived`.

**The license gate is now enforced at each source-consuming entry point, 2026-12-19.** `mass_from`, `q_value_from`,
`decay_constant`, `link_rate`, and `rate_table_from` all require a `BuildProfile`; Release refuses a GATED source before
asking it for masses, branches, or reaction sections. Development may read a player's copy and preserves its source
provenance. The low-level arithmetic over caller-provided values remains available, but constructing a production
source path requires an explicit profile. In addition, `rate_table_from` now refuses a source section without
semantic channel/tail metadata and rejects requested temperature nodes whose integration window extends beyond the
tabulated maximum. `EndfCrossSectionSource` validates section identities and parses ZA, mapping audited neutron
MT=16 `(n,2n)`, MT=102 capture, and MT=103–107 light ejectiles; zero-below-first and constant-above-last behavior
remain explicit caller/source claims.

Decides it on: ²³⁸U 4.468×10⁹ a; ²³²Th 1.405×10¹⁰ a; ⁴⁰K 1.248×10⁹ a; ¹⁴C 5700 a; ²²²Rn 3.823 d; D–T Q =
17.59 MeV; ~200 MeV per ²³⁵U fission; the **neutron-lifetime tension** (bottle ≈ 878.4 s against beam ≈ 888 s)
reproduced as two numbers that disagree for the documented reasons.
Exit: half-lives within σ of the evaluated file; element and charge balance exact; the tension reported.

### B5 — Big-bang nucleosynthesis

Builds: the network at BBN conditions, weak rates, expansion history.
Fixes: F4 — this block is where the tension rule is tested first.
Decides it on: at fixed η₁₀ = 6.10 ± 0.06 and the published neutron lifetime — Y_p = 0.2470 and D/H ≈
2.44…2.53×10⁻⁵ (dataset-dependent, hence the ledger), N_eff = 3.044, and **⁷Li/H ≈ 5.6×10⁻¹⁰ against the
observed ≈1.6×10⁻¹⁰**. The gap is output, never input.
Exit: the published calculation is reproduced at the published inputs, and both tensions are printed.

### B6 — Recombination and the CMB

**Hydrogen thermal-history rung plus coupled helium-equilibrium extension.** `helicity-laws::recombination` takes
explicit flat-background parameters, a baryon-to-photon ratio, a hydrogen mass fraction, and source/revision/licence
metadata. `saha_hydrogen` solves hydrogen equilibrium; `saha_hydrogen_helium` now solves charge-neutral H I/II and
He I/II/III Saha fractions with caller-supplied, source-tagged helium ionization energies. Its tests check cold-neutral,
He II-dominated and He III-dominated limits, charge closure, source metadata, and release refusal for restricted
atomic data. `peebles_history` remains hydrogen-only: it starts from hydrogen equilibrium in the bounded 1450–1600
redshift interval, advances the one-level Peebles equation with RK4, then integrates Thomson optical depth backwards
from today and emits sampled visibility `e⁻τ dτ/dz`. The synthetic flat-cosmology gate places its maximum near
**z = 1.08×10³** with `x_e ≈ 0.117`; both history buffers are caller-owned and final output is staged.

This is explicitly an approximation: helium has equilibrium composition only and is not yet coupled into a
non-equilibrium history; the case-B recombination coefficient is the Pequignot fit in `T/10⁴ K`; there is no
reionization, and this calculates neither CMB spectral distortions nor anisotropies or the acoustic peak. Therefore
it does **not** decide the B6 exit. Builds next: non-equilibrium helium kinetics and coupling, improved atomic
rates/escape physics, tighter convergence and source audit, then photon decoupling and perturbation evolution.

Decides it on: T_CMB = 2.725 48 ± 0.000 57 K; a blackbody to the FIRAS limits (|μ| < 9×10⁻⁵, |y| < 1.5×10⁻⁵);
z_rec ≈ 1100; first acoustic peak at l ≈ 220; ΔT/T ≈ 1.1×10⁻⁵.
Exit: the blackbody emerges from the thermal history, not from a constant.

### B7 — Gravity, structure, and the star

**First structural rung landed, 2026-12-19: `helicity-laws::stellar`.** `integrate_lane_emden` solves the dimensionless
Lane–Emden equation for an explicitly supplied polytropic index `0 ≤ n < 5`, writing the centre-to-surface profile into
a caller-owned buffer. The centre uses the regular series through `ξ⁶`; classical RK4 advances with the caller's fixed
step; a cubic Hermite interpolant locates the first zero; and `−ξ₁² θ'(ξ₁)` gives the dimensionless mass. The result
retains both `n` and the step so it can be replayed. Tests cover the analytic uniform-density sphere (`n = 0`), the
`n = 1` sine solution (surface `π`, mass parameter `π`), refinement convergence, and typed refusals for invalid
indices, steps, and undersized output. `dimensionalize_lane_emden` now accepts explicit `K` and central density for
`0 < n < 5`, applies `a² = (n + 1)Kρ_c^((1−n)/n)/(4πG)`, returns `R = aξ₁` and `M = 4πa³ρ_cω_n`, and maps the
caller-owned profile to SI radius and density samples. `G` is the measured CODATA 2022 value and its uncertainty and
source travel with the result. The `n = 1` scales are checked against their closed forms and the carried `G`
provenance; dimensional refusals are tested to leave the output buffer untouched. The incompressible `n = 0`
limit remains dimensionless because this polytropic scaling is singular there. `ideal_gas_polytrope` now derives
`μ⁻¹ = Σ X_i(1 + Z_i)/A_i` and `K = k_B T_c/(μm_uρ_c^(1/n))` from an explicit source-tagged composition and central
state. It refuses a GATED composition in Release before reading its fractions, ships no default mixture, and carries
the composition source, revision, redistribution status, and atomic-mass-unit provenance into the EOS result. Its stated approximations are full
ionization, ideal-gas pressure only, constant `μ`, and `m_i ≈ A_i m_u`; there is no radiation pressure, degeneracy,
Coulomb correction, mass-defect correction, or uncertainty propagation. `ideal_gas_profile` emits the conditional
`T = T_c θ` temperature alongside the dimensioned radius and density; the central state remains caller-supplied.
`gross_reaction_power` combines one balanced two-ion reaction, an explicitly gated cross-section section, a gated mass
source for Q, and the gated composition to return gross W kg⁻¹ with all three provenances and the measured quadrature
error. It applies the identical-reactant factor and treats endothermic Q as negative. This is a local single-channel
source term, not a network; it does not model neutrino escape, deposition, transport, or depletion, and no evaluated
stellar reaction data has been added. `gross_reaction_power_profile` now evaluates multiple explicitly sourced
channels over the existing thermal profile in channel-major order, retaining per-radius/per-channel results and
provenance. It checks channel composition provenance against the EOS inputs, requires stable sources for its
validation-and-fill passes, represents the exact zero-density surface without inventing a zero-temperature rate, and
leaves output untouched on refusal. Before integrating, it requires source-provided MAT/MT reaction metadata that
matches the balanced channel, explicit zero-below-first and constant-above-last assumptions, and table coverage through
`40 kT`. The finite integral's omitted tail is bounded using the maximum tabulated cross-section at/above the cutoff;
the combined refinement estimate plus tail bound must pass the rate tolerance. This is conditional, not an independently
validated physical extrapolation: a source needing energy-dependent behavior above its last point is refused. The
`EndfCrossSectionSource` adapter requires both extension claims, validates an exact MF=3 section against its MAT/MF/MT
records, derives only audited MT=16 `(n,2n)`, MT=102 `(n,γ)`, and MT=103–107 light-ejectile channels from ZA plus
the incident neutron supplied from evaluation context, and refuses other projectiles and MT mappings rather than
guessing. MT=16's products explicitly include both outgoing neutrons and the `(A−1,Z)` residual, so `Reaction::new`
checks the integer balance; MT=103–107 residuals are derived by conservation and excited-state subranges are
collapsed to nuclide identity. The semantics are cross-checked against ENDF-102 Appendix B and the NNDC MT table.
The real ENDF/B-VIII.0 capture section remains the evaluated-data fixture; MT=16 and MT=103–107 mapping gates use
clearly labeled synthetic caller-supplied tables and claim no evaluated cross-section values. This is a generic caller-data adapter,
not a shipped dataset, and does not infer fusion channels. The profile does not sum channels into a deposited-heating
claim or add network evolution. The independent radial closure `integrate_gross_luminosity` consumes that
channel-major profile and the same density samples, integrates `ρ ε` and `ρ` shell-by-shell in the volume coordinate
`r³`, and emits cumulative enclosed mass/luminosity plus per-channel and total surface integrals. Each channel result
retains MAT/MT, reactants, Q-mass provenance, rate provenance, composition provenance, and licence declarations;
radial metadata drift within a channel is refused. An analytic synthetic two-channel gate includes an endothermic
(negative-Q) source and checks the closed spherical integral, channel sum, provenance retention, cumulative profile,
malformed-layout refusal, and untouched outputs on short-buffer refusal. These are gross source integrals only; they
do not establish that nuclear energy is deposited or escapes at the surface.

**Scope boundary:** dimensional outputs and local rates are conditional on caller-supplied sources and central-state
inputs, not a solar model and not fitted values. No calibrated mass, radius, opacity, luminosity, or neutrino flux is
inferred from observation. The full B7 exit remains open.

Builds next: keep additional MT mappings unsupported until their semantics and source provenance are independently
audited. The current adapter does not map charged-particle fusion channels or supply evaluated stellar data. No
deposition or transport has been added; those laws remain out of scope at this stage. Hydrostatic/thermal evolution,
a stellar network, gravitational instability, and Jeans collapse remain later steps.
Fixes: F3 — this is where a calibrated parameter is admitted in the open.
Decides it on: L☉ = 3.828×10²⁶ W and T_eff = 5772 K from a cloud, not a placed object; solar neutrino fluxes
pp 5.98×10¹⁰, ⁷Be 4.79×10⁹, pep 1.44×10⁸, ⁸B 5.25×10⁶ cm⁻²s⁻¹ against Borexino's 2.7 % ⁷Be and ⁸B
5.68×10⁶ cm⁻²s⁻¹; solar calibration reproducing R☉ and L☉ at 4.57 Gyr with α_MLT stated.
Exit: the Sun is found by collapse; its light is the network's; the neutrino flux is the same number's other face.

### B8 — Bulk matter and surfaces (the reading layer)

Builds: bonding → bands → phases; dielectric response from composition; thermal networks; the scene-referred
buffer and the declared display transform.
Fixes: F6, F7.
Decides it on: water's specific heat 4.18 J·g⁻¹·K⁻¹; copper's conductivity 401 W·m⁻¹·K⁻¹; Wien peak at 9.66 µm
for 300 K; Stefan–Boltzmann 5.670 374 419×10⁻⁸ W·m⁻²·K⁻⁴; a measured U-value for a real wall assembly.
Exit: a spectrometer pointed at a pixel reads the physical spectrum to the declared tolerance; the image inverts
before display.

### B9 — Instruments, the closure ledger, the player

Builds: the player's metrology, the published closure table, the T3 budget, the tension report.
Fixes: F10.
Decides it on: standard gravity 9.806 65 m·s⁻²; local g from the geodetic model; boiling point against altitude;
and the single number this entire project exists to make meaningful — **the fraction of observable classes in
which a measurement made inside the world reproduces the published one within its uncertainty.**
Exit: the table is published, and every row names its dataset, its revision and its tier.

---

## Part C — the contract for "tested against the real world"

1. **Ingested, never typed.** Battery values come from pinned datasets at build time. This turn's own α⁻¹ spread
   is the argument.
2. **Inputs external, outputs free.** Where the world disagrees with a published calculation, the disagreement is
   printed. A model that agrees with everything has been tuned.
3. **Exact means bit-exact** for the defining constants, and **within σ** for the measured ones — never "close
   enough".
4. **Every block has a killing test** (the Hercules step): something that a plausible fake would pass and the
   real mechanism cannot fail.
5. **Two classes of observable** — invariant and statistical — so chaos is never mistaken for error.
6. **The unknown is displayed.** Every refusal is a row in the same table as the successes, because a table that
   lists only wins is the oldest fake of all.
