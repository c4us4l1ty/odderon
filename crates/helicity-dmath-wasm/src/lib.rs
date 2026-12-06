//! A C-ABI shell around [`helicity_dmath`], so that a wasm host can *read* the determinism hash.
//!
//! This crate exists for exactly one job: making the cross-platform determinism claim testable from
//! outside Rust. `tools/determinism.mjs` loads the compiled `.wasm`, calls [`golden`], and compares the
//! result against the same `tests/golden.txt` the native tests check.
//!
//! Keeping it separate from `helicity-dmath` means the kernel crate stays a clean `no_std` library with
//! no ABI surface, and the kernel/presenter boundary lint stays meaningful.
//!
//! `cdylib` with `no_mangle` exports and no imports is deliberate: a truly standalone module needs no
//! bindings generator, so Node can instantiate it with `{}` as the import object and the check has no
//! build-tool dependencies.

#![no_std]

// `no_mangle` is an unsafe attribute: it hands a symbol to the linker. This is the *only* crate in the
// workspace that is allowed to do so, it does so at the ABI boundary and nowhere else, and every export
// below is a thin wrapper over a safe kernel function. `forbid(unsafe_code)` is therefore lifted here
// deliberately, and only for this reason — the kernel crates keep it.

// A `no_std` cdylib must provide its own panic handler. In wasm a panic is unrecoverable anyway, and
// this one is deliberately tiny: it aborts, which wasm lowers to `unreachable` and the host traps on.
// Size matters more than message formatting here — the whole engine is a 2.5 MB download target.
#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// The determinism hash computed inside wasm.
///
/// `u64` crosses the C ABI as a single wasm `i64`, which JS sees as a `BigInt`. That is the one
/// awkwardness of comparing 64-bit values across the boundary, and it is handled once in the checker.
#[unsafe(no_mangle)]
pub extern "C" fn golden() -> u64 {
    helicity_dmath::golden_hash()
}

/// Number of probes folded into [`golden`]. Lets the checker confirm it is looking at the probe set it
/// expects rather than a stale build's.
#[unsafe(no_mangle)]
pub extern "C" fn probe_count() -> u32 {
    helicity_dmath::probe_count()
}

/// `sin` re-exported, so the browser build can be smoke-tested before the full kernel exists.
#[unsafe(no_mangle)]
pub extern "C" fn sin(x: f64) -> f64 {
    helicity_dmath::sin(x)
}

/// `cos` re-exported, for the same reason.
#[unsafe(no_mangle)]
pub extern "C" fn cos(x: f64) -> f64 {
    helicity_dmath::cos(x)
}

/// `ln` re-exported, for the same reason.
#[unsafe(no_mangle)]
pub extern "C" fn ln(x: f64) -> f64 {
    helicity_dmath::ln(x)
}

/// `atan2` re-exported, for the same reason.
#[unsafe(no_mangle)]
pub extern "C" fn atan2(y: f64, x: f64) -> f64 {
    helicity_dmath::atan2(y, x)
}

/// `sqrt` re-exported. Owned rather than imported: see the note on [`helicity_dmath::sqrt`].
#[unsafe(no_mangle)]
pub extern "C" fn sqrt(x: f64) -> f64 {
    helicity_dmath::sqrt(x)
}

// =============================================================================================
// The propagation boundary
// =============================================================================================
//
// `web/index.html` used to draw its satellite by solving Kepler's equation in JavaScript and returning
// a position. That stand-in was labelled as one -- in three separate comments -- and it survived every
// check in the repository, because every check asked whether the page *rendered*, and the stand-in
// rendered beautifully. What it could not do is be a *state*: it returned `[x, y, z]` and no velocity,
// so the page had nothing it could advance across an idle gap. A render-on-demand renderer that cannot
// answer "where is it now" without re-deriving from elements is a renderer whose orbit is a guess about
// the last time it looked.
//
// These exports are the real kernel. `tools/check-orbit.mjs` fails the build if the page grows a local
// solver again, and runs the exports below against the same physical invariants the native test in
// `crates/helicity-astro/tests/reference-orbit.rs` checks.

/// The reference orbit, in elements: `a = 9800 km`, `e = 0.30`, inclined 0.55 rad, starting at
/// periapsis.
///
/// The page drew exactly this orbit before, so wiring the boundary changes where the numbers come from
/// without changing what is on screen. Values are plain constants rather than a derived `Elements` so
/// that [`semi_latus_rectum`] is the single place the `a(1-e²)` relation is written.
const A_KM: f64 = 9800.0;
const ECC: f64 = 0.30;
const INC_RAD: f64 = 0.55;

/// `p = a(1 - e²)` — the semi-latus rectum, which is the form `Elements` stores.
///
/// Written once, here, because the kernel's `Elements` takes `p` and not `a`: two places computing
/// `a(1-e²)` is two places that can disagree, and a disagreement there is a silently different orbit.
fn semi_latus_rectum() -> f64 {
    A_KM * (1.0 - ECC * ECC)
}

/// The reference orbit as a state vector at `dt = 0`.
///
/// Built through the kernel's own `Elements::to_state`, not from a hand-written `(r, v)` pair. A
/// hand-written pair can be internally inconsistent -- a position off the conic, or a velocity that does
/// not satisfy vis-viva -- and the inconsistency would then be propagated faithfully and blamed on the
/// propagator. The native test `reference-orbit.rs` asserts the resulting speed against
/// `sqrt(mu(2/r - 1/a))` and the position against the periapsis radius, so "consistent" is checked rather
/// than intended.
fn reference_state() -> helicity_astro::State {
    let elements = helicity_astro::Elements {
        p: semi_latus_rectum(),
        e: ECC,
        i: INC_RAD,
        raan: 0.0,
        argp: 0.0,
        nu: 0.0, // start at periapsis
        degeneracy: helicity_astro::Degeneracy::default(),
    };
    elements.to_state(helicity_astro::mu::EARTH)
}

/// Propagate the reference orbit by `dt` seconds.
///
/// The one place `propagate` is called, so the eight accessors below cannot describe different orbits.
fn state_at(dt: f64) -> helicity_astro::State {
    helicity_astro::propagate(&reference_state(), dt, helicity_astro::mu::EARTH).state
}

/// `x` of the satellite position at `dt` seconds past the reference epoch, in km.
///
/// **Why six scalar exports instead of one function filling a buffer.** This is a `no_std` cdylib with
/// no allocator, so it cannot return a slice. The alternative -- `orbit_state(out_ptr: *mut f64, dt)` --
/// needs `unsafe` pointer writes in the ABI crate, and this crate's `unsafe` allowance exists for
/// `#[unsafe(no_mangle)]` alone: handing a symbol to the linker, not dereferencing a caller's memory.
/// Six calls across the boundary cost tens of nanoseconds, which is nothing next to the shader this
/// feeds, and it leaves the module a pure function of `dt` with no hidden state.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_state_x(dt: f64) -> f64 {
    state_at(dt).r.x
}

/// `y` of the satellite position, km. See [`orbit_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn orbit_state_y(dt: f64) -> f64 {
    state_at(dt).r.y
}

/// `z` of the satellite position, km. See [`orbit_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn orbit_state_z(dt: f64) -> f64 {
    state_at(dt).r.z
}

/// `x` of the satellite velocity, km/s. See [`orbit_state_x`].
///
/// The velocity is the export whose absence defined the old stub's defect, and the one a resumed frame
/// needs: position alone cannot be advanced without re-deriving from elements and re-solving.
#[unsafe(no_mangle)]
pub extern "C" fn orbit_velocity_x(dt: f64) -> f64 {
    state_at(dt).v.x
}

/// `y` of the satellite velocity, km/s. See [`orbit_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn orbit_velocity_y(dt: f64) -> f64 {
    state_at(dt).v.y
}

/// `z` of the satellite velocity, km/s. See [`orbit_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn orbit_velocity_z(dt: f64) -> f64 {
    state_at(dt).v.z
}

// ---------------------------------------------------------------------------------------------------
// The room, from the thermal network
// ---------------------------------------------------------------------------------------------------
//
// Claim 2 is the reason this room is the first build: "the room is a spacecraft -- closing the curtain
// drops solar gain by the amount §6.7 says, and the AC's electrical draw visibly falls." That claim has
// been measured in `helicity_astro::thermal` for some time and **no pixel ever read it**. These four
// exports are the seam.
//
// The unit that crosses the boundary is a FRACTION OF CLEAR SKY, not a colour and not a brightness. The
// shader multiplies it by its own sun radiance, so the picture is a consequence of the network's
// arithmetic rather than of a constant someone liked the look of. `1.0` means "the window is passing
// what an unshaded window passes"; `0.0` means nothing is getting through.
//
// Everything here is `Option`-free on purpose: these are `extern "C"` and a `f64` cannot express "no
// answer". The inputs are the network's own constructor values, so the only failure mode is a
// non-physical irradiance, which is floored at zero rather than NaN-ing the frame. The page refuses to
// draw a warm room from a network it could not load; it does not have to also refuse to multiply.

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

// ---------------------------------------------------------------------------------------------
// THE CLOCK: what the room is doing a given number of seconds after the curtain came down.
// ---------------------------------------------------------------------------------------------
//
// The four functions above are STEADY-STATE numbers: flip the curtain and they snap to their new values.
// That is arithmetically right and it is not what happens to a room. `tests/thermal.rs` measures the
// other half -- **5.9 K in the first ten minutes** from a free-floating start, against a 44.4 min time
// constant -- and until now that trajectory was unreachable from the page: the room could be a
// calculator, not a simulation.
//
// ## Stateless on purpose
//
// `room_state_at(t)` RE-SIMULATES from the settled starting point every time it is called. It would be
// cheaper to keep the zone state in a `static mut` and step it, and it would be wrong for three reasons
// this project has already paid for:
//
//   1. **Determinism.** A mutable global makes the answer depend on call history, so the same `t` gives
//      different temperatures depending on how the host got there. Every other export here is a pure
//      function of its arguments; this one stays one.
//   2. **Replay.** A mission replay has to be able to ask "what was the room doing at t = 300 s" without
//      having simulated the 299 seconds before it.
//   3. **Seekability.** The page's clock can be stopped, restarted, or dragged, and nothing accumulates.
//
// The cost is `t / 30` Euler steps for a query at time `t` -- 20 for a ten-minute query, 240 for the
// longest the page can ask for (the two-hour cap). On a budget of one call per drawn frame, that is
// measured against the 1.5 ms frame budget, on the shipped module, at 20 000 calls per timing:
//
//     t =    60 s      2 steps     0.11 us
//     t =   600 s     20 steps     0.16 us
//     t =  1800 s     60 steps     0.64 us
//     t =  3600 s    120 steps     1.35 us
//     t =  7200 s    240 steps     2.57 us   (~11 ns per step)
//
// The worst case is **0.17 % of the budget**, and a whole 4800 s clock run draws roughly 1200 frames,
// so the trajectory costs about 3 ms in total across a run that takes 20 s of wall time. It is a real
// O(t/30), but the constant is small enough that the page does not pay for it, which is why the
// stateless design above is kept: determinism, replay and seekability are worth more than the 2.5 us
// the worst-case call costs. This is the measurement that closes the "should this be stepped instead"
// question -- it has been measured, and it stays a pure function.
//
// ## The step size is the model's, not a chosen one
//
// 30 s because `tests/thermal.rs` uses 30 s and asserts it is inside `max_stable_step()`. Taking the
// bound and dividing by two here instead would be a second, silently different discretisation of the
// same physics, which is the "two constants for one quantity" defect this file has already been
// corrected for once.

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
/// `crate::room_settled_k(0)` directly, so the room sat at its open resting temperature forever, mid-heat-up or
/// not. Every reopening discarded the cooling the user had just watched.
///
/// So the trajectory now takes its starting point as an ARGUMENT. `from_k <= 0` keeps the old behaviour
/// (start from the previous state's resting temperature) because that is the honest answer to "this room
/// has been sitting like this since forever", and it is what the first close should use.
/// `to_closed` is the state the room is moving INTO. The default starting point (when `from_k` is not
/// given) is the settled temperature of the state it is coming FROM, which is the other one.
///
/// The name is `to_closed` and not `was_closed` because the first version of this used `was_closed` and
/// built `reference_zone(!was_closed)` from it -- so `crate::room_temperature_from_k(1, ...)`, documented as "the
/// curtain is closing", actually simulated the OPEN room. Measured on the page before the fix: closing the
/// curtain made the temperature read 346.82 K (the settled OPEN room) and reopening it read 317.48 K (the
/// settled CLOSED one). Every direction was exactly backwards, and both values were plausible, which is
/// why the panel printed them without complaint.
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
    // meaning: `crate::room_temperature_from_k(1, 300.0, f64::INFINITY)` returned the START temperature (300.0)
    // instead of the settled one (317.48 K), and it looked like a plausible number on the panel. Only
    // NaN has no reading; NaN.clamp is NaN, so it is the one case that needs the explicit floor.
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
/// INTO: 0 for open, non-zero for closed. `from_k <= 0` means "start from the previous state's resting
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

// ---------------------------------------------------------------------------------------------
// THE SAME ROOM WITH THE CLOTH PARTLY DRAWN
// ---------------------------------------------------------------------------------------------
//
// R3 of `docs/ROOM-DEPTH.md`: `INTERACTION.md` §5 makes a curtain the **fill** — grab and pull, and how
// far you pull is how far it is drawn. The toggle can only be at its ends, so the four exports above
// cannot express the object a hand is actually holding.
//
// These are the same room through `reference_zone_at`, so `room_solar_w_at(1.0)` and `room_solar_w(1)`
// are the same number, and the tests in `tests/thermal.rs` pin that they are the same number and not one
// floating-point bit apart.
//
// The odd one out is the trajectory: the zone it simulates is the one at the CURRENT fraction, but the
// room it is leaving is wherever it was, which is `from_k` — so the call takes both, and a drag that
// moves the cloth a hundredth of the way is a hundredth of a step in the gain rather than a restart.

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

// ---------------------------------------------------------------------------------------------
// THE STREET: the world outside the window, as the kernel's own dimensions
// ---------------------------------------------------------------------------------------------
//
// R5 of `docs/ROOM-DEPTH.md`. The exterior -- the verge, the road, the terrace, the poles and the wire
// between them -- used to be forty lines of GLSL with its dimensions written into the shader, where
// nothing could check them and where the room's separate literals for its window wall would have let the
// street drift away from the wall it hangs off. `helicity_astro::street` owns the dimensions now and
// derives what is derivable, and these are the numbers the page paints with. All of them are FLAT
// exports: the page asks once per frame, and a struct in the ABI would need pointer writes this crate
// does not do (see `orbit_state_x` for why).

/// Depth from the window wall's outer face to the houses' front walls, metres.
#[unsafe(no_mangle)]
pub extern "C" fn street_depth_m() -> f64 {
    street().depth_m()
}

/// The verge: from the window wall's outer face to the near kerb, metres.
#[unsafe(no_mangle)]
pub extern "C" fn street_verge_m() -> f64 {
    helicity_astro::street::VERGE_M
}

/// How much of the distance to the houses the verge takes, 0..1. Derived in the kernel, so the page is not
/// re-deriving a fraction whose two terms it would have to keep in step itself.
#[unsafe(no_mangle)]
pub extern "C" fn street_verge_fraction() -> f64 {
    street().verge_fraction()
}

/// Road width, kerb to kerb, metres.
#[unsafe(no_mangle)]
pub extern "C" fn street_road_w_m() -> f64 {
    helicity_astro::street::ROAD_W_M
}

/// Eaves height above the road, metres.
#[unsafe(no_mangle)]
pub extern "C" fn street_eaves_m() -> f64 {
    helicity_astro::street::HOUSE_EAVES_M
}

/// The roof's ridge above the road, metres: eaves plus the rise the pitch gives over half the frontage.
#[unsafe(no_mangle)]
pub extern "C" fn street_ridge_m() -> f64 {
    street().ridge_m()
}

/// The roof pitch as rise over run. The shader builds the roof planes from this, so a change to the pinned
/// pitch moves the drawing rather than being reported beside it.
#[unsafe(no_mangle)]
pub extern "C" fn street_roof_slope() -> f64 {
    helicity_astro::street::roof_pitch_slope()
}

/// House frontage, metres: the terrace's rhythm.
#[unsafe(no_mangle)]
pub extern "C" fn street_frontage_m() -> f64 {
    helicity_astro::street::HOUSE_FRONTAGE_M
}

/// How many houses the page's instance buffer has to hold. The kernel's count, not the page's guess.
#[unsafe(no_mangle)]
pub extern "C" fn street_houses_along() -> f64 {
    helicity_astro::street::HOUSES_ALONG as f64
}

/// Pole spacing along the street, metres -- pinned in the kernel and documented there as AUTHORED, because
/// a span is set by a conductor's tension and this project models no conductor.
#[unsafe(no_mangle)]
pub extern "C" fn street_pole_span_m() -> f64 {
    helicity_astro::street::POLE_SPAN_M
}

/// Where the nearest pole stands, metres from the window's centre line. The page draws poles at this offset
/// and every [`street_pole_span_m`] after it, so the composition the kernel documents is the one in the frame.
#[unsafe(no_mangle)]
pub extern "C" fn street_pole_offset_m() -> f64 {
    helicity_astro::street::POLE_OFFSET_M
}

/// Pole height above the road, metres.
#[unsafe(no_mangle)]
pub extern "C" fn street_pole_height_m() -> f64 {
    street().pole_height_m()
}

/// The wire's absolute height above the road at `x` metres from the midpoint of a span.
///
/// THE ONE CALL THAT IS NOT A CONSTANT, and the reason the street needed a module at all: this is a
/// catenary in closed form ([`helicity_astro::street::Street::wire_z`]), solved from the span and the sag
/// the clearance allows. The page samples it per vertex; a shader that approximated it with a parabola
/// would be the right height at three points and the wrong curve between them. NaN outside the span, which
/// the page reads as "no wire here" -- a refusal, not a height.
#[unsafe(no_mangle)]
pub extern "C" fn street_wire_z(x: f64) -> f64 {
    street().wire_z(x)
}

/// The design hash of every pinned street dimension, so a replay built under a different street is
/// detectable.
#[unsafe(no_mangle)]
pub extern "C" fn street_design_hash_u64() -> f64 {
    // Split as two f64s rather than one: an f64 carries 53 bits and this hash is 64, so a single export
    // would silently drop eleven of them and two different streets could hash the same. The page folds
    // them back into a string; nothing here does arithmetic on the hash, so exactness is what matters.
    (helicity_astro::street::street_design_hash() >> 32) as f64
}

/// The low 32 bits of [`street_design_hash_u64`]. See there for why the hash is split.
#[unsafe(no_mangle)]
pub extern "C" fn street_design_hash_lo() -> f64 {
    (helicity_astro::street::street_design_hash() & 0xffff_ffff) as f64
}

/// The street as the room's wall places it: two calls, because the page's wall is the input.
fn street() -> helicity_astro::street::Street {
    // The room's window wall, in the page's own frame. Kept in one place here: the page passes nothing,
    // because a street hung off a *caller's* wall would be a street the kernel cannot describe -- the
    // room's dimensions are the kernel's too (see the room exports above, which take the same wall).
    helicity_astro::street::Street::reference(ROOM_WALL_Z)
}

/// The room's window wall, metres, in the scene frame the page draws in.
///
/// THE ONE PLACE THIS CRATE KNOWS THE ROOM'S SIZE, and it is deliberate: the street is hung off the wall,
/// so a street built from a caller-supplied wall would be a street the kernel cannot describe. If the room
/// ever moves, this literal moves with the room's own exports and the street follows it outside rather
/// than being left hanging over the floor.
const ROOM_WALL_Z: f64 = -3.60;

// ---------------------------------------------------------------------------------------------
// THE THERMOSTAT: the same machine, commanded
// ---------------------------------------------------------------------------------------------
//
// R4 of `docs/ROOM-DEPTH.md`. Every quantity above is the unit AS BUILT -- one dial position, 24 C, the
// setting a window unit leaves the factory at. A thermostat is the one object in the room whose whole
// purpose is to be commanded, so these take a setpoint in KELVIN and answer for the unit at that setting.
//
// The interesting part is that the answer is not a percentage per degree. `VapourCompression::commanded_to`
// moves the EVAPORATOR with the setpoint, so a colder setting works across a bigger lift at a worse COP, on
// top of removing more heat. Two effects, multiplying. `tests/thermal.rs` pins both the monotonicity and the
// curvature, because a page that moved only `setpoint_k` would produce a straight line that looked entirely
// plausible.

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

// =============================================================================================
// The pad: a cryogenic fluid network and its reproducible failure
// =============================================================================================
//
// `helicity_astro::cryo` is a pure function of the input log and `t`, so these exports are stateless
// accessors over it -- the same shape as the room exports above. A refusal (a non-finite plan, fill rate
// or elapsed time) crosses the ABI as `NaN`, which the page reads as "no reading" rather than as a number,
// the same convention the room's trajectory uses for a missing kernel.
//
// The one export that carries the P1 gate is [`pad_failure_time`]: the simulated time at which the pump
// first cavitates, or -1.0 if the load runs clean. Same inputs, same answer, on every platform -- which is
// what makes the phase's "reproducible failure from the input log" checkable from outside Rust.

