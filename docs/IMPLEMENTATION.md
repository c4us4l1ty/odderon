# Implementation — how the physics is actually built

> **Status: plan, 2026-12-13.** The technical layer under [`GENESIS.md`](GENESIS.md) and [`BLOCKS.md`](BLOCKS.md).
> Concrete crates, types, numerics, data pipeline and test machinery, written against the constraints this repo
> already enforces. No code.

**Ordering correction, accepted:** the star is not a starting point, it is an *attractor*. Nothing in this plan
constructs one. §9 shows what the final block contains instead, and why that is the stronger claim.

---

## 1. Constraints inherited, not chosen

Everything below has to live inside rules the repository already enforces (`ci/kernel-policy.sh`):

| rule | consequence for physics |
|---|---|
| R1 transcendentals only from `helicity-dmath` | `exp`, `ln`, `pow`, `sin` in any rate or EOS call come from one file. Physics becomes bit-identical on every engine — the asset that makes measurement reproducible |
| R2 time is an argument, `i64` µs since J2000 | **cannot represent cosmic time** — see §6, this rule needs amending |
| R3 no `HashMap` | every accumulation has a fixed order; sparse state is indexed vectors |
| R4 no presentation | physics crates never import the shell; readings are data, not draw calls |
| R5 zero binary assets | data tables are **generated Rust source**, not `.bin` files; no textures, ever |
| R6 `no_std` kernel | static slices and fixed-capacity structures; no allocator in the hot path |

**A seventh constraint, discovered by reading the manifests:** the kernel has *zero third-party dependencies*
today. This plan adds none. Linear algebra, radix sorts, interpolation and RNG are hand-written and small —
dense LU for a 30-species block is eighty lines, and Philox4x32 is forty. That keeps determinism ours, keeps
`DATA-LICENSING.md`'s "100 % commercially legal" claim true of the shipped binary, and keeps the build time flat
as the physics grows.

Two existing assets are reused rather than rewritten: `helicity-astro/src/provenance.rs` (`Prov` as a sum type —
`Measured{σ} | Defined | Derived | Assumed | Unknown`) is promoted to the units crate and becomes the type of
*every* number in the world; `helicity-dmath` is the arithmetic every law computes with.

---

## 2. The dependency graph — why the star is last

```
L0 units, constants, provenance, revision ledger
 └─ L1 state · ledger · clock · propagator
     ├─ L2 quantum substrate (ensembles, sampling, decoherence)
     ├─ L3 matter (electronic ladder → the periodic table)
     ├─ L4 bulk continua (EOS, radiation transport, conduction, 1-D flow)
     │   └─ L5 nuclear data and networks (masses, rates, decays)
     │       └─ L6 cosmology: expansion → BBN → recombination → CMB
     │           └─ L7 structure: Jeans instability → collapse → hand-off →
     │               ★ stellar structure as a boundary-value problem
     │                   ├─ L8 surfaces and materials (the reading layer)
     │                   └─ L9 instruments and the closure ledger
```

A layer may only import from below. That is checkable by a build-time dependency assertion, and it is the
mechanical version of "stars are emergent": **no line of star code can exist before the machinery that makes
collapse possible exists, and the star is the equations' fixed point, never an object placed in the world.**

---

## 3. The crates

Six, by dependency layer — not by domain. A new phenomenon is a new *file*, never a new crate; a new crate is a
new claim on the dependency graph and has to earn it.

| crate | contents | est. lines |
|---|---|---|
| `helicity-units` | dimensioned quantities, exact SI, `Prov`, `Revision`, `Dataset` | 600 |
| `helicity-state` | state tree, band storage, ledger, `CosmicTime`, epochs | 900 |
| `helicity-laws` | the `Law` trait, one file per law, `Deriv`, `LedgerMask` | 1,400 |
| `helicity-propagate` | integrators, step control, epoch hand-off, symplectic gravity | 900 |
| `helicity-data` | manifest, `build.rs`, generated tables, subset policy | 500 + generated |
| `helicity-closure` | the battery, the measures, the report | 700 |

`helicity-astro`'s `thermal.rs` and `frames.rs` **migrate** into `helicity-laws` rather than being duplicated —
two implementations of one law is the failure `integrate.rs` already warns about in its own header.

---

## 4. The types

### 4.1 Units are checked at every operation — but at runtime, not by the compiler

The intended design was `Q<const M: i8, …>` with `Mul` producing `Q<{M1 + M2}, …>`, so a bad conversion would
not compile. That needs `generic_const_exprs`, which is **not stable on the pinned 1.83 toolchain**, and the
alternative — a newtype per derived unit with hand-written impls — is O(units²) code for a checker whose whole
job is to catch a category error that happens once per formula.

Built instead (as shipped in `helicity-units`):

```rust
pub struct Dim { pub e: [i8; 7] }            // kg, m, s, A, mol, K, cd
pub struct Q   { v: f64, d: Dim }            // a value that knows its dimension

Q::add/sub   -> panic naming both exponent vectors on a mismatch
Q::mul/div   -> exponents add/subtract; no checking needed, the result is whatever it is
Q::scale     -> the only sanctioned way to multiply by a bare number
```

