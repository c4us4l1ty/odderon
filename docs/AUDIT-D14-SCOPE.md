# Audit D14 — the two deferred items, scoped

**Status: plan. Nothing in this file is built.** This is the decision-grade scope of the two audit
items D14 deferred (`docs/DECISIONS.md` D14: *"binding `Books` to law instances"* and *"the
four-layer replay-verification architecture"*), written so the owner can accept, trim or reject them
without reading the audit. Every "what exists today" line below was verified against the tree on
2026-12-22; where the audit's claim and the tree disagree, the tree wins and says so.

Neither item displaces the M0–M6 order. Both are gated work with their own acceptance batteries;
nothing lands without the gates passing, and no gate is loosened to make an implementation fit.

---

## Item A — the books bound to the law, and transitions that commit or refuse

### What the audit claimed, and what the tree actually does

Claim (§II/§XI): the ledger is accounting without enforcement — `System::step` measures a drift and
never binds the law's declared `Books` to the books, and the ledger's movers take a caller-supplied
mask, so any law's books can be moved with any mask.

The tree, verified:

- `Law` declares `MOVES: Books` and `ID: &'static str` plus `accumulate`/`energy`. `System::new`
  refuses a law that does not declare `MOMENTUM` — but that is the *only* binding that exists.`
- `Ledger::move_energy(de, mask)` etc. take `mask` from the caller. Nothing asks the law for its
  `MOVES`. A caller that writes `Books::ENERGY` into a `move_momentum` mask is accepted if it
  contains `MOMENTUM`.
- `System::step` never calls a ledger mover. `System::audit()` reads `ledger.energy()` — which holds
  exactly the initial energy, opened once at construction — and compares it to the law's current
  `energy()`. So `System::audit()` **is** the drift, restated through the books. The momentum and
  angular books stay `0` forever; their audits compare stored construction-time vectors directly.
- The machinery *is* used downstream, honestly, where the stakes are real:
  `tests/conservation.rs` drives `helicity-astro`'s closed-form Kepler solver and its adaptive
  DP5(4) integrator under J2+J3+J4 with a `CONSERVATIVE = Books::ENERGY` grant, audits every accepted
  step (`integrate_zonal_observed` callback), and asserts a run that must pass and one that must fail.
  Enforcement-by-gate exists there; it does not exist inside `helicity-state` itself.

So the audit's diagnosis is correct for `helicity-state` and imprecise as a blanket statement: the
ledger is a real instrument whose usage pattern varies by layer, and the missing piece is a
*capability*, not a design epiphany.

### A1 — bind the books to the law (small, contained, recommended now)

**Design.** Introduce a short-lived capability token minted only from a law:

```rust
/// The right to move the books one law is granted, for one transition.
/// Constructed only from a `Law` implementation; carries exactly that law's `MOVES`.
pub struct Grant<'law, L: Law + ?Sized> {
    mask: Books,
    law: core::marker::PhantomData<&'law L>,
}
impl<L: Law> Grant<'_, L> { pub(crate) fn mask(&self) -> Books { self.mask } }
```

- `System::step` (and `System::new`) mint one `Grant` per transition from the law itself.
- Every `Ledger::move_*` gains a sibling `_with(de, &Grant<L>)`; the `mask` argument form is
  deprecated to `pub(crate)` or cfg'd to tests — callers outside the crate cannot fabricate a grant.
- `System::step` **books what actually happened**: after the half-kick/drift/half-kick it computes
  the energy delta the law reports for this step and either (a) routes it through
  `ledger.move_energy_with(delta, &grant)` when the law books it, or (b) — the honest default for a
  conservative law — books nothing and leaves the audit to measure rounding against the deposit,
  exactly the `tests/conservation.rs` convention. (b) is the current physical semantics; (a) is what
  an *open* law (expansion, drag, insolation) needs.
- `System` gains `step_committing()` alongside `step()`: after the audit, it **rejects** the commit
  (returns the old state alongside a structured refusal) when the residual exceeds a caller-set gate.
  Default stays report-only — a replay's bit-identity must not depend on a runtime residual, or the
  credential becomes a number a server asked you to trust.

**Acceptance gates.**

1. A law that declares only `ENERGY` cannot move the momentum book through any public API (compile
   error or typed refusal — not a runtime assert buried in a test).
2. Every existing `conservation.rs` row passes unchanged — the gate bounds were not moved.
3. `System::audit()` on a 10 000-orbit Sun–Earth run reads the same relative residual as
   `StepReport::drift` (the books and the step are the same instrument).
4. `step_committing` with a tightened-enough gate refuses a deliberately wrong law (e.g. a gravity
   law with a 1 % energy source term) and commits the honest one.
5. `wasm32-unknown-unknown` build still green; golden hash unchanged (the dmath fingerprint is a
   different object and is not touched).

**Honest cost.** One file touch in `helicity-state` (dynamics.rs), one in `ledger.rs` (grant +
minting), new tests in both, one row added to `tests/conservation.rs`. Order of magnitude: a day,
most of it fighting the borrow checker on the token lifetime, not the physics.

### A2 — the full transactional transition (large, sequenced behind A1, not now)

The audit's §VI/XII proposal made real: a `Transition` abstraction
`T(S_n, Δt, θ) -> (S_{n+1}, ΔQ, R, P)` with committed-or-refused semantics, a solver context carrying
absolute time (today `Law::accumulate` receives **no time argument at all** — verified; that is a real
gap for time-dependent forcing), and a typed failure taxonomy (`InvalidInput`, `NonConvergence`,
`Overflow`, `LossOfValidity`, `ConservationViolation`) returned structurally instead of `panic!`.

**Why not now.** It is a redesign of the `Law` trait — every implementor (gravity today; nuclear and
stellar paths consume `helicity-state`'s integer types) gets a new signature. It is strictly larger
than A1, and A1's gates will tell us whether the capability token is the right shape before A2 builds
on it. Scoping A2 now would be architecture astronautics with A0 evidence.

**What A2 must not do.** It must not route the astronomical propagators, the stellar solver and the
electronic-structure surface through one integrator. One theory ≠ one method (the audit's own §VI
concession); A2 is a *contract*, not a unifier.

---

## Item B — replay verification in four layers

### Layer 1 — arithmetic determinism (exists; this is the strong layer)

`helicity-dmath` covers 34 probe inputs per function, native vs wasm32 CI-compared, golden hash
`0xd61216696e45d805` committed. Kernel-policy lint enforces no host libm (rules 1–6,
`docs/DETERMINISM.md`).

**What is missing (scoped, cheap):**

1. **Special-value probes.** The 34 probes hit reduction branches; they do not pin `±0`, subnormals,
   `±∞`, `NaN` payloads, or the rounding at the table seams. Add a probe class; CI gate unchanged.
2. **A cross-architecture claim boundary.** CI runs ubuntu-x86_64 + wasm32. There is **no aarch64 or
   ARM runner anywhere in this repository.** `DETERMINISM.md` must state that the armed claim is
   *x86_64-native ≡ wasm32-on-this-CI*, not *every platform*, and `README`'s claim is scoped the same
   way. (Adding an ARM runner is a CI-provider decision for the owner, not a code change.)

### Layer 2 — solver determinism (half-built; finish the identity)

Exists: `System::fingerprint()` (now including the step count — D14 fix), bit-identical replay tests
(`a_replay_is_bit_identical`, `energy_and_both_momentum_vectors_close_over_one_full_period`),
`steps()` accessor, CI golden-hash.

**Scoped gaps:**

1. **`ReplayIdentity`** — a serialisable, hashable record: engine build identity, `Law::ID` + law
   parameters as bits (`g`, …), `dt` as bits, `N`, per-body bits, data revision digest, and the step
   count. `fingerprint()` covers bodies+steps; the identity covers everything a replay needs that is
   *not* the bodies. Pure additive API; nothing existing changes semantics.
2. **Convergence-decision logging.** A replay that re-runs an adaptive solver must re-take the same
   branches. DP5(4)'s accept/reject decisions are deterministic given identical arithmetic (Layer 1
   says they are), so the *check* is: run the zonal integrator twice from the same `ReplayIdentity`,
   hash both accepted-step sequences, compare. One test file.

### Layer 3 — world determinism (the bundle; design + a checker, not a framework)

**The bundle** (`ReplayBundle v1`, JSON, schema-owned by the repo):

```
H_engine   # engine build identity (semver + git sha of the build)
H_data     # per-dataset revision digests — the CLASSES manifest + M2-REFERENCES already carry these
H_config   # solver config: method, tolerances, dt/max-steps, seed policy
I          # initial state: bodies, epoch/coordinate type (UTC/TDB/cosmic — typed, see D14 §V note), inputs/event sequence
E          # evidence: expected state hashes at declared step/epoch checkpoints + residual summaries
```

**Deliverables.**

1. `docs/REPLAY-FORMAT.md` — the format, the epistemic status rules for `I` (measured vs assumed
   inputs must be typed via the existing `Prov` sum type, already in `helicity-astro::provenance` —
   the audit asked for epistemic status; the tree has it as a *type*; the bundle carries it),
   refusal cases (missing digests, unknown law ID).
2. `tools/check-replay.mjs` — validates a bundle against the schema, recomputes H_data digests from
   the manifests, and refuses `complete` claims without checkpoints. CI-gated like the other checkers.
3. **One exemplar end-to-end**: the Sun–Earth 1 000-step replay as a checked-in bundle + a test that
   rebuilds it bit-for-bit.

### Layer 4 — artifact determinism (one vertical exemplar, PySCF-pattern)

Independent re-derivation of one bundle's `E` using a **different code path**: e.g. the bundle's
final orbital period recovered from `helicity-astro`'s closed-form f/g Kepler solution versus the
`helicity-state` leapfrog trajectory — two propagators that share no stepping code, agreeing within a
declared tolerance at a declared epoch. The analogue of "PySCF is the oracle for the molecule
gates": the fourth layer for the orbit leg.

**Not scoped for this round:** any third-party machine reconstruction (needs an external runner and a
release bundle; that is a release-engineering problem, and it belongs to the `Survey`/second-player
track, not to this crate).

### What none of the four layers proves

- Physical correctness (determinism ≠ validity — the audit is right; the molecule gates carry that
  leg against PySCF, the closure battery carries it against reality).
- ARM/aarch64 agreement (until a runner exists; the claim boundary above says so).
- That the bundle schema covers the *whole* world (event ordering across domains is only as complete
  as Layer 3's event model; the exemplar covers the orbit leg only).

### Order and honest cost

| Slice | Content | Cost (order) |
| --- | --- | --- |
| B-L1 | special-value probes + CI claim-boundary wording | hours |
| B-L2 | `ReplayIdentity` + double-run DP5(4) branch-hash test | a day |
| B-L3 | `REPLAY-FORMAT.md` + `check-replay.mjs` + Sun–Earth exemplar | 1–2 days |
| B-L4 | orbit bundle closed-form-vs-leapfrog cross check | hours–a day |
| A1 | grant tokens + bus commits | a day |
| A2 | transactional Transition + solver context + typed failures | days; sequenced behind A1 |

**Suggested order:** A1 → B-L2 → B-L3 → B-L4 → B-L1 → A2, *after* M2 closes (the M0–M6 ladder is
the standing order; none of this displaces an M2 gate). A1 is the only slice small enough to ride
along into the next milestone's instrumentation work.

## Decisions needed from the owner

1. Adopt A1 now (rides the M3 instrumentation path) or hold both items entirely for a scheduled leg?
2. ARM runner for the determinism claim (GitHub/self-hosted/neither), or keep the claim boundary as
   written?
3. Should `REPLAY-FORMAT.md` + `check-replay.mjs` be binding (CI-enforced for release artifacts) or
   advisory (documented only) until the second player exists?
4. `step_committing()` reject-on-residual: report-only forever, or opt-in per call site?