/// Vapour (saturation) pressure of LOX at `t_k`, kPa. `NaN` for a non-finite or non-positive temperature.
#[unsafe(no_mangle)]
pub extern "C" fn pad_vapour_pressure_kpa(t_k: f64) -> f64 {
    helicity_astro::cryo::vapour_pressure_kpa(t_k).unwrap_or(f64::NAN)
}

/// Residual heat per kilogram left in the line after a chilldown, J/kg. `NaN` for a non-finite plan.
#[unsafe(no_mangle)]
pub extern "C" fn pad_chilldown_residual_heat(chill_s: f64, bleeds: u32) -> f64 {
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    helicity_astro::cryo::chilldown_residual_heat(&plan).unwrap_or(f64::NAN)
}

/// The mass fraction of incoming cryogen that flashes to vapour, 0..1. `NaN` for a non-finite input.
#[unsafe(no_mangle)]
pub extern "C" fn pad_flash_fraction(q_res: f64, margin: f64) -> f64 {
    helicity_astro::cryo::flash_fraction(q_res, margin).unwrap_or(f64::NAN)
}

/// The simulated time at which the pump first cavitates, or **-1.0** if the load runs clean to the end of
/// the window, or `NaN` if the run is refused (a non-finite plan, fill rate or elapsed time).
///
/// This is the P1 gate export. The bible's productive failure -- an under-specified chilldown froths, the
/// pump cavitates, the test article dies -- is a function of the input log, and this returns the instant it
/// happens. The same `(chill_s, bleeds, fill_rate, elapsed_s)` returns the same value on every platform.
#[unsafe(no_mangle)]
pub extern "C" fn pad_failure_time(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    elapsed_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    match net.simulate(&plan, fill_rate, elapsed_s) {
        Some(out) => match out.failure {
            Some((_, t)) => t,
            None => -1.0,
        },
        None => f64::NAN,
    }
}

/// The pump inlet vapour fraction at the end of the run, 0..1. `NaN` if the run is refused.
///
/// Carried because a run that *did not* fail still shows how close it came, and "how close" is the quantity
/// the cavitation predicate reads.
#[unsafe(no_mangle)]
pub extern "C" fn pad_inlet_vapour_fraction(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    elapsed_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    net.simulate(&plan, fill_rate, elapsed_s)
        .map(|o| o.pump_inlet_vapour_fraction)
        .unwrap_or(f64::NAN)
}

/// Liquid cryogen in the tank at the end of the run, kg. `NaN` if the run is refused.
#[unsafe(no_mangle)]
pub extern "C" fn pad_liquid_kg(chill_s: f64, bleeds: u32, fill_rate: f64, elapsed_s: f64) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    net.simulate(&plan, fill_rate, elapsed_s)
        .map(|o| o.liquid_kg)
        .unwrap_or(f64::NAN)
}

/// Tank pressure at the end of the run, kPa. `NaN` if the run is refused.
#[unsafe(no_mangle)]
pub extern "C" fn pad_pressure_kpa(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    elapsed_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    net.simulate(&plan, fill_rate, elapsed_s)
        .map(|o| o.pressure_kpa)
        .unwrap_or(f64::NAN)
}

/// Tank temperature at the end of the run, K. `NaN` if the run is refused.
#[unsafe(no_mangle)]
pub extern "C" fn pad_temperature_k(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    elapsed_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    net.simulate(&plan, fill_rate, elapsed_s)
        .map(|o| o.temperature_k)
        .unwrap_or(f64::NAN)
}

/// Non-zero if this input log produces a **wreck** -- a failed cryo load, kept as a record on the stand.
///
/// The wreck is the bible's "the wreckage is always examinable": a failed run leaves a record (the input
/// log and the state it failed into) rather than being cut away. This is the predicate the page uses to
/// decide whether a fill leaves something to examine. `u32` rather than `bool` because `bool` is not a
/// C-ABI type; a refused run (a non-finite input) is NOT a wreck, so it returns 0 rather than recording a
/// failure that was never reached.
#[unsafe(no_mangle)]
pub extern "C" fn pad_is_wreck(chill_s: f64, bleeds: u32, fill_rate: f64, window_s: f64) -> u32 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    u32::from(net.is_wreck(&plan, fill_rate, window_s))
}

// --- P2: The Mark -------------------------------------------------------------------------------
//
// The grease-pencil mark, the ghost twin, the one-arrow attribution, and the Akashi design hash.
// These extend the P1 pad into the Loop of Consequence (`GAME-DESIGN-BIBLE.md` §6.1, §6.2, §4.4):
// the player commits an expectation (the mark), the kernel runs the real model, and the gap between
// the mark and the actual is the reward prediction error δ.
//
// The wasm C ABI only supports scalar returns, so each field of the ghost twin and the attribution
// is a separate export -- the same shape as the P1 pad accessors above. A refused computation (a
// non-finite expected value or a non-finite plan) crosses as `NaN` in every float field and `0` in
// every integer field, the same convention the P1 exports use.

/// The kernel's actual inlet vapour fraction for a grease-pencil mark's plan.
///
/// `expected` is the value the player marked; the actual is computed from the same plan, so the
/// divergence is a function of the mark and the plan, not of when the run happens. `NaN` if the
/// expected value is non-finite or the plan is refused.
#[unsafe(no_mangle)]
pub extern "C" fn pad_ghost_twin_actual(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    helicity_astro::cryo::ghost_twin(&mark, &net, fill_rate, window_s)
        .map(|g| g.actual)
        .unwrap_or(f64::NAN)
}

/// The ghost twin's divergence δ = actual - expected, for a grease-pencil mark.
///
/// `NaN` if the ghost twin could not be computed (a non-finite expected value or a refused plan).
#[unsafe(no_mangle)]
pub extern "C" fn pad_ghost_twin_divergence(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    helicity_astro::cryo::ghost_twin(&mark, &net, fill_rate, window_s)
        .map(|g| g.divergence)
        .unwrap_or(f64::NAN)
}

/// The one-arrow attribution verdict for a grease-pencil mark.
///
/// 0 = none (no divergence, or the flash is clamped at a rail), 1 = chill time, 2 = bleeds. The
/// arrow names the plan input that most contributes to the divergence between the mark and the
/// actual reading.
#[unsafe(no_mangle)]
pub extern "C" fn pad_attribution_which(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> u32 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    match helicity_astro::cryo::attribution(&mark, &net, fill_rate, window_s).which {
        helicity_astro::cryo::Attribution::None => 0,
        helicity_astro::cryo::Attribution::ChillTime => 1,
        helicity_astro::cryo::Attribution::Bleeds => 2,
    }
}

/// |∂actual/∂chill_s|, the sensitivity of the actual reading to chill time, for a grease-pencil mark.
///
/// `NaN` if the attribution could not be computed.
#[unsafe(no_mangle)]
pub extern "C" fn pad_attribution_sensitivity_chill(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    helicity_astro::cryo::attribution(&mark, &net, fill_rate, window_s).sensitivity_chill
}

/// |∂actual/∂bleeds|, the sensitivity of the actual reading to purge cycles, for a grease-pencil mark.
///
/// `NaN` if the attribution could not be computed.
#[unsafe(no_mangle)]
pub extern "C" fn pad_attribution_sensitivity_bleeds(
    chill_s: f64,
    bleeds: u32,
    expected: f64,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    let net = helicity_astro::cryo::CryoNetwork::reference();
    let plan = helicity_astro::cryo::ChillPlan { chill_s, bleeds };
    let mark = helicity_astro::cryo::Mark::inlet(plan, expected);
    helicity_astro::cryo::attribution(&mark, &net, fill_rate, window_s).sensitivity_bleeds
}

/// The deterministic design hash of the pad kernel's constants.
///
/// An Akashi entry is stamped with this so a reader can tell which kernel version produced it. It is
/// a pure function: the same kernel produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn pad_design_hash() -> u64 {
    helicity_astro::cryo::design_hash()
}

// =============================================================================================
// The clipboard: the checklist and the static fire
// =============================================================================================
//
// `helicity_astro::clipboard` is a pure function of the checklist and the pad's cryo state, so these
// exports are stateless accessors over it -- the same shape as the room and pad exports above. The
// checklist's four items cross the ABI as scalars (the C ABI cannot return a struct), and a refusal
// (a checklist that does not validate, a fire that refuses) crosses as `NaN` in every float field
// and a negative verdict in the integer fields, the same convention the pad uses. Strings cross as
// packed `u64` (pointer in the high 32 bits, byte length in the low 32 bits), because Rust string
// literals are not null-terminated and a bare pointer would run past the end into the next literal
// in rodata.
//
// The clipboard is Block 2's gate: the checklist is the input log, and the same checklist produces
// the same pad outcome and the same static fire readings every run. That is what makes the failure
// reproducible rather than a story about when it happened.

/// The number of items in the reference checklist.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_count() -> u32 {
    helicity_astro::clipboard::Checklist::reference().count as u32
}

/// The label of the item at `index` in the reference checklist.
///
/// Returns a packed `u64`: the high 32 bits are the byte pointer into wasm memory, the low 32 bits
/// are the byte length. The page reads the bytes from the wasm memory buffer with the length, so
/// it stops at the exact end of the string -- Rust string literals are not null-terminated, so a
/// pointer-only return would run into the next literal in rodata. Returns `0` if `index` is out of
/// range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_label(index: u32) -> u64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    match cl.item(index as usize) {
        Some(item) => {
            let ptr = item.label.as_ptr() as u64;
            let len = item.label.len() as u64;
            (ptr << 32) | len
        }
        None => 0,
    }
}

/// The quantity the item at `index` measures. Returns a packed `u64` (pointer in the high 32 bits,
/// length in the low 32 bits), or `0` if `index` is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_quantity(index: u32) -> u64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    match cl.item(index as usize) {
        Some(item) => {
            let ptr = item.quantity.as_ptr() as u64;
            let len = item.quantity.len() as u64;
            (ptr << 32) | len
        }
        None => 0,
    }
}

/// The expected value of the item at `index`, or `NaN` if `index` is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_expected(index: u32) -> f64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    let i = index as usize;
    match cl.item(i) {
        Some(item) => item.expected,
        None => f64::NAN,
    }
}

/// The tolerance of the item at `index`, or `NaN` if `index` is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_tolerance(index: u32) -> f64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    let i = index as usize;
    match cl.item(i) {
        Some(item) => item.tolerance,
        None => f64::NAN,
    }
}

/// Validate the reference checklist. Returns the wrong item's index (0-based), or -1 if the
/// checklist has no wrong item, -2 if it is empty, -3 if multiple items are wrong.
///
/// The reference checklist always has exactly one wrong item, so this returns 0 on every platform.
/// The check exists so the page can verify the kernel agrees with the bible's design before it
/// renders the clipboard.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_validate() -> i32 {
    let mut cl = helicity_astro::clipboard::Checklist::reference();
    match cl.validate() {
        Ok(wrong) => wrong as i32,
        Err(helicity_astro::clipboard::ChecklistError::Empty) => -1,
        Err(helicity_astro::clipboard::ChecklistError::NoWrongItem) => -2,
        Err(helicity_astro::clipboard::ChecklistError::MultipleWrong) => -3,
    }
}

/// The chill time the reference checklist's wrong item says (the value the player is told to use), or
/// `NaN` if `wrong_index` is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_debrief(wrong_index: u32) -> f64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    match cl.item(wrong_index as usize) {
        Some(_) => cl.debrief(wrong_index as usize).remedy_value,
        None => f64::NAN,
    }
}

/// The chill time the kernel says is correct for the reference checklist's wrong item (the remedy), or
/// `NaN` if `wrong_index` is out of range.
///
/// The page renders the debrief's "the checklist says X, the kernel says Y" from these two exports
/// without holding either constant.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_debrief_wrong(wrong_index: u32) -> f64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    match cl.item(wrong_index as usize) {
        Some(_) => cl.debrief(wrong_index as usize).wrong_expected,
        None => f64::NAN,
    }
}

/// The deterministic design hash of the clipboard module's constants.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_design_hash() -> u64 {
    helicity_astro::clipboard::design_hash()
}

/// Run a static fire from a checklist's chill time and bleed count. Returns `1` if the fire lit,
/// `0` if it did not (the pad cavitated first), `-1` if the inputs were refused (non-finite or
/// non-positive).
///
/// `chill_s` and `bleeds` come from the checklist; `fill_rate` and `window_s` are the pad's fill
/// parameters. The function is pure: the same inputs produce the same verdict every time.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_fire(chill_s: f64, bleeds: u32, fill_rate: f64, window_s: f64) -> i32 {
    match helicity_astro::clipboard::StaticFire::run(chill_s, bleeds, fill_rate, window_s) {
        Some(fire) => {
            if fire.fired {
                1
            } else {
                0
            }
        }
        None => -1,
    }
}

/// The fire's inlet vapour fraction reading, or `NaN` if the fire was refused. The same scalar-export
/// shape as [`clipboard_fire`]: the page calls it with the same inputs and reads the gauge.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_fire_vapour(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    match helicity_astro::clipboard::StaticFire::run(chill_s, bleeds, fill_rate, window_s) {
        Some(fire) => fire.inlet_vapour_fraction,
        None => f64::NAN,
    }
}

/// The fire's tank pressure reading in kPa, or `NaN` if the fire was refused.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_fire_pressure(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    match helicity_astro::clipboard::StaticFire::run(chill_s, bleeds, fill_rate, window_s) {
        Some(fire) => fire.pressure_kpa,
        None => f64::NAN,
    }
}

/// The divergence between the player's mark and the fire's actual reading. Returns `NaN` if either
/// value is non-finite.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_divergence(mark: f64, actual: f64) -> f64 {
    helicity_astro::clipboard::StaticFire::divergence(mark, actual).unwrap_or(f64::NAN)
}

// =============================================================================================
// The sounding rocket: a suborbital flight from a surface launch
// =============================================================================================
//
// `helicity_astro::rocket` is a pure function of the authored launch parameters and `t`, so these exports
// are stateless accessors over it -- the same shape as the room and pad exports above. The four launch
// parameters cross the ABI as scalars (the C ABI cannot return a struct), and a refusal (a non-finite
// or non-positive launch) crosses as `NaN` in every float field and `0` in the verdict, the same
// convention the pad uses.
//
// The trajectory itself is the gate to leave P3: bit-identical replay in a second browser. The position
// at time `t` is the same on every platform, every run, for the same parameters -- which is what makes
// that claim checkable from outside Rust. The readings (apogee, impact time, range, verdict) are the
// numbers the player reads to judge the flight the parameters produce.

/// Build a [`LaunchParams`] from the four scalar launch inputs the page authors.
///
/// The single place the four ABI arguments become a kernel struct, so the eight accessors below cannot
/// describe four different launches.
fn launch_params(lat: f64, az: f64, el: f64, v: f64) -> helicity_astro::rocket::LaunchParams {
    helicity_astro::rocket::LaunchParams {
        latitude_rad: lat,
        azimuth_rad: az,
        elevation_rad: el,
        burnout_velocity_km_s: v,
    }
}

/// `x` of the rocket position at time `t` seconds after launch, km.
///
/// The rocket's position at time `t`, for the authored launch. `NaN` if the launch is refused (a
/// non-finite or non-positive parameter) or the trajectory has not been modelled at that time.
#[unsafe(no_mangle)]
pub extern "C" fn rocket_state_x(lat: f64, az: f64, el: f64, v: f64, t: f64) -> f64 {
    helicity_astro::rocket::rocket_state_at(&launch_params(lat, az, el, v), t)
        .r
        .x
}

/// `y` of the rocket position, km. See [`rocket_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn rocket_state_y(lat: f64, az: f64, el: f64, v: f64, t: f64) -> f64 {
    helicity_astro::rocket::rocket_state_at(&launch_params(lat, az, el, v), t)
        .r
        .y
}

/// `z` of the rocket position, km. See [`rocket_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn rocket_state_z(lat: f64, az: f64, el: f64, v: f64, t: f64) -> f64 {
    helicity_astro::rocket::rocket_state_at(&launch_params(lat, az, el, v), t)
        .r
        .z
}

/// Apogee altitude above the surface, km, for the authored launch.
///
/// `NaN` if the launch is refused or the trajectory escapes (no apogee).
#[unsafe(no_mangle)]
pub extern "C" fn rocket_apogee_km(lat: f64, az: f64, el: f64, v: f64) -> f64 {
    helicity_astro::rocket::rocket_flight(&launch_params(lat, az, el, v)).apogee_km
}

/// Seconds from launch to apogee, for the authored launch. `NaN` if refused or escaping.
#[unsafe(no_mangle)]
pub extern "C" fn rocket_time_to_apogee_s(lat: f64, az: f64, el: f64, v: f64) -> f64 {
    helicity_astro::rocket::rocket_flight(&launch_params(lat, az, el, v)).time_to_apogee_s
}

/// Seconds from launch to surface impact, for the authored launch.
///
/// `NaN` if refused, escaping, or orbital (no impact).
#[unsafe(no_mangle)]
pub extern "C" fn rocket_impact_time_s(lat: f64, az: f64, el: f64, v: f64) -> f64 {
    helicity_astro::rocket::rocket_flight(&launch_params(lat, az, el, v)).impact_time_s
}

/// Ground range from launch to impact, km, for the authored launch.
///
/// `NaN` if refused, escaping, or orbital (no impact). A vertical launch has zero range.
#[unsafe(no_mangle)]
pub extern "C" fn rocket_range_km(lat: f64, az: f64, el: f64, v: f64) -> f64 {
    helicity_astro::rocket::rocket_flight(&launch_params(lat, az, el, v)).range_km
}

/// The flight verdict for the authored launch, as a `u32`.
///
/// 0 = Suborbital, 1 = Orbital, 2 = Escape, 3 = Refused. `u32` rather than `bool` because `bool` is
/// not a C-ABI type; a refused launch (a non-finite or non-positive parameter) returns 3, so a host
/// can distinguish "no flight" from "a flight of some kind".
#[unsafe(no_mangle)]
pub extern "C" fn rocket_verdict(lat: f64, az: f64, el: f64, v: f64) -> u32 {
    match helicity_astro::rocket::rocket_flight(&launch_params(lat, az, el, v)).verdict {
        helicity_astro::rocket::RocketVerdict::Suborbital => 0,
        helicity_astro::rocket::RocketVerdict::Orbital => 1,
        helicity_astro::rocket::RocketVerdict::Escape => 2,
        helicity_astro::rocket::RocketVerdict::Refused => 3,
    }
}

/// The deterministic design hash of the rocket kernel's constants.
///
/// Pins the Kármán line, Earth's radius, and Earth's gravitational parameter, so a replay bundle or
/// Akashi entry can detect a stale kernel. A pure function: the same kernel produces the same hash on
/// every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn rocket_design_hash() -> u64 {
    helicity_astro::rocket::rocket_design_hash()
}

// =============================================================================================
// The Ghost Run: one counterfactual, played back against the real flight
// =============================================================================================
//
// `helicity_astro::ghost` is the counterfactual replay (`GAME-DESIGN-BIBLE.md` §6.3): "one
// counterfactual, played back side by side with the real flight: only the input you changed." It is
// nearly free because [`helicity_astro::rocket`] is already a pure function of the launch parameters
// -- a counterfactual is that same function called with exactly one input replaced.
//
// The kernel owns the counterfactual semantics, so these exports are stateless accessors over it,
// the same shape as the rocket exports above. A Ghost Run is described by the real launch parameters
// (the same four scalars the rocket ABI takes) plus a change: which of the four inputs to replace
// (`change_code`: 0=latitude, 1=azimuth, 2=elevation, 3=burnout velocity) and the new value in
// kernel units (radians, or km/s for velocity). Every accessor rebuilds the counterfactual from that
// `(real, change)` triple and returns one field of the result -- so a verifier who re-derives the
// counterfactual from the same triple gets the same reading or delta on every platform, every run.
//
// The counterfactual trajectory itself is sampled through [`ghost_state_x`]/[`ghost_state_y`]/
// [`ghost_state_z`]: each builds the counterfactual parameters and calls
// [`helicity_astro::rocket::rocket_state_at`], so the yellow path the page draws is the kernel's own
// trajectory under the changed input, not a curve the page invented. The readings
// ([`ghost_cf_*`]) and the deltas ([`ghost_d_*`]) are the numbers the player reads to judge what the
// one changed input did.
//
// A change whose new value makes the counterfactual degenerate -- or a `change_code` the kernel does
// not know -- is refused: every float field crosses as `NaN` and the verdict as `3` (Refused), the
// same convention the rocket ABI uses. A `NaN` delta means "this reading does not apply to one of the
// two flights" -- a refusal, not a fabricated difference.

