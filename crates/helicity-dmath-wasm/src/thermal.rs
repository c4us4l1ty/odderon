//! The room, from the thermal network
//!
//! Claim 2 is the reason this room is the first build: "the room is a spacecraft -- closing the curtain
//! drops solar gain by the amount §6.7 says, and the AC's electrical draw visibly falls." That claim has
//! been measured in `helicity_astro::thermal` for some time and **no pixel ever read it**. These four
//! exports are the seam.
//!
//! The unit that crosses the boundary is a FRACTION OF CLEAR SKY, not a colour and not a brightness. The
//! shader multiplies it by its own sun radiance, so the picture is a consequence of the network's
//! arithmetic rather than of a constant someone liked the look of. `1.0` means "the window is passing
//! what an unshaded window passes"; `0.0` means nothing is getting through.
//!
//! Everything here is `Option`-free on purpose: these are `extern "C"` and a `f64` cannot express "no
//! answer". The inputs are the network's own constructor values, so the only failure mode is a
//! non-physical irradiance, which is floored at zero rather than NaN-ing the frame. The page refuses to
//! draw a warm room from a network it could not load; it does not have to also refuse to multiply.
//!
//! The clock: what the room is doing a given number of seconds after the curtain came down.
//!
//! The four functions above are STEADY-STATE numbers: flip the curtain and they snap to their new values.
//! That is arithmetically right and it is not what happens to a room. `tests/thermal.rs` measures the
//! other half -- **5.9 K in the first ten minutes** from a free-floating start, against a 44.4 min time
//! constant -- and until now that trajectory was unreachable from the page: the room could be a
//! calculator, not a simulation.
//!
//! ## Stateless on purpose
//!
//! `room_state_at(t)` RE-SIMULATES from the settled starting point every time it is called. It would be
//! cheaper to keep the zone state in a `static mut` and step it, and it would be wrong for three reasons
//! this project has already paid for:
//!
//! 1. **Determinism.** A mutable global makes the answer depend on call history, so the same `t` gives
//! different temperatures depending on how the host got there. Every other export here is a pure
//! function of its arguments; this one stays one.
//! 2. **Replay.** A mission replay has to be able to ask "what was the room doing at t = 300 s" without
//! having simulated the 299 seconds before it.
//! 3. **Seekability.** The page's clock can be stopped, restarted, or dragged, and nothing accumulates.
//!
//! The cost is `t / 30` Euler steps for a query at time `t` -- 20 for a ten-minute query, 240 for the
//! longest the page can ask for (the two-hour cap). On a budget of one call per drawn frame, that is
//! measured against the 1.5 ms frame budget, on the shipped module, at 20 000 calls per timing:
//!
//! t =    60 s      2 steps     0.11 us
//! t =   600 s     20 steps     0.16 us
//! t =  1800 s     60 steps     0.64 us
//! t =  3600 s    120 steps     1.35 us
//! t =  7200 s    240 steps     2.57 us   (~11 ns per step)
//!
//! The worst case is **0.17 % of the budget**, and a whole 4800 s clock run draws roughly 1200 frames,
//! so the trajectory costs about 3 ms in total across a run that takes 20 s of wall time. It is a real
//! O(t/30), but the constant is small enough that the page does not pay for it, which is why the
//! stateless design above is kept: determinism, replay and seekability are worth more than the 2.5 us
//! the worst-case call costs. This is the measurement that closes the "should this be stepped instead"
//! question -- it has been measured, and it stays a pure function.
//!
//! ## The step size is the model's, not a chosen one
//!
//! 30 s because `tests/thermal.rs` uses 30 s and asserts it is inside `max_stable_step()`. Taking the
//! bound and dividing by two here instead would be a second, silently different discretisation of the
//! same physics, which is the "two constants for one quantity" defect this file has already been
//! corrected for once.
//!
//! The same room WITH THE CLOTH PARTLY DRAWN
//!
//! R3 of `docs/ROOM-DEPTH.md`: `INTERACTION.md` §5 makes a curtain the **fill** — grab and pull, and how
//! far you pull is how far it is drawn. The toggle can only be at its ends, so the four exports above
//! cannot express the object a hand is actually holding.
//!
//! These are the same room through `reference_zone_at`, so `room_solar_w_at(1.0)` and `room_solar_w(1)`
//! are the same number, and the tests in `tests/thermal.rs` pin that they are the same number and not one
//! floating-point bit apart.
//!
//! The odd one out is the trajectory: the zone it simulates is the one at the CURRENT fraction, but the
//! room it is leaving is wherever it was, which is `from_k` — so the call takes both, and a drag that
//! moves the cloth a hundredth of the way is a hundredth of a step in the gain rather than a restart.
//!
//! The thermostat: the same machine, commanded
//!
//! R4 of `docs/ROOM-DEPTH.md`. Every quantity above is the unit AS BUILT -- one dial position, 24 C, the
//! setting a window unit leaves the factory at. A thermostat is the one object in the room whose whole
//! purpose is to be commanded, so these take a setpoint in KELVIN and answer for the unit at that setting.
//!
//! The interesting part is that the answer is not a percentage per degree. `VapourCompression::commanded_to`
//! moves the EVAPORATOR with the setpoint, so a colder setting works across a bigger lift at a worse COP, on
//! top of removing more heat. Two effects, multiplying. `tests/thermal.rs` pins both the monotonicity and the
//! curvature, because a page that moved only `setpoint_k` would produce a straight line that looked entirely
//! plausible.