One array comparison per addition. A dimension error is caught at the first operation that mixes units, in the
test that exercises the formula — not at compile time, and that is a real loss. What survives is the part that
matters most in practice: `expect(dim, "σ_SB")` at a function boundary, so `π²k⁴/(60ħ³c²)` proves it produced
W m⁻² K⁻⁴ rather than merely producing a number. If the toolchain ever admits const-expression generics, the
upgrade is contained to two files.

### 4.2 A law, and what it must declare

```rust
pub trait Law {
    const ID: LawId;
    const TIER: Tier;                  // T1 measured · T2 derived-untested · T3 speculative
    const KIND: Kind;                  // Derived | Closed { calibration: &'static str }
    const MOVES: LedgerMask;           // which books this law can change
    fn domain(&self) -> Domain;        // band + validity range; outside it, the law refuses
    fn rate(&self, s: StateView<'_>, t: CosmicTime, out: &mut Deriv);
}
```

`MOVES` is enforced by the ledger, `domain` by the propagator (a rate requested outside its domain is an error,
not a zero), and `KIND` is what makes §F3 honest: a `Closed` law must name its calibration target, and the
closure table prints it.

### 4.3 The ledger: exact where exact is possible

```rust
pub struct Ledger {
    // discrete books are integers — conservation is then exact, not "to rounding"
    nucleons: i128,
    charge_e:  i128,
    baryons:   i128,
    // continuous books are compensated sums
    energy:    Neumaier,
    momentum:  [Neumaier; 3],
    angular:   [Neumaier; 3],
    entropy_production: Neumaier, // must be >= 0 every step
    open:      [Neumaier; 1],     // the declared expansion term (F9)
}
```

Nucleon number and charge are **integers**, so "element balance exact" is a statement about integers, not about
f64 luck. Energy is compensated and closes to 1×10⁻¹⁵ relative *within a freely-falling frame*; under expansion
the difference is booked to `open` with its cause, and a step that moves energy without a legal `open` entry is a
hard failure.

---

## 5. Numerics, chosen per law and stated

| problem | method | why |
|---|---|---|
| gravity, few bodies, long integration | symplectic leapfrog, fixed step | bounded energy error over 10⁴ orbits; the existing closed-form/`DOPRI` pair stays as the reference |
| gravity, planetary + J2–J4 | `j2::propagate_j2_secular` (exists) | closed form, no integration |
| nuclear networks (stiff, 10²–10⁴ species) | Radau IIA (5th order), dense LU via `nalgebra`-free fixed-size blocks | stiffness ratio 10¹² at BBN temperatures |
| chemistry equilibria | Gibbs minimisation (Newton on the Lagrangian), CEA tables as `Closed` | already the doctrine in `LAWS.md` |
| electronic structure | Roothaan–Hall SCF + DIIS, then a build-time DLPNO-CCSD(T) oracle | the ladder from `PHYSICS.md` §4 |
| radiation transport | discrete ordinates (S_N) on the mesh; Monte Carlo only where geometry wins | deterministic by construction, which R3 wants |
| conduction/flow | implicit Crank–Nicolson, tridiagonal | unconditionally stable at the step sizes the sim clock uses |
| expansion | comoving coordinates, `a(t)` integrated separately | redshift becomes arithmetic, not a fudge |
| statistical physics | Philox4x32 counter-based RNG, seed in the state | replayable; counter-based so parallelism cannot reorder it |

**Cost of R1, and its fix.** A nuclear network evaluates `exp` per rate per step; `helicity-dmath`'s `exp` is
bit-identical but slower than libm. So rate constants are **pre-tabulated in ln k over T₉ on a mesh**, and
evaluated at runtime by monotone cubic interpolation — arithmetic only. That is a `Closed` contraction with a
declared error, checked against direct `dmath::exp` evaluation in the battery. The rule is general: *hot loops
interpolate verified tables; the tables are regenerated from the exact function in CI.*

---

## 6. Time — a defect found while writing this

R2 fixes time as `i64` microseconds since J2000. It cannot hold the universe:

- `i64` µs overflows at ±292,000 years. **Recombination is at 380,000 years.** The CMB block would fail on
  arithmetic, not physics.
- BBN needs microsecond resolution at t ≈ 1 s and nanosecond-ish resolution at 10⁻⁶ s; a stellar lifetime needs
  seconds at 10¹⁷ s. One scale cannot serve both.

**Fix:** `CosmicTime { epoch: Epoch, t: i64 }`, where each epoch declares its unit and its range, and hand-off is
an explicit, tested operation:

```rust
pub enum Epoch { Planck, Bbn, Recombination, DarkAges, Stellar, Present }  // + game epochs
```

Physical laws take `CosmicTime` and are free to interpret it in their epoch; cross-epoch comparisons go through
`to_seconds() -> f64` with a declared precision. This is also the honest resolution of the "one clock" claim from
`PHYSICS.md` §7: one *logical* time with epoch-local representations and exact, tested boundaries. R2 keeps its
purpose — no wall clock in the kernel — and gains a range.

---