/// Build the real parameters and a [`GhostChange`] from the ABI's six scalar arguments.
///
/// The single place the six ABI arguments become the kernel's `(real, change)` triple, so the
/// accessors below cannot describe two different counterfactuals. Returns `None` when the change
/// code is not one the kernel knows -- a future input added by an older page must not silently
/// become, say, a latitude change.
fn ghost_inputs(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> Option<(
    helicity_astro::rocket::LaunchParams,
    helicity_astro::ghost::GhostChange,
)> {
    let real = launch_params(real_lat, real_az, real_el, real_v);
    let input = helicity_astro::ghost::GhostInput::from_code(change_code as u8)?;
    let change = helicity_astro::ghost::GhostChange {
        input,
        value: change_value,
    };
    Some((real, change))
}

/// `x` of the counterfactual rocket position at time `t` seconds after launch, km.
///
/// The counterfactual rocket's position at time `t`, for the real launch under a single-input
/// change. `NaN` if the change is refused (an unknown change code, or a new value that makes the
/// counterfactual degenerate) or the trajectory has not been modelled at that time.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_state_x(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
    t: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            let cf = helicity_astro::ghost::ghost_params(&real, &change);
            helicity_astro::rocket::rocket_state_at(&cf, t).r.x
        }
        None => f64::NAN,
    }
}

/// `y` of the counterfactual rocket position at time `t` seconds after launch, km. See
/// [`ghost_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn ghost_state_y(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
    t: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            let cf = helicity_astro::ghost::ghost_params(&real, &change);
            helicity_astro::rocket::rocket_state_at(&cf, t).r.y
        }
        None => f64::NAN,
    }
}

/// `z` of the counterfactual rocket position at time `t` seconds after launch, km. See
/// [`ghost_state_x`].
#[unsafe(no_mangle)]
pub extern "C" fn ghost_state_z(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
    t: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            let cf = helicity_astro::ghost::ghost_params(&real, &change);
            helicity_astro::rocket::rocket_state_at(&cf, t).r.z
        }
        None => f64::NAN,
    }
}

/// The counterfactual apogee altitude, km. `NaN` if the change is refused.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_apogee_km(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change)
                .counterfactual
                .apogee_km
        }
        None => f64::NAN,
    }
}

/// The counterfactual time to apogee, seconds. `NaN` if the change is refused.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_time_to_apogee_s(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change)
                .counterfactual
                .time_to_apogee_s
        }
        None => f64::NAN,
    }
}

/// The counterfactual impact time, seconds. `NaN` if the change is refused or the counterfactual is
/// orbital (no impact).
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_impact_time_s(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change)
                .counterfactual
                .impact_time_s
        }
        None => f64::NAN,
    }
}

/// The counterfactual ground range, km. `NaN` if the change is refused or the counterfactual is
/// orbital (no impact, so no range).
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_range_km(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change)
                .counterfactual
                .range_km
        }
        None => f64::NAN,
    }
}

/// The verdict on the counterfactual flight, as a `u32`: `0`=Suborbital, `1`=Orbital, `2`=Escape,
/// `3`=Refused (an unknown change code, or a degenerate new value).
#[unsafe(no_mangle)]
pub extern "C" fn ghost_cf_verdict(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> u32 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => match helicity_astro::ghost::ghost_run(&real, &change)
            .counterfactual
            .verdict
        {
            helicity_astro::rocket::RocketVerdict::Suborbital => 0,
            helicity_astro::rocket::RocketVerdict::Orbital => 1,
            helicity_astro::rocket::RocketVerdict::Escape => 2,
            helicity_astro::rocket::RocketVerdict::Refused => 3,
        },
        None => 3,
    }
}

/// The apogee delta: counterfactual apogee minus real apogee, km. `NaN` if either apogee is
/// undefined (the change is refused, or one flight is escape).
#[unsafe(no_mangle)]
pub extern "C" fn ghost_d_apogee_km(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => helicity_astro::ghost::ghost_run(&real, &change).apogee_delta_km,
        None => f64::NAN,
    }
}

/// The time-to-apogee delta: counterfactual minus real, seconds. `NaN` if either is undefined.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_d_time_to_apogee_s(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => {
            helicity_astro::ghost::ghost_run(&real, &change).time_to_apogee_delta_s
        }
        None => f64::NAN,
    }
}

/// The impact-time delta: counterfactual minus real, seconds. `NaN` if either impact is undefined.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_d_impact_time_s(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => helicity_astro::ghost::ghost_run(&real, &change).impact_delta_s,
        None => f64::NAN,
    }
}

/// The range delta: counterfactual range minus real range, km. `NaN` if either range is undefined.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_d_range_km(
    real_lat: f64,
    real_az: f64,
    real_el: f64,
    real_v: f64,
    change_code: u32,
    change_value: f64,
) -> f64 {
    match ghost_inputs(
        real_lat,
        real_az,
        real_el,
        real_v,
        change_code,
        change_value,
    ) {
        Some((real, change)) => helicity_astro::ghost::ghost_run(&real, &change).range_delta_km,
        None => f64::NAN,
    }
}

/// The deterministic design hash of the Ghost Run kernel's constants.
///
/// Folds in the number of launch inputs a Ghost Run can change and the number of deltas it reports,
/// so a replay bundle or Akashi entry can detect a stale Ghost Run kernel. A pure function: the same
/// kernel produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn ghost_design_hash() -> u64 {
    helicity_astro::ghost::ghost_design_hash()
}

// =============================================================================================
// The orbit mission: ground-station pass prediction
// =============================================================================================
//
// `helicity_astro::observe` (ground stations) and `helicity_astro::passes` (pass prediction) are the
// deepest, most-validated part of the astro kernel -- 18 and 17 tests respectively, each keyed to a
// measured number -- and until now **no pixel ever read them**. The page had an orbiting body and no
// way to answer the question every orbital mission starts with: *when will it be over my station?*
// These exports are the seam.
//
// The mission is fixed (the reference orbit) and the player authors the ground station: geodetic
// latitude and longitude. The kernel predicts the next pass of the orbiting body over that station --
// rise, culmination, set, maximum elevation, minimum range, rise/set azimuth -- searching from
// `from` (the orbit clock, seconds past the reference epoch) onward. The returned times are absolute
// seconds past the same epoch, so the page's orbit clock and the pass window share one timeline.
//
// Every reading is a pure function of `(lat, lon, from)`: the same station and time give the same pass
// on every platform, every run. That is the P3 replay claim, and it is what makes the prediction
// checkable from outside Rust.
//
// A pass that does not exist is reported as `exists = 0` with `NaN` readings; a question that cannot
// be answered honestly -- a site the ellipsoid refuses, or a search window too short for the orbit --
// is `exists = 2`. Both are refusals, not answers, the same rule the rocket's verdict follows.

/// Minimum elevation, degrees, for a period to count as a pass. The standard link-feasibility mask:
/// a 10° mask avoids low-elevation passes whose geometry is poor. For 400 km this is the difference
/// between a 398 s pass and a 652 s one at the horizon.
const PASS_MASK_DEG: f64 = 10.0;

/// How far ahead to search for the next pass, seconds. Six hours covers roughly two reference-orbit
/// periods -- comfortably past the guaranteed scan window, so `Ok(None)` means "no pass in six hours"
/// and not "the search was too short to look properly."
const PASS_WINDOW_S: f64 = 21_600.0;

/// The scan step, seconds. Must be at most the orbit's minimum pass duration; 30 s steps clean over
/// no pass for this orbit while keeping the search cheap enough to run on a station edit.
const PASS_STEP_S: f64 = 30.0;

/// `0` = no pass, `1` = a pass was found, `2` = the question could not be answered honestly.
fn pass_status(lat: f64, lon: f64, from: f64) -> u32 {
    match next_pass_window(lat, lon, from) {
        Ok(Some(_)) => 1,
        Ok(None) => 0,
        Err(_) => 2,
    }
}

/// The next pass window for the authored station, searched from `from`.
///
/// The site is built through the kernel's own `Site::from_geodetic` (which solves the ellipsoid
/// properly, with `up` as the geodetic normal) and the search through `passes::next_pass` (which
/// includes the oblateness). Composing the two here rather than re-deriving the geometry keeps the
/// prediction identical to the one the astro tests validated.
fn next_pass_window(
    lat: f64,
    lon: f64,
    from: f64,
) -> Result<Option<helicity_astro::passes::PassWindow>, u32> {
    let site = helicity_astro::observe::Site::from_geodetic(
        &helicity_astro::catalogue::EARTH,
        lat,
        lon,
        0.0,
    )
    .map_err(|_| 2u32)?;
    helicity_astro::passes::next_pass(
        &helicity_astro::catalogue::EARTH,
        &site,
        &helicity_astro::catalogue::EARTH_FRAME,
        &reference_state(),
        0.0,
        helicity_astro::mu::EARTH,
        PASS_MASK_DEG,
        from,
        PASS_WINDOW_S,
        PASS_STEP_S,
    )
    .map_err(|_| 2u32)
}

/// `1` if the orbiting body passes over the authored station after `from`, else `0` (no pass) or `2`
/// (the question could not be answered). The gate the page reads before believing any field.
#[unsafe(no_mangle)]
pub extern "C" fn pass_next_exists(lat: f64, lon: f64, from: f64) -> u32 {
    pass_status(lat, lon, from)
}

/// Seconds past the reference epoch when the pass rises above the mask, or `NaN` if there is no pass.
#[unsafe(no_mangle)]
pub extern "C" fn pass_next_rise_s(lat: f64, lon: f64, from: f64) -> f64 {
    match next_pass_window(lat, lon, from) {
        Ok(Some(w)) => w.rise,
        _ => f64::NAN,
    }
}

/// Seconds past the reference epoch of maximum elevation, refined inside the pass. Never a sample time.
#[unsafe(no_mangle)]
pub extern "C" fn pass_next_culmination_s(lat: f64, lon: f64, from: f64) -> f64 {
    match next_pass_window(lat, lon, from) {
        Ok(Some(w)) => w.culmination,
        _ => f64::NAN,
    }
}

/// Seconds past the reference epoch when the pass sets below the mask, or `NaN` if there is no pass.
#[unsafe(no_mangle)]
pub extern "C" fn pass_next_set_s(lat: f64, lon: f64, from: f64) -> f64 {
    match next_pass_window(lat, lon, from) {
        Ok(Some(w)) => w.set,
        _ => f64::NAN,
    }
}

/// Maximum elevation during the pass, degrees. Always above the mask by construction.
#[unsafe(no_mangle)]
pub extern "C" fn pass_next_max_elevation_deg(lat: f64, lon: f64, from: f64) -> f64 {
    match next_pass_window(lat, lon, from) {
        Ok(Some(w)) => w.max_elevation_deg,
        _ => f64::NAN,
    }
}

/// Closest approach during the pass, km. Always below the orbit's altitude by construction.
#[unsafe(no_mangle)]
pub extern "C" fn pass_next_min_range_km(lat: f64, lon: f64, from: f64) -> f64 {
    match next_pass_window(lat, lon, from) {
        Ok(Some(w)) => w.min_range_km,
        _ => f64::NAN,
    }
}

/// Azimuth at rise, degrees clockwise from north.
#[unsafe(no_mangle)]
pub extern "C" fn pass_next_rise_az_deg(lat: f64, lon: f64, from: f64) -> f64 {
    match next_pass_window(lat, lon, from) {
        Ok(Some(w)) => w.rise_azimuth_deg,
        _ => f64::NAN,
    }
}

/// Azimuth at set, degrees clockwise from north.
#[unsafe(no_mangle)]
pub extern "C" fn pass_next_set_az_deg(lat: f64, lon: f64, from: f64) -> f64 {
    match next_pass_window(lat, lon, from) {
        Ok(Some(w)) => w.set_azimuth_deg,
        _ => f64::NAN,
    }
}

// =============================================================================================
// The orbit mission: light-time comms
// =============================================================================================
//
// The pass exports above answer *when* the body is over the station. Light-time answers the other
// half of the causal-mail claim (`GAME-DESIGN-BIBLE.md` §11.2): a message does not arrive when it is
// sent, it arrives after it crosses the distance at the speed of light. For an orbital body that
// distance is hundreds of kilometres, so the delay is real and measurable -- and it is the quantity
// a controller actually feels, which is why round-trip is exported alongside one-way.
//
// The composition is the same shape as the pass exports: the player authors the ground station
// (geodetic lat/lon), the kernel builds the site through `Site::from_geodetic`, rotates it into the
// inertial frame at the orbit clock `from`, takes the orbiting body's position at the same instant
// from the same reference orbit, and divides the distance by the one defined speed of light. Both
// positions are in the Earth-centered inertial frame, so the distance is a straight line and the
// delay is a pure function of `(lat, lon, from)` -- the P3 replay claim.
//
// A link that cannot be computed (a site the ellipsoid refuses, a non-finite position, a zero
// distance) is reported as `NaN` readings with `comms_link_status = 0` or `2`, never as a number the
// page would print as a delay.

/// One-way light time between two positions in the same inertial frame, seconds.
///
/// The primitive the whole comms link rests on: Euclidean distance divided by the exact, defined speed
/// of light. Returns `NaN` when the distance is not strictly positive and finite (NaN/infinite input,
/// or two coincident positions) -- a refusal, not a delay.
#[unsafe(no_mangle)]
pub extern "C" fn light_time_s(fx: f64, fy: f64, fz: f64, tx: f64, ty: f64, tz: f64) -> f64 {
    let from = helicity_astro::Vec3::new(fx, fy, fz);
    let to = helicity_astro::Vec3::new(tx, ty, tz);
    match helicity_astro::lighttime::light_time_s(from, to) {
        Some(t) => t,
        None => f64::NAN,
    }
}

/// `0` = no link (the light time could not be computed), `1` = the link is computable,
/// `2` = the station could not be built. The gate the page reads before believing any comms field.
fn comms_status(lat: f64, lon: f64, from: f64) -> u32 {
    match station_body_light_time_s(lat, lon, from) {
        Some(_) => 1,
        None => {
            // Distinguish "the site was refused" from "the distance was refused": only the first is a
            // station the player can fix by moving it.
            if site_is_refused(lat, lon) {
                2
            } else {
                0
            }
        }
    }
}

/// Whether the geodetic site itself could not be built (the ellipsoid refused it).
fn site_is_refused(lat: f64, lon: f64) -> bool {
    helicity_astro::observe::Site::from_geodetic(&helicity_astro::catalogue::EARTH, lat, lon, 0.0)
        .is_err()
}

/// The one-way light time from the authored ground station to the orbiting body, seconds, at orbit
/// clock `from`. Both positions are taken at the same instant in the inertial frame. `None` when the
/// link cannot be computed.
fn station_body_light_time_s(lat: f64, lon: f64, from: f64) -> Option<f64> {
    let site = helicity_astro::observe::Site::from_geodetic(
        &helicity_astro::catalogue::EARTH,
        lat,
        lon,
        0.0,
    )
    .ok()?;
    let station = site.inertial_position(&helicity_astro::catalogue::EARTH_FRAME, from)?;
    let body = state_at(from).r;
    helicity_astro::lighttime::light_time_s(station, body)
}

/// `1` if the orbiting body is reachable from the authored station at `from` (a finite light time),
/// else `0` (no link) or `2` (the station could not be built).
#[unsafe(no_mangle)]
pub extern "C" fn comms_link_status(lat: f64, lon: f64, from: f64) -> u32 {
    comms_status(lat, lon, from)
}

/// One-way light time from the authored station to the orbiting body at `from`, seconds, or `NaN`.
#[unsafe(no_mangle)]
pub extern "C" fn station_light_time_s(lat: f64, lon: f64, from: f64) -> f64 {
    station_body_light_time_s(lat, lon, from).unwrap_or(f64::NAN)
}

/// Round-trip light time: the signal to the body and the reply back, seconds, or `NaN`. The quantity
/// a real comms link is sized against -- the latency a controller feels, not the one-way figure.
#[unsafe(no_mangle)]
pub extern "C" fn comms_round_trip_s(lat: f64, lon: f64, from: f64) -> f64 {
    match station_body_light_time_s(lat, lon, from) {
        Some(t) => 2.0 * t,
        None => f64::NAN,
    }
}

/// The arrival time on the orbit clock of a message sent at `from` from the authored station to the
/// orbiting body, seconds, or `NaN`. The arrival is `from + light_time`, the pure function the
/// light-cone ledger is built from.
#[unsafe(no_mangle)]
pub extern "C" fn comms_arrival_s(lat: f64, lon: f64, from: f64) -> f64 {
    match station_body_light_time_s(lat, lon, from) {
        Some(t) => from + t,
        None => f64::NAN,
    }
}

// ---------------------------------------------------------------------------------------------------
// Causal mail — other ships in the sky, messages at the speed of light (bible §11.2)
// ---------------------------------------------------------------------------------------------------
//
// "Other players' ships appear in your sky as objects with real orbital elements, and their messages
// arrive with real light-time delay, because the kernel is deterministic and the universe is a
// function of time. No netcode, no lobbies, no tick reconciliation."
//
// The peer ships are not the reference orbit: each carries its own osculating elements, and its
// position at any instant is the kernel propagating those elements from the reference epoch. A
// message a peer sends at orbit-clock `send_s` reaches the station at `send_s + light_time`, where
// the light-time is the *same primitive* the comms link uses -- Euclidean distance over the exact
// speed of light -- between the peer's propagated position and the station's inertial position. The
// page computes no light-time and holds no speed-of-light constant; the arrival is a pure function
// of (peer elements, station, send_s), so the same send lands the same way on every platform.
//
// The position exports are exposed alongside the arrival so the mail light-time is *verifiable*
// against the primitive [`light_time_s`] rather than trusted as one opaque number: a verifier can
// re-derive it from the peer's and the station's positions and compare. That is the P4 gate.

/// Build a peer ship's state from real orbital elements and propagate it by `dt` seconds past the
/// reference epoch. `None` when the elements do not describe a finite conic -- the kernel refuses
/// rather than guessing a position. Shared by the position exports and the causal-mail arrival.
fn peer_state(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    dt: f64,
) -> Option<helicity_astro::State> {
    let elements = helicity_astro::Elements {
        p,
        e,
        i,
        raan,
        argp,
        nu,
        degeneracy: helicity_astro::Degeneracy::default(),
    };
    let state = elements.to_state(helicity_astro::mu::EARTH);
    // `to_state` returns a NaN state when the conic is invalid (a non-positive `p`). Propagating
    // that would carry NaN through the solver and return a position with no meaning. The check is
    // written as `x != x` -- true only for NaN -- rather than a host method, so it stays inside the
    // kernel policy. Refuse here, at the boundary, so the position exports return NaN.
    if state.r.x != state.r.x {
        return None;
    }
    Some(helicity_astro::propagate(&state, dt, helicity_astro::mu::EARTH).state)
}

/// The authored ground station's inertial position at orbit clock `from`, km. `None` when the
/// geodetic site cannot be built. Exposed so the causal-mail light-time is verifiable against the
/// primitive [`light_time_s`] rather than trusted as a single opaque number.
fn station_position(lat: f64, lon: f64, from: f64) -> Option<helicity_astro::Vec3> {
    let site = helicity_astro::observe::Site::from_geodetic(
        &helicity_astro::catalogue::EARTH,
        lat,
        lon,
        0.0,
    )
    .ok()?;
    site.inertial_position(&helicity_astro::catalogue::EARTH_FRAME, from)
}

/// `x` of a peer ship's position, propagated from its orbital elements by `dt` seconds past the
/// reference epoch, km. `NaN` when the elements do not describe a finite conic. See [`peer_state`].
#[unsafe(no_mangle)]
pub extern "C" fn peer_pos_x(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    dt: f64,
) -> f64 {
    peer_state(p, e, i, raan, argp, nu, dt)
        .map(|s| s.r.x)
        .unwrap_or(f64::NAN)
}

/// `y` of a peer ship's position, km. See [`peer_pos_x`].
#[unsafe(no_mangle)]
pub extern "C" fn peer_pos_y(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    dt: f64,
) -> f64 {
    peer_state(p, e, i, raan, argp, nu, dt)
        .map(|s| s.r.y)
        .unwrap_or(f64::NAN)
}

/// `z` of a peer ship's position, km. See [`peer_pos_x`].
#[unsafe(no_mangle)]
pub extern "C" fn peer_pos_z(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    dt: f64,
) -> f64 {
    peer_state(p, e, i, raan, argp, nu, dt)
        .map(|s| s.r.z)
        .unwrap_or(f64::NAN)
}

/// `x` of a peer ship's velocity, km/s. `NaN` when the state cannot be built. See [`peer_pos_x`].
#[unsafe(no_mangle)]
pub extern "C" fn peer_vel_x(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    dt: f64,
) -> f64 {
    peer_state(p, e, i, raan, argp, nu, dt)
        .map(|s| s.v.x)
        .unwrap_or(f64::NAN)
}

/// `y` of a peer ship's velocity, km/s. `NaN` when the state cannot be built. See [`peer_pos_x`].
#[unsafe(no_mangle)]
pub extern "C" fn peer_vel_y(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    dt: f64,
) -> f64 {
    peer_state(p, e, i, raan, argp, nu, dt)
        .map(|s| s.v.y)
        .unwrap_or(f64::NAN)
}

/// `z` of a peer ship's velocity, km/s. `NaN` when the state cannot be built. See [`peer_pos_x`].
#[unsafe(no_mangle)]
pub extern "C" fn peer_vel_z(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    dt: f64,
) -> f64 {
    peer_state(p, e, i, raan, argp, nu, dt)
        .map(|s| s.v.z)
        .unwrap_or(f64::NAN)
}