use crate::scene::{reference_state, A_KM, ECC};

/// The reference room the game ships: 25 m² floor, 3 m² glazing, SHGC 0.60 open.
fn reference_zone(curtain: bool) -> helicity_astro::thermal::Zone {
    let z = helicity_astro::thermal::Zone::small_apartment_room();
    if curtain {
        z.curtain_closed()
    } else {
        z
    }
}

/// The same room with the cloth anywhere between open (`0.0`) and closed (`1.0`).
///
/// The boolean constructor above stays, because the four steady-state exports and every test in
/// `tests/thermal.rs` speak in toggle states and a boolean is the honest type for "which of the two".
/// This is the variant the PAGE uses once a hand can hold the cloth halfway: it goes through
/// `Zone::curtain_at`, which is the thermal module's model of a partly covered aperture, so the page is
/// still not computing an SHGC. A host that passed a fraction and lerped the two boolean answers itself
/// would be re-deriving the window transmission in JavaScript, which is the defect this seam exists to
/// prevent.
///
/// Out-of-range and non-finite fractions are clamped by `curtain_at`, not here: one clamp, in the module
/// that owns the quantity.
fn reference_zone_at(fraction: f64) -> helicity_astro::thermal::Zone {
    helicity_astro::thermal::Zone::small_apartment_room().curtain_at(fraction)
}

/// Outdoor conditions the room is judged against: §6.7's peak summer day.
///
/// These are **the test suite's fixture, not a new set of assumptions** -- `tests/thermal.rs`'s
/// `summer()` and `occupant()`. That matters: the first version of this file invented 32 C and no
/// occupant, and the AC draw came out at **582 W open / 161.5 W closed, a 72.25 % drop**, against the
/// module's documented **713 / 304 W, a 57.4 % drop**. Both are internally consistent; only one is the
/// number `BUILD-PLAN.md` ships. Re-deriving a fixture beside a tested one is how two constants for one
/// quantity get into a codebase, so this reads the same values and pins them against the test's own.
fn reference_outdoors() -> helicity_astro::thermal::Outdoors {
    helicity_astro::thermal::Outdoors {
        temperature_k: 35.0 + 273.15, // §6.7 peak summer, as `summer()` has it
        irradiance_w_per_m2: 800.0,   // plane of the glazing
    }
}

/// The light load of a person and a laptop, as `occupant()` has it. 300 W is 17 % of the open-window
/// solar gain, so leaving it out is not a rounding difference -- it moves the draw drop by 15 points.
fn reference_internal() -> helicity_astro::thermal::InternalGain {
    helicity_astro::thermal::InternalGain { watts: 300.0 }
}

