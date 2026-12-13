# Helicity — interaction: nothing drawn is inert

> **The renderer this document describes was deleted on 2026-12-13** — the room, its materials, its
> windows, and the 17,711-line page that carried them. This file is kept as judgement, not as a
> description of the codebase. What replaces it is [`PHYSICS.md`](PHYSICS.md): one state, many readings.

**Status: binding. This is the ninth law.** It is enforced by a checker that does not exist yet
(`tools/check-scene.mjs`) and, until that checker exists, by this paragraph and a reviewer — which is
exactly the arrangement `CLASSES.md` argues against, and is therefore temporary and stated as such.

Authority: this document owns **what is player-addressable and what "interactive" means**. `VISION.md`
owns the laws and their enforcement; `GRAPHICS.md` owns what a pixel costs; `SCALE.md` owns reach and
frames; `DATA-LICENSING.md`/`CLASSES.md` own what data may exist.

---

## 0. The claim, made falsifiable

The brief: *everything, from the tiniest object in the room to the largest cosmological object, should
work as it works in reality.*

Taken literally that sentence cannot fail, and an unfalsifiable claim is not a design law — it is a
mood. So it is sharpened into three sentences a program can check:

> **Nothing is drawn that has no state.
> Nothing has state that has no affordance.
> Nothing has an affordance that refuses silently.**

Each half catches a different way of faking it:

- The first forbids **decoration**. A prop that is only a surface is a lie about the world being real.
- The second forbids a **dead world**: state you can see but never touch. Today's build fails this one
  badly (§2).
- The third forbids **silent failure**, which is how a game hides that it had no answer. A refusal must
  be a typed, displayed fact — the same discipline that makes `Prov::Unknown` carry `NaN`.

"Passive" is still allowed, but only as an **explicit model decision**: a chair is passive *because
sitting in it is not yet modelled*, and the inventory says so. An accidental gap between what is drawn
and what is simulated is a defect, not a style.

---

## 1. The chain every interaction must form

Adopted from Project 2501's `docs/HELICITY-INTEGRATION.md`, which states it better than a second draft
would, and made binding here:

```text
player intent
  → named affordance
  → preconditions and authority
  → deterministic transition, or an explicit typed refusal
  → consequence (including delayed ones)
  → presentation (visual / instrument / audio)
  → replayable evidence of what changed and why
```

The last step is not decoration: a world where everything is interactive but nothing is replayable is a
toy. This is why `DETERMINISM.md` is a prerequisite for interactivity rather than a parallel concern.

Six things must be specified for every addressable thing:

| Field | Question | Where it lives |
| --- | --- | --- |
| identity & provenance | what is it, and where did its state come from? | `Prov`, `CLASSES.md` |
| state | smallest representation at the current scale | kernel struct |
| affordances | the verbs, including *observe* and *diagnose* | the scene manifest |
| preconditions | state, timing, reach, permission, resource, knowledge | kernel, tested |
| transition | the rule, and the refusal | kernel, tested |
| consequence & feedback | what changes elsewhere, what the player perceives | kernel → presenter |

---

## 2. Where the build actually stands (the finding)

This is the uncomfortable section, and it is the reason the law is being written now.

**The pointer exists and cannot touch anything.** This section originally said the page had no pointer
handler at all. That was wrong, and `tools/check-scene.mjs` is what caught it — which is the whole reason
the gate exists. The page has **three** pointer handlers on the world canvas:

```js
canvas.addEventListener('pointermove', (e) => {
  // A small camera nudge, so "input" is not a fiction: this genuinely changes the image.
  ...
  requestFrame();
});
canvas.addEventListener('pointerdown', () => { dragging = true; ... });
canvas.addEventListener('pointerup',   () => { dragging = false; ... });
```

They do not address a thing. There is **no picking path anywhere in the page** — no `pick`, no
`raycast`, no hit test — so no handler can name the object under the cursor. `pointermove` rewrites
`sunDir` from the client coordinates and invalidates the frame cache; its own comment admits the
purpose is that *"input is not a fiction"*. **The pointer can move the sun and cannot touch the room.**
That is a sharper and more embarrassing finding than the one it replaces, and the distinction matters
for what comes next: the missing piece is *picking*, not input plumbing.