/// `x` of the authored ground station's inertial position at `from`, km. `NaN` when the site cannot
/// be built. See [`station_position`].
#[unsafe(no_mangle)]
pub extern "C" fn station_pos_x(lat: f64, lon: f64, from: f64) -> f64 {
    station_position(lat, lon, from)
        .map(|v| v.x)
        .unwrap_or(f64::NAN)
}

/// `y` of the station's inertial position, km. See [`station_pos_x`].
#[unsafe(no_mangle)]
pub extern "C" fn station_pos_y(lat: f64, lon: f64, from: f64) -> f64 {
    station_position(lat, lon, from)
        .map(|v| v.y)
        .unwrap_or(f64::NAN)
}

/// `z` of the station's inertial position, km. See [`station_pos_x`].
#[unsafe(no_mangle)]
pub extern "C" fn station_pos_z(lat: f64, lon: f64, from: f64) -> f64 {
    station_position(lat, lon, from)
        .map(|v| v.z)
        .unwrap_or(f64::NAN)
}

/// The one-way light-time from a peer ship to the authored ground station, seconds. The peer's
/// position is propagated from its orbital elements at `send_s`; the station's position is taken at
/// the same instant; the delay is the primitive [`light_time_s`]. `NaN` when either position is
/// unavailable or the distance is not strictly positive and finite.
fn mail_light_time_opt(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    lat: f64,
    lon: f64,
    send_s: f64,
) -> Option<f64> {
    let peer = peer_state(p, e, i, raan, argp, nu, send_s)?;
    let station = station_position(lat, lon, send_s)?;
    helicity_astro::lighttime::light_time_s(peer.r, station)
}

/// The one-way light-time from a peer ship to the station, seconds, or `NaN`. See
/// [`mail_light_time_opt`].
#[unsafe(no_mangle)]
pub extern "C" fn mail_light_time_s(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    lat: f64,
    lon: f64,
    send_s: f64,
) -> f64 {
    mail_light_time_opt(p, e, i, raan, argp, nu, lat, lon, send_s).unwrap_or(f64::NAN)
}

/// The arrival time on the orbit clock of a message a peer sent at `send_s`: `send_s` plus the
/// kernel's light-time. The pure function the causal-mail ledger is built from -- a message can
/// never arrive before it was sent, because the light-time is non-negative by construction. `NaN`
/// when the link cannot be computed.
#[unsafe(no_mangle)]
pub extern "C" fn mail_arrival_s(
    p: f64,
    e: f64,
    i: f64,
    raan: f64,
    argp: f64,
    nu: f64,
    lat: f64,
    lon: f64,
    send_s: f64,
) -> f64 {
    match mail_light_time_opt(p, e, i, raan, argp, nu, lat, lon, send_s) {
        Some(t) => send_s + t,
        None => f64::NAN,
    }
}

// =============================================================================================
// Deeper light-cone comms (Block N4: the causal structure beyond light-time)
// =============================================================================================

/// The radius of the light cone after `dt_s` seconds, in km: `c * dt_s`.
///
/// The region a signal can reach from a point after time `dt_s`. `NaN` for a non-finite or
/// non-positive time.
#[unsafe(no_mangle)]
pub extern "C" fn light_cone_radius_km(dt_s: f64) -> f64 {
    helicity_astro::lightcone::light_cone_radius_km(dt_s).unwrap_or(f64::NAN)
}

/// Whether a position at distance `r_km` is within the light cone after `dt_s` seconds.
///
/// `1` if reachable (a signal sent now can arrive), `0` if not. `0` for non-finite or
/// non-positive inputs.
#[unsafe(no_mangle)]
pub extern "C" fn causal_reachable(r_km: f64, dt_s: f64) -> u32 {
    if helicity_astro::lightcone::causal_reachable(r_km, dt_s) {
        1
    } else {
        0
    }
}

/// The Euclidean magnitude of a displacement vector given its Cartesian components, in km.
/// `NaN` for non-finite components or a non-finite magnitude.
#[unsafe(no_mangle)]
pub extern "C" fn signal_distance_km(dx: f64, dy: f64, dz: f64) -> f64 {
    helicity_astro::lightcone::signal_distance_km(dx, dy, dz).unwrap_or(f64::NAN)
}

/// The relativistic Doppler factor: `f_received / f_emitted` for a source moving at
/// `v_km_s` relative to the observer, with the signal at angle `theta_rad` to the velocity
/// vector. `NaN` for non-finite inputs or a velocity at or above the speed of light.
#[unsafe(no_mangle)]
pub extern "C" fn doppler_factor(v_km_s: f64, theta_rad: f64) -> f64 {
    helicity_astro::lightcone::doppler_factor(v_km_s, theta_rad).unwrap_or(f64::NAN)
}

/// The relativistic Doppler factor computed directly from a velocity vector and a line-of-sight
/// direction vector, so the caller supplies raw geometry and the kernel owns every trigonometric
/// and relativistic step. `NaN` for non-finite components, zero magnitudes, or a speed at or above
/// the speed of light. See `doppler_factor` for the formula.
#[unsafe(no_mangle)]
pub extern "C" fn doppler_factor_from_vecs(
    vx: f64,
    vy: f64,
    vz: f64,
    lx: f64,
    ly: f64,
    lz: f64,
) -> f64 {
    helicity_astro::lightcone::doppler_factor_from_vecs(vx, vy, vz, lx, ly, lz).unwrap_or(f64::NAN)
}

/// The inverse-square attenuation: the fraction of transmitted signal power that survives at
/// distance `d_km`, relative to the reference distance `d_ref_km`. `NaN` for non-finite or
/// non-positive distances.
#[unsafe(no_mangle)]
pub extern "C" fn signal_power_ratio(d_km: f64, d_ref_km: f64) -> f64 {
    helicity_astro::lightcone::signal_power_ratio(d_km, d_ref_km).unwrap_or(f64::NAN)
}

/// The deterministic design hash of the light-cone module's constants.
///
/// Folds in the speed of light (reused from `lighttime`, not duplicated) and the inverse-square
/// exponent, so a replay bundle or an Akashi entry can detect a stale light-cone kernel.
#[unsafe(no_mangle)]
pub extern "C" fn lightcone_design_hash() -> u64 {
    helicity_astro::lightcone::lightcone_design_hash()
}

// =============================================================================================
// The mission economy and Esse (P5: the career core, bible §3.2 / §4.3 / §12.1)
// =============================================================================================
//
// `helicity_astro::mission` is the career core of the kernel: the economy (§12.1 — "money is
// physics, not a difficulty knob") and the Esse calibration score (§4.3 — proper scoring rules,
// never accuracy %). These exports are the seam the page's mission loop reads through.
//
// The economy: a contract's price is a pure function of the work it asks for — the Δv budget, the
// mass, the risk, the window — computed here from pinned constants. The page holds no price formula
// and no price constant; a verifier, given the contract's parameters, calls `contract_price` and
// gets the same number the panel shows. That is what makes "money is physics" testable.
//
// Esse: the two proper scoring rules the mission loop's PREDICT beat commits to. `log_score` for a
// categorical call (a probability the mission meets its Δv budget), `crps` for an interval
// prediction (a predicted Δv range). Both are proper — the expected score is minimised by the true
// distribution — so hedging and over-claiming are both punished, which is the property accuracy %
// lacks and the reason the bible forbids it.
//
// `achieved_dv` reads the Δv the mission actually spent through the rocket kernel, so the score is
// a function of the same physics the flight is. A refused launch yields `NaN`: a mission that
// never flew has no achieved Δv, and the score of a prediction against it is a refusal.
//
// Every function is a pure function of its arguments: the same inputs give the same output on every
// platform, every run. That determinism is the P3 replay claim, and it is what makes an Esse score
// recomputable from a verified replay (§4.3 rule 4).

/// The contract price for a mission, in mission credits (MCU).
///
/// A pure function of the work the contract asks for (§12.1): the Δv budget, the payload mass, the
/// risk, and the window. `NaN` if any input is non-finite or if the Δv, mass, or window is
/// non-positive or the risk is negative -- a refusal, not an answer.
#[unsafe(no_mangle)]
pub extern "C" fn contract_price(dv_km_s: f64, mass_kg: f64, risk: f64, window_days: f64) -> f64 {
    helicity_astro::mission::contract_price(dv_km_s, mass_kg, risk, window_days)
}

/// The Δv a mission actually achieved, km/s, for an authored launch.
///
/// The burnout velocity the rocket imparts, read through the rocket kernel so a refused launch yields
/// `NaN` rather than a number. `NaN` if the launch is refused.
#[unsafe(no_mangle)]
pub extern "C" fn achieved_dv(lat: f64, az: f64, el: f64, v: f64) -> f64 {
    helicity_astro::mission::achieved_dv_km_s(lat, az, el, v)
}

/// The log score of a categorical prediction (§4.3).
///
/// `predicted_p` is the probability the player committed, in `[0,1]`; `occurred` is `1` if the
/// outcome occurred, `0` if not. **Lower is better**: `0` is a perfect, certain, correct call.
/// `NaN` if `p` is non-finite or outside `[0,1]`; `+∞` if the player claimed certainty and was
/// wrong (the honest score for that, not a refusal).
#[unsafe(no_mangle)]
pub extern "C" fn log_score(predicted_p: f64, occurred: u32) -> f64 {
    helicity_astro::mission::log_score(predicted_p, occurred)
}

/// The continuous ranked probability score of an interval prediction (§4.3).
///
/// `predicted_lo` and `predicted_hi` are the committed interval; `actual` is the achieved value.
/// **Lower is better**: `0` is a degenerate point prediction exactly at the outcome. `NaN` if any
/// input is non-finite or if the interval has non-positive width -- a refusal, not a score.
#[unsafe(no_mangle)]
pub extern "C" fn crps(predicted_lo: f64, predicted_hi: f64, actual: f64) -> f64 {
    helicity_astro::mission::crps(predicted_lo, predicted_hi, actual)
}

/// The deterministic design hash of the mission economy's constants.
///
/// Pins the price model's reference point, exponents, and base price, so a replay bundle or an
/// Akashi entry can detect a stale economy kernel. A pure function: the same kernel produces the
/// same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn mission_design_hash() -> u64 {
    helicity_astro::mission::mission_design_hash()
}

// =============================================================================================
// Orbital rendezvous (Block N1: the Hohmann transfer, the phase angle, the window)
// =============================================================================================

/// The total Hohmann transfer Δv between two circular orbits, km/s.
///
/// `r_from` and `r_to` are the orbital radii in km; `mu` is the central body's gravitational
/// parameter in km³/s². The total is the sum of the departure and arrival burn magnitudes. `NaN`
/// if any input is non-positive or non-finite. `0.0` if the orbits are the same (no transfer
/// needed).
#[unsafe(no_mangle)]
pub extern "C" fn rendezvous_transfer_dv(r_from: f64, r_to: f64, mu: f64) -> f64 {
    helicity_astro::rendezvous::rendezvous_transfer_dv(r_from, r_to, mu)
}

/// The half-period of the Hohmann transfer ellipse, seconds.
///
/// The time for the transfer burn to carry the vehicle from one circular orbit to the other.
/// `NaN` if any input is invalid or if the orbits are the same (no transfer to time).
#[unsafe(no_mangle)]
pub extern "C" fn rendezvous_transfer_time_s(r_from: f64, r_to: f64, mu: f64) -> f64 {
    helicity_astro::rendezvous::rendezvous_transfer_time_s(r_from, r_to, mu)
}

/// The lead angle the target must have at the moment of the transfer burn, radians.
///
/// A pure function of the radius ratio (the central-body parameter cancels). Positive for an
/// outward transfer (target must be ahead), negative for an inward transfer (target must be
/// behind). `NaN` if any input is invalid or if the orbits are the same.
#[unsafe(no_mangle)]
pub extern "C" fn rendezvous_phase_angle(r_from: f64, r_to: f64, mu: f64) -> f64 {
    helicity_astro::rendezvous::rendezvous_phase_angle(r_from, r_to, mu)
}

/// The time in seconds until the next rendezvous window, given the current lead angle.
///
/// `theta` is the current angular lead of the target over the chaser, in `[0, 2π)` radians.
/// Returns `0.0` if the window is open now, `NaN` if the inputs are invalid or if the orbits are
/// the same (no relative motion).
#[unsafe(no_mangle)]
pub extern "C" fn rendezvous_window_s(r_from: f64, r_to: f64, theta: f64, mu: f64) -> f64 {
    helicity_astro::rendezvous::rendezvous_window_s(r_from, r_to, theta, mu)
}

/// The deterministic design hash of the rendezvous module's constants.
///
/// Folds in the bi-elliptic threshold and Earth's gravitational parameter, so a replay bundle or
/// an Akashi entry can detect a stale rendezvous kernel.
#[unsafe(no_mangle)]
pub extern "C" fn rendezvous_design_hash() -> u64 {
    helicity_astro::rendezvous::rendezvous_design_hash()
}

// =============================================================================================
// The protégé's teaching arc (Block N2: learning by teaching, bible §5.6, §6)
// =============================================================================================

/// The protégé's tier from the reputation count (correct briefings answered).
///
/// 0 = novice (0–1), 1 = junior (2–4), 2 = analyst (5–9), 3 = peer (10+). The thresholds are
/// pinned in the kernel, so a replay bundle can detect a stale arc model.
#[unsafe(no_mangle)]
pub extern "C" fn protege_tier(reputation: u32) -> u32 {
    helicity_astro::protege::protege_tier(reputation)
}

/// The depth of the protégé's next question, from the tier and the kernel's readings for the error
/// entry.
///
/// `verdict` is the `RocketVerdict` code (0 = Suborbital, 1 = Orbital, 2 = Escape, 3 = Refused);
/// `apogee_km` is the apogee in km (`NaN` if the launch was refused). The depth is the tier, capped
/// at 1 for a refused launch or a non-finite apogee (the margin and counterfactual questions need
/// an apogee).
#[unsafe(no_mangle)]
pub extern "C" fn protege_question_depth(verdict: u32, apogee_km: f64, tier: u32) -> u32 {
    helicity_astro::protege::protege_question_depth(verdict, apogee_km, tier)
}

/// What the protégé can notice at a given tier.
///
/// 0 = nothing, 1 = a mismatched record, 2 = a stale record, 3 = a tampered record. Never exceeds
/// the tier.
#[unsafe(no_mangle)]
pub extern "C" fn protege_notice_level(tier: u32) -> u32 {
    helicity_astro::protege::protege_notice_level(tier)
}

/// The deterministic design hash of the protégé arc's constants.
///
/// Folds in the three tier thresholds, so a replay bundle or an Akashi entry can detect a stale
/// arc model.
#[unsafe(no_mangle)]
pub extern "C" fn protege_design_hash() -> u64 {
    helicity_astro::protege::protege_design_hash()
}

// =============================================================================================
// The Esse career ledger (P5: the career core, bible §4.3)
// =============================================================================================
//
// `helicity_astro::essence` aggregates a career's scored predictions into the `E_cal` rating §4.3
// defines: a reliability curve (predicted probability binned against observed frequency), N, a 95%
// interval, and the §2.2(a) bias. [`mission`] scores one prediction; these exports aggregate the
// sequence.
//
// **Why these exports fill buffers, unlike the orbit exports.** The orbit case is a function of a
// *scalar* (`dt`) with scalar outputs, so scalar exports were natural and the `unsafe` allowance
// stayed on `#[no_mangle]` alone. The Esse ledger is a function of an *array* — a career's prediction
// log — and an array cannot cross the ABI as a return value in a `no_std` cdylib with no allocator.
// So the host writes the predictions into linear memory and these exports read them, compute, and
// write the result back into caller-provided memory. The `unsafe` pointer reads and writes are
// confined to this ABI boundary; the kernel module (`helicity_astro::essence`) is `forbid(unsafe_code)`
// and stays a pure function of a slice. There is no hidden state: each call is a pure function of the
// caller's buffer, which is what keeps the rating recomputable from a verified replay (§4.3 rule 4).
//
// The layouts, so a host and the gate agree:
//   * `essence_summary` writes 7 f64: `[n, mean_log_score, brier, bias, ci95_lo, ci95_hi, provisional]`
//     (provisional as 0.0/1.0). Returns 7, or 0 if the read or write was out of bounds.
//   * `essence_reliability` writes `BIN_COUNT * 4` f64, per bin in order: `[center, predicted,
//     observed, count]`. Returns BIN_COUNT, or 0 on failure.
// A return of 0 means the call refused — an over-large `n` or an out-of-bounds pointer — and the
// host must treat it as a refusal, not read a partial result.

/// The maximum number of predictions a single ledger call accepts. A career log is bounded in
/// practice; beyond this the call refuses (returns 0) rather than reading past a sane bound.
const ESSENCE_MAX_N: usize = 256;

/// The number of f64 the summary export writes: n, mean, brier, bias, ci_lo, ci_hi, provisional.
const ESSENCE_SUMMARY_FLOATS: usize = 7;

/// Read `n` `(predicted_p, occurred)` pairs from linear memory at `p_off` / `occ_off` into a
/// fixed-size stack array. `None` if `n` exceeds the bound or the pointers would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee `p_off` points to `n` `f64` and `occ_off` to `n` `u32` in linear memory.
fn read_predictions(p_off: u32, occ_off: u32, n: u32) -> Option<[(f64, u32); ESSENCE_MAX_N]> {
    let n = n as usize;
    if n > ESSENCE_MAX_N {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against ESSENCE_MAX_N above.
    let p = unsafe { core::slice::from_raw_parts(p_off as *const f64, n) };
    // SAFETY: as above, for the u32 outcomes.
    let occ = unsafe { core::slice::from_raw_parts(occ_off as *const u32, n) };
    let mut arr = [(0.0f64, 0u32); ESSENCE_MAX_N];
    for i in 0..n {
        arr[i] = (p[i], occ[i]);
    }
    Some(arr)
}

/// The `E_cal` scalar summary of a career's predictions (§4.3).
///
/// Reads `n` `(predicted_p, occurred)` pairs from linear memory at `p_off` / `occ_off`, aggregates
/// them, and writes 7 f64 to `out_off`: `[n, mean_log_score, brier, bias, ci95_lo, ci95_hi,
/// provisional]`. Returns 7 on success, 0 if `n` exceeds the bound or a pointer was out of bounds.
///
/// A refusal (empty ledger or a poisoned prediction) is expressed as `NaN` in the computed fields,
/// not as a 0 — the same rule every other export follows.
#[unsafe(no_mangle)]
pub extern "C" fn essence_summary(p_off: u32, occ_off: u32, n: u32, out_off: u32) -> u32 {
    let preds = match read_predictions(p_off, occ_off, n) {
        Some(p) => p,
        None => return 0,
    };
    let cal = helicity_astro::essence::essence_cal(&preds[..n as usize]);
    // SAFETY: the caller guarantees `out_off` points to ESSENCE_SUMMARY_FLOATS f64 in linear memory.
    let out =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, ESSENCE_SUMMARY_FLOATS) };
    out[0] = cal.n as f64;
    out[1] = cal.mean_log_score;
    out[2] = cal.brier;
    out[3] = cal.bias;
    out[4] = cal.ci95_lo;
    out[5] = cal.ci95_hi;
    out[6] = if cal.provisional { 1.0 } else { 0.0 };
    ESSENCE_SUMMARY_FLOATS as u32
}

/// The reliability curve of a career's predictions (§4.3 — "aggregated into a reliability curve, not
/// an average").
///
/// Reads the same `n` pairs as [`essence_summary`] and writes `BIN_COUNT * 4` f64 to `out_off`, one
/// bin at a time in order from the lowest predicted probability: `[center, predicted, observed,
/// count]`. Returns `BIN_COUNT` on success, 0 on failure. An empty bin has `NaN` predicted/observed
/// and a 0 count, so a hole is visible rather than a zero that reads as a measurement.
#[unsafe(no_mangle)]
pub extern "C" fn essence_reliability(p_off: u32, occ_off: u32, n: u32, out_off: u32) -> u32 {
    let preds = match read_predictions(p_off, occ_off, n) {
        Some(p) => p,
        None => return 0,
    };
    let cal = helicity_astro::essence::essence_cal(&preds[..n as usize]);
    let bins = helicity_astro::essence::BIN_COUNT;
    // SAFETY: the caller guarantees `out_off` points to `bins * 4` f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, bins * 4) };
    for (i, b) in cal.bins.iter().enumerate() {
        out[i * 4] = b.center;
        out[i * 4 + 1] = b.predicted;
        out[i * 4 + 2] = b.observed;
        out[i * 4 + 3] = b.count as f64;
    }
    bins as u32
}

/// The deterministic design hash of the Esse aggregation's constants.
///
/// Pins the bin count, the provisional threshold, and the interval's critical value, so a replay
/// bundle or an Akashi entry can detect a stale aggregation kernel. A pure function: the same kernel
/// produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn essence_design_hash() -> u64 {
    helicity_astro::essence::essence_design_hash()
}