/// The step the trajectory is integrated at, s. The test suite's own.
const ROOM_STEP_S: f64 = 30.0;

/// The longest trajectory the page may ask for, s (two hours).
///
/// A host that passes a nonsense `t` gets a clamped answer rather than an unbounded loop: this is a
/// `no_std` cdylib whose only failure mode is a trap, and a trap in the renderer is a blank page.
const ROOM_MAX_T_S: f64 = 7200.0;

/// Sanity clamps on a caller-supplied starting temperature, kelvin (0.01 K to 2000 K).
///
/// The host sends a number it got from this module, so these should never bite. They exist because a
/// `no_std` cdylib's only failure mode is a trap: a host that passes `-1e9` or a stale pointer-decoded
/// value gets a clamped room rather than a NaN that spreads into the shader.
const ROOM_MIN_K: f64 = 0.01;

const ROOM_MAX_K: f64 = 2000.0;

/// Zone temperature `elapsed_s` seconds into the current curtain state, kelvin.
///
/// ## The room has a memory, and assuming otherwise was a visible lie
///
/// The first version of this function had no `from_k`: it started every trajectory at the SETTLED
/// temperature of the previous curtain state, on the argument that a settled room is where a real room is
/// when someone gets up and pulls the curtain. That is true the first time, and false every time after.
/// Measured on the page: close the curtain, let the room cool to 329.48 K, then reopen it -- the room
/// jumped to 346.82 K **in one frame**, a step of **17.34 K**, where a 120 kJ/K zone with UA 45 W/K takes
/// about forty minutes to get back. The model in `thermal.rs` has heat capacity; the presentation had
/// none. A room that cannot remember being cold is not a room with a thermal mass, it is a calculator
/// that reads the curtain position.
///
/// Worse, it was not merely a jump at the moment of the toggle: while the curtain was OPEN the page read
/// `crate::thermal::room_settled_k(0)` directly, so the room sat at its open resting temperature forever,
/// mid-heat-up or not. Every reopening discarded the cooling the user had just watched.
///
/// So the trajectory now takes its starting point as an ARGUMENT. `from_k <= 0` keeps the old behaviour
/// (start from the previous state's resting temperature) because that is the honest answer to "this room
/// has been sitting like this since forever", and it is what the first close should use.
/// `to_closed` is the state the room is moving INTO. The default starting point (when `from_k` is not
/// given) is the settled temperature of the state it is coming FROM, which is the other one.
///
/// The name is `to_closed` and not `was_closed` because the first version of this used `was_closed` and built
/// `reference_zone(!was_closed)` from it -- so `crate::thermal::room_temperature_from_k(1, ...)`, documented
/// as "the curtain is closing", actually simulated the OPEN room. Measured on the page before the fix:
/// closing the curtain made the temperature read 346.82 K (the settled OPEN room) and reopening it read
/// 317.48 K (the settled CLOSED one). Every direction was exactly backwards, and both values were plausible,
/// which is why the panel printed them without complaint.
fn room_temperature_after(to_closed: bool, from_k: f64, elapsed_s: f64) -> f64 {
    let outdoors = reference_outdoors();
    let internal = reference_internal();
    let start = if from_k.is_finite() && from_k > 0.0 {
        from_k
    } else {
        let before = reference_zone(!to_closed); // ... the state it is coming from
        match before.free_float_temperature(&outdoors, &internal) {
            Some(t) => t,
            None => return 0.0, // no conductance => no resting temperature => nothing to report
        }
    };
    let after = reference_zone(to_closed);

    // `Infinity` is a real reading and it means "fully settled", so it must clamp UP to the cap like any
    // other large finite time -- the old branch sent every non-finite value to 0.0, which inverted the
    // meaning: `crate::thermal::room_temperature_from_k(1, 300.0, f64::INFINITY)` returned the START
    // temperature (300.0) instead of the settled one (317.48 K), and it looked like a plausible number on the
    // panel. Only NaN has no reading; NaN.clamp is NaN, so it is the one case that needs the explicit floor.
    let t = if elapsed_s.is_nan() {
        0.0
    } else {
        elapsed_s.clamp(0.0, ROOM_MAX_T_S)
    };

    let mut state = helicity_astro::thermal::ZoneState {
        temperature_k: start.clamp(ROOM_MIN_K, ROOM_MAX_K),
    };
    let mut elapsed = 0.0;
    // `while elapsed + step <= t` rather than `while elapsed < t`: the last partial step would be a
    // different dt from every other one, and an explicit Euler step's error depends on dt. Better to
    // stop on the last full step than to mix step sizes in one trajectory.
    while elapsed + ROOM_STEP_S <= t {
        state = after.step(&state, &outdoors, &internal, 0.0, ROOM_STEP_S);
        elapsed += ROOM_STEP_S;
    }
    state.temperature_k
}

