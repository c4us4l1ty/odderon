//! The street: the world outside the window, as the kernel's own dimensions
//!
//! R5 of `docs/ROOM-DEPTH.md`. The exterior -- the verge, the road, the terrace, the poles and the wire
//! between them -- used to be forty lines of GLSL with its dimensions written into the shader, where
//! nothing could check them and where the room's separate literals for its window wall would have let the
//! street drift away from the wall it hangs off. `helicity_astro::street` owns the dimensions now and
//! derives what is derivable, and these are the numbers the page paints with. All of them are FLAT
//! exports: the page asks once per frame, and a struct in the ABI would need pointer writes this crate
//! does not do (see `orbit_state_x` for why).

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
/// and every [`crate::street::street_pole_span_m`] after it, so the composition the kernel documents is the
/// one in the frame.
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

/// The low 32 bits of [`crate::street::street_design_hash_u64`]. See there for why the hash is split.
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
