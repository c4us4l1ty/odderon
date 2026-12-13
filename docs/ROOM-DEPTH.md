# The room, in depth — the plan for making it a place

> **The renderer this document describes was deleted on 2026-12-13** — the room, its materials, its
> windows, and the 17,711-line page that carried them. This file is kept as judgement, not as a
> description of the codebase. What replaces it is [`PHYSICS.md`](PHYSICS.md): one state, many readings.

*Opened 2026-12-03, after the user asked for **depth** and pointed at `IMPORTANT-2.md` and the reference
image. This is a plan, not a claim: nothing here is true until a gate says so.*

---

## 0. What the reference asks for, in one paragraph

`IMPORTANT-2.md` is not asking for a prettier room. It is asking for a room that **carries the emotional
weight of the whole game**: a small, sunlit, lived-in space on Earth, so that the cold razor-sharp physics of
orbit later has something to be measured against — *"a very small living area … a psychological trick"* to
make the universe feel vast. The reference image supplies the grammar: corrugated metal, timber, a tiled roof,
power lines, grass, deep blue sky, and — the detail the user pointed at twice — **the AC condenser hanging on
the outside wall**. Warm where the sun lands, cool where it does not, and *almost no UI*.

Our current room fails this on the axis that matters most, and it took a photograph to see it.

## 1. The measurement that reorders the work

Screenshots taken 2026-12-03 from the spawn, and from a step to the right (`artifacts/now-spawn.png`,
`artifacts/now-window.png`), against the reference:

| | reference | the room today |
| --- | --- | --- |
| **where the light is** | the whole frame is in sunlight or in graded shade; the sky is a blue wall behind the buildings | ~~**one sunbeam on the floor.** The walls are near-uniform brown; the ceiling is a dark slab~~ — **R7**: 2.52:1 across the side walls, monotone, and a ceiling with 12.4 luma of relief in it |
| **the window** | an opening onto a street full of objects | ~~a bright rectangle onto an empty grey plane with a hard horizon~~ — **R5**: a street, 20.2 m deep, with a catenary over it |
| **the sky** | towering cumulus with lit rims, deep cyan at the zenith | ~~a flat band with one soft white smear~~ — **R8**: clear sky 64 % saturated at the top of the view (RGB 60,133,168), deepening 1.34:1 to 2.45:1 blue-over-red upward, cloud lit on its sunward face |
| **the AC** | a box with a fan grille and louvres **on the outside wall, in view** | a small block on the yard, only visible if you walk to the far side of the room |
| **furniture** | izakaya counter, lanterns, menu boards, a balcony, potted plants | ~~a desk, a lamp, a fuse box~~ — **R9**: a shelf, a stool, a mat, a plant, a coat and a crate standing where a person leaves things; props cover 5.4 % of the spawn view against 1.0 % before |
| **the frame itself** | no HUD at all | ~~a 340 px panel down the left side, and a 51-button instrument list below it~~ — **R6**: at rest, no panel and no button on the glass |

**THE AC REGRESSION IS FIXED, IN THE FIRST INCREMENT (R1, this branch).** The unit hangs on the outside
face of the window wall, straddling its right jamb at 1.62–2.22 m × 0.90–1.45 m. It reads as an AC — a polar
grille of rings and spokes with a fan that turns at the kernel's part load — rather than as corrugation.

**THE RECTANGLE ABOVE WAS WRONG, AND THE GATE LET IT THROUGH.** R1 first placed it at 2.15–2.75 m, entirely
outboard of the right jamb, and this paragraph described that rectangle as *measured* because the sweep had
been run — but the sweep was only ever asked whether **any** view named the unit, and the answer was 5 of
20160, 0.02 %. A rectangle that a person cannot turn to face is not a measured placement; it is the reach
gate's floor, which was "more than zero". The end-to-end pass caught it, the floor is now 20 rays, and the
unit straddles the jamb: **47 of 20160**. The lesson is the one this document keeps re-learning, one level up:
**a gate with no floor certifies a placement nobody can see.**

The deeper finding is the one to keep: **the room's own gate could not see it.** `check-scene.mjs` proved the
manifest covered the id, and the id had laws, a consequence and an owner. None of that asks whether a person
can find the object. `tools/check-reach.mjs` now does, and it would have failed the old placement:

```
FAIL 'ac-condenser' has an affordance and was named by the picker in NONE of 20160 swept views
```