/// Zone temperature, kelvin, `elapsed_s` seconds after the curtain CLOSES from a settled open room.
///
/// `elapsed_s` is floored at 0 and capped at two hours (`ROOM_MAX_T_S`); see `room_temperature_after`.
/// Kept as the exact first-close trajectory, because it is the one `tests/thermal.rs` measures and the
/// one the 5.9 K figure belongs to. A room that has already moved should use `room_temperature_from_k`.
#[unsafe(no_mangle)]
pub extern "C" fn room_temperature_k(elapsed_s: f64) -> f64 {
    room_temperature_after(true, 0.0, elapsed_s)
}

/// Zone temperature `elapsed_s` seconds after the curtain moves, STARTING FROM `from_k`, kelvin.
///
/// This is the general trajectory and the one the page uses. `curtain` is the state the room is moving
/// Into 0 for open, non-zero for closed. `from_k <= 0` means "start from the previous state's resting
/// temperature", which is what a room that has been left alone looks like -- so a host that has no better
/// number is not forced to invent one.
///
/// Replaces the old `room_temperature_k` + read-`room_settled_k`-while-open arrangement, which was a
/// different law for each curtain position: a curve one way, a constant the other. Both halves are now
/// the same first-order response of the same zone, which is the only thing that makes reopening the
/// curtain the reverse of closing it.
#[unsafe(no_mangle)]
pub extern "C" fn room_temperature_from_k(curtain: u32, from_k: f64, elapsed_s: f64) -> f64 {
    // `curtain != 0` is "the room is moving into the closed state". Written with the C convention spelled
    // out, because the first version had this as `curtain == 0` and every trajectory ran backwards: a
    // closing curtain simulated the room WARMING to 323.42 K and an opening one simulated it COOLING.
    room_temperature_after(curtain != 0, from_k, elapsed_s)
}

/// The room's SETTLED temperature, kelvin, with the curtain in the given state.
///
/// This is the free-floating temperature the zone holds with that much sun coming in -- the room's
/// answer to "what does it sit at", as opposed to what it is doing on the way there.
#[unsafe(no_mangle)]
pub extern "C" fn room_settled_k(curtain: u32) -> f64 {
    let zone = reference_zone(curtain != 0);
    zone.free_float_temperature(&reference_outdoors(), &reference_internal())
        .unwrap_or(0.0)
}

/// Solar gain through the window, W.
///
/// Open: 800 × 3 × 0.60 = **1440 W**. Closed: 800 × 3 × 0.05 = **120 W**. Those two numbers are the
/// bible's §6.7 arithmetic and the entire curtain experiment.
#[unsafe(no_mangle)]
pub extern "C" fn room_solar_w(curtain: u32) -> f64 {
    let zone = reference_zone(curtain != 0);
    let outdoors = reference_outdoors();
    let g = zone.solar_gain(&outdoors);
    if g.is_finite() && g > 0.0 {
        g
    } else {
        0.0
    }
}

/// Solar gain as a fraction of the fully-open window, 0..1.
///
/// This is what the shader multiplies its sun radiance by, so the room's brightness IS the network's
/// ratio of two gains rather than a second constant. Closing the curtain gives 0.05/0.60 = **0.0833**,
/// which is the SHGC ratio and nothing else.
#[unsafe(no_mangle)]
pub extern "C" fn room_light_fraction(curtain: u32) -> f64 {
    let open = room_solar_w(0);
    if open <= 0.0 {
        return 0.0;
    }
    let here = room_solar_w(if curtain != 0 { 1 } else { 0 });
    (here / open).clamp(0.0, 1.0)
}