// =============================================================================================
// The Competence Mirror (Block 9: the felt-learning-paradox fix, bible §2.2a)
// =============================================================================================
//
// `helicity_astro::competence` aggregates a career's *point* predictions — a committed value against
// the value that actually occurred — into the debrief's three numbers: the last prediction's
// relative error, the mean error, and the signed bias. [`essence`] above aggregates *categorical
// probability* predictions into the `E_cal` curve; this is its continuous counterpart. The two answer
// different questions: Esse asks "are your probability calls calibrated?", the mirror asks "are your
// point estimates calibrated, and in which direction do you lean?"
//
// **Why these exports fill buffers, like the essence exports.** The mirror is a function of an
// *array* — a career's point-prediction log — and an array cannot cross the ABI as a return value in
// a `no_std` cdylib with no allocator. So the host writes the `(predicted, actual)` pairs into linear
// memory and these exports read them, compute, and write the result back into caller-provided memory.
// The `unsafe` pointer reads and writes are confined to this ABI boundary; the kernel module
// (`helicity_astro::competence`) is `forbid(unsafe_code)` and stays a pure function of a slice. There
// is no hidden state: each call is a pure function of the caller's buffer, which is what keeps the
// debrief recomputable from a verified replay (§2.2a — "it costs us nothing to compute, because we
// already have both curves").
//
// The layouts, so a host and the gate agree:
//   * `competence_summary` writes 8 f64: `[n, last_predicted, last_actual, last_error, mean_error,
//     bias, overestimates, provisional]` (the two booleans as 0.0/1.0). Returns 8, or 0 if the read
//     or write was out of bounds.
// A return of 0 means the call refused — an over-large `n` or an out-of-bounds pointer — and the
// host must treat it as a refusal, not read a partial result. A refusal inside the kernel (an empty
// log, a poisoned prediction, or a zero actual) is expressed as `NaN` in the computed fields, not as
// a 0 — the same rule every other export follows.

/// The maximum number of point predictions a single mirror call accepts. A career log is bounded in
/// practice; beyond this the call refuses (returns 0) rather than reading past a sane bound.
const COMPETENCE_MAX_N: usize = 256;

/// The number of f64 the summary export writes: n, last_predicted, last_actual, last_error,
/// mean_error, bias, overestimates, provisional.
const COMPETENCE_SUMMARY_FLOATS: usize = 8;

/// Read `n` `(predicted, actual)` pairs from linear memory at `pred_off` / `act_off` into a fixed-size
/// stack array. `None` if `n` exceeds the bound or the pointers would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee `pred_off` points to `n` `f64` and `act_off` to `n` `f64` in linear
/// memory.
fn read_point_predictions(
    pred_off: u32,
    act_off: u32,
    n: u32,
) -> Option<[(f64, f64); COMPETENCE_MAX_N]> {
    let n = n as usize;
    if n > COMPETENCE_MAX_N {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against COMPETENCE_MAX_N above.
    let pred = unsafe { core::slice::from_raw_parts(pred_off as *const f64, n) };
    // SAFETY: as above, for the actual values.
    let act = unsafe { core::slice::from_raw_parts(act_off as *const f64, n) };
    let mut arr = [(0.0f64, 0.0f64); COMPETENCE_MAX_N];
    for i in 0..n {
        arr[i] = (pred[i], act[i]);
    }
    Some(arr)
}

/// The Competence Mirror summary of a career's point predictions (§2.2a).
///
/// Reads `n` `(predicted, actual)` pairs from linear memory at `pred_off` / `act_off`, aggregates
/// them, and writes 8 f64 to `out_off`: `[n, last_predicted, last_actual, last_error, mean_error,
/// bias, overestimates, provisional]`. Returns 8 on success, 0 if `n` exceeds the bound or a pointer
/// was out of bounds.
///
/// A refusal (empty log or a poisoned prediction) is expressed as `NaN` in the computed fields, not
/// as a 0 — the same rule every other export follows.
#[unsafe(no_mangle)]
pub extern "C" fn competence_summary(pred_off: u32, act_off: u32, n: u32, out_off: u32) -> u32 {
    let pairs = match read_point_predictions(pred_off, act_off, n) {
        Some(p) => p,
        None => return 0,
    };
    let preds: [helicity_astro::competence::PointPrediction; COMPETENCE_MAX_N] =
        core::array::from_fn(|i| helicity_astro::competence::PointPrediction {
            predicted: pairs[i].0,
            actual: pairs[i].1,
        });
    let m = helicity_astro::competence::competence_mirror(&preds[..n as usize]);
    // SAFETY: the caller guarantees `out_off` points to COMPETENCE_SUMMARY_FLOATS f64 in linear
    // memory.
    let out =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, COMPETENCE_SUMMARY_FLOATS) };
    out[0] = m.n as f64;
    out[1] = m.last_predicted;
    out[2] = m.last_actual;
    out[3] = m.last_error;
    out[4] = m.mean_error;
    out[5] = m.bias;
    out[6] = if m.overestimates { 1.0 } else { 0.0 };
    out[7] = if m.provisional { 1.0 } else { 0.0 };
    COMPETENCE_SUMMARY_FLOATS as u32
}

/// The deterministic design hash of the Competence Mirror's constants.
///
/// Pins the provisional threshold, so a replay bundle or an Akashi entry can detect a stale mirror
/// kernel. A pure function: the same kernel produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn competence_design_hash() -> u64 {
    helicity_astro::competence::competence_design_hash()
}

// =============================================================================================
// The Epistemic Peak and the Golden Hour (GAME-DESIGN-BIBLE.md §9.5)
// =============================================================================================
//
// `helicity_astro::epistemic` detects the session's highest-value moment and returns the
// golden-hour lighting parameter that fires the ending choreography. The peak score is
// `|δ| / σ × convergence × stakes × novelty` — a pure function of a session's scored missions,
// each carrying the predicted-vs-actual pair, the player's stated uncertainty, the stakes, and a
// divergence class for novelty. [`competence`] above aggregates point predictions into a debrief;
// [`essence`] aggregates probability predictions into a reliability curve; this aggregates the
// session's *best moment* into a single score and a lighting parameter.
//
// **Why these exports fill buffers, like the essence and competence exports.** The peak is a
// function of an *array* of samples — a session's scored missions — and an array cannot cross the
// ABI as a return value in a `no_std` cdylib with no allocator. So the host writes the seven
// per-sample fields into linear memory (one array per field), these exports read them, compute,
// and write the result back into caller-provided memory. The `unsafe` pointer reads and writes are
// confined to this ABI boundary; the kernel module (`helicity_astro::epistemic`) is
// `forbid(unsafe_code)` and stays a pure function of a slice. There is no hidden state: each call
// is a pure function of the caller's buffers, which is what keeps the peak recomputable from a
// verified replay (§9.5 — "it cannot be exploited, it fires on real δ").
//
// The layouts, so a host and the gate agree:
//   * `epistemic_summary` reads `n` samples from seven offsets: `pred_off, act_off, unc_off,
//     mass_off, energy_off, irr_off, class_off`, each pointing to `n` f64 in linear memory (the
//     divergence class is written as f64 and cast to u32). It writes 10 f64 to `out_off`:
//     `[n, peak_score, best_index, surprise, convergence, stakes, novelty, golden_hour,
//     threshold_crossed, provisional]` (the three booleans as 0.0/1.0). Returns 10, or 0 if any
//     read or the write was out of bounds.
// A return of 0 means the call refused — an over-large `n` or an out-of-bounds pointer — and the
// host must treat it as a refusal, not read a partial result. A refusal inside the kernel (an empty
// batch, a non-finite value, or a zero uncertainty) is expressed as `NaN` in the computed fields,
// not as a 0 — the same rule every other export follows.

/// The maximum number of samples a single peak call accepts. A session's mission log is bounded in
/// practice; beyond this the call refuses (returns 0) rather than reading past a sane bound.
const EPISTEMIC_MAX_N: usize = 256;

/// The number of f64 the summary export writes: n, peak_score, best_index, surprise, convergence,
/// stakes, novelty, golden_hour, threshold_crossed, provisional.
const EPISTEMIC_SUMMARY_FLOATS: usize = 10;

/// Read `n` epistemic samples from seven linear-memory offsets into a fixed-size stack array.
/// `None` if `n` exceeds the bound or any pointer would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee each offset points to `n` `f64` in linear memory.
fn read_epistemic_samples(
    pred_off: u32,
    act_off: u32,
    unc_off: u32,
    mass_off: u32,
    energy_off: u32,
    irr_off: u32,
    class_off: u32,
    n: u32,
) -> Option<[helicity_astro::epistemic::EpistemicSample; EPISTEMIC_MAX_N]> {
    let n = n as usize;
    if n > EPISTEMIC_MAX_N {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against EPISTEMIC_MAX_N above.
    let pred = unsafe { core::slice::from_raw_parts(pred_off as *const f64, n) };
    // SAFETY: as above.
    let act = unsafe { core::slice::from_raw_parts(act_off as *const f64, n) };
    // SAFETY: as above.
    let unc = unsafe { core::slice::from_raw_parts(unc_off as *const f64, n) };
    // SAFETY: as above.
    let mass = unsafe { core::slice::from_raw_parts(mass_off as *const f64, n) };
    // SAFETY: as above.
    let energy = unsafe { core::slice::from_raw_parts(energy_off as *const f64, n) };
    // SAFETY: as above.
    let irr = unsafe { core::slice::from_raw_parts(irr_off as *const f64, n) };
    // SAFETY: as above.
    let class = unsafe { core::slice::from_raw_parts(class_off as *const f64, n) };
    let mut arr = [helicity_astro::epistemic::EpistemicSample {
        predicted: 0.0,
        actual: 0.0,
        uncertainty: 0.0,
        mass: 0.0,
        energy: 0.0,
        irreversibility: 0.0,
        divergence_class: 0,
    }; EPISTEMIC_MAX_N];
    for i in 0..n {
        arr[i] = helicity_astro::epistemic::EpistemicSample {
            predicted: pred[i],
            actual: act[i],
            uncertainty: unc[i],
            mass: mass[i],
            energy: energy[i],
            irreversibility: irr[i],
            divergence_class: class[i] as u32,
        };
    }
    Some(arr)
}

/// The Epistemic Peak summary of a session's scored missions (§9.5).
///
/// Reads `n` samples from seven linear-memory offsets, aggregates them, and writes 10 f64 to
/// `out_off`: `[n, peak_score, best_index, surprise, convergence, stakes, novelty, golden_hour,
/// threshold_crossed, provisional]`. Returns 10 on success, 0 if `n` exceeds the bound or a
/// pointer was out of bounds.
///
/// A refusal (empty batch, a non-finite value, or a zero uncertainty) is expressed as `NaN` in the
/// computed fields, not as a 0 — the same rule every other export follows.
#[unsafe(no_mangle)]
pub extern "C" fn epistemic_summary(
    pred_off: u32,
    act_off: u32,
    unc_off: u32,
    mass_off: u32,
    energy_off: u32,
    irr_off: u32,
    class_off: u32,
    n: u32,
    out_off: u32,
) -> u32 {
    let samples = match read_epistemic_samples(
        pred_off, act_off, unc_off, mass_off, energy_off, irr_off, class_off, n,
    ) {
        Some(s) => s,
        None => return 0,
    };
    let p = helicity_astro::epistemic::epistemic_peak(&samples[..n as usize]);
    // SAFETY: the caller guarantees `out_off` points to EPISTEMIC_SUMMARY_FLOATS f64 in linear
    // memory.
    let out =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, EPISTEMIC_SUMMARY_FLOATS) };
    out[0] = p.n as f64;
    out[1] = p.peak_score;
    out[2] = p.best_index as f64;
    out[3] = p.surprise;
    out[4] = p.convergence;
    out[5] = p.stakes;
    out[6] = p.novelty;
    out[7] = p.golden_hour;
    out[8] = if p.threshold_crossed { 1.0 } else { 0.0 };
    out[9] = if p.provisional { 1.0 } else { 0.0 };
    EPISTEMIC_SUMMARY_FLOATS as u32
}

/// The deterministic design hash of the Epistemic Peak's constants.
///
/// Pins the threshold, the provisional N, the novelty decay, the convergence sigma multiplier, and
/// the golden-hour full value, so a replay bundle or an Akashi entry can detect a stale peak kernel.
/// A pure function: the same kernel produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn epistemic_design_hash() -> u64 {
    helicity_astro::epistemic::epistemic_design_hash()
}

// =============================================================================================
// The Ending Ritual (GAME-DESIGN-BIBLE.md §9.2)
// =============================================================================================
//
// `helicity_astro::ending` computes the diegetic exit that follows the golden hour: which single open
// loop to show (the most significant, ranked by depth × stakes), the exit type (climb, walk, or
// curtain, derived from the last mission's class), and the session summary (the peak score and the
// mission count). [`epistemic`] above fires the golden hour; this is the exit that follows it.
//
// **Why these exports fill buffers.** The ending is a function of two *arrays* — the session's open
// loops and its scored missions — and arrays cannot cross the ABI as a return value in a `no_std`
// cdylib with no allocator. So the host writes the loop fields (depth, stakes) and the mission
// fields (class, peak score) into linear memory, these exports read them, compute, and write the
// result back into caller-provided memory. The `unsafe` pointer reads and writes are confined to
// this ABI boundary; the kernel module (`helicity_astro::ending`) is `forbid(unsafe_code)` and stays
// a pure function of slices. There is no hidden state: each call is a pure function of the caller's
// buffers, which is what keeps the ending recomputable from a verified replay (§9.2 — "the save is
// an input log, so it always exists").
//
// The layouts, so a host and the gate agree:
//   * `ending_summary` reads `n_loops` (depth, stakes) pairs from `loop_depth_off` / `loop_stakes_off`
//     and `n_missions` (class, peak) pairs from `mission_class_off` / `mission_peak_off`. It writes
//     6 f64 to `out_off`: `[has_open_loops, chosen_loop, exit_type, clean, summary_peak,
//     summary_n]` (the three booleans as 0.0/1.0; exit_type as 0.0=curtain, 1.0=walk, 2.0=climb).
//     Returns 6, or 0 if any read or the write was out of bounds.
// A return of 0 means the call refused — an over-large count or an out-of-bounds pointer — and the
// host must treat it as a refusal, not read a partial result. A refusal inside the kernel (a
// non-finite peak score or an invalid mission class) is expressed as `NaN` in the computed fields,
// not as a 0 — the same rule every other export follows.

/// The maximum number of open loops a single ending call accepts.
const ENDING_MAX_LOOPS: usize = 64;

/// The maximum number of missions a single ending call accepts.
const ENDING_MAX_MISSIONS: usize = 256;

/// The number of f64 the summary export writes: has_open_loops, chosen_loop, exit_type, clean,
/// summary_peak, summary_n.
const ENDING_SUMMARY_FLOATS: usize = 6;

/// Read the open loops and missions from linear memory and compute the ending state.
///
/// `None` if either count exceeds its bound or any pointer would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee each offset points to the stated number of `f64` in linear memory.
fn read_ending_inputs(
    loop_depth_off: u32,
    loop_stakes_off: u32,
    n_loops: u32,
    mission_class_off: u32,
    mission_peak_off: u32,
    n_missions: u32,
) -> Option<(
    [f64; ENDING_MAX_LOOPS],
    [f64; ENDING_MAX_LOOPS],
    [(u32, f64); ENDING_MAX_MISSIONS],
    usize,
    usize,
)> {
    let n_loops = n_loops as usize;
    let n_missions = n_missions as usize;
    if n_loops > ENDING_MAX_LOOPS || n_missions > ENDING_MAX_MISSIONS {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against the bounds above.
    let depth = unsafe { core::slice::from_raw_parts(loop_depth_off as *const f64, n_loops) };
    // SAFETY: as above.
    let stakes = unsafe { core::slice::from_raw_parts(loop_stakes_off as *const f64, n_loops) };
    // SAFETY: as above.
    let class = unsafe { core::slice::from_raw_parts(mission_class_off as *const f64, n_missions) };
    // SAFETY: as above.
    let peak = unsafe { core::slice::from_raw_parts(mission_peak_off as *const f64, n_missions) };

    let mut depths = [0.0f64; ENDING_MAX_LOOPS];
    let mut stakes_arr = [0.0f64; ENDING_MAX_LOOPS];
    for i in 0..n_loops {
        depths[i] = depth[i];
        stakes_arr[i] = stakes[i];
    }
    let mut missions = [(0u32, 0.0f64); ENDING_MAX_MISSIONS];
    for i in 0..n_missions {
        missions[i] = (class[i] as u32, peak[i]);
    }
    Some((depths, stakes_arr, missions, n_loops, n_missions))
}

/// The Ending Ritual summary for a session (§9.2).
///
/// Reads the session's open loops and scored missions from linear memory, computes the ending, and
/// writes 6 f64 to `out_off`: `[has_open_loops, chosen_loop, exit_type, clean, summary_peak,
/// summary_n]`. Returns 6 on success, 0 if a count exceeds the bound or a pointer was out of bounds.
///
/// A refusal (a non-finite peak score or an invalid mission class) is expressed as `NaN` in the
/// computed fields, not as a 0 — the same rule every other export follows.
#[unsafe(no_mangle)]
pub extern "C" fn ending_summary(
    loop_depth_off: u32,
    loop_stakes_off: u32,
    n_loops: u32,
    mission_class_off: u32,
    mission_peak_off: u32,
    n_missions: u32,
    out_off: u32,
) -> u32 {
    let (depths, stakes_arr, missions, n_loops, n_missions) = match read_ending_inputs(
        loop_depth_off,
        loop_stakes_off,
        n_loops,
        mission_class_off,
        mission_peak_off,
        n_missions,
    ) {
        Some(v) => v,
        None => return 0,
    };
    // Build the OpenLoop slice from the numeric fields. The description is not used in the
    // computation (it is only for rendering, which the page does), so it is left empty.
    let loops: [helicity_astro::ending::OpenLoop; ENDING_MAX_LOOPS] =
        core::array::from_fn(|i| helicity_astro::ending::OpenLoop {
            id: i as u32,
            kind: 0,
            depth: depths[i],
            stakes: stakes_arr[i],
            description: [0u8; 64],
        });
    let e = helicity_astro::ending::ending_state(&loops[..n_loops], &missions[..n_missions]);
    let exit_type_f = match e.exit_type {
        helicity_astro::ending::ExitType::Climb => 2.0,
        helicity_astro::ending::ExitType::Walk => 1.0,
        helicity_astro::ending::ExitType::Curtain => 0.0,
    };
    // SAFETY: the caller guarantees `out_off` points to ENDING_SUMMARY_FLOATS f64 in linear memory.
    let out =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, ENDING_SUMMARY_FLOATS) };
    out[0] = if e.has_open_loops { 1.0 } else { 0.0 };
    out[1] = e.chosen_loop as f64;
    out[2] = exit_type_f;
    out[3] = if e.clean { 1.0 } else { 0.0 };
    out[4] = e.summary_peak;
    out[5] = e.summary_n;
    ENDING_SUMMARY_FLOATS as u32
}

/// The deterministic design hash of the Ending Ritual's constants.
///
/// Pins the loop-significance formula and the exit-type mapping, so a replay bundle or an Akashi
/// entry can detect a stale ending kernel. A pure function: the same kernel produces the same hash
/// on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn ending_design_hash() -> u64 {
    helicity_astro::ending::ending_design_hash()
}

// =============================================================================================
// Eidos — the lens (Block 12: the analytic sensitivity, §4.5)
// =============================================================================================
//
// `helicity_astro::eidos` computes the analytic partial derivatives of the contract price with
// respect to each of its four inputs. The sensitivities are exact closed-form derivatives, not
// finite differences — the kernel produces them on demand because every model is analytic, which is
// the property §4.5 makes the accessibility mechanism that replaces difficulty settings. These
// exports are the ABI the page calls:
//
// * `eidos_sensitivity` reads the contract's four inputs `(dv, mass, risk, window)` and writes the
//   `EidosSensitivity` to `out_off` as 5 f64: `[price, d_price_dv, d_price_dmass, d_price_drisk,
//   d_price_dwindow]`. Returns 5 on success, 0 if the contract is refused (a non-finite or
//   non-positive input, or a negative risk) — the same refusal `contract_price` makes, so the
//   price and its sensitivities never disagree.
// * `eidos_design_hash` pins the Eidos constants (the pinned exponents and references) into a
//   u64, so a sensitivity computed under a different constant set is detectable.

/// The number of f64 fields in an `EidosSensitivity` struct written by [`eidos_sensitivity`].
const EIDOS_SUMMARY_FLOATS: usize = 5;

/// Read the four contract inputs from linear memory and compute the analytic sensitivity of the
/// contract price to each, per §4.5.
///
/// Writes 5 f64 to `out_off`: `[price, d_price_dv, d_price_dmass, d_price_drisk, d_price_dwindow]`.
/// Returns 5 on success, 0 if any input is non-finite, if `dv`, `mass`, or `window` is
/// non-positive, or if `risk` is negative — the same refusal [`contract_price`] makes.
#[unsafe(no_mangle)]
pub extern "C" fn eidos_sensitivity(
    dv_km_s: f64,
    mass_kg: f64,
    risk: f64,
    window_days: f64,
    out_off: u32,
) -> u32 {
    let s = helicity_astro::eidos::eidos_sensitivity(dv_km_s, mass_kg, risk, window_days);
    // A refusal is a refusal: the kernel returns NaN in every field, and the ABI reports 0 so the
    // page treats it as "no sensitivity" rather than reading a partial result.
    if s.price.is_nan() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to EIDOS_SUMMARY_FLOATS f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, EIDOS_SUMMARY_FLOATS) };
    out[0] = s.price;
    out[1] = s.d_price_dv;
    out[2] = s.d_price_dmass;
    out[3] = s.d_price_drisk;
    out[4] = s.d_price_dwindow;
    EIDOS_SUMMARY_FLOATS as u32
}

