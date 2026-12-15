# Helicity

> A real aerospace workstation and a real universe, disguised as a summer afternoon.

A browser simulator of astronautics, astrodynamics and space-company economics that runs on a 2015
laptop with integrated graphics — and produces artifacts a real engineer can audit: a committed
prediction, a debrief, a technical report, an exported GMAT script or NASA CEA deck.

**Status: built, block by block.** P0–P5 are all merged to `main`: the spine (P0), the pad (P1), the
mark (P2), flight and comms (P3), the archive (P4), and the failure-design layer — the anomaly
drawer, the logic rack and the E_an rating (P5). P5 now includes the J2+J3+J4 zonal-harmonic
propagator for the rendezvous case, a Dormand–Prince 5(4) adaptive integrator of the full Earth
gravitational field (point mass + J2 + J3 + J4), cross-checked to conserve energy and self-consistent
to under 50 m over 7 days at LEO. The kernel also solves Lambert's problem (two positions + time of
flight → transfer velocities) via the y-parameter universal-variable method, validated against the
Vallado/Curtis published solution to ~1e-9 relative with the 180° degenerate case solved directly,
and models the first-order Schwarzschild periapsis advance (relativistic corrections) — reproducing
the published 43.0″/century precession of Mercury from first principles. The **ecliptic frame**
implements the ICRF ↔ ecliptic transformation as a pure rotation about the x-axis by the obliquity
of the ecliptic (IAU 2006), and the **Hohmann transfer planner** — the first module to use it —
plans interplanetary transfers between two co-planar elliptical orbits: the transfer ellipse,
departure and arrival Δv, transfer time, and phase angle, with an ICRF → ecliptic inclination
transformation so published planetary elements can be fed in directly. The kernel is pure `no_std`
Rust compiled to WASM; the page is a single `web/index.html`; every
block ships a CI gate (`tools/check-*.mjs`) that someone else can run.

Three laws were added on 2026-12-03, after reading the build against the brief, and none of them is
implemented yet: **law 9 — nothing drawn is inert** ([`docs/INTERACTION.md`](docs/INTERACTION.md)); the
scale contract behind the 4,000 ly world, which is a *data* problem and not a precision one
([`docs/SCALE.md`](docs/SCALE.md)); and **one universe, many lives**, which is what a save actually is
([`docs/LIFE.md`](docs/LIFE.md)). The shortest honest statement of where the build is: the kernel is real
and measured, the session exists and is gated, **the room does not look like a room**, and every verb in
the game is still a DOM button. That debt is recorded as **D7** in
[`docs/DECISIONS.md`](docs/DECISIONS.md) rather than left to be discovered.

**Underneath the game, the science ladder is the same code.** Blocks B0–B3 sit in the kernel and answer a
narrower question than the room does: *is the arithmetic the physics we think it is?* B0 recomputes
published metrology, and the closure table now has **53 rows**, each pinned to a published value and
compared against an oracle that is not the code under test. B2 solves hydrogen and reproduces the 21 cm
line. B3 is matter's electronic ladder, and it is where the honest number lives: H₂ correlation in a
two-centre spheroidal basis reaches **411.6 of 458.1 kJ/mol** of `D_e` — 89.9 % — and the remaining
residue is a *basis* residue, measured rather than argued: 24.8 kJ/mol of the 71 is the π channel and
46.5 is the σ basis, which is not what the earlier docs predicted and is now what they say. The answer
to a basis residue is a basis, so B3.11 ports a many-centre Gaussian solver rather than linking one
(`DETERMINISM.md` §2.3 rules a kernel dependency out, so PySCF is an offline oracle only): **B3.11a**,
the basis, the product theorem and Boys' function, is held to quadrature at 2.7e−13; **B3.11b**, the
angular nuclear attraction and the two-electron integral; and **B3.11c**, the self-consistent loop on
top of both — helium, Li⁺ and beryllium land within 5.5e−7, 3.2e−6 and 5.3e−5 hartree of their
published Hartree–Fock limits, never below them, and the three rows they add to the table are the
first whose integrals were never written in spheroidal coordinates. `cargo run -p helicity-closure --example battery-report`
prints the whole table, misses included.

**Start here: [`docs/README.md`](docs/README.md)** — the documentation index, in reading order, with an
authority table for which document decides what. Working on it with an agent? [`docs/AGENT-BRIEFING.md`](docs/AGENT-BRIEFING.md)
is the orientation pack and [`docs/WORKSTREAMS.md`](docs/WORKSTREAMS.md) is who owns what.

## Playing on a phone