Every verb in the game is a **DOM `<button>`** — forty of them, from `#curtain` and `#mission-commit` to
`#session-resolve` and `#survey-search`. That includes the room's single physical action: the curtain is
closed by `<button id="curtain">close the curtain</button>`, not by touching cloth.

So the honest count for the opening scene:

| Quantity | Count | Evidence |
| --- | --- | --- |
| drawn entities in the room shader | **15 ids** | `web/index.html`, the shader's `id` ladder 1–15 |
| of those, player-addressable | **2** — the curtain, the rocket | `#curtain`, `#rocket-launch` |
| affordances reachable by hand | **3** — the curtain, the fuse box, the lamp | `pick()` + `activate()`, measured by `tools/check-walk.mjs` and `tools/check-room.mjs` |
| gestures from bible §5.2 implemented in the room | **2** of 6 | the visor stands on the desk as `shader:id-27` and the clipboard lies on it as `shader:id-28`; a tap flips the position and a tap reads the checklist (`pick()` + `activate()`). The checklist reading is the page's `sessionClipboard()` path -- the same call the console button makes -- plus the validator's line struck in grease on the paper the player is holding (`uClipStrike`) |

**Update, same day.** The room was furnished from 12 ids to 15 after this table was first written: a desk,
a fuse box and a lamp were added (`INTERACTION.md` §7's named work), together with a skirting board and a
contact-occlusion term that are *surfaces on existing objects* rather than new ones. The addressable count
did not move — still 2, still through buttons — and `tools/check-scene.mjs` still reports `picking: NONE`.
The furniture makes the room a place; it does not make it touchable, and this document must not pretend the
two are the same thing.

**Update, later.** The rows above are the state at the time of the finding, and two of them have since
moved. The room is now walked rather than watched: a body with a head height, a time-based step, and a
captured pointer. `pick()` resolves the ray the shader marches to the manifest's own ids, so the pointer can
name the floor, the ceiling, the four walls, the desk, the fuse box and the lamp, and `activate()` holds the
verb table — three entries, of which two answer out loud and one refuses out loud. The furniture that was
added as *surfaces* is now addressable as objects, which is the difference this document was written to
draw.

| Quantity | Count | Evidence |
| --- | --- | --- |
| pointer mode | **captured** (Pointer Lock), ESC releases | `web/index.html` §the pointer is captured; `check-walk` asserts the capture, the release and the settle window |
| fallback when capture is refused | **drag**, tracked as a separate mode | `look.drag`; a refusal says so in the panel |
| aim in captured mode | **the crosshair (canvas centre)**, not the cursor | `activate()`; the cursor's coordinates freeze while captured |
| verbs | **3 real, 0 refusals** | `setCurtain()` via the kernel; the lamp's switch and the fuse box's breakers, all reached by clicking the object |

**Update, the props pass.** The two "explicit refusals" above are now real verbs, and the refusals are
gone because they were the honest description of a missing implementation. Measured through a real pointer
press-and-release on the rendered page (`tools/.click.mjs`), not by calling the functions directly:

| object | before | now | consequence |
| --- | --- | --- | --- |
| lamp | `say("the lamp is lit by the room's own daylight")` | click toggles `roomState.lampOn` | the bulb's emissive term scales by the switch; measured 84 levels of difference on the lamp's base between on and off |
| fuse box | `say("there is no bus in the kernel to throw a breaker against yet")` | click throws a breaker, five of them, wrapping at five | part load falls 0.63 -> 0.46 -> 0.30, and the lit bars fall with it |
| curtain | already real | unchanged, now also checked by hand rather than by button | click on the cloth reopens it; measured `curtain true -> false` |

**And a defect that only the second verb could find.** Wiring the breaker exposed that the fuse box was
never a read-out at all. `uBusLoad` was `room_cooling_w / 760`: a THERMAL load over an ELECTRICAL rating,
a COP apart. Both curtain states therefore saturated, all six bars lit either way, and the panel looked
completely convincing in a still frame. The denominator is now `ac_capacity_w()`, exported from the kernel
(1091 W rated x COP 3.253 = 3549 W), so the panel reads 4 of 6 bars open and 2 of 6 closed — the kernel's
part load, 63 % and 26 %. `check-room.mjs` now toggles the curtain and diffs the frame to prove the
read-out moves, and is shown failing on the old denominator (6 of 6 in both states).

**A bug hunt afterwards found the other half of the same defect.** The lamp's switch worked and the screen
did not: `uLampOn` was uploaded to the shader but was not in `cacheInvalidated`, so the shade after a click
re-used the cached picture. Measured through the lamp's own verb with the pose held still, the click flipped
`lampOn` true -> false, forced **zero** re-shades and changed **zero** pixels; forcing a shade afterwards
produced 1728 changed pixels. The verb was right and the player saw a frame that never changed.

`check-room` passed throughout, because it cleared `cache.valid` by hand before every measurement -- the
harness performed the invalidation the product did not. That is the general shape worth remembering: **a test
that does the setup the code is supposed to do will certify the code's absence of it.** The same hunt found
`uBusLoad` and `uRoomLight` missing from the same list, `cache.lastSun` aliasing the caller's array instead
of copying it (so the "did the sun move" test could compare an object to itself), the curtain's button
still naming its old state after the cloth was clicked open, and no panel row for the breakers at all.

**And one more, found because the hunt broke an artifact nobody expected it to.** The new breaker row was
added to the panel with a comment mentioning *"left lit" -- a number*. The page's HTML parser accepts a `--`
inside a comment; XML does not, and `capturePicture()` serialises the panel as XML on its way into the saved
PNG. The raster threw, the `catch` that exists so a missing overlay never costs you the frame dropped the
overlay, and **every saved picture lost its instrument panel** while the live page was perfect. `check-hud-capture`
caught it at once. `check-script-syntax` now rejects a double hyphen in any HTML comment, because the failure is
silent by design and the check costs nothing.

**And a third report of an inverted camera, which was the real one.** `turnBy` added `dy` to the pitch, so
dragging the mouse up turned the head down. Asking the renderer instead of reasoning about conventions makes
it unarguable: with the yaw held still, a pitch of +0.5 puts the ceiling at the centre of the picture and
-0.5 puts the floor there, so **positive pitch is up** and the mouse-vertical sign was the wrong way round.
The horizontal axis was checked at the same time and was correct, holding yaw still and watching the desk's
centroid slide left on a rightward mouse.

`check-walk` had a vertical assertion and it **demanded the bug**. It read the marker's screen y, called a
downward slide "looking down", and required it. That is the failure mode to remember: *a gate written from a
misread coordinate convention does not catch a sign error, it encodes one.* The gate now asks two questions
that cannot agree with a convention -- what object is at the centre of the picture at three known pitches,
and which way does the pitch move when the mouse goes up -- and it fails when the sign is reverted.

**And the fallback that could not fall back.** Checking the fix with the pointer lock *refused* rather than
absent — `requestPointerLock` stubbed to a silent no-op, which is what a refusal looks like from the page —
showed the drag doing nothing at all: a 60 px drag moved the pitch by `0.000` in both directions. The press
armed the drag only if `capturePointer()` returned false, and that function can only report whether the
**method exists**; a browser that has it and declines the call returns normally. So the page armed neither
input. The drag is now armed by the press and stood down by `pointerlockchange`, which is the only thing that
knows whether the lock was granted.

The lesson is not "a bug in a prop". It is that **a read-out that nothing can disturb is a read-out nobody
has tested**: the bars were wrong for as long as they existed, and no gate noticed, because no verb ever
asked the panel a question. Giving a hand access to an instrument is the cheapest test of the instrument.''

**Update, the firing-pad pass.** The two rows in the first table of this section that were true when they were
written are no longer true, and the table above is kept as the record of what the finding *was*. The firing
pad is now a set of physical objects in the room — two gauges with grease pencils, a chill dial and a purge
dial on ratchet detents, two cranks, a fill valve, a fire key, a checklist key, the Akashi pull, and the test
article — reached by the same `pick()` + `activate()` path as the lamp and the fuse box. The page boots with
nobody's hand in evidence: the pad does **not** fire at load, the checklist panel shows the under-specified
plan, and the wreck is the player's to cause. The grease-mark refusal fires when the marks are missing, the
chill dial wraps the nine detents 5…360 s, the fill line reports its own verdict, the fire key lights FIRE LIT
only after real marks, and the Akashi pull files the entry with a fresh epoch. The instruments are swept by
`tools/check-reach.mjs` like everything else: the sweep set their sizes (nothing under ~0.19 m survives a
0.10 rad yaw step from the far wall) and their heights (chest height — the −0.45 rad pitch floor of the sweep
is also where a control people actually use belongs). Every object in the manifest with an affordance or a
position is named by the picker somewhere in the swept views; `check-pad` 20/20 and `check-scene` pass.

| Quantity | Count | Evidence |
| --- | --- | --- |
| verbs reachable by hand | **every addressable entry** (curtain, fuse-box, lamp, visor, clipboard, vapour-gauge, pressure-gauge, chill-dial, purge-dial, vapour-crank, pressure-crank, fill-valve, fire-key, checklist-key, akashi-pull, test-article) | `pick()` + `activate()`; `check-scene` reports zero affordances addressed by a DOM control (the rocket remains a declared DOM debt, not an in-room verb) |
| gestures from bible §5.2 present in the room | **3** of 6 — the fill (curtain, per the manifest), the tap (eleven objects), the crank (rocket, fuse-box, chill-dial, purge-dial, vapour-crank, pressure-crank) | `src/scene.json` `gesture` field, enforced by `check-scene` |
| gestures from bible §5.2 not present | the bleed (pull, wait, push), the bolt (hold + rotate, six detents), the visor gesture (swipe at the brow — the visor object flips by tap, which is the tap, not the brow swipe) | same manifest |

Two conclusions, both already implied by documents that predate this one:

1. **The room is a thermal test chamber with good light.** `BUILD-PLAN.md` §4b's Room row says so in its
   own words — *"Read honestly, it was a crate and a hole"* — and the measurement it closed was a heat
   balance, not a room. The art is honest; the *place* is not there yet.
2. **The build is currently 100 % UI, which is a Law 4 violation, not a UI preference.** Law 4 is *zero
   UI: hands-on, physical controls and real instruments only*. A panel of forty buttons is the thing Law 4
   forbids, and it accumulated because each block was graded on its kernel wiring rather than on its hands.

This does not retract the blocks. Every one of those forty buttons is backed by a real kernel call with
its own gate, and that work is what makes a physical version possible. It means the **presentation
layer** has been a placeholder while the **kernel** was real — which is the correct order to have built
it in, and is now the largest single piece of debt in the project.

---

## 3. Why "everything is interactive" is affordable: one object, many laws

Games author per-object behaviour, so their worlds are convex: every interactive object costs a script,
and the world shrinks to the objects with scripts. Helicity does not have to do this, because it already
has the opposite structure.

> **An object is a parameter set; its verbs are derived from the laws it participates in.**

`GAME-DESIGN-BIBLE.md` §6.7 makes this argument for exactly one case — *the apartment is a spacecraft* —
and the same move generalises:

| Thing | Parameters | Laws it obeys | Verbs that fall out |
| --- | --- | --- | --- |
| mug / kettle | mass, `c_p`, volume, boundary | thermal network | fill, pour, hold, feel heat |
| curtain | SHGC, area, position | solar gain + cloth | draw, tie, leave half open |
| fuse box / breaker | bus voltage, load budget, inrush | DC bus | switch, trip, reset |
| valve | flow coefficient, torque, detent | fluid network | quarter-turn, hold, crack open |
| stage / vehicle | mass, `Isp`, area, attitude | rocket equation, astro | fuel, arm, light, gimbal |
| site / orbit | lat, lon, elements | `observe.rs`, `passes.rs` | request a pass, aim, wait |
| planet | radius, `J2`, rotation, atmosphere | `frames.rs`, thermal | enter, land, orbit, heat |
| star | position, magnitude, `T_eff`, `Prov` | catalogue + extinction | look, measure, compare |

So "everything interactive" costs **one registry and one set of laws**, not ten thousand scripts. That
is the same trade as *time is a query, not a loop*: the world is a function, so touching it is evaluating
that function at a point rather than playing back a hand-authored animation.

---

## 4. Across thirty orders of magnitude

The dream is "from the tiniest object to the largest cosmological object". The honest version has a
floor and a ceiling, and both are stated here rather than discovered later:

| Scale (m) | Addressable things | What a touch *is* | Resolves to | Status |
| --- | --- | --- | --- | --- |
| 10⁻²–10⁰ | mug, kettle, curtain, door | contact, lift, turn | thermal + structure | **specified**, no code |
| 10⁰–10¹ | valve, bolt, breaker | torque, detent, inrush | fluid + DC bus | **specified** (bible §5.2 gestures) |
| 10¹–10⁷ | vehicle, stage, tank | attitude, throttle, Δv | rocket equation | **partly built** (rocket, pad, clipboard panels) |
| 10⁷–10¹¹ | site, atmosphere column, orbit | request a pass, window, aim | `passes.rs`, `observe.rs`, rendezvous | **built** |
| 10¹⁶ | star | photometry, spectrum, proper motion | catalogue + `Prov` | **seam built, no catalogue** |
| 10²⁰–10²³ | galaxy, cluster, dust lane | extinction look-up, redshift | survey + provenance | **not in scope of the 4,000 ly brief** |

Three boundary statements, so the law cannot be over-read:

- **Below the mug there is no object — there is *material*.** A bolt's grain, a plate's alloy, a
  propellant's chemistry are properties an instrument can report, not things a hand can pick up. The
  smallest *addressable* thing is a component; below that, the correct affordance is a **reading**.
- **Above the galaxy there is no reach.** Objects beyond the brief's 4,000 ly are *visible and
  look-up-able*, and their affordance is measurement, not manipulation. Extending the reach is a data
  operation (`SCALE.md` §3), not a new interaction model.
- **Fidelity changes with distance, consequence does not.** A star 3,000 ly away is a catalogue row and a
  signal delay; a valve at arm's length is a torque and a thermodynamic state. Different resolutions of
  interaction, one standard of consequence — which is the sentence Project 2501's brief gets exactly
  right and this document adopts.

---

## 5. The nouns are objects; the verbs are six gestures

Bible §5.2 already fixes the vocabulary at **six canonical gestures**, with a standing rule: *never add a
seventh without deleting one.* That rule is what keeps a physical interface from becoming a button panel
with extra steps. This document adds nothing to it — it only says that **every object must be reachable
through that vocabulary**, or it is not addressable yet.

| Gesture | Physical action | Objects it must serve |
| --- | --- | --- |
| the fill | quarter-turn, then hold | valves, tanks, lines |
| the bleed | pull, wait, push | vents, purges, ullage |
| the tap | two-finger tap on a face | any instrument, any reading |
| the crank | circular turn with ratchet | anything with stored energy |
| the bolt | hold + rotate, six detents | fasteners, panels, hatches |
| the visor | swipe at the brow | Eidos on/off — **and the surface/L2 reveal** (`SCALE.md` §5) |

---

## 6. The enforcement: a scene manifest, read by a program

Same shape as `src/classes.json`, for the same reason — a list a program reads beats a promise a reviewer
remembers (`CLASSES.md` §0).

```json
{
  "schema": 1,
  "scene": "room",
  "objects": [
    {
      "id": "curtain",
      "drawn_by": "shader:id-6",
      "state": ["open", "closed", "position"],
      "affordances": ["draw"],
      "gesture": "the-fill",
      "laws": ["thermal-network/solar-gain"],
      "consequence": ["zone-temperature", "ac-draw"],
      "refuses": ["torn-cloth"],
      "replayable": true
    }
  ]
}
```

`tools/check-scene.mjs` fails the build in **both directions**, exactly as `check-classes.mjs` does:

- **R1** — a drawn entity with no manifest entry → **fail**: *"decoration"*.
- **R2** — a manifest entry with no affordance and no declared `state` → **fail**: *"inert"*.
- **R3** — an affordance with no refusal path and no test → **fail**: *"silent"*.
- **R4** — a gesture not in the six (§5) → **fail**: *"seventh gesture"*.
- **R5** — a physical verb reachable only through a DOM control → **fail**: *"Law 4"*. **This is the rule
  that fails today's page** and it is deliberately the last to be armed, because it cannot pass before a
  hand exists.

As with every gate in this repository, it must be **shown failing** against the defect it guards before it
is trusted (`BUILD-PLAN.md` §3). For `check-scene.mjs` that means running it against the current page and
publishing `12 drawn / 1 addressable / 0 gestures` as the failure output.

---

## 7. What this changes in the plan, and what it deletes

Per `DECISIONS.md` §4, a decision without a deletion is a compromise.

**Measured 2026-12-03** by `tools/check-scene.mjs`: 15 ids in the shader's ladder, 15 manifest entries,
**2 addressable** (curtain, rocket), **13 explicitly passive with a named reason**.

**And now measured a second way**, by `tools/check-walk.mjs`, because a picker that exists is not a picker
that works. Nine checks: the body moves **1.54 m** when W is held for one second at 1.55 m/s; walking does
not turn the head; a body pushed outside the room is clamped back in; aiming down names the floor, up names
the ceiling, and at the desk names the desk; a ray that leaves through the window names **null** rather
than an interior surface; the opening picks the hole with the curtain up and the **cloth** with it down.

Three defects it caught, all of them mine, all of the same shape — *the picker answered a different
question than the one the picture asks*:

1. the vertical term was `+1.0 * uy` where the shader uses `* 0.82`, so the picker's rays were splayed
   wider than the shader's and a crosshair on the floor named the ceiling;
2. the ceiling plane was written inline without the positive-`t` test, so a downward ray "hit" a ceiling
   7.7 m behind the eye;
3. the floor and ceiling are **infinite planes**, so a ray leaving through the window returned t = 17 to a
   ceiling outside the building. The shader has always rejected that — *"anything outside the room's x/z
   span is not the room"* — and the picker did not. It answered *"which plane do you intersect"* when the
   question was *"what is in this room"*. Shown failing three ways before it was trusted: a deleted
manifest row (*"shader can emit id 8 and no manifest entry claims it — that is decoration"*), an invented
entry (*"manifest claims shader:id-14, which no shader assignment ever produces"*), and an affordance with
neither consequence nor refusal (*"that is a silent affordance"*).

**Deleted or demoted:**

- The fixed camera (`vec3 ro = vec3(0.30, 1.52, 1.90)` in the shader) as the room's viewpoint — the room
  is a place a body occupies, not a diorama viewed from one seat.
- The `<button>` as the room's verb mechanism. Buttons remain legitimate for **instruments and admin**
  (a bench panel, a console) but not for the world.
- The claim that Block 1 is complete. Its five claims in `BUILD-PLAN.md` §4 are still the right claims
  for the *measurement* — but Block 1 also promised *"wake up, walk"* and that is now an open row.

**Added:**

- `docs/INTERACTION.md` (this document) as the ninth law, with the three-part claim of §0.
- A scene-manifest deliverable and `tools/check-scene.mjs`.
- The room rebuild as a named block of work: free camera, a body with a head height, and three objects
  from §6.7 that are already promised and not drawn — the **AC unit** (with a live draw reading), the
  **curtain as cloth** (the fill gesture, not a button), and the **fuse box** (a real DC bus with inrush).
  That is the smallest scene where this law earns its keep, and it is also the Day-1 proof of the whole
  thesis.

**Unchanged, and load-bearing:** the kernel work behind every one of those forty buttons. This document
does not ask for any of it to be thrown away — it asks for the hands to catch up with the physics.