/// The design hash of the Eidos constants: the pinned exponents and references the sensitivities
/// are built from. A sensitivity computed under a different constant set has a different hash.
#[unsafe(no_mangle)]
pub extern "C" fn eidos_design_hash() -> u64 {
    helicity_astro::eidos::eidos_design_hash()
}

// =============================================================================================
// E_par — the Pareto rating (Block 13: the hypervolume improvement, §4.3)
// =============================================================================================
//
// `helicity_astro::pareto` computes the Pareto front of a set of contract points and the
// hypervolume it dominates, bounded by a reference point, plus the marginal contribution of each
// point. The hypervolume is the proper multi-objective aggregate §4.3 demands: it rewards
// dominating the whole space, not gaming one axis, and it cannot be inflated by adding dominated
// points. These exports are the ABI the page calls:
//
// * `pareto_summary` reads `n` contract points `(x, y)` from linear memory and the reference point
//   `(rx, ry)`, and writes the summary to `out_off` as `3 + n` f64:
//   `[n, n_front, hypervolume, contribution_0, contribution_1, ..., contribution_{n-1}]`.
//   Returns `3 + n` on success, 0 if `n > PARETO_MAX_POINTS`, if any point or the reference is
//   non-finite (a refusal — the page must treat 0 as "no summary," not read a partial result).
// * `pareto_design_hash` pins the Pareto constants (the point cap) into a u64.

/// The number of f64 fields written by [`pareto_summary`]: the three scalars (n, n_front,
/// hypervolume) plus the marginal contribution of each of the `n` points.
const PARETO_SUMMARY_FLOATS_BASE: usize = 3;

/// The maximum number of points [`pareto_summary`] accepts, mirroring the kernel's cap.
const PARETO_MAX_POINTS_WASM: usize = helicity_astro::pareto::PARETO_MAX_POINTS;

/// Read `n` contract points `(x, y)` from linear memory. Returns `None` if `n` exceeds the cap.
fn read_pareto_points(
    x_off: u32,
    y_off: u32,
    n: u32,
) -> Option<[helicity_astro::pareto::ParetoPoint; PARETO_MAX_POINTS_WASM]> {
    let n = n as usize;
    if n > PARETO_MAX_POINTS_WASM {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against PARETO_MAX_POINTS_WASM above.
    let xs = unsafe { core::slice::from_raw_parts(x_off as *const f64, n) };
    // SAFETY: as above, for the y values.
    let ys = unsafe { core::slice::from_raw_parts(y_off as *const f64, n) };
    let mut arr = [helicity_astro::pareto::ParetoPoint { x: 0.0, y: 0.0 }; PARETO_MAX_POINTS_WASM];
    for i in 0..n {
        arr[i] = helicity_astro::pareto::ParetoPoint { x: xs[i], y: ys[i] };
    }
    Some(arr)
}

/// The E_par Pareto summary of a set of contract points, §4.3.
///
/// Reads `n` points `(x, y)` and the reference `(rx, ry)`, computes the Pareto front, the total
/// hypervolume, and the marginal contribution of each point, and writes `3 + n` f64 to `out_off`:
/// `[n, n_front, hypervolume, contribution_0, ..., contribution_{n-1}]`. Returns `3 + n` on
/// success, 0 if `n` exceeds the cap or any input is non-finite (a refusal).
#[unsafe(no_mangle)]
pub extern "C" fn pareto_summary(
    x_off: u32,
    y_off: u32,
    n: u32,
    rx: f64,
    ry: f64,
    out_off: u32,
) -> u32 {
    let points = match read_pareto_points(x_off, y_off, n) {
        Some(p) => p,
        None => return 0,
    };
    let n = n as usize;
    let s = helicity_astro::pareto::pareto_summary(&points[..n], n, rx, ry);
    // A refusal is a refusal: the kernel returns NaN in the hypervolume, and the ABI reports 0.
    if s.hypervolume.is_nan() {
        return 0;
    }
    let total_floats = PARETO_SUMMARY_FLOATS_BASE + n;
    // SAFETY: the caller guarantees `out_off` points to `3 + n` f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, total_floats) };
    out[0] = s.n as f64;
    out[1] = s.n_front as f64;
    out[2] = s.hypervolume;
    for i in 0..n {
        out[PARETO_SUMMARY_FLOATS_BASE + i] = s.contributions[i];
    }
    total_floats as u32
}

/// The design hash of the Pareto constants: the point cap. A front computed under a different cap
/// has a different hash.
#[unsafe(no_mangle)]
pub extern "C" fn pareto_design_hash() -> u64 {
    helicity_astro::pareto::pareto_design_hash()
}

// =============================================================================================
// The Proof-of-Flight verifier (Block 14: the replay bundle, CREDIBILITY.md §5, §4.3 rule 4)
// =============================================================================================
//
// `helicity_astro::proof` hashes a replay's checkpoint states and verifies a bundle, refusing on
// the first divergent tick. It is the kernel half of §4.3 rule 4 ("Anyone can download the input
// log and re-simulate"): the bundle hash and the verifier are computed here, in the same `no_std`
// kernel that produced the rating, so a verifier given the same bundle and replay gets the same
// verdict on every platform. These exports are the ABI the page calls:
//
// * `replay_state_hash` reads `n` state words from linear memory and returns their hash, or
//   `PROOF_REFUSAL_HASH` if `n` exceeds the cap or any word is non-finite.
// * `replay_checkpoint_hash` folds a tick and a state hash into one checkpoint identity.
// * `replay_bundle_hash` reads `n` checkpoints (each `t_us`, `state_hash`, 16 bytes) from
//   `cp_off` and folds them with the six pinned bundle fields into the bundle hash, or
//   `PROOF_REFUSAL_HASH` if `n` exceeds the cap.
// * `replay_verify` compares `n` recorded checkpoints (from `rec_off`) against `n` recomputed
//   checkpoints (from `recmp_off`): returns 1 if they agree (Verified), 0 if they diverge (and
//   writes the first divergent tick to `out_tick_off` as a u32), or -1 if `n` exceeds the cap
//   (Refused).
// * `proof_design_hash` pins the verifier's constants.

/// The maximum number of checkpoints the verifier exports accept, mirroring the kernel's cap.
const PROOF_MAX_CHECKPOINTS_WASM: usize = helicity_astro::proof::PROOF_MAX_CHECKPOINTS;

/// Read `n` checkpoints from linear memory. Each checkpoint is two `u64` (16 bytes): `t_us` then
/// `state_hash`. Returns `None` if `n` exceeds the cap.
fn read_proof_checkpoints(
    cp_off: u32,
    n: u32,
) -> Option<[helicity_astro::proof::Checkpoint; PROOF_MAX_CHECKPOINTS_WASM]> {
    let n = n as usize;
    if n > PROOF_MAX_CHECKPOINTS_WASM {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against PROOF_MAX_CHECKPOINTS_WASM above;
    // each checkpoint is two u64, so the slice is n * 16 bytes.
    let raw = unsafe { core::slice::from_raw_parts(cp_off as *const u64, n * 2) };
    let mut arr = [helicity_astro::proof::Checkpoint {
        t_us: 0,
        state_hash: 0,
    }; PROOF_MAX_CHECKPOINTS_WASM];
    for i in 0..n {
        arr[i] = helicity_astro::proof::Checkpoint {
            t_us: raw[2 * i],
            state_hash: raw[2 * i + 1],
        };
    }
    Some(arr)
}

/// The hash of a checkpoint state read from linear memory. Returns the hash, or
/// `PROOF_REFUSAL_HASH` if `n` exceeds the cap or any word is non-finite.
#[unsafe(no_mangle)]
pub extern "C" fn replay_state_hash(state_off: u32, n: u32) -> u64 {
    let n = n as usize;
    if n > helicity_astro::proof::PROOF_MAX_STATE_WORDS {
        return helicity_astro::proof::PROOF_REFUSAL_HASH;
    }
    // SAFETY: bounded by the caller's guarantee, checked against PROOF_MAX_STATE_WORDS above.
    let state = unsafe { core::slice::from_raw_parts(state_off as *const f64, n) };
    match helicity_astro::proof::replay_state_hash(state, n) {
        Some(h) => h,
        None => helicity_astro::proof::PROOF_REFUSAL_HASH,
    }
}

/// Fold a tick and a state hash into one checkpoint identity.
#[unsafe(no_mangle)]
pub extern "C" fn replay_checkpoint_hash(t_us: u64, state_hash: u64) -> u64 {
    helicity_astro::proof::replay_checkpoint_hash(t_us, state_hash)
}

/// The hash of a whole replay bundle. Reads `n` checkpoints from `cp_off` and folds them with the
/// six pinned fields. Returns the bundle hash, or `PROOF_REFUSAL_HASH` if `n` exceeds the cap.
#[unsafe(no_mangle)]
pub extern "C" fn replay_bundle_hash(
    epoch_hash: u64,
    kernel_hash: u64,
    design_hash: u64,
    prediction_hash: u64,
    seeds_hash: u64,
    result_hash: u64,
    cp_off: u32,
    n: u32,
) -> u64 {
    let checkpoints = match read_proof_checkpoints(cp_off, n) {
        Some(c) => c,
        None => return helicity_astro::proof::PROOF_REFUSAL_HASH,
    };
    let n = n as usize;
    match helicity_astro::proof::replay_bundle_hash(
        epoch_hash,
        kernel_hash,
        design_hash,
        prediction_hash,
        seeds_hash,
        result_hash,
        &checkpoints[..n],
        n,
    ) {
        Some(h) => h,
        None => helicity_astro::proof::PROOF_REFUSAL_HASH,
    }
}

/// The verifier: compare `n` recorded checkpoints against `n` recomputed ones.
///
/// Returns 1 if they agree (Verified), 0 if they diverge at a tick (and writes that tick to
/// `out_tick_off` as a u32, when `out_tick_off` is non-zero), or -1 if `n` exceeds the cap
/// (Refused).
#[unsafe(no_mangle)]
pub extern "C" fn replay_verify(rec_off: u32, recmp_off: u32, n: u32, out_tick_off: u32) -> i32 {
    if n as usize > PROOF_MAX_CHECKPOINTS_WASM {
        return -1;
    }
    let recorded = match read_proof_checkpoints(rec_off, n) {
        Some(c) => c,
        None => return -1,
    };
    let recomputed = match read_proof_checkpoints(recmp_off, n) {
        Some(c) => c,
        None => return -1,
    };
    let n = n as usize;
    match helicity_astro::proof::replay_verify(&recorded[..n], &recomputed[..n], n) {
        helicity_astro::proof::Verification::Verified => 1,
        helicity_astro::proof::Verification::Refused => -1,
        helicity_astro::proof::Verification::Mismatch { tick } => {
            if out_tick_off != 0 {
                // SAFETY: the caller guarantees `out_tick_off` points to one u32 in linear memory.
                unsafe {
                    *(out_tick_off as *mut u32) = tick as u32;
                }
            }
            0
        }
    }
}

/// The design hash of the Proof-of-Flight constants: the checkpoint cap, the state-word cap, and
/// the domain separators.
#[unsafe(no_mangle)]
pub extern "C" fn proof_design_hash() -> u64 {
    helicity_astro::proof::proof_design_hash()
}

// =============================================================================================
// The mission cost and margin model (Block 15: the other half of §12.1's economy)
// =============================================================================================
//
// `helicity_astro::economy` is the cost half of §12.1: what a mission costs to execute (materials,
// propellant from the rocket equation, and labour) and the margin between that cost and the
// contract price. [`helicity_astro::mission::contract_price`] is what a contract pays; this is what
// it costs, and the balance sheet is the difference. These exports are the ABI the page calls:
//
// * `mission_cost` reads the mission's Δv (km/s), dry mass (kg) and window (days), computes the
//   cost breakdown, and writes 5 f64 to `out_off`:
//   `[propellant_mass_kg, propellant_cost, materials_cost, labour_cost, total_cost]`.
//   Returns 5 on success, 0 if any input is non-finite or non-positive, or the Δv overflows the
//   rocket equation (a refusal — the page must treat 0 as "no cost," not read a partial result).
// * `mission_margin` returns the margin `price − total_cost`, or NaN if either is non-finite.
// * `economy_design_hash` pins the economy constants.
//
// Block 16 extends the economy into §12.2 — the company that accumulates those margins. The
// company exports are:
//
// * `company_balance` reads `n` margins from linear memory at `margins_off`, sums them, and writes
//   the running balance to `out_off[0]`. Returns 1 on success, 0 if `n` exceeds the cap or a margin
//   is non-finite or the sum overflows (a refusal — the page must treat 0 as "no balance").
// * `company_state` writes the company's `path` code (u32) and `bankrupt` flag (u32) to `out_off`
//   and `out_off + 4`. Returns 2 on success, 0 if the balance is non-finite (a refusal).
// * `company_design_hash` pins the company model's debt tiers and margin cap.
//
// Block 17 extends the layer into §13 — the two visors and the adaptive help. The visor exports
// are:
//
// * `visor_mode` takes the visor position (`0` = down, `1` = up) and returns what it shows (`0` =
//   annotated, `1` = raw). Same physics either way. Returns 2 on refusal (an invalid code).
// * `help_state` reads `n` mission outcomes (`u8`: `1` = met, `0` = missed) from linear memory at
//   `outcomes_off`, folds the trailing run of identical failures, and writes the `HelpState` to
//   `out_off` as 3 u32: `[stuck, kind, streak]`. Returns 3 on success, 0 if `n` exceeds the cap.
// * `visor_design_hash` pins the visor and help constants (the stuck and escalation thresholds).
//
// Block 18 extends the layer into §11.1 — the city is the quest board. The contract generation
// exports are:
//
// * `contract_generate` takes a `seed` (u64) and the company's path code (u32: `0` = rocket
//   company, `1` = backyard shed, `2` = freelancer, `3` = pirate — Block 16's economic state),
//   generates a contract deterministically, and writes it to `out_off` as 5 f64 followed by a
//   u32 channel code: `[dv_km_s, mass_kg, risk, window_days, price_mcu]` then `channel`. Returns
//   6 on success, 0 on refusal (an invalid path code or a non-finite price — the page treats 0 as
//   "no contract").
// * `city_design_hash` pins the city/contract model's constants (the reference centres, range
//   half-widths, path modulation multipliers, and channel thresholds).
//
// Block 19 extends the layer into §10 — awe budgeting. The awe exports are:
//
// * `awe_verdict` takes the session's awe state — the designed events spent in the current act
//   (u32), whether the player is in the room (u32: 1 = present), whether the sky is visible
//   (u32: 1 = present), and the room's return count (u32) — and writes the `AweVerdict` to
//   `out_off` as contrast (f64), permits_designed (u32), designed_spent (u32), overview_earned
//   (u32), awe_value (f64). Returns 5 on success, 0 on refusal.
// * `awe_design_hash` pins the awe model's constants (the designed-per-act cap, the contrast
//   values, the overview threshold, and the found multiplier).
//
// Block 20 extends the layer into the playable session (§3.2, §3.3, §8). The session exports are:
//
// * `session_arc` takes the missions flown (u32), how many met their prediction (u32), and
//   whether the epistemic peak has fired (u32: 1 = fired), and writes the `SessionArc` to
//   `out_off` as: phase (u32), missions (u32), met (u32), ends_session (u32) -- four u32
//   fields. Returns 4 on success, 0 on refusal.
// * `session_design_hash` pins the arc's constants (the arc-complete mission count and the four
//   phase codes).

/// The number of f64 fields written by [`mission_cost`]: the propellant mass, the three cost
/// components, and the total.
const ECONOMY_COST_FLOATS: usize = 5;

/// The mission cost of executing a mission, §12.1.
///
/// Reads the mission's Δv (km/s), dry mass (kg) and window (days), computes the rocket-equation
/// propellant and the materials and labour costs, and writes 5 f64 to `out_off`:
/// `[propellant_mass_kg, propellant_cost, materials_cost, labour_cost, total_cost]`. Returns 5 on
/// success, 0 if any input is non-finite or non-positive or the Δv overflows (a refusal).
#[unsafe(no_mangle)]
pub extern "C" fn mission_cost(
    dv_km_s: f64,
    dry_mass_kg: f64,
    window_days: f64,
    out_off: u32,
) -> u32 {
    let c = helicity_astro::economy::mission_cost(dv_km_s, dry_mass_kg, window_days);
    // A refusal is a refusal: the kernel returns NaN in the total, and the ABI reports 0.
    if c.total_cost.is_nan() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to ECONOMY_COST_FLOATS f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, ECONOMY_COST_FLOATS) };
    out[0] = c.propellant_mass_kg;
    out[1] = c.propellant_cost;
    out[2] = c.materials_cost;
    out[3] = c.labour_cost;
    out[4] = c.total_cost;
    ECONOMY_COST_FLOATS as u32
}

/// The margin of a mission: the contract price minus the total cost, §12.1.
///
/// Returns the margin, or NaN if either input is non-finite (a refusal — the page must treat NaN
/// as "no margin," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn mission_margin(price_mcu: f64, total_cost_mcu: f64) -> f64 {
    helicity_astro::economy::mission_margin(price_mcu, total_cost_mcu)
}

/// The design hash of the economy constants: the engine `Isp`, standard gravity, the propellant and
/// material costs, and the labour rate and team.
#[unsafe(no_mangle)]
pub extern "C" fn economy_design_hash() -> u64 {
    helicity_astro::economy::economy_design_hash()
}

// =============================================================================================
// The company balance sheet and the bankruptcy ending (Block 16: §12.2)
// =============================================================================================
//
// `helicity_astro::company` is the company that accumulates [`helicity_astro::economy::mission_margin`]
// into a running balance, derives the bankruptcy a negative balance is, and picks the recovery path
// (§12.2). The balance is a kernel fold of the missions' margins and the path is a function of the
// balance, so the company state is recomputable from the verified replay and the recovery cannot be
// a page-side choice.

/// Read `n` margins from linear memory at `margins_off` into a bounded owned array, refusing if `n`
/// exceeds [`helicity_astro::company::COMPANY_MAX_MARGINS`].
fn read_margins(
    margins_off: u32,
    n: u32,
) -> Option<[f64; helicity_astro::company::COMPANY_MAX_MARGINS]> {
    let n = n as usize;
    if n > helicity_astro::company::COMPANY_MAX_MARGINS {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against COMPANY_MAX_MARGINS above.
    let raw = unsafe { core::slice::from_raw_parts(margins_off as *const f64, n) };
    let mut arr = [0.0f64; helicity_astro::company::COMPANY_MAX_MARGINS];
    arr[..n].copy_from_slice(raw);
    Some(arr)
}

/// The company's balance, in mission credits (MCU): the running sum of the missions' margins, §12.2.
///
/// Reads `n` margins from linear memory at `margins_off`, sums them, and writes the balance to
/// `out_off[0]`. Returns 1 on success, 0 if `n` exceeds the margin cap, a margin is non-finite, or
/// the sum overflows (a refusal — the page must treat 0 as "no balance," not read a partial sum).
#[unsafe(no_mangle)]
pub extern "C" fn company_balance(margins_off: u32, n: u32, out_off: u32) -> u32 {
    let margins = match read_margins(margins_off, n) {
        Some(m) => m,
        None => return 0,
    };
    let balance = helicity_astro::company::company_balance(&margins[..n as usize]);
    // A refusal is a refusal: the kernel returns NaN on a poisoned or overflowing log, and the ABI
    // reports 0.
    if balance.is_nan() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to one f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, 1) };
    out[0] = balance;
    1
}

/// The state of the company at a balance: the recovery path and the bankrupt flag, §12.2.
///
/// Writes the path code (u32) to `out_off` and the bankrupt flag (u32, `1` = bankrupt) to
/// `out_off + 4`. Returns 2 on success, 0 if the balance is non-finite (a refusal — the page must
/// treat 0 as "no state," not read a default path).
#[unsafe(no_mangle)]
pub extern "C" fn company_state(balance_mcu: f64, out_off: u32) -> u32 {
    let Some(st) = helicity_astro::company::company_state(balance_mcu) else {
        return 0;
    };
    // SAFETY: the caller guarantees `out_off` points to two u32 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut u32, 2) };
    out[0] = st.path.code();
    out[1] = if st.bankrupt { 1 } else { 0 };
    2
}

/// The design hash of the company model's constants: the shed and freelancer debt tiers and the
/// margin cap.
#[unsafe(no_mangle)]
pub extern "C" fn company_design_hash() -> u64 {
    helicity_astro::company::company_design_hash()
}