/// Cooling the AC must supply to hold the setpoint, W -- the quantity whose fall claim 2 is about.
#[unsafe(no_mangle)]
pub extern "C" fn room_cooling_w(curtain: u32) -> f64 {
    let zone = reference_zone(curtain != 0);
    let outdoors = reference_outdoors();
    let unit = helicity_astro::thermal::VapourCompression::window_unit();
    let w = unit.cooling_to_hold(&zone, &outdoors, &reference_internal());
    if w.is_finite() && w > 0.0 {
        w
    } else {
        0.0
    }
}

/// Cooling the unit can deliver at full speed, W -- the denominator a part-load fraction needs.
///
/// THE DENOMINATOR WAS AN ELECTRICAL WATTAGE. `web/index.html` drew its breaker bars as
/// `room_cooling_w / 760`, dividing a THERMAL load by a number that is an ELECTRICAL draw, and the two are a
/// COP apart. Measured on the shipped page: open curtain 2235 W cooling and closed 915 W, against a
/// threshold of 760 W in both cases -- so all six breakers lit in both states and the "read-out" read
/// nothing. It was invisible in a screenshot because six lit bars look like a working panel; only toggling
/// the curtain and finding the same picture shows it. Capacity is `rated_draw_w * COP` = 1091 * 3.253 =
/// **3549 W**, so the honest part load is 63 % open and 26 % closed: four bars and two.
///
/// Returned as a number rather than left to the page to recompute, because a page that re-derives a
/// physical quantity beside the kernel is exactly how the first denominator got there.
#[unsafe(no_mangle)]
pub extern "C" fn ac_capacity_w() -> f64 {
    let unit = helicity_astro::thermal::VapourCompression::window_unit();
    match unit.capacity_w() {
        Some(w) if w.is_finite() && w > 0.0 => w,
        _ => 0.0,
    }
}

/// Electrical draw of the unit doing that cooling, W.
///
/// This is the number on a meter, and the one the bible says "visibly falls": **713 W to 304 W**, a 57%
/// drop, and *not* the 59% load ratio, because ASHRAE's cyclic degradation coefficient makes a cycling
/// unit worse at part load. If this ever returns a ratio equal to the load ratio, the degradation term
/// has been lost.
#[unsafe(no_mangle)]
pub extern "C" fn room_draw_w(curtain: u32) -> f64 {
    let zone = reference_zone(curtain != 0);
    let outdoors = reference_outdoors();
    let unit = helicity_astro::thermal::VapourCompression::window_unit();
    let cooling = unit.cooling_to_hold(&zone, &outdoors, &reference_internal());
    match unit.draw_for(cooling) {
        Some(w) if w.is_finite() && w > 0.0 => w,
        _ => 0.0,
    }
}

/// Solar gain through the window, W, with the cloth `fraction` of the way down.
#[unsafe(no_mangle)]
pub extern "C" fn room_solar_w_at(fraction: f64) -> f64 {
    let zone = reference_zone_at(fraction);
    let g = zone.solar_gain(&reference_outdoors());
    if g.is_finite() && g > 0.0 {
        g
    } else {
        0.0
    }
}

/// Solar gain as a fraction of the fully-open window, 0..1, with the cloth `fraction` of the way down.
///
/// This is the shader's `uRoomLight`. `fraction = 0.0` gives 1.0 and `1.0` gives the SHGC ratio, **not** a
/// page-side lerp between them: the ratio of two gains is the network's, at every position of the cloth.
#[unsafe(no_mangle)]
pub extern "C" fn room_light_fraction_at(fraction: f64) -> f64 {
    let open = room_solar_w(0);
    if open <= 0.0 {
        return 0.0;
    }
    (room_solar_w_at(fraction) / open).clamp(0.0, 1.0)
}