**The AC regression was the sharpest one**, because it is not a matter of taste. The condenser was moved from
the wall to the *ground beyond the window* in an earlier pass (the shader's comment says so: *"THE CONDENSER.
This was the 'crate' — a brown box on the ground beyond the window"*). The reference image, `IMPORTANT-2.md`
and `INTERACTION.md` §7 all name the AC **on the wall**. So the one object the brief singles out as the
physics you can see is currently out of reach and out of frame, at z = −8.2 in a room whose window wall is at
z = −3.0.

**And the light.** A room can be an unfinished box and still feel real if the light is right; ours is a box
with a spotlight. In the reference, the *gradient* is the image: warm wall in sun, cool cyan-grey in shadow,
and every surface somewhere on that curve. That is one shader term — the interior fill and the occlusion are
in the right place in the code — and it is worth more than another object.

## 2. The plan, in order, with the reason for the order

Each rung is a separate increment with its own gate, because a rung that cannot be measured is a wish.

### R1 — the condenser comes back to the wall, in view (DONE, reverses a regression)
Move it onto the outside face of the window wall, left of the opening, at the height the reference shows, with
a **fan grille** (concentric ring + radial spokes, analytical) rather than a louvre sawtooth, because the
grille is what makes it read as an AC and not a crate. It stays kernel-driven: `uBusLoad` is already the
fraction of capacity, so the grille is what moves when the room's load changes.
**Gate:** `check-scene` gains a real assertion — every object the `activate()` table and the manifest call
addressable must be **visible from somewhere inside the room** (the picker sweep that found the 0.05% fuse box
becomes permanent). Today that gate would fail on "the condenser is never visible".

### R2 — every surface answers a hand
The measurement from the previous session: `desk` 53% of sampled rays from the spawn, `wall` 60%, and all of
them return their name and **say nothing** (`activate()`'s `default:`). Law 9's third clause — *nothing has an
affordance that refuses silently* — is currently violated by the largest surfaces in the room.
**Gate:** a harness sweeps the crosshair and clicks every id it finds; each must produce a sentence or a state
change. A silent surface fails.

### R3 — the curtain can be taken hold of (the fill gesture) — **DONE (#166)**
Today the cloth is a toggle. The gesture table (`INTERACTION.md` §5) says a cloth hanging in front of you is
**the fill**: *quarter-turn, then hold* — for us, grab and pull, and how far you pull is how far it is drawn.
This is the object in the room a player's hand goes to first, and it is the visible end of the thermal chain.
**Gate:** a press-and-drag across the window must move the cloth *proportionally*, and the room's light,
solar gain and AC draw must follow it continuously. The kernel currently takes a **boolean** curtain; the
honest version takes a **fraction**, so this rung has a kernel change, not just a page change.

**As built.** `Zone::curtain_at(f)` is linear in coverage between the module's own open and closed SHGC, and
returns the two toggle states *by name* at its ends, so "fully drawn" and "closed" are the same object.
Five `*_at(f)` exports carry it across the seam. In the shader `clothCovers(q)` decides three things from one
line -- what the ray stops on, what the aperture lets through, and what the shaft shows -- because a second
copy of that test is how the drawn cloth and the moved sun patch drift apart. `tools/check-cloth.mjs` gates
it: ends exact against the toggle, monotone across eleven positions, the kernel *called* (a counting door,
since the light fraction is exactly linear and a lerp reproduces it to 14 places), the picker following the
cloth, a real mouse drag, and the sun patch shrinking as a subset.

### R4 — the thermostat (the AC becomes commanded, not merely read) — **DONE (#167)**
`INTERACTION.md` §7 names this as the first object to make addressable, and it is the payoff of claim 2:
close the curtain and the draw falls 713 → 304 W — today you can only *watch* it happen.
The kernel already owns the right hook: `cooling_to_hold()` computes `net_gain` at **`setpoint_k`**, so a
setpoint input makes the unit a real closed loop rather than a hard-coded 24 °C.
**Gate:** turning the setpoint down must increase the measured draw, non-linearly, through the kernel; and the
no-kernel path must still read OFF rather than invent a number.

**As built.** The dial is a real input to the machine, not a label beside it.
`VapourCompression::commanded_to(setpoint_k)` derives the **evaporating** temperature from the setpoint
(`setpoint − 9 K`, the approach the module already documents) and leaves the condenser alone, so a colder
setting means a bigger lift *and* more heat to remove — the two effects multiply. The dial is clamped to
16–30 °C inside the kernel and its ends are exported, so the page has no range of its own; a NaN setting is
the unit it already was rather than a third state.

Six exports cross the seam (`room_cooling_w_commanded`, `room_draw_w_commanded`, `ac_capacity_w_commanded`,
and the three range reads). Four numbers move together as the dial turns — the load, the draw, the capacity
*and* the part load — and the fourth is the failure this rung is really about: a colder evaporator moves less
refrigerant per cycle, so capacity falls 4 493 → 2 743 W across the travel while the load rises 1 965 →
2 595 W, and the bars read 44 % → 95 % of a machine that is getting weaker exactly as it is asked for more.
A page that kept dividing by the factory 3 549 W would show "73 %" at the cold end — a number the commanded
machine cannot be at, and one indistinguishable from the truth on a bar chart.

The verb is a tap on the condenser through the aperture (one degree colder, wrapping at the bottom), and the
panel carries the setting and its range. `tools/check-thermostat.mjs` gates it in seven parts: the factory
setting reproduces the pre-dial exports **to the bit** (713.4116… W, the number R2 published); every one of the
fifteen settings equals the kernel asked directly; the response **steepens** (32.4 → 43.3 W/K) *and* sits
**below its chord** in the middle (751 W against 772 W) — the two halves of "non-linearly", which a lerp
fails simultaneously; capacity falls while part load rises; a tap through the crosshair moves the dial and the
meter; the sentence names the setting, the cooling, the draw and the commanded machine's own ratio; and with
the module hidden the dial reads OFF rather than inventing 24 °C.

**What this rung also found.** The unit's own dial, as first written, wrapped one degree early: from 17 °C a
tap landed on 30 °C and **16 °C was unreachable by hand** — drawn, documented, exported and unavailable. And
the room never reaches its setting: it settles at 73.7 °C open and 44.3 °C with the cloth down, and the dial
stops at 30 °C, so a window unit in this room is always working. The sentence's "stopped" branch is therefore
dead in this room, which the gate records as a measurement rather than asserting a scenario that cannot
happen.

### R5 — the street outside the window — **DONE**

The window is the emotional promise: *"outside the window, past the power lines … the faint white condensation
plume of a rocket test firing"*. Everything in the reference's exterior is a clean primitive — catenary power
lines, a tiled roof, corrugated siding (a sine extrusion), grass as instanced ribbons — and all of it is the
project's own 0-KB-asset rule. This is the rung that turns the window from a bright rectangle into a world.

**As built.** `helicity_astro::street` is the rung's whole arithmetic: a `Street` from the room's window wall,
with the verge, both kerbs, the road, the far pavement, six frontages, a 35° pitch derived to a ridge, a pole
span and a **catenary** — `y = a·cosh(x/a)` solved in closed form from the attachment height and the clearance
the line must hold, not a parabola chosen to look slack (the parabola misses it by 0.13 mm at this span, which
the test records rather than claims). The design hash is a `u64` the page never sees. Fifteen `street_*`
exports carry it to the page; the shader holds none of the numbers.

What the page derives is only what the kernel cannot: where each house sits along the street (frontage × index),
and the wire's plane, which is the middle of the road because that is where a line between two kerbside poles
actually hangs. Nine wire samples across a span, an **odd** count on purpose: it puts one exactly at mid-span,
which is the one height the line is built to hold (5.5 m). Eight never land there — the nearest are 2.86 m
away, at 5.518 m — so an eight-point wire is 18 mm high at the middle and nothing could say which was right.

**What the rung found, and it is all in the picker.** (1) An out-of-room hit on the **infinite** floor or
ceiling plane was accepted as the nearest candidate and then deleted, so a ray leaving through the aperture
named *nothing* rather than the street behind it; candidates are now kept and the planar ids are refused only
where they fall outside the room (`bestBehind`). (2) The picker and the shader disagreed about the wire's span
origin — one used `i·span + offset`, the other `cx − span/2` — so a ray aimed at the wire's lowest point fell in
a span that does not exist; one helper, `wireAt`, serves both now, and the wire is picked 981 times in the
aperture. (3) The picker projected the wire onto the **near kerb** while the shader draws it over the **middle
of the road** — 3.5 m apart, so the picker's copy sat at a height the wire never reaches. (4) The street's
ground is one plane at the same height as the yard ground it replaced, and a **strict** `<` left the yard
winning every pixel: the road was painted as meadow, no kerb and no asphalt visible anywhere. (5) The facade
was sky-lit — the sun is *behind* the houses, `n·l` on the frontage is −0.71 — so repainting the brick changed
nothing; the missing term was the sunlit road throwing light back up at the wall, which is now an additive warm
bounce, strongest at the pavement. (6) `0.60` in the parapet's colour tripped `check-room`'s SHGC scan, which
was right: a wall's colour and a glass's transmission are the same three digits.

**Gate.** `tools/check-street.mjs`, six parts: the module is asked directly and the page's uniform block is
compared to it (8 dimensions, exact); the street hangs off the wall and is 20.2 m deep; the roof's ridge is the
pitch over half the frontage; the wire holds 5.5 m at mid-span, *sags below its own chord* at the quarter-span,
and is symmetric to the bit; the aperture names every part of the street through the page's own picker
(terrace 21 021, street-ground 63 355, street-poles 9 038, street-wire 981); the ground is under the houses,
measured in metres from the picker's hits; the terrace reads as brick — **median** RGB 103,85,83 over 14 220
pixels, 60 % of them warmer in red than blue — rather than a slab of glass (measured at the gate's pinned
sun, 2026-12-03T12:00Z; the count moves with the frame, the hue does not); and with the module hidden the
street is absent (frontage −1e9, wire NaN) and the window is a yard again, which is what no-substitute means.

The median is the point: two earlier versions of that probe read a single pixel the picker called `terrace`,
which at 24 m is a coin flip between brick and **glazing** — half a bay — so it kept reporting a grey-blue wall
on a warm facade. A median is the value a wall has and a window does not.

R5 also forced three other gates to stop meaning what they used to mean, and each is recorded where it lives:
`check-room` found its window by "bright and sky-coloured", which after R5 described the terrace's parapet
rather than the opening, and now asks the picker; `check-cloth` counted "blue" pixels as sky, which was the
terrace's own glazing, and now asks the picker for the view the cloth covers; `check-walk` called a ray that
named the terrace "a pick behind the eye", which was true when the window looked onto grass.

### R6 — the frame carries no buttons — **DONE**

51 `<button>` elements, ~30 of them the instrument console, laid out down the left side. `IMPORTANT-2.md`'s
whole thesis is the frame *freezing as a painting* when you stand still. The instrument must become
**summonable, not resident**: hidden unless asked for, with the room's own objects carrying their readings.
**Gate:** at rest with no input, the rendered page contains **no panel and no buttons** — measured on the
screenshot, not on a CSS class. `check-cache`/`check-shell` only assert about render-on-demand today; this is
a new clause about what is *on* the glass.

**As built.** At rest the glass carries the room and nothing else. The panel is shut; the controls are a block
inside it rather than a strip on the canvas; the "capture the mouse" sign is gone (the gesture it named is the
one every player tries, and it is now the first thing the panel says when it is opened with a free pointer); and
the tab that opens the instrument **is not painted either**. It fades in on any pointer move or key press and
fades out 2.2 s after the last one, so a person standing still is looking at a picture with no button on it.
That fade is a CSS transition driven by `body.aware`, not a frame: an affordance that had to schedule a shade to
appear would break the idleness claim it exists to serve, and the same reasoning is why the reveal is a class
flip rather than a `requestFrame()`.

`I` or `Tab` opens it, `Escape` closes it, the tab does both. Everything that was resident is still inside —
182 rows, 46 verbs — and still reading: the solar row is 1440 W against the kernel's 1440 W. This is a move, not
a deletion. `setInstrument()` is the only writer, and the panel's class, the tab's label and `aria-expanded` are
all painted from `roomState.instrument`, because the first version of this button had two independent writers
and a label that could lie.

**Gate.** `tools/check-instrument.mjs`, in four parts, all on the glass: at rest **0 of the page's 48 buttons are
drawn**, the panel's own rectangle is 98 % room (265 169 of 266 560 pixels in it differ once it is summoned), and
the tab is `opacity: 0` with `pointer-events: none` until a hand moves; the sight survives, and only while the
pointer is captured, because "no buttons" must not be satisfied by a page with no aim; the instrument answers
`I`, `Escape` and its tab, and keeps every row and verb; opening it does not re-shade the room (3 shades shut, 3
open), because a panel is chrome over a picture and if the two disagreed one of them is lying.

**What the rung cost elsewhere, and it is the same lesson three times.** Three gates had quietly assumed a
resident panel, and each failed in a way that looked like a product defect: `check-cache` clicked an exposure
button on a shut panel and timed out; `check-hud-capture` measured a `#scales` block of 0 × 0 (a saved picture
composites an *open* panel, so the check opens it); and `check-room` excluded the panel's whole rectangle
unconditionally — which, with the panel shut, is the room's own left third. Measured: the floor mean fell from 82
to 66 and the check called a correctly lit room "a hole". It now asks the picker which pixels are boards, which
is the same fix R5's window probe needed: **measure the surface, not the rectangle.** Floor mean 70.2, spread
46.2 luma.

### R7 — the light is a solid, not a gradient — **DONE**

R1–R6 fixed what is in the frame and what is on the glass. They did not fix what the light *does*, and the
table's first row is still the worst one: *"the whole frame is in sunlight or in graded shade"* against
*"one image on the floor"*. Measured on the frame a player opens the page to (1200 × 800, spawn, shade passes
by the picker), those are the numbers:

| surface | mean luma | spread | what it means |
| --- | --- | --- | --- |
| walls, nearest third of the room | 85.0 | — | lit by ambient, not by the window |
| walls, furthest third | 63.8 | — | 1.33:1 from the near wall to the far one |
| ceiling | 69.7 | **4.1** | one value, everywhere: there is nothing on it to light unevenly |
| every wall and the ceiling together | 63–86 | — | **45 % of the visible frame, inside 1.3:1** |

Forty-five percent of the picture is one flat plane of brown with a 1.3:1 range across it. That is the whole
of the reference's fourth row and it survives every rung above because none of them looked at it.

**Why it is flat, and it is two causes, not one.**

1. **The daylight fill cannot reach a vertical surface.** `skyFillRoom` is gated on `n.y > 0.5`: only surfaces
   facing *up* collect light through the aperture. A wall's normal faces sideways, so its fill is exactly zero
   and its only light is the ambient term — which is a constant multiplied by `(0.285 + bounce)`, and `bounce`
   depends on the normal only. Two walls at opposite ends of the room get the same number. The comment above
   the gate argues for keeping the fill away from the *perimeter*, and it is right about that: an omnidirectional
   fill is a second ambient and makes the box uniform again. It is not right that a wall receives nothing,
   because a wall in a room with a window is not lit by the window uniformly — it is lit by **the patch of
   light the window paints on the surfaces it can see**, and that patch is the brightest thing in the room.
2. **There is nothing on the surfaces to receive it.** The ceiling has joists, but a joist band is a *colour*
   (0.19 against 0.40) and its own measured spread is 4.1 luma — the banding is drawn and the light does not
   know it is there. Plaster has a 6 % mottle and nothing else. A shadow needs an edge to fall across; this room
   has none, so even a correct light would have nothing to show.

**What it will do.** The window casts, and the room answers.

* **The patch becomes a light source, not a texture.** The sunlit quad on the floor is already traced
  (`apertureVis`); its position and extent are a consequence of the aperture, so the term that lights the room
  from it is a consequence of the geometry rather than a new constant. Walls and ceiling collect from it with
  a cosine falloff, so the near wall is bright, the far wall is dim, and a wall inside the beam's reach has a
  soft-edged bright zone that moves when the curtain moves.
* **The same term, twice: the beam's own bounce.** A wall *inside* the beam gets the direct sun as well, which
  is the case the current aperture visibility already computes for the floor and never asks of a wall.
* **Surface that can hold a shadow.** The joists get a real gap between boards rather than a painted band, and
  the architrave's reveal and the skirting's top edge become edges the new term can fall across. No new object
  and no new state: it is how the surfaces the room already has are finished.

**Gate.** `tools/check-light.mjs` (8 clauses). It was written first and failed 4 of them against the tree it
was written for — the walls at 1.19:1, non-monotone, the ceiling at 4.1, the room at 2.7:1 — and passes now
at 2.52:1, monotone in every step, 12.3 and 6.3:1. The last two clauses are the ones that keep it honest:
closing the cloth 55 % must take light off the wall beside the window (44 % of it, measured), so the patch is
the light's and not a texture's; and the solar row must still be the kernel's 1440 W, so a renderer may not
move a number the physics is answerable for.

**As built, and the four things that were wrong on the way.** The fill was gated on `n.y > 0.5`, so vertical
surfaces collected nothing and a constant ambient set every wall. That is fixed by three terms, each derived
rather than tuned: the sunlit patch as a source (traced from the aperture along the sun, its extent the
aperture's own at the solar slope), the window as an **area** light — its area over `PI d² + area`, which is
the form factor and which saturates near the opening instead of running away — and the jamb as **diffuse**
rather than a spotlight, `0.42 + 0.58 cos`, because a wall beside an opening is lit by the bright reveal and
not by a square-on cosine that goes to zero exactly where the wall is parallel to the glass.

1. *Adding light everywhere made the room flatter.* A flat gain on the form factor took the near wall 85 → 87.5
   and the far wall 63.8 → 70.2: the room got brighter and the **ratio fell**, 1.33 → 1.25. Light added
   everywhere is the ambient with more arithmetic. What had to grow was the *difference*, which meant the
   ambient coming down (1.34 → 0.86 on the way; the shipped constants are lower still — **0.70 with the
   kernel live, 1.85 as the no-kernel floor** — see `ambFull` in the shader) so the window's light could be
   the difference.
2. *The far wall was pinned at 64 no matter what the window did* — it moved by tenths while the term meant to
   light it changed by a factor of four. That is what an ambient-dominated surface looks like, and it is why
   the fix is a balance rather than a brightness.
3. *The gate was pooling three walls into one series.* The 2 m bin came out brighter than the 1 m bin on a
   frame where both walls fell away from the window: the bins were mixing the side walls (which have a distance
   to walk) with the window wall and the wall behind (which do not). It measures each side wall's own series
   now, and the lesson is the one R6 already paid for — measure the surface, not the rectangle.
4. *The room's "range" was a mean.* The mean of every wall pixel is the value of the room's **middle** and
   cannot see a room that is half sunlit plaster and half grey corner. It is a 5th-to-95th percentile now,
   which is the measure the reference's own 9:1 is stated in.

The ceiling needed one more idea to hold a shadow: its joist bands were a colour, and the well between boards
is now a geometry — 40 mm deep, its own shading normal tilted into it, its floor darker, and its mouth scaled
by how square-on it is to the aperture. That took its spread from 4.1 to 12.3 luma.

**What it cost elsewhere.** `check-room`'s floor mean went 70.2 → 67.5 while its spread went 46.2 → 54.3 — a
floor that lost even wash and gained a sunbeam and a shadow — so its mean-only threshold, which was always a
proxy for contrast, now says what it meant. `check-instrument` counted "panel" as dark and *within 14 levels
of neutral*, and a room with a dark side is dark: 18.7 % of the shut panel's rectangle read as panel, all of
it correctly shaded ceiling. The room's shadow is never neutral — its ambient is the timber, so dark pixels
peak at 6–8 levels of channel spread while the overlay is under 4 — and the band is 5 now, reading 1.4 %.

### R8 — the sky is air, not a backdrop — **DONE**

R1–R7 fixed the room. The sky was the last row of the table, and it is the largest single surface in the frame:
through a 2.3 x 1.44 m opening it is most of what a player sees of the outside world.

**The source said it was finished, and that was the trap.** `web/index.html`'s sky block is a model of this
project's own method: it cites the reference's RGB 49,141,169, inverts the tonemap to derive its constants, and
records three separate passes where a haze term neutralised the hue and was removed. Every comment was true. The
picture was still wrong, and nothing in the repository measured it — exactly the gap R1's reach gate found, one
level up: **the code can be right about a thing and the picture can still be wrong about it.**

**Measured, from where a person stands** (two poses, sky pixels sampled through the picker and read off the
shaded target):

- The clear sky at the top of the view read **RGB 137,160,176, 22 % saturated** — white with a blue tinge —
  against **85,142,172, 50 %** in the middle. The picture went PALE AS IT CLIMBED, and the deepest blue sat
  where the houses are. Three causes, each found by isolation:
  1. **The lit-cloud colour was a wash.** The comment named the target (130,166,171) and the constant under it
     was 0.78,0.90,0.96, which through `emit()`'s tonemap is **RGB 175,182,184** — neutral to within 9 levels.
     The inversion the gradient's own comment documents had simply been skipped on this term. Both ends of the
     cloud's shading are now the inverse tonemap of the colours they claim: 130,166,171 lit, 104,132,146 shaded.
  2. **The halo was a blanket.** `pow(sunDot, 12) * 0.16` put **0.13 to 0.16 of linear white light on every
     square degree of the visible sky**, because the sun sits at elevation 0.379 rad — inside the 0.0–0.68 band
     this window delivers. A "halo" was adding a fifth of the sky's own blue as white. It is now `pow(sunDot,
     900)` — 4.7 degrees, the forward-scattering lobe around a disc this size.
  3. **The deck was an overcast, and its shading had no range.** `smoothstep(0.44, 0.70, n)` covered most of the
     field, putting a floor at luma 120–121 under the whole upper band; and `sunward` runs 0.88–0.92 across this
     aperture (the sun is nearly in front of the eye), so `pow(sunward, 5)` never left 0.51–0.62 and every cloud
     pixel got the same middling colour. Coverage is now 0.46–0.70 and the lit face is a rim, not the billow.

**Measured after:** clear sky at the top of the view **64 % saturated (RGB 60,133,168)**; blue-over-red deepens
**1.34:1 to 2.45:1** upward; clear-sky luma falls 124 → 120; the billows are paler than the sky they sit in
(59 % against 64 %) and brighter on their sunward face in 7 of 10 sampled strips.

**Gate.** `tools/check-sky.mjs`, five clauses, all stated on the band of elevation the aperture actually
delivers across two standing poses: (A) the sky deepens upward, in blue-over-red; (B) the clear sky keeps its
colour and darkens upward — **cloud excluded**, because the reference's own cloud face (luma 159) is brighter
than its sky (luma 124), and a first version of this clause measured the whole band and punished the clouds for
being lit; (C) within a billow, the sunward face is brighter, tested per pose per strip after a first version
grouped strips across both poses and called two different pictures one billow; (D) the spread of luma is that of
air rather than a constant.

Both of the clause shapes that were wrong were wrong in the same direction: they measured a mixture and drew a
conclusion about a part. The gate now separates clear sky from cloud before saying anything about either, and
it was shown failing on the shipped frame (four clauses) and again on the restored defect (the bright neutral
cloud), so its green is earned rather than assumed. **NOTE, added in R9: the numbers in this section were
measured through a picker whose horizontal ray was 2.56x too wide; see the R9 addendum for the corrected
measurements and the rewritten clauses.**

### R9 — the room is inhabited — **DONE**

R1–R8 settled the ingredients: a room, a street, a sky, light that lands somewhere. What no rung had yet
asked was whether the frame held a place where somebody lives, and by the numbers it did not. Measured
through the picker at the spawn pose (1280x800, the same grid check-scene uses), the three props covered
**1.01 %** of the frame and the walls, floor and ceiling **96.8 %**. It was a room in a renderer test. The
reference image fills the same small space with counter, shelf, plants, lanterns and cloth; the plan's own
note about "a very small living area ... a psychological trick" means the objects are the psychology.

**The props are now data.** `PROP_TABLE` in `web/index.html` is the source of truth: nine rows of
`{ centre, half-extents, id }`, from which the uniform arrays, the prop ids, the name map and the intersection
loop are all derived. Before this rung the prop system was three hand-written boxes with literal
`uProp[0]` / `uProp[1]` / `uProp[2]` references scattered through the shading ladder, the shadow loop and the
contact-occlusion loop — a fourth prop would have meant finding them all, and missing one would have been a
silent mis-shade. The refactor was proved pixel-identical first: the id histogram after the refactor matched
the pre-refactor run exactly, so the six-prop change is separable from the machinery change.

**Six pieces, each placed the way a person leaves it:** a low shelf along the left wall (three boards with
things standing on them), a stool pushed back from the desk and turned, a woven mat in front of the desk
where a foot lands, a sansevieria in a terracotta pot by the window in the light, a coat on a hook at
shoulder height beside the aperture, and a crate along the left wall where a workshop keeps one. All six are
explicitly passive in the manifest (`affordances: []`, `laws: ["graphics/analytical-surface"]`) — sitting,
wearing, inventory and workshop verbs do not exist here yet, and a prop that implied them would be a lie
about the game.

**Measured after:** props cover **5.39 %** of the spawn view (was 1.01 %), the shell is **91.1 %** (was
96.8 %), the beam still lands on the floor at **3.30x** the mean floor brightness. Every prop is visible
from at least one of four standing poses, and the walk path's centre column is **0.0 %** blocked. All four
numbers are from after the picker fix below -- see that section for what they cost and what they are worth.

**The dead ends are the rung's real content, because three of them were invisible in code and visible in the
picture:**

1. **The plant was in the dark corner, and the corner is the one place with no light.** Placed there it
   measured RGB 89,89,67 across its whole surface — the colour of the plaster behind it — because the
   window's fill does not reach there. It now stands beside the aperture where the beam crosses.
2. **A box painted green is not a plant, twice.** Two octaves of mottled noise read as a pale flat green
   (RGB 128,124,94); a thresholded cluster field meant to fake leaves read as camouflage. What a box can
   honestly be is blades: vertical stripes with ragged tips, which this renderer's straight edges survive,
   standing in a terracotta pot with throwing rings. A sansevieria is the plant people who are never home
   actually own, and the only houseplant whose silhouette is a rectangle with a fringe.
3. **The mat at 8 mm thick was unreachable.** Swept, the picker named it in 14 of 20160 views — below the
   reach floor — because from a standing eye a floor mat is a sliver of pixels. It is now where a foot lands
   in front of the desk and 0.26 % reachable.
4. **The stool intersected the mat's footprint by 5 cm** and, at its first position, sat five centimetres
   inside it. Found by an overlap test that did not exist yet (see the reach gate below).
5. **A reachable object can still stand in the light.** The plant at the window measured 0.52 % reachable
   — well over the floor — and took 27 % of the spawn's sightline to the aperture, caught by the walk-path
   clause. It now stands right of the window: the same light, out of the view.
6. **The crate stood 0.30 m from the spawn eye** and read as a striped slab the size of the right edge of
   the frame; its board lines were painted to the object's y on every face, so seen end-on they showed as
   vertical stripes. The lines now follow the face (y on the sides, z on the ends and lid) and the crate
   moved down the wall.

**Gate.** `tools/check-furniture.mjs`, six outputs, stated on the standing poses rather than on any one
frame: the two declarations of what the props are must agree; (A) the furniture fills the spawn view
(floor 4 %; shipped 5.39 %; the pre-R9 frame re-measured under the corrected picker at **1.03 %** and fails
it — the gate was shown failing on the pre-R9 room reconstructed by removing the six rows from the table);
(B) the room is still a room (shell >= 60 %; shipped 91.1 %); (C) every prop in `PROP_TABLE` is visible from
at least one of four standing poses; (D) the walk path's centre column is <= 25 % blocked (shipped 0.0 %;
the plant at its window position took 27 % and fails it — the gate was shown failing on that mutation);
(E) the beam still lands on the floor at >= 1.8x the mean brightness (shipped 3.30x). `tools/check-reach.mjs` gained a clause that parses
`PROP_TABLE` itself: **no two props intersect** (the two intended arrangements — lamp on desk, mat under
it — are declared), and the parse must read exactly as many boxes as the name map declares, because a
first version of the count compared the regex against itself and proved nothing. A hidden under-read
(rows with leading spaces) was also caught and fixed. The light gate caught the six new objects answering
with "a surface this room has not found words for yet" and now every one of them answers in a sentence;
the scene manifest carries all six as explicitly passive, or the id ladder drifts; the reach gate now
sweeps furniture, not just verbs, because a thing nobody can turn to face is in the table and not in the
room whether or not it does anything.

### R9 addendum — the picker was marching the wrong ray — **DONE**

R9's own measurement tooling failed it, and what was found is one of the largest defects in this repository.
The fuse-box breakers read **5/2** against a kernel that said **4/2**, and the extra green band was not the
fuse box: it was the new plant's blades. The picker named those pixels **"walls"**, while the renderer
plainly drew a plant there. Chasing that produced the deepest bug this plan has logged:

**The picker multiplied the horizontal ray by the aspect ratio; the shader does not.** The shader computes
`uv.x *= uRes.x / uRes.y` and then `uv2.x = uv.x * uRes.y / uRes.x`, and the two cancel: its horizontal term
is `uv` in [-1,1], unscaled. Every pick outside the vertical centre line was therefore wrong by a factor of
up to **aspect² (2.56)**, since the picker's rays fanned out 1.6x too wide in each direction. Measured, not
theorised: the rendered plant occupied screen x 245-360 and the picker placed its box at 392-464, ~140 px
away, and a ray cast at the crosshair only agreed at screen centre. The crosshair is what every tap verb
uses, which is why the room mostly "worked": at frame centre both agree. Everything else -- sweeps, gates,
sentence eligibility, the breakers read-out -- was measuring the room through a ray that was not the ray the
picture was built from.

**Fixed on the picker, not the picture.** The shipped frame is this room's art reference; the shader's camera
model (unscaled horizontal, 0.82 vertical focal, camera's own up vector) is the one the reference was judged
against, so the picker now marches the shader's ray exactly. Verified after the fix: the picked plant box and
the rendered plant box coincide (x 242-360).

**Every gate that samples off-centre pixels was re-measured, and the margins reset from new data, three of
them in the sky gate:**

- The B/R "the sky deepens upward" clause compared the top fifth of elevations against the bottom fifth of
  the *whole* sky population, clouds included. Through the true rays the aperture's top band is mostly sun
  neighbourhood (sun face-on at elevation 0.38) and fails its own 1.15x floor on a correct sky. It is replaced
  by two absolute claims with defect-separated margins: the visible sky is **cloud-coloured at most 20 % of
  pixels** (correct frame 8.1 %, R8 defect 28.1 %) and the clear sky's pooled blue-over-red is **at least
  2.28** (correct 2.42, R8 defect 2.15).
- The "clear sky keeps its colour as it climbs" direction clause and the sd >= 12 spread clause measured
  nothing separable under true rays (the defect *raises* the spread to 18.9 against the correct 11.3). Both
  are gone; the top-of-view saturation floor (>= 40 %) stays, and the spread floor stays only as an
  anti-flattening sanity check at >= 4.
- The cloud-lit-side clause compared screen-half brightness, noise at this face-on sun geometry (5 of 9 on a
  correct sky vs 3 of 10 on the defect — statistically indistinguishable). It now splits each pale strip by
  the shader's own sunward (the exact quantity `litFace` is built from), excludes poses with too little
  cloud to answer the question (~360 pale pixels: noise for any frame), and requires at least 2/3 of the
  remaining strips to obey. Measured: 5 of 5 on the correct frame, 3 of 6 on the defect.

**And the recalibrated gate still fails on the recorded R8 defect — all three of A, B and C — and, for the
first time, on the blanket-halo-only mutant** (pooled B/R 2.16 < 2.28), which the R8 constant could not see.

**The rest of the fallout, all measured:**

- `check-room`'s breaker bands counted green pixels anywhere on screen; after the plant it read **5/2
  against a kernel of 4/2**. Green is now kept only where the picker names the fuse box — a read-out scoped
  to its own meter. It passes at 4/2.
- `check-room` also flagged a bare `0.05` (the shelf paint) against its SHGC scan; that literal is now
  `0.055`. Paint, not physics.
- `check-furniture`'s spawn measurements under the true rays: **5.39 %** props, **91.1 %** shell (the old
  picker reported 8.7 % / 89.1 % by overcounting off-centre rays; the pre-R9 frame re-measured at **1.03 %**,
  still failing the 4 % floor).
- `check-reach`'s furniture sweep, the no-two-props-intersect clause and its parse-count assertion, and the
  furniture gate itself are unchanged in what they assert; their numbers moved (shelf 430→424, plant
  104→102) and all still pass.
- The 60/60 gate suite was re-run after the fix; `check-screenshot-errors` reports "passed" (its output
  contains the word "error" in its own name; a grep tally flagged it falsely).

## 3. What this plan deliberately does not do

- **It does not touch the rocket's verbs.** Its manifest entry already records the debt; its verbs are a
  session's worth of design, not a click.
- **It does not add objects for their own sake.** Every rung above makes an existing thing reachable, visible
  or legible. The reference has more stuff in it; the room needs its light and its reach first.
- **It does not change the physics to make the art easier.** The AC stays a vapour-compression loop with a
  measured COP; the curtain stays an SHGC ratio in the kernel. The art is what makes the numbers visible, never
  what replaces them.
- **It does not delete the instrument.** The panel is the evidence for claims 1–4 and the project's whole
  method. It becomes summonable rather than resident, and every read-out in it stays exactly as measured.

## 4. Order of work

R1 → R2 → R3 → R4 → R5 → R6 → R7 → R8 → R9, one PR each, each with its gate shown failing before it is trusted.

R1 and R2 are small and they are the ones the reference makes unarguable. R3 and R4 are a kernel change each
(the curtain becomes a fraction; the setpoint becomes an input) and are where "everything interactive, like
real life" stops being true-or-false and starts being a number. R5 is the largest painterly rung. R6 comes before R7
because it deletes the scaffolding the earlier rungs are measured with, and deleting a scaffold before the
building stands is how a wall gets built in the wrong place. R7 is last because it is the only rung whose
subject is the light itself, and light is what every earlier rung is finally judged by.