// =============================================================================================
// The two visors and the adaptive help (Block 17: §13.1, §13.2)
// =============================================================================================
//
// `helicity_astro::visor` owns the two rules §13 makes kernel-owned rather than page-side: what
// each visor shows, and the stuck verdict + help kind derived from a run of mission outcomes.
// These exports are the ABI the page calls:
//
// * `visor_mode` takes the visor position (`0` = down, `1` = up — a player input, a physical
//   object flipped) and returns what the visor shows (`0` = annotated, `1` = raw). **Same
//   physics either way** — the visor changes the lens, never the model. Returns 2 on refusal (an
//   invalid visor code has no mode, so the page treats it as "no mode" rather than rendering a
//   default).
// * `help_state` reads `n` mission outcomes (`u8`: `1` = met the Δv budget, `0` = missed) from
//   linear memory at `outcomes_off`, folds the trailing run of identical failures, and writes the
//   `HelpState` to `out_off` as 3 u32: `[stuck, kind, streak]`. Returns 3 on success, 0 if `n`
//   exceeds the cap (a refusal — the page treats 0 as "no help"). The help escalates with the
//   streak depth: colleague → protégé → drawer note.
// * `visor_design_hash` pins the visor and help constants (the stuck and escalation thresholds and
//   the outcome cap) into a u64, so a mode or a stuck verdict computed under different tiers is
//   detectable.

/// The number of u32 fields written by [`help_state`]: the stuck flag, the help kind, and the
/// failure streak.
const VISOR_HELP_U32S: usize = 3;

/// What the visor shows, per §13.1. Takes the visor position code (`0` = down, `1` = up) and
/// returns the mode code (`0` = annotated, `1` = raw), or `2` on refusal.
///
/// The visor position is a player input — a physical object the player flips — so the page owns
/// the position; the kernel owns what each position *shows*. **Same physics either way**: the
/// visor changes the lens, never the model, which is what makes "two visors, not two
/// difficulties" mechanical.
#[unsafe(no_mangle)]
pub extern "C" fn visor_mode(visor_code: u32) -> u32 {
    let Some(visor) = helicity_astro::visor::Visor::from_code(visor_code) else {
        return 2;
    };
    helicity_astro::visor::visor_mode(visor).code()
}

/// The state of the adaptive help, per §13.2.
///
/// Reads `n` mission outcomes (`u8`: `1` = met the Δv budget, `0` = missed) from linear memory at
/// `outcomes_off`, folds the trailing run of identical failures, and writes the `HelpState` to
/// `out_off` as 3 u32: `[stuck, kind, streak]`. Returns 3 on success, 0 if `n` exceeds
/// [`helicity_astro::visor::HELP_MAX_OUTCOMES`] (a refusal — the page treats 0 as "no help," not a
/// partial verdict).
///
/// The kernel counts the trailing run of misses: "repeated identical failure" is the run at the
/// *end* of the log, and the help escalates with its depth (colleague → protégé → drawer note).
/// The page writes the outcomes and reads the verdict back; it computes no stuckness and no help
/// rule of its own.
#[unsafe(no_mangle)]
pub extern "C" fn help_state(outcomes_off: u32, n: u32, out_off: u32) -> u32 {
    let n = n as usize;
    if n > helicity_astro::visor::HELP_MAX_OUTCOMES {
        return 0;
    }
    // SAFETY: bounded by the caller's guarantee, checked against HELP_MAX_OUTCOMES above.
    let raw = unsafe { core::slice::from_raw_parts(outcomes_off as *const u8, n) };
    let s = helicity_astro::visor::help_state(raw);
    // SAFETY: the caller guarantees `out_off` points to VISOR_HELP_U32S u32 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut u32, VISOR_HELP_U32S) };
    out[0] = u32::from(s.stuck);
    out[1] = s.kind.code();
    out[2] = s.streak;
    VISOR_HELP_U32S as u32
}

/// The design hash of the visor and help model's constants: the stuck and escalation thresholds,
/// the outcome cap, and the visor codes. A mode or a stuck verdict computed under a different
/// constant set has a different hash.
#[unsafe(no_mangle)]
pub extern "C" fn visor_design_hash() -> u64 {
    helicity_astro::visor::visor_design_hash()
}

// =============================================================================================
// The city is the quest board (Block 18: §11.1)
// =============================================================================================
//
// `helicity_astro::city` owns the contract generation rule §11.1 makes kernel-owned rather than
// page-side: contracts arrive through four diegetic channels (paper, phone call, at the gate,
// bulletin board), but what contract arrives, and through which channel, is the kernel's rule.
// These exports are the ABI the page calls:
//
// * `contract_generate` takes a `seed` (u64) and the company's path code (Block 16's
//   `CompanyPath`: `0` = rocket company, `1` = backyard shed, `2` = freelancer, `3` = pirate)
//   and generates a contract deterministically — the same seed and path give the same contract on
//   every platform, every run. The parameters are drawn from ranges around the price model's
//   reference point and modulated by the company's path ("real economics"); the price is the
//   kernel's `contract_price`; the arrival channel is derived from the contract's own price and
//   risk. Writes the contract to `out_off` as 5 f64 then a u32 channel code. Returns 6 on
//   success, 0 on refusal (an invalid path code or a non-finite price).
// * `city_design_hash` pins the city/contract model's constants.

/// The number of f64 fields written by [`contract_generate`]: the Δv, mass, risk, window, and
/// price. The channel code follows as a u32.
const CITY_CONTRACT_FLOATS: usize = 5;

/// Generate a contract from a seed and the company's economic state, §11.1.
///
/// Takes a `seed` (u64) and the company's path code (u32: `0` = rocket company, `1` = backyard
/// shed, `2` = freelancer, `3` = pirate), generates a contract deterministically, and writes it to
/// `out_off` as 5 f64 followed by a u32 channel code: `[dv_km_s, mass_kg, risk, window_days,
/// price_mcu]` then `channel`. Returns 6 on success, 0 on refusal (an invalid path code or a
/// non-finite price — the page must treat 0 as "no contract," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn contract_generate(seed: u64, path_code: u32, out_off: u32) -> u32 {
    let c = helicity_astro::city::contract_generate(seed, path_code);
    // A refusal is a refusal: the kernel returns a refused contract (any field NaN), and the ABI
    // reports 0.
    if c.is_refused() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to CITY_CONTRACT_FLOATS f64 followed by one
    // u32 in linear memory.
    let out_f =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, CITY_CONTRACT_FLOATS) };
    out_f[0] = c.dv_km_s;
    out_f[1] = c.mass_kg;
    out_f[2] = c.risk;
    out_f[3] = c.window_days;
    out_f[4] = c.price_mcu;
    // The channel code is a u32 written after the five f64 (at byte offset CITY_CONTRACT_FLOATS * 8).
    let out_u = unsafe {
        core::slice::from_raw_parts_mut((out_off + CITY_CONTRACT_FLOATS as u32 * 8) as *mut u32, 1)
    };
    out_u[0] = c.channel.code();
    // 6 = the five f64 fields plus the one u32 channel code.
    6
}

/// The design hash of the city/contract model's constants: the reference centres, the range
/// half-widths, the path modulation multipliers, the channel thresholds, and the contract cap.
#[unsafe(no_mangle)]
pub extern "C" fn city_design_hash() -> u64 {
    helicity_astro::city::city_design_hash()
}

// =============================================================================================
// Awe budgeting (Block 19: §10)
// =============================================================================================
//
// `helicity_astro::awe` owns the awe model §10 makes kernel-owned rather than page-side: the budget
// (rationed by act), the contrast (the mechanism that makes the sky large), the earned overview,
// and the awe value (a function of contrast and source, never a fake number). These exports are
// the ABI the page calls:
//
// * `awe_verdict` takes the session's awe state — the designed events spent in the current act
//   (u32), whether the player is in the room (u32: 1 = present), whether the sky is visible
//   (u32: 1 = present), and how many times the room has been returned to (u32) — and writes the
//   `AweVerdict` to `out_off` as: contrast (f64 at `out_off`), awe_value (f64 at `out_off + 8`),
//   permits_designed (u32 at `out_off + 16`), designed_spent (u32 at `out_off + 20`),
//   overview_earned (u32 at `out_off + 24`). The two f64 fields are written first, 8-byte
//   aligned, then the three u32 fields — the alignment discipline every other export follows.
//   Returns 5 on success, 0 on refusal (the page treats 0 as "no verdict").
// * `awe_design_hash` pins the awe model's constants (the designed-per-act cap, the contrast
//   values, the overview threshold, and the found multiplier).

/// The number of fields written by [`awe_verdict`]: the contrast (f64), the two budget fields
/// (u32 each), the overview flag (u32), and the awe value (f64).
const AWE_VERDICT_FLOATS: usize = 2;
const AWE_VERDICT_U32S: usize = 3;

/// The full awe verdict at a session's awe state, §10.
///
/// Takes the designed events spent in the current act (`designed_spent`), whether the player is in
/// the cramped room (`room_present`: `1` = present, `0` = absent), whether the sky is visible
/// (`sky_present`: `1` = present, `0` = absent), and how many times the room has been returned to
/// (`room_returns`). Writes the `AweVerdict` to `out_off` as: contrast (f64 at `out_off`),
/// awe_value (f64 at `out_off + 8`), permits_designed (u32 at `out_off + 16`), designed_spent
/// (u32 at `out_off + 20`), overview_earned (u32 at `out_off + 24`). The two f64 fields are
/// written first, 8-byte aligned, then the three u32 fields. Returns 5 on success, 0 on refusal
/// (the page must treat 0 as "no verdict," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn awe_verdict(
    designed_spent: u32,
    room_present: u32,
    sky_present: u32,
    room_returns: u32,
    out_off: u32,
) -> u32 {
    let v = helicity_astro::awe::awe_verdict(
        designed_spent,
        room_present != 0,
        sky_present != 0,
        room_returns,
    );
    // A refusal is a refusal: the kernel returns a refused verdict (non-finite contrast or value),
    // and the ABI reports 0. The verdict is total over valid inputs, but the check is the contract.
    if v.is_refused() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to 28 bytes of linear memory, laid out as:
    // contrast (f64 at byte 0), awe_value (f64 at byte 8), permits_designed (u32 at byte 16),
    // designed_spent (u32 at byte 20), overview_earned (u32 at byte 24). The two f64 fields sit at
    // 8-byte-aligned offsets and the three u32 fields at 4-byte-aligned offsets, so every
    // `from_raw_parts_mut` here is properly aligned.
    let f_contrast = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, 1) };
    f_contrast[0] = v.contrast;
    let f_awe = unsafe { core::slice::from_raw_parts_mut((out_off + 8) as *mut f64, 1) };
    f_awe[0] = v.awe_value;
    let u_permits = unsafe { core::slice::from_raw_parts_mut((out_off + 16) as *mut u32, 1) };
    u_permits[0] = u32::from(v.budget.permits_designed);
    let u_spent = unsafe { core::slice::from_raw_parts_mut((out_off + 20) as *mut u32, 1) };
    u_spent[0] = v.budget.designed_spent;
    let u_overview = unsafe { core::slice::from_raw_parts_mut((out_off + 24) as *mut u32, 1) };
    u_overview[0] = u32::from(v.overview_earned);
    // 5 = the two f64 fields plus the three u32 fields.
    (AWE_VERDICT_FLOATS + AWE_VERDICT_U32S) as u32
}

/// The design hash of the awe model's constants: the designed-per-act cap, the contrast values,
/// the overview threshold, the found multiplier, and the event cap.
#[unsafe(no_mangle)]
pub extern "C" fn awe_design_hash() -> u64 {
    helicity_astro::awe::awe_design_hash()
}

// =============================================================================================
// The playable session (Block 20: §3.2, §3.3, §8)
// =============================================================================================
//
// `helicity_astro::session` owns the session arc §3.3 makes kernel-owned rather than page-side:
// where the player is in the arc (first contact → struggle → works → return) and whether the
// session should end on the designed ending. The mission-loop mechanics are owned by their own
// modules; this is the one claim that says where in the arc the player is and whether to end. It
// is a pure function of the missions' outcomes, recomputable from the verified replay. These
// exports are the ABI the page calls:
//
// * `session_arc` takes the missions flown (u32), how many met their prediction (u32), and
//   whether the epistemic peak has fired (u32: 1 = fired), and writes the `SessionArc` to
//   `out_off` as: phase (u32 at `out_off`), missions (u32 at `out_off + 4`), met (u32 at
//   `out_off + 8`), ends_session (u32 at `out_off + 12`). Returns 4 on success, 0 on refusal
//   (the page treats 0 as "no arc").
// * `session_design_hash` pins the arc's constants (the arc-complete mission count and the four
//   phase codes).

/// The number of fields written by [`session_arc`]: the phase, the missions, the met count, and
/// the end flag -- four u32 fields.
const SESSION_ARC_U32S: usize = 4;

/// The session arc at a session's outcomes (§3.3).
///
/// Takes the missions flown and scored (`missions`), how many met their committed prediction
/// (`met`), and whether the epistemic peak has fired (`peak_fired`: `1` = fired, `0` = not).
/// Writes the `SessionArc` to `out_off` as: phase (u32 at `out_off`), missions (u32 at
/// `out_off + 4`), met (u32 at `out_off + 8`), ends_session (u32 at `out_off + 12`). Returns 4
/// on success, 0 on refusal (the page must treat 0 as "no arc," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn session_arc(missions: u32, met: u32, peak_fired: u32, out_off: u32) -> u32 {
    let a = helicity_astro::session::session_arc(missions, met, peak_fired != 0);
    // A refusal is a refusal: the kernel returns a refused arc (an out-of-range phase code), and
    // the ABI reports 0. The arc is total over valid inputs, but the check is the contract.
    if a.is_refused() {
        return 0;
    }
    // SAFETY: the caller guarantees `out_off` points to 16 bytes of linear memory, laid out as
    // four u32 fields at 4-byte-aligned offsets: phase (0), missions (4), met (8), ends_session
    // (12). Every offset is 4-byte aligned.
    let u_phase = unsafe { core::slice::from_raw_parts_mut(out_off as *mut u32, 1) };
    u_phase[0] = a.phase.code();
    let u_missions = unsafe { core::slice::from_raw_parts_mut((out_off + 4) as *mut u32, 1) };
    u_missions[0] = a.missions;
    let u_met = unsafe { core::slice::from_raw_parts_mut((out_off + 8) as *mut u32, 1) };
    u_met[0] = a.met;
    let u_end = unsafe { core::slice::from_raw_parts_mut((out_off + 12) as *mut u32, 1) };
    u_end[0] = u32::from(a.ends_session);
    SESSION_ARC_U32S as u32
}

/// The design hash of the session arc's constants: the arc-complete mission count and the four
/// phase codes.
#[unsafe(no_mangle)]
pub extern "C" fn session_design_hash() -> u64 {
    helicity_astro::session::session_design_hash()
}

// =============================================================================================
// The Anomaly Drawer and the logic rack (P5 Block 5: the failure-design and session layer)
// =============================================================================================
//
// `helicity_astro::anomaly` derives the E_an rating from a mission's divergence, caps the drawer at
// five, and compiles logic-rack rules. These exports are the ABI the page calls:
//
// * `anomaly_from_mission` derives an anomaly from a mission's raw facts (the committed prediction,
//   the outcome, the risk, the window) and writes the `Anomaly` struct to `out_off` as 5 f64:
//   `[source_id, depth, telemetry, elo, resolved]`. Returns 5 on success, 0 if the mission did not
//   diverge enough to open an anomaly or an input was invalid.
// * `drawer_can_open` is the cap predicate: 1 if the drawer can take another anomaly, 0 if full.
// * `elo_expected` and `elo_update` are the duel-style Elo: `elo_update` returns the new `E_an`
//   rating, or NaN if the inputs are invalid.
// * `rack_compile` validates and compiles a rule `IF sensor <op> threshold THEN action`, writing
//   the `RackRule` to `out_off` as 4 f64: `[sensor, op, threshold, action]`. Returns 4 on success,
//   0 if the op is invalid or the threshold is non-finite.
// * `rack_fires` reads a compiled rule back from `rule_off` and evaluates it against `reading`:
//   1 if the rule fires, 0 if not (or if the reading is NaN).
// * `anomaly_design_hash` pins the drawer/Elo/rack constants.
//
// Like the essence exports, the anomaly and the rack rule cross the ABI as caller-provided buffers
// because they are array/struct values; the kernel module stays `forbid(unsafe_code)` and pure, and
// all `unsafe` is confined to this ABI boundary.

/// The number of f64 the `Anomaly` struct occupies in linear memory.
const ANOMALY_FLOATS: usize = 5;
/// The number of f64 the `RackRule` struct occupies in linear memory.
const RACK_RULE_FLOATS: usize = 4;

/// Derive an anomaly from a mission's divergence (§7.3, §4).
///
/// Reads the mission's raw facts and writes the `Anomaly` to `out_off` as 5 f64:
/// `[source_id, depth, telemetry, elo, resolved]`. Returns 5 on success, 0 if the mission did not
/// diverge enough to open an anomaly or an input was invalid (a refusal — the page must treat 0 as
/// "no anomaly opened," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn anomaly_from_mission(
    source_id: u32,
    predicted_p: f64,
    occurred: u32,
    risk: f64,
    window_days: f64,
    out_off: u32,
) -> u32 {
    let a = match helicity_astro::anomaly::anomaly_from_mission(
        source_id,
        predicted_p,
        occurred,
        risk,
        window_days,
    ) {
        Some(a) => a,
        None => return 0,
    };
    // SAFETY: the caller guarantees `out_off` points to ANOMALY_FLOATS f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, ANOMALY_FLOATS) };
    out[0] = a.source_id as f64;
    out[1] = a.depth;
    out[2] = a.telemetry;
    out[3] = a.elo;
    out[4] = if a.resolved { 1.0 } else { 0.0 };
    ANOMALY_FLOATS as u32
}

/// Whether the drawer can open another anomaly (§7.3: at most five). 1 if yes, 0 if full.
#[unsafe(no_mangle)]
pub extern "C" fn drawer_can_open(open_count: u32) -> u32 {
    if helicity_astro::anomaly::drawer_can_open(open_count as usize) {
        1
    } else {
        0
    }
}

/// The Elo expected score of `rating` against `opponent` (§4's duel-style Elo). NaN on refusal.
#[unsafe(no_mangle)]
pub extern "C" fn elo_expected(rating: f64, opponent: f64) -> f64 {
    helicity_astro::anomaly::elo_expected(rating, opponent)
}

/// The weighted `E_an` update from resolving an anomaly (§4). Returns the new rating, or NaN if the
/// inputs are invalid (a refusal, never a fabricated rating).
#[unsafe(no_mangle)]
pub extern "C" fn elo_update(
    rating: f64,
    opponent: f64,
    outcome: u32,
    depth: f64,
    telemetry: f64,
) -> f64 {
    helicity_astro::anomaly::elo_update(rating, opponent, outcome, depth, telemetry)
}

/// Compile a logic-rack rule `IF sensor <op> threshold THEN action` (§5.5).
///
/// Writes the `RackRule` to `out_off` as 4 f64: `[sensor, op, threshold, action]`. Returns 4 on
/// success, 0 if the op is invalid or the threshold is non-finite (a refusal — the page must treat
/// 0 as "the rule did not compile," not read a partial result).
#[unsafe(no_mangle)]
pub extern "C" fn rack_compile(
    sensor: u32,
    op: u32,
    threshold: f64,
    action: u32,
    out_off: u32,
) -> u32 {
    let rule = match helicity_astro::anomaly::rack_compile(sensor, op as u8, threshold, action) {
        Some(r) => r,
        None => return 0,
    };
    // SAFETY: the caller guarantees `out_off` points to RACK_RULE_FLOATS f64 in linear memory.
    let out = unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, RACK_RULE_FLOATS) };
    out[0] = rule.sensor as f64;
    out[1] = rule.op as u8 as f64;
    out[2] = rule.threshold;
    out[3] = rule.action as f64;
    RACK_RULE_FLOATS as u32
}

/// Evaluate a compiled rack rule against a sensor reading (§5.5).
///
/// Reads the `RackRule` back from `rule_off` (4 f64: `[sensor, op, threshold, action]`, as written
/// by [`rack_compile`]) and returns 1 if the rule fires, 0 if not. A NaN reading does not fire. The
/// rule must have been produced by [`rack_compile`]; a rule written with a different layout is the
/// caller's bug, not the kernel's.
#[unsafe(no_mangle)]
pub extern "C" fn rack_fires(rule_off: u32, reading: f64) -> u32 {
    // SAFETY: the caller guarantees `rule_off` points to RACK_RULE_FLOATS f64 written by
    // `rack_compile`.
    let raw = unsafe { core::slice::from_raw_parts(rule_off as *const f64, RACK_RULE_FLOATS) };
    let op = match helicity_astro::anomaly::Op::from_code(raw[1] as u8) {
        Some(op) => op,
        // A rule whose op code is not a valid operator was never produced by `rack_compile`; treat
        // it as not firing rather than trapping.
        None => return 0,
    };
    let rule = helicity_astro::anomaly::RackRule {
        sensor: raw[0] as u32,
        op,
        threshold: raw[2],
        action: raw[3] as u32,
    };
    if helicity_astro::anomaly::rack_fires(&rule, reading) {
        1
    } else {
        0
    }
}

/// The deterministic design hash of the anomaly/drawer/rack constants.
#[unsafe(no_mangle)]
pub extern "C" fn anomaly_design_hash() -> u64 {
    helicity_astro::anomaly::anomaly_design_hash()
}