/// The room's settled temperature, kelvin, with the cloth `fraction` of the way down.
#[unsafe(no_mangle)]
pub extern "C" fn room_settled_k_at(fraction: f64) -> f64 {
    reference_zone_at(fraction)
        .free_float_temperature(&reference_outdoors(), &reference_internal())
        .unwrap_or(0.0)
}

/// Cooling the AC must supply to hold the setpoint, W, with the cloth `fraction` of the way down.
#[unsafe(no_mangle)]
pub extern "C" fn room_cooling_w_at(fraction: f64) -> f64 {
    let zone = reference_zone_at(fraction);
    let unit = helicity_astro::thermal::VapourCompression::window_unit();
    let w = unit.cooling_to_hold(&zone, &reference_outdoors(), &reference_internal());
    if w.is_finite() && w > 0.0 {
        w
    } else {
        0.0
    }
}

/// Electrical draw of the unit doing that cooling, W, with the cloth `fraction` of the way down.
#[unsafe(no_mangle)]
pub extern "C" fn room_draw_w_at(fraction: f64) -> f64 {
    let zone = reference_zone_at(fraction);
    let unit = helicity_astro::thermal::VapourCompression::window_unit();
    let cooling = unit.cooling_to_hold(&zone, &reference_outdoors(), &reference_internal());
    match unit.draw_for(cooling) {
        Some(w) if w.is_finite() && w > 0.0 => w,
        _ => 0.0,
    }
}

/// Zone temperature `elapsed_s` seconds after the cloth moved to `fraction`, starting from `from_k`, kelvin.
///
/// One law, not two. The room does not cool *because the curtain closed*: it cools because the gain it is
/// receiving fell, and the gain is the zone's. So the trajectory integrates **the zone at this fraction**
/// from wherever the room actually is — which is exactly what `room_temperature_after` does with `bool`,
/// and this is that function with the zone passed in instead of chosen.
#[unsafe(no_mangle)]
pub extern "C" fn room_temperature_from_k_at(fraction: f64, from_k: f64, elapsed_s: f64) -> f64 {
    let outdoors = reference_outdoors();
    let internal = reference_internal();
    let after = reference_zone_at(fraction);
    let start = if from_k.is_finite() && from_k > 0.0 {
        from_k
    } else {
        match after.free_float_temperature(&outdoors, &internal) {
            Some(t) => t,
            None => return 0.0,
        }
    };
    let t = if elapsed_s.is_nan() {
        0.0
    } else {
        elapsed_s.clamp(0.0, ROOM_MAX_T_S)
    };
    let mut state = helicity_astro::thermal::ZoneState {
        temperature_k: start.clamp(ROOM_MIN_K, ROOM_MAX_K),
    };
    let mut elapsed = 0.0;
    while elapsed + ROOM_STEP_S <= t {
        state = after.step(&state, &outdoors, &internal, 0.0, ROOM_STEP_S);
        elapsed += ROOM_STEP_S;
    }
    state.temperature_k
}

/// The cooling the unit must supply to hold `setpoint_k`, W, cloth `fraction` of the way down.
#[unsafe(no_mangle)]
pub extern "C" fn room_cooling_w_commanded(setpoint_k: f64, fraction: f64) -> f64 {
    let zone = reference_zone_at(fraction);
    let unit = helicity_astro::thermal::VapourCompression::window_unit().commanded_to(setpoint_k);
    let w = unit.cooling_to_hold(&zone, &reference_outdoors(), &reference_internal());
    if w.is_finite() && w > 0.0 {
        w
    } else {
        0.0
    }
}

/// The electrical draw of the unit holding `setpoint_k`, W, cloth `fraction` of the way down.
///
/// ZERO IS AN ANSWER HERE, and it is `draw_for(0.0)` -- the compressor stopped because the room is already
/// below its setpoint -- not a missing measurement. The callers distinguish the two by asking
/// `room_cooling_w_commanded`, which is zero on exactly the same condition.
#[unsafe(no_mangle)]
pub extern "C" fn room_draw_w_commanded(setpoint_k: f64, fraction: f64) -> f64 {
    let zone = reference_zone_at(fraction);
    let commanded =
        helicity_astro::thermal::VapourCompression::window_unit().commanded_to(setpoint_k);
    let cooling = commanded.cooling_to_hold(&zone, &reference_outdoors(), &reference_internal());
    match commanded.draw_for(cooling) {
        Some(w) if w.is_finite() && w > 0.0 => w,
        _ => 0.0,
    }
}