Use the arrow pad to walk, and drag the scene with another finger to look around. Tap an object
or aim at it and press **USE** to interact. **RESET** returns you to the starting position.
The **instrument** tab opens the settings and game
consoles; its close button stays at the top while you scroll.

Touch-primary devices start at 0.5× render scale to reduce rendering work. If the scene is still slow, the instrument also offers a 0.35× scale and a simple-detail setting; both trade visual detail for less GPU work. The legacy shadow-taps setting does not affect the current scene shader.
You can raise or lower the scale and shadow quality in the instrument. Actual performance depends
on the device. Run `npm run check:mobile` for the automated touch and scheduling checks.

## Room benchmark on your device

Run `npm ci`, make sure the WASM kernel is built or fetched (`npm run fetch:wasm`), and start `npm run serve -- 8080`. Open **http://localhost:8080/room-benchmark.html** on the target machine. Choose **Compiled window lighting**, **Floor regions (retrace)**, or **Floor regions (visibility mask)**, keep the tab visible and the window size fixed, run the test, then copy the compact text report to share. You can also load an earlier full report locally without rerunning, and download individual comparison images. An optional untimed 2× sampling reference is a visual aid, not ground truth; choose native target capture for maximum detail. Nothing is uploaded automatically. See the [benchmark instructions and limitations](experiments/radiance-topology/README.md#run-the-room-benchmark-on-target-hardware).

## Experimental window lighting

Open **instrument** and select **try experimental window lighting**, or start the page with `?rtr=1`. The optional **show light regions** view highlights window transmission in orange and unlit areas in blue; it is a diagnostic, not the final look, and does not include object shadows. Turn the diagnostic off to return to the normal view, or switch back to standard window lighting at any time. This tests one compiled sunlight projection in the real room; it does not yet improve art quality or establish a speedup. A separate **try floor regions** control draws polygons on the actual floor and skips the window-beam calculation in guaranteed-dark regions, but repeats visibility work and adds draws. Its optional **use visibility mask** mode reuses visibility for interior floor pixels while retracing at occlusion edges, at the cost of another render-size mask and reads. These are equivalence experiments, not a demonstrated visual upgrade or speedup. See [`experiments/radiance-topology/README.md`](experiments/radiance-topology/README.md).

## The room

The cupboard is opposite the window. Slide its larger panel, take the folded futon, then aim at a clear patch of tatami and interact to lay it down. Interact with it again to pick it up; interact with the open cupboard to put it away. The table, chair, drawers, wastebasket and sliding room door also respond to interaction. Drag the wooden window sash directly, or interact with it to slide it fully open or closed. On touch, drag the sash with one finger; use the movement pad and a second finger to walk and look.

Beyond the room door is the upstairs passage: the toilet is at the window end and the stair landing is at the other end. The corridor continues to a wall, with the stair flight turning right at the end. The opposite room is a simple walkable empty room, and the stairs lead to a basic enclosed ground floor. Walk through the open shopfront beneath the hanging noren to reach a limited outdoor area; the cloth does not block movement. The toilet has animated water, synthesized sound and a simplified cistern refill, not a simulated plumbing network. The stair flight is steep and the lower floor is not yet a furnished shop. Opening the sash does not yet simulate ventilation or change the thermal model. Run `npm run check:room-layout` for the room interaction regression.

## The argument in four lines

```
   physics gives you an advantage  ->  you learn the physics to win
            ^                                   |
            |                                   v
   a stranger trusts the proof  <-  your work product is real
```

Every educational simulator breaks at the last step: the skill is real but the artifact is a game
score. Helicity's whole bet is that the artifact can be real.

## What is fixed

- **Real physics, no shortcuts.** One kernel; conservation of energy, momentum and mass absolute; no
  FTL; relativity where it matters.
- **Real universe, never invented.** Public catalogue data only, preprocessed offline. What is unknown
  is *shown* as unknown, with error bars — never filled with procedural noise.
- **Zero 3D assets.** Every nozzle, tank, pipe, building and instrument is generated from mathematics.
- **Zero UI.** The control panel is a physical object: valves, throttles, switches and hands. There is
  no button that says "add propellant".
- **Near-zero idle cost.** The universe is a function of time, not a loop. When nothing happens, nothing
  is scheduled.
- **Transferable skill is priority one.** Exports in formats real tools read; ratings verified by
  deterministic replay, not by our word.

## What to build first

Block 1, *The Room* (`docs/GAME-DESIGN-BIBLE.md` §17): wake up, walk, close the curtain, and watch the
room cool because the apartment runs on the same thermal solver as the spacecraft. Then measure the
frame cost on the reference hardware and publish the number, including the misses.