## 7. Data: ingested, hashed, generated, subset

```
data/manifest.toml
  [[dataset]]
  id = "codata-2022"                     revision = "2022"
  url = "https://physics.nist.gov/cuu/pdf/wallet_2022.pdf"
  kind = "constants"                     licence = "public-domain (US Gov)"
  sha256 = "…"                           retrieved = "2026-12-13"
  subset = "all"                         omitted = []
  [[dataset]]
  id = "reaclib-2026-06"                 revision = "2026-06-01"
  kind = "thermonuclear-rates"           licence = "per-rate, see DATA-LICENSING.md"
  subset = "closure(pp, cno, bbn, s-process, r-process)"   omitted = "24,118 rates"
```

`build.rs` verifies the hash, parses, and emits `$OUT_DIR/tables/*.rs` — `pub static RATES: [Rate; N] = […];` —
so the kernel gets static slices, R5 is respected, and no file IO exists at runtime. Three policies:

1. **Subset by closure, not by convenience.** The game ingests the reaction closure it can actually reach, and
   the manifest records what was omitted and why. Ingesting all 74,500 REACLIB rates to use 4,000 is the
   bloat the user vetoed, in bytes rather than lines.
2. **Every row carries a revision.** The battery names a revision; the test compares against that revision; mixed
   revisions fail the build.
3. **Licence is a build gate.** A dataset without a `licence` field does not compile into the build.

---

## 8. The battery is the test suite, joined at compile time

```
battery/b0-metrology.toml
  [[row]]
  id = "alpha-inv"        class = "measured"     tier = "T1"
  value = 137.035999177   sigma = 0.000000021    unit = "1"
  dataset = "codata-2022" tolerance = "1 sigma"
  measure = "units::tests::alpha_inverse"        # must exist, or the build fails
```

`helicity-closure` generates a `match` over row ids to measure functions. A row without a measure does not
compile; a measure without a row is dead code reported by the same build. **You cannot add a claim without an
instrument, or an instrument without a claim.** `cargo test -p helicity-closure -- --report` prints the table:
row, tier, class, measured-vs-published, pass/fail, and the T3 budget line.

---

## 9. The star, as the last block — and what it contains

No block contains a star. L7 contains:

1. **A collapse stage.** A self-gravitating cloud (grid or SPH) with the L4 cooling function and the L5 network:
   gravity vs pressure vs radiation loss. It is unstable above the Jeans mass and fragments; the block's job is
   to produce a *first core* and then stop, because 3-D collapse to a main sequence is unsolved at any budget
   and pretending otherwise would be the biggest lie in the project.
2. **A hand-off.** At the point where the core is nearly hydrostatic, the state becomes the initial guess for a
   1-D boundary-value problem on ~1,000 shells — the four structure equations (hydrostatic, continuity,
   transport, generation), Henyey relaxation, opacity/EOS from the L4 tables, nuclear heating from L5.
3. **The fixed point.** The solution is the attractor. Nothing is placed, nothing is coloured, no luminosity is
   written down: `L` and `T_eff` are *unknowns* on the mesh.

The test is therefore not "does our star model match the Sun" — it is:

> seed a cloud of 1 M☉ with BBN composition and solar Z/X; integrate; read the converged state; compare
> `L = 3.828×10²⁶ W` and `T_eff = 5772 K`, with pp/⁷Be/pep/⁸B fluxes against Borexino's 2.7 %.

If any of those numbers were authored anywhere, that test would be meaningless, and the kill-list in
`BLOCKS.md` Part C is what keeps them out.

---

## 10. The first PR — small, and it decides everything after it

`helicity-units` + the B0 battery + the closure report. Concrete contents: the dimensioned `Q` type; exact SI
constants as `const`; `Prov` moved from `helicity-astro` with its tests; `Revision`/`Dataset`; ~40 battery rows
of CODATA 2022 and PDG values; `helicity-closure` printing the table; one CI step.

Acceptance: `bash ci/kernel-policy.sh` clean (R1–R6 preserved); `cargo test -p helicity-units -p helicity-closure`
green; the exact constants **bit-exact** by construction; every measured row within 1σ of its pinned revision;
and the report shows zero borrowed digits — every value came out of a table that was hashed on the way in.

Deliberately not in it: any dynamics. B0 is metrology, and metrology is the only block where being wrong is
invisible in every later test.

---

## 11. Kill criteria per layer

A layer that cannot meet these does not get built further; the *plan* is what fails, and that is the point of
building in this order.

| layer | killed if |
|---|---|
| L1 | books cannot close to 10⁻¹⁵ over 10⁴ orbits without special-casing |
| L2 | sampling cannot reproduce a published distribution within its statistical error at fixed seed |
| L3 | any element band cannot reach its declared accuracy, and the fidelity matrix cannot be printed honestly |
| L4 | a `Closed` law's calibration target is not itself a measurement |
| L5 | a subset cannot reproduce the full-library result on the reactions it contains |
| L6 | BBN at published inputs cannot reproduce the published calculation before the gap is discussed |
| L7 | the converged solution depends on the initial guess — which would make it a fit, not a fixed point |