/// Cooling the commanded unit can still deliver, W -- capacity FALLS with a colder setting.
///
/// This is the number a part-load fraction needs, and it is NOT `ac_capacity_w()`. A colder evaporator moves
/// less refrigerant per cycle, so the machine that can remove 3 549 W at a 24 C setpoint can remove less at
/// 16 C: the plant gets weaker exactly as the load gets bigger. Reading the fixed capacity here would make
/// the breakers show a part load the machine cannot be at.
#[unsafe(no_mangle)]
pub extern "C" fn ac_capacity_w_commanded(setpoint_k: f64) -> f64 {
    let unit = helicity_astro::thermal::VapourCompression::window_unit().commanded_to(setpoint_k);
    match unit.capacity_w() {
        Some(w) if w.is_finite() && w > 0.0 => w,
        _ => 0.0,
    }
}

/// The setpoint the dial ships at, K -- the kernel's, so the page does not carry a 24 of its own.
#[unsafe(no_mangle)]
pub extern "C" fn ac_setpoint_default_k() -> f64 {
    helicity_astro::thermal::VapourCompression::window_unit().setpoint_k
}

/// The lowest setpoint the dial can be turned to, K.
///
/// Two exports rather than one packed value. The first version packed the pair into a single `f64` as
/// `low + high/1e4` "because a caller cannot use half of it" -- which is clever, unreadable in a wasm
/// export table, and puts the unpacking arithmetic in the host where it can drift from the packing here.
/// The range is also not a fact this file owns: it is `commanded_to`'s clamp, and the test in
/// `tests/thermal.rs` pins that the two agree.
#[unsafe(no_mangle)]
pub extern "C" fn ac_setpoint_min_k() -> f64 {
    helicity_astro::thermal::VapourCompression::window_unit()
        .commanded_to(-1.0e9)
        .setpoint_k
}

/// The highest setpoint the dial can be turned to, K. See `ac_setpoint_min_k`.
#[unsafe(no_mangle)]
pub extern "C" fn ac_setpoint_max_k() -> f64 {
    helicity_astro::thermal::VapourCompression::window_unit()
        .commanded_to(1.0e9)
        .setpoint_k
}

/// Newton iterations the propagator needed at `dt`./// Newton iterations the propagator needed at `dt`.
///
/// A pure function of `dt` like the accessors above, so a caller gets the iteration count for the
/// propagation it just asked about. That matters because the universal-variable solver is iterative:
/// a device that reports convergence is reporting something a device that assumes it cannot.
///
/// `u32` rather than `usize` so the width does not depend on the target.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_iterations(dt: f64) -> u32 {
    helicity_astro::propagate(&reference_state(), dt, helicity_astro::mu::EARTH).iterations
}

/// Non-zero if the propagation at `dt` failed to converge or overflowed.
///
/// `u32` rather than `bool` because `bool` is not a C-ABI type: its wasm representation is not
/// guaranteed to round-trip as 0/1, and a caller testing the wrong byte silently sees "converged".
#[unsafe(no_mangle)]
pub extern "C" fn orbit_unconverged(dt: f64) -> u32 {
    let p = helicity_astro::propagate(&reference_state(), dt, helicity_astro::mu::EARTH);
    u32::from(p.unconverged || p.overflowed)
}

/// Gravitational parameter of Earth, km³/s², as the kernel defines it.
///
/// The page reads `mu` from here rather than carrying its own copy: a page-local constant is a second
/// definition of Earth that can drift from the one every test is calibrated against.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_mu() -> f64 {
    helicity_astro::mu::EARTH
}

/// Semi-major axis of the reference orbit, km.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_semi_major_axis() -> f64 {
    A_KM
}

/// Eccentricity of the reference orbit.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_eccentricity() -> f64 {
    ECC
}