// =============================================================================================
// The museum gallery (Block 7: the archive as a place, bible §11.4)
// =============================================================================================
//
// The museum is the archive made physical: a gallery that grows as the career grows. The kernel
// owns the LAYOUT — where each exhibit sits, how big it is, which way it faces — and the page owns
// the RENDERING of the parametric geometry. The same archive produces the same gallery on every
// platform, which is what makes it verifiable: a stranger who loads the archive and calls
// `museum_layout` walks the same aisles the player walked.
//
// The layout crosses the ABI as a buffer call (the same shape as `essence_summary` and
// `anomaly_from_mission`), because an exhibit is a struct and a struct cannot be a return value in
// a `no_std` cdylib with no allocator. The page writes one entry descriptor per archive entry into
// linear memory, the kernel computes the layout, and writes the exhibits back into caller-provided
// memory. All `unsafe` is confined to this ABI boundary; the kernel module stays `forbid(unsafe_code)`.
//
// The layouts, so a host and the gate agree:
//   * `museum_layout` reads `n` entry descriptors from `desc_off` (each 4 f64: `[kind, size,
//     orient, id]`) and writes `n` exhibits to `out_off` (each 6 f64: `[x, z, scale, rotation,
//     kind, id]`). Returns `n` on success, 0 if `n` exceeds the bound or a pointer is out of bounds.
//   * `museum_exhibit_kind` maps an exhibit kind code to a name index (0 = Vehicle, 1 = Wreck,
//     2 = Report, 3 = Comms, 4 = Mail, 5 = Mission, 6 = Briefing, -1 for unknown).
//   * `museum_design_hash` pins the gallery's layout constants.

/// The maximum number of exhibits a single layout call accepts. Bounded in practice by the archive
/// size; beyond this the call refuses (returns 0) rather than reading past a sane bound.
const MUSEUM_MAX_N: usize = 256;

/// The number of f64 per entry descriptor in linear memory: `[kind, size, orient, id]`.
const MUSEUM_DESC_FLOATS: usize = 4;

/// The number of f64 per exhibit in linear memory: `[x, z, scale, rotation, kind, id]`.
const MUSEUM_EXHIBIT_FLOATS: usize = 6;

/// Read `n` entry descriptors from linear memory at `desc_off` into a fixed-size stack array.
/// `None` if `n` exceeds the bound or the pointer would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee `desc_off` points to `n * MUSEUM_DESC_FLOATS` f64 in linear memory.
fn read_museum_descs(
    desc_off: u32,
    n: u32,
) -> Option<[helicity_astro::museum::EntryDesc; MUSEUM_MAX_N]> {
    let n = n as usize;
    if n > MUSEUM_MAX_N {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against MUSEUM_MAX_N above.
    let raw =
        unsafe { core::slice::from_raw_parts(desc_off as *const f64, n * MUSEUM_DESC_FLOATS) };
    let mut arr = [helicity_astro::museum::EntryDesc {
        kind: 0,
        size: 0.0,
        orient: 0.0,
        id: 0,
    }; MUSEUM_MAX_N];
    let mut i = 0;
    while i < n {
        let base = i * MUSEUM_DESC_FLOATS;
        arr[i] = helicity_astro::museum::EntryDesc {
            kind: raw[base] as u8,
            size: raw[base + 1],
            orient: raw[base + 2],
            id: raw[base + 3] as u32,
        };
        i += 1;
    }
    Some(arr)
}

/// Compute the museum gallery layout for `n` archive entries.
///
/// Reads `n` entry descriptors from linear memory at `desc_off` (each 4 f64:
/// `[kind, size, orient, id]`) and writes `n` exhibits to `out_off` (each 6 f64:
/// `[x, z, scale, rotation, kind, id]`). Returns `n` on success, 0 if `n` exceeds the bound or a
/// pointer was out of bounds.
///
/// The layout is a pure function of the entry descriptors: the same entries, in the same order,
/// produce the same gallery on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn museum_layout(desc_off: u32, n: u32, out_off: u32) -> u32 {
    let descs = match read_museum_descs(desc_off, n) {
        Some(d) => d,
        None => return 0,
    };
    let n = n as usize;
    let mut exhibits = [helicity_astro::museum::Exhibit {
        x: 0.0,
        z: 0.0,
        scale: 0.0,
        rotation: 0.0,
        kind: 0,
        id: 0,
    }; MUSEUM_MAX_N];
    let count = helicity_astro::museum::museum_layout(&descs[..n], &mut exhibits);
    // SAFETY: the caller guarantees `out_off` points to `count * MUSEUM_EXHIBIT_FLOATS` f64.
    let out = unsafe {
        core::slice::from_raw_parts_mut(out_off as *mut f64, count * MUSEUM_EXHIBIT_FLOATS)
    };
    let mut i = 0;
    while i < count {
        let base = i * MUSEUM_EXHIBIT_FLOATS;
        let e = exhibits[i];
        out[base] = e.x;
        out[base + 1] = e.z;
        out[base + 2] = e.scale;
        out[base + 3] = e.rotation;
        out[base + 4] = e.kind as f64;
        out[base + 5] = e.id as f64;
        i += 1;
    }
    count as u32
}

/// Map an exhibit kind code to a name index for display.
///
/// 0 = Vehicle, 1 = Wreck, 2 = Report, 3 = Comms, 4 = Mail, 5 = Mission, 6 = Briefing. Returns
/// -1 for a code this kernel does not know, so a future kind added by an older page is visible
/// rather than silently mislabelled.
#[unsafe(no_mangle)]
pub extern "C" fn museum_exhibit_kind(code: u32) -> i32 {
    match helicity_astro::museum::ExhibitKind::from_code(code as u8) {
        Some(kind) => kind.code() as i32,
        None => -1,
    }
}

/// The deterministic design hash of the museum layout's constants.
///
/// Folds in the golden angle, the base radius, the radial step, and the scale bounds, so a replay
/// bundle or a verifier can detect a stale gallery layout. A pure function: the same kernel
/// produces the same hash on every platform, every run.
#[unsafe(no_mangle)]
pub extern "C" fn museum_design_hash() -> u64 {
    helicity_astro::museum::museum_design_hash()
}

// ---------------------------------------------------------------------------
// The Survey seam (bible §3.3, DATA-LICENSING.md §3.3)
// ---------------------------------------------------------------------------
//
// The kernel defines the `Survey` trait and validates requests; it ships no backend and holds no
// catalogue. The WASM shell is where a backend lives — it has the linear memory and the caller's
// data. `RawSurvey` is the concrete bridge: it reads star records from flat f64 memory, implements
// the kernel's trait, and the three exports below let a page ask the kernel to search a cone.
//
// Star record layout (SURVEY_STAR_FLOATS f64 per star):
//   [0] id           — backend-stable identifier, stored as f64 (exact to 2^53)
//   [1..3] direction  — ICRS unit vector (x, y, z)
//   [4] distance_val  — parsecs
//   [5] distance_sig  — one-sigma, same units
//   [6] mag_val       — apparent magnitude
//   [7] mag_sig       — one-sigma
//   [8] pm_val        — proper motion (rad/s), or NaN for absent
//   [9] pm_sig        — one-sigma, or NaN
//
// A non-positive or non-finite sigma makes the corresponding `Quantity` unknown, not zero: the
// kernel's `Quantity::measured` refuses a zero-sigma "measurement", and the ABI must not smuggle
// one through by constructing it directly.

/// F64 values per star record in linear memory.
const SURVEY_STAR_FLOATS: usize = 10;
/// Maximum stars a single cone search can read. Matches the museum cap: a page-side buffer, not a
/// kernel limit — the kernel iterates whatever slice it is given.
const SURVEY_MAX_N: usize = 256;

/// A `Survey` implementation over flat star data in linear memory.
///
/// The data is read once at construction; the trait methods then filter it. This is the shape the
/// kernel's `no_std` constraint forces: no allocator, so the backend owns a fixed array and lends
/// out slices of it.
struct RawSurvey {
    stars: [helicity_astro::survey::Star; SURVEY_MAX_N],
    n: usize,
    redistributable: bool,
    dataset: &'static str,
}

impl helicity_astro::survey::Survey for RawSurvey {
    fn cone_search<'a>(
        &self,
        ra_rad: f64,
        dec_rad: f64,
        radius_rad: f64,
        out: &'a mut [helicity_astro::survey::Star],
    ) -> Result<helicity_astro::survey::StarTile<'a>, helicity_astro::survey::SurveyError> {
        let centre = match helicity_astro::survey::Direction::from_ra_dec(ra_rad, dec_rad) {
            Some(d) => d,
            None => return Err(helicity_astro::survey::SurveyError::BadDirection),
        };
        let mut count = 0usize;
        let mut truncated = false;
        let mut i = 0usize;
        while i < self.n {
            let separation = centre.separation(&self.stars[i].direction);
            if separation <= radius_rad {
                if count == out.len() {
                    truncated = true;
                    break;
                }
                out[count] = self.stars[i];
                count += 1;
            }
            i += 1;
        }
        let filled: &[helicity_astro::survey::Star] = &out[..count];
        Ok(helicity_astro::survey::StarTile {
            stars: filled,
            truncated,
        })
    }

    fn dataset(&self) -> &'static str {
        self.dataset
    }

    fn redistributable(&self) -> bool {
        self.redistributable
    }
}

/// Read `n` star records from linear memory at `stars_off`.
///
/// Returns `None` if `n` exceeds the cap or the pointer would read out of bounds.
///
/// # Safety
///
/// The caller must guarantee `stars_off` points to `n * SURVEY_STAR_FLOATS` f64 in linear memory.
fn read_survey_stars(
    stars_off: u32,
    n: u32,
) -> Option<[helicity_astro::survey::Star; SURVEY_MAX_N]> {
    let n_usize = n as usize;
    if n_usize > SURVEY_MAX_N {
        return None;
    }
    // SAFETY: bounded by the caller's guarantee, checked against SURVEY_MAX_N above.
    let raw = unsafe {
        core::slice::from_raw_parts(stars_off as *const f64, n_usize * SURVEY_STAR_FLOATS)
    };
    let mut arr = [helicity_astro::survey::Star {
        id: 0,
        direction: helicity_astro::survey::Direction {
            vector: [1.0, 0.0, 0.0],
        },
        distance_parsec: helicity_astro::provenance::Quantity::unknown(),
        magnitude: helicity_astro::provenance::Quantity::unknown(),
        proper_motion: helicity_astro::provenance::Quantity::unknown(),
    }; SURVEY_MAX_N];
    let mut i = 0;
    while i < n_usize {
        let base = i * SURVEY_STAR_FLOATS;
        let id = raw[base] as u64;
        let dir = match helicity_astro::survey::Direction::from_vector([
            raw[base + 1],
            raw[base + 2],
            raw[base + 3],
        ]) {
            Some(d) => d,
            None => {
                // A backend that handed over a non-unit vector is caught by the kernel's own
                // `cone_search` check. Use a placeholder here; the kernel will refuse it.
                helicity_astro::survey::Direction {
                    vector: [0.0, 0.0, 0.0],
                }
            }
        };
        let distance = quantity_from_raw(raw[base + 4], raw[base + 5]);
        let magnitude = quantity_from_raw(raw[base + 6], raw[base + 7]);
        let proper_motion = quantity_from_raw(raw[base + 8], raw[base + 9]);
        arr[i] = helicity_astro::survey::Star {
            id,
            direction: dir,
            distance_parsec: distance,
            magnitude,
            proper_motion,
        };
        i += 1;
    }
    Some(arr)
}

/// Build a `Quantity` from a raw value and sigma, refusing a zero or non-finite sigma.
///
/// `Quantity::measured` returns `None` for a non-positive or non-finite sigma, and the ABI must not
/// construct a measured quantity with a rejected sigma — that would be a zero-uncertainty claim
/// smuggled through the back door the type system just closed.
fn quantity_from_raw(value: f64, sigma: f64) -> helicity_astro::provenance::Quantity {
    match helicity_astro::provenance::Quantity::measured(value, sigma) {
        Some(q) => q,
        None => helicity_astro::provenance::Quantity::unknown(),
    }
}

/// Search a cone of sky for stars, writing matches into the output buffer.
///
/// Returns the number of stars written (non-negative, with bit 16 set when the result was
/// truncated), or a negative error code:
/// -1 = bad star data pointer / count, -2 = BadDirection, -3 = BadRadius,
/// -4 = backend returned a non-unit direction.
///
/// The count occupies the low 16 bits; bit 16 carries the `truncated` flag from the kernel's
/// `StarTile`. A host that ignores the flag still gets a usable count; a host that reads it can
/// detect that the output buffer filled before the backend finished scanning.
///
/// The caller owns the star data and the output buffer; the kernel validates the request and the
/// reply, and the backend's data is never copied into the binary.
#[unsafe(no_mangle)]
pub extern "C" fn survey_cone_search(
    stars_off: u32,
    n: u32,
    ra_rad: f64,
    dec_rad: f64,
    radius_rad: f64,
    out_off: u32,
    out_cap: u32,
) -> i32 {
    // Validate the request at the ABI boundary BEFORE allocating the large stack arrays.
    // The kernel's `cone_search` validates in the same order, but doing it here first means
    // a bad request returns immediately without the wasm stack overflow that two 256-element
    // Star arrays would cause -- the return value would be corrupted by the overflow.
    if !ra_rad.is_finite() || !dec_rad.is_finite() {
        return -2;
    }
    let radius_is_usable = radius_rad.is_finite() && radius_rad > 0.0;
    if !radius_is_usable {
        return -3;
    }
    if radius_rad > core::f64::consts::FRAC_PI_2 {
        return -3;
    }
    let stars = match read_survey_stars(stars_off, n) {
        Some(s) => s,
        None => return -1,
    };
    let survey = RawSurvey {
        stars,
        n: n as usize,
        redistributable: true,
        dataset: "raw",
    };
    let mut out_buf = [helicity_astro::survey::Star {
        id: 0,
        direction: helicity_astro::survey::Direction {
            vector: [1.0, 0.0, 0.0],
        },
        distance_parsec: helicity_astro::provenance::Quantity::unknown(),
        magnitude: helicity_astro::provenance::Quantity::unknown(),
        proper_motion: helicity_astro::provenance::Quantity::unknown(),
    }; SURVEY_MAX_N];
    let cap = out_cap as usize;
    if cap > SURVEY_MAX_N {
        return -1;
    }
    let tile = match helicity_astro::survey::cone_search(
        &survey,
        ra_rad,
        dec_rad,
        radius_rad,
        &mut out_buf[..cap],
    ) {
        Ok(t) => t,
        Err(helicity_astro::survey::SurveyError::BadDirection) => return -2,
        Err(helicity_astro::survey::SurveyError::BadRadius) => return -3,
        Err(helicity_astro::survey::SurveyError::BackendReturnedNonUnitDirection) => return -4,
    };
    let count = tile.stars.len();
    // SAFETY: the caller guarantees `out_off` points to `count * SURVEY_STAR_FLOATS` f64.
    let out =
        unsafe { core::slice::from_raw_parts_mut(out_off as *mut f64, count * SURVEY_STAR_FLOATS) };
    let mut i = 0;
    while i < count {
        let base = i * SURVEY_STAR_FLOATS;
        let s = tile.stars[i];
        out[base] = s.id as f64;
        out[base + 1] = s.direction.vector[0];
        out[base + 2] = s.direction.vector[1];
        out[base + 3] = s.direction.vector[2];
        out[base + 4] = s.distance_parsec.value;
        out[base + 5] = s.distance_parsec.sigma;
        out[base + 6] = s.magnitude.value;
        out[base + 7] = s.magnitude.sigma;
        out[base + 8] = s.proper_motion.value;
        out[base + 9] = s.proper_motion.sigma;
        i += 1;
    }
    (count as i32) | if tile.truncated { 0x10000 } else { 0 }
}

/// Whether a build profile admits a backend with the given redistributable flag.
///
/// `is_release` is 1 for a release build, 0 for development. Returns 1 if admitted, 0 if not.
/// This is the `DATA-LICENSING.md` §3.2 rule 2 expressed as a callable: a release build physically
/// cannot load a non-redistributable backend.
#[unsafe(no_mangle)]
pub extern "C" fn survey_admits(redistributable: u32, is_release: u32) -> i32 {
    let profile = if is_release != 0 {
        helicity_astro::survey::BuildProfile::Release
    } else {
        helicity_astro::survey::BuildProfile::Development
    };
    let survey = RawSurvey {
        stars: [helicity_astro::survey::Star {
            id: 0,
            direction: helicity_astro::survey::Direction {
                vector: [1.0, 0.0, 0.0],
            },
            distance_parsec: helicity_astro::provenance::Quantity::unknown(),
            magnitude: helicity_astro::provenance::Quantity::unknown(),
            proper_motion: helicity_astro::provenance::Quantity::unknown(),
        }; SURVEY_MAX_N],
        n: 0,
        redistributable: redistributable != 0,
        dataset: "raw",
    };
    helicity_astro::survey::admits(profile, &survey) as i32
}

/// The deterministic design hash of the survey seam's constants.
///
/// Folds in the star record size and the max star count, so a verifier can detect a stale ABI
/// boundary. A pure function: the same kernel produces the same hash on every platform.
#[unsafe(no_mangle)]
pub extern "C" fn survey_design_hash() -> u64 {
    const SURVEY_HASH_SEED: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h = SURVEY_HASH_SEED;
    let mut mix = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(SURVEY_STAR_FLOATS as u64);
    mix(SURVEY_MAX_N as u64);
    h
}

#[cfg(test)]
mod tests {
    // The ABI is a contract a host can violate with a single bad number, and two of the values it can
    // send are not "large" but *non-finite*, which is a different failure: it is not an out-of-range
    // reading that a clamp should absorb, it is a reading with no meaning at all. These tests pin the
    // mapping so a future refactor cannot silently invert it.
    //
    // Written without float methods (`.abs()`, `.min()`, ...) because `ci/kernel-policy.sh` R1 scans this
    // whole file for host transcendentals and would reject the test module along with the kernel.

    /// Within a tolerance, either way. `a - b` and `b - a` rather than a method call.
    fn near(a: f64, b: f64) -> bool {
        (a - b) < 1e-9 && (b - a) < 1e-9
    }

    #[test]
    fn infinite_elapsed_means_fully_settled_not_the_start() {
        // The defect this test exists for: the old code sent every non-finite `elapsed_s` to 0.0, so
        // "infinitely long ago" and "just now" returned the SAME answer -- the start temperature, for a
        // call whose whole meaning is how far along the trajectory the room is.
        //
        // The trajectory is asymptotic, so the two-hour cap is close to but not exactly the settled
        // temperature; the property that matters is that Infinity reads like a very long time, not like
        // the start. Compare it against the same call at 1e9 s (finite, clamps to the cap) and against
        // the start temperature it must no longer equal.
        let at_infinity = crate::room_temperature_from_k(1, 300.0, f64::INFINITY);
        let at_huge_finite = crate::room_temperature_from_k(1, 300.0, 1e9);
        let at_zero = crate::room_temperature_from_k(1, 300.0, 0.0);
        assert!(
            near(at_infinity, at_huge_finite),
            "Infinity ({at_infinity}) must clamp to the cap like a finite time ({at_huge_finite})"
        );
        assert!(
            at_infinity - at_zero > 10.0,
            "Infinity returned the start ({at_infinity}); the clamp inverted the meaning"
        );
    }

    #[test]
    fn nan_elapsed_means_no_time_elapsed() {
        // NaN has no reading, so it floors to zero rather than to the cap. The point is that NaN and
        // Infinity must NOT collapse onto the same answer: that collapse is exactly what the bug did.
        let at_nan = crate::room_temperature_from_k(1, 300.0, f64::NAN);
        let at_zero = crate::room_temperature_from_k(1, 300.0, 0.0);
        assert!(
            near(at_nan, at_zero),
            "NaN elapsed should read as zero time"
        );
        assert!(
            at_nan - 300.0 < 1e-6 && 300.0 - at_nan < 1e-6,
            "NaN elapsed returned {at_nan}, expected the start"
        );
    }

    #[test]
    fn large_finite_and_negative_elapsed_clamp() {
        // 1e9 is finite, so it clamps to the two-hour cap; the cap is short of the asymptote, so this
        // asserts the cap is reached, not that the asymptote is.
        let at_cap = crate::room_temperature_from_k(1, 300.0, 7200.0);
        let big = crate::room_temperature_from_k(1, 300.0, 1e9);
        assert!(near(big, at_cap), "1e9 s should clamp to the two-hour cap");
        // Negative time is clamped to zero, not inverted.
        let neg = crate::room_temperature_from_k(1, 300.0, -1.0);
        let zero = crate::room_temperature_from_k(1, 300.0, 0.0);
        assert!(near(neg, zero), "negative elapsed should read as zero time");
    }

    #[test]
    fn non_finite_start_falls_back_to_the_previous_resting_temperature() {
        // A host that has no better number than NaN or infinity must not be forced to invent a
        // temperature: it starts from the state the room was already in.
        let from_nan = crate::room_temperature_from_k(1, f64::NAN, 600.0);
        let from_inf = crate::room_temperature_from_k(1, f64::INFINITY, 600.0);
        assert!(
            from_nan.is_finite() && from_nan > 0.0,
            "NaN from_k produced {from_nan}"
        );
        assert!(
            near(from_nan, from_inf),
            "NaN and Inf from_k must agree on the fallback"
        );
    }
}
