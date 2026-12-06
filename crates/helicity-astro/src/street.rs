//! The street outside the window: the geometry the exterior is built from, as numbers.
//!
//! ## Why this is a kernel module and not forty lines of GLSL
//!
//! R5 of `docs/ROOM-DEPTH.md` is a *painting* rung — power lines, a tiled roof, corrugated siding, grass
//! — and the temptation is to hang it in the shader as literals. The project's rule is against exactly
//! that: **nothing is drawn that has no state**, and a number written into a shader is a number nothing
//! can check. The street's state is a handful of dimensions — how deep the verge is, how wide the road,
//! how tall the houses, where the poles stand and how far the wire between them sags — and those are the
//! things an eye reads as *scale*. They also have to agree with each other: a 7 m road in front of 5.2 m
//! eaves is a different place from a 12 m road in front of 3 m eaves, and nothing in a shader would
//! notice if the two were chosen separately.
//!
//! So the module owns them, derives what is derivable ([`Street::sag_m`] from the attachment height and
//! the clearance, [`Street::ridge_m`] from the eaves and the pitch, [`Street::verge_fraction`] from the
//! widths), and publishes a design hash.
//!
//! ## The physics that IS here
//!
//! * **The sag is not a taste value.** A wire is strung from an attachment at [`WIRE_ATTACH_M`] and must
//!   hold a clearance of [`WIRE_CLEARANCE_M`] over the road, so the sag it is allowed is exactly the
//!   difference — [`Street::sag_m`]. A line is hung at that limit because tension is lowest there, which
//!   is why real lines *look* slack rather than tight.
//! * **The wire is a catenary**, `a·cosh(x/a) − a`, solved for `a` from the span and the sag. Not a
//!   parabola: at 40 m of span and 0.9 m of sag the two differ by a few centimetres, but they differ in
//!   *shape* at the ends, and that is the one thing the eye uses to tell a slack line from a tight one.
//! * **The pole span is authored, and this says so.** A span is set by the conductor's tension limit —
//!   a material property (weight per metre over allowable tension) that this project does not model.
//!   Rather than fake a derivation, [`POLE_SPAN_M`] is pinned at the reference's own spacing and folded
//!   into the hash, and the module is explicit that it is a choice.
//!
//! ## What this module deliberately does not do
//!
//! It does not describe *looks*: no colours, no materials, no "corrugated" flag. Those are the page's,
//! and `ART-DIRECTION.md` owns them. It describes **where things are and how big**, which is the part a
//! picture cannot check by looking at itself.

use helicity_dmath::{cosh, fabs, is_finite};

// =============================================================================================
// The pinned constants
// =============================================================================================

/// Clearance from the road surface to the lowest point of a distribution wire, metres. A line over a
/// road lorries use holds this at its worst (hottest, most sagged) condition.
pub const WIRE_CLEARANCE_M: f64 = 5.5;

/// Where the conductors attach to the pole, metres above the road. A 7 m pole with its top 0.6 m above
/// the cross-arm's wires.
pub const WIRE_ATTACH_M: f64 = 6.4;

/// The pole's total height above the road, metres.
pub const POLE_TOP_M: f64 = 7.0;

/// Pole spacing along the street, metres.
///
/// **Authored, not derived, and that is the honest statement.** A span is set by the conductor's
/// allowable tension over its weight per metre; this project models no conductor material, so any
/// "derivation" here would be arithmetic dressed up as physics. It is pinned at the reference's own
/// spacing, which is also the span at which the catenary is visibly not a parabola, and it is folded
/// into [`street_design_hash`] so a street strung at a different spacing is detectable.
pub const POLE_SPAN_M: f64 = 40.0;

/// Where the nearest pole stands, metres from the window's centre line.
///
/// **This is a composition fact and it is measured, not chosen for looks.** The window is a 2.3 m slot in a
/// 3.6 m-deep wall, so what it admits is a narrow cone: standing a metre back from the glass, the eye can see
/// about 2.3 m either side of the centre line at the pole line's distance, and no more. Two placements were
/// tried and both failed for different reasons:
///
/// * poles on multiples of the span put one dead opposite the window, 4 m out, and a capture showed it cutting
///   the view in two — a 300-pixel-wide post down the middle of the only opening in the room;
/// * poles half a span off put every one of them at ±20 m, **outside the cone from every position in the
///   room**, so the street had poles that no player could ever see — the exact defect `check-reach.mjs` exists
///   to catch.
///
/// Five metres puts the nearest pole in the frame's right-hand third from close to the glass, which is where a
/// person actually stands to look out, and it keeps the middle of the view clear. The wire still spans
/// [`POLE_SPAN_M`] between neighbours, which is all the catenary depends on.
pub const POLE_OFFSET_M: f64 = 5.0;

/// Poles stand this far back from the kerb, metres: far enough that a lorry does not take the pole with
/// it, and far enough that the wire crosses the view rather than hanging down the middle of it.
pub const POLE_SETBACK_M: f64 = 1.2;

/// The verge between the window wall and the near kerb, metres. This is what makes the window read as
/// looking *out* rather than looking at a road surface.
pub const VERGE_M: f64 = 2.6;

/// Road width, kerb to kerb, metres. Two lanes and a shoulder: a residential street, not a highway.
pub const ROAD_W_M: f64 = 7.0;

/// The far pavement, metres. The same depth as the verge, because streets are built symmetrically and an
/// asymmetric one reads as a mistake even to an eye that cannot say why.
pub const FAR_PAVEMENT_M: f64 = VERGE_M;

/// The front gardens between the far pavement and the houses' walls, metres.
///
/// **This is the dimension the composition turned on, and it is worth saying so.** The first street put
/// the houses straight onto the pavement 12.2 m from the window, and the captured frame showed why that
/// does not work: the aperture's vertical cone is narrow — the whole sky it can see spans about 0.13 rad,
/// measured in the sky block — so a 7 m terrace at 12 m fills it from sill to head and the window comes
/// back as a wall with windows painted on it. At 20 m the same terrace sits under the top of the aperture,
/// its roofline crosses the frame near the top, and the sky and the wires are above it. The street did not
/// need to be prettier; it needed to be 8 m deeper.
pub const FRONT_GARDEN_M: f64 = 8.0;

/// How many houses along the street the page has to be able to draw. Not a style choice: it is the
/// number of distinct houses the window can see at the widest angle from any standing position, so the
/// page sizes its instance buffer from it rather than guessing.
pub const HOUSES_ALONG: usize = 6;

/// House frontage, metres. A terrace's rhythm is its frontage, not its depth.
pub const HOUSE_FRONTAGE_M: f64 = 5.4;

/// Eaves height, metres above the road: the wall head where the roof starts. Two storeys and a course.
pub const HOUSE_EAVES_M: f64 = 5.2;

/// Roof pitch, degrees. About 35° is the shallow end of a tiled roof and what the reference shows: any
/// steeper reads as alpine, any shallower reads as flat.
pub const ROOF_PITCH_DEG: f64 = 35.0;

// =============================================================================================
// The street
// =============================================================================================

/// The dimensions of the street outside the window, in metres, in the room's own frame.
///
/// The room's window wall is its `-z` face (the page's `ROOM_LO.z`), so "outside" is **further from
/// zero z**: the street runs away from the room along `-z`. Everything here is measured from the window
/// wall's outer face, so moving the room's wall moves the whole street with it instead of leaving the
/// road floating where no wall is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Street {
    /// The window wall's outer face, metres. Negative: the street is beyond it.
    pub wall_z: f64,
    /// The road's near kerb, metres.
    pub kerb_near_z: f64,
    /// The road's far kerb, metres.
    pub kerb_far_z: f64,
    /// The houses' front walls, metres.
    pub frontage_z: f64,
}

impl Street {
    /// The street as the reference gives it, hung off a wall at `wall_z`.
    ///
    /// Built in one expression on purpose: the far kerb is the near kerb plus the road's width, and the
    /// frontage is the far kerb plus the pavement. Three independent literals would let a later edit move
    /// one and leave a street 0.4 m out of step with its own road.
    pub fn reference(wall_z: f64) -> Self {
        let kerb_near_z = wall_z - VERGE_M;
        let kerb_far_z = kerb_near_z - ROAD_W_M;
        Self {
            wall_z,
            kerb_near_z,
            kerb_far_z,
            frontage_z: kerb_far_z - FAR_PAVEMENT_M - FRONT_GARDEN_M,
        }
    }

    /// Depth from the window wall to the houses' front walls, metres.
    pub fn depth_m(&self) -> f64 {
        self.wall_z - self.frontage_z
    }

    /// How much of the distance to the houses the verge takes, 0..1.
    ///
    /// Derived so the page does not re-derive it: this is what decides whether the road sits at the
    /// bottom of the window or fills it.
    pub fn verge_fraction(&self) -> f64 {
        let d = self.depth_m();
        if d <= 0.0 {
            return f64::NAN;
        }
        VERGE_M / d
    }

    /// The sag a wire hung from [`WIRE_ATTACH_M`] is allowed before its lowest point drops below the
    /// clearance, metres. The difference of two pinned heights, not a taste value.
    pub fn sag_m(&self) -> f64 {
        WIRE_ATTACH_M - WIRE_CLEARANCE_M
    }

    /// Where a pole stands along the street: an `x` offset from the window's centre line, metres.
    ///
    /// **Half a span off the centre, and that offset is a composition fact rather than a surveying one.**
    /// Placed on multiples of the span, a 7 m pole stands 4 m outside the window at almost exactly the
    /// bearing the player looks out along, and a capture from beside the sill showed it cutting the view in
    /// two: the terrace behind it was visible on either side of a 300-pixel-wide pole. A real street's poles
    /// are never opposite anybody's window -- they are wherever the span puts them -- and half a span is
    /// what "wherever" means when the window is the origin. Every pole is still `POLE_SPAN_M` from its
    /// neighbour, which is the only property the wire cares about, so the catenary is unchanged.
    pub fn pole_x(&self, index: i32) -> f64 {
        index as f64 * POLE_SPAN_M + POLE_OFFSET_M
    }

    /// The wire's height above its lowest point at `x` metres from the span's midpoint.
    ///
    /// A catenary in closed form. The parameter `a` solves `a·(cosh(L/2a) − 1) = sag`, which has no
    /// elementary inverse, so it is bisected: the left-hand side is monotonically decreasing in `a`, so a
    /// bracket is enough, no Newton step is needed, and bisection cannot diverge — which matters because
    /// this is evaluated per vertex every frame the wire moves.
    ///
    /// Returns `NaN` for a non-finite argument or a sag the span cannot carry, rather than a plausible
    /// zero: a wire with no sag is a wire the caller asked for wrongly.
    pub fn wire(&self, x: f64) -> f64 {
        let sag = self.sag_m();
        let span = POLE_SPAN_M;
        if !is_finite(x) || !is_finite(sag) || sag <= 0.0 || !is_finite(span) || span <= 0.0 {
            return f64::NAN;
        }
        let half = span * 0.5;
        // Outside the span there is no wire between these poles.
        if fabs(x) > half {
            return f64::NAN;
        }
        let f = |a: f64| a * (cosh(half / a) - 1.0) - sag;
        let mut lo = 1e-6;
        let mut hi = 1e7;
        if f(lo) < 0.0 || f(hi) > 0.0 {
            return f64::NAN; // no `a` in a sane bracket carries this sag over this span
        }
        for _ in 0..96 {
            let mid = 0.5 * (lo + hi);
            if !is_finite(mid) {
                return f64::NAN;
            }
            if f(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let a = 0.5 * (lo + hi);
        if !is_finite(a) || a <= 0.0 {
            return f64::NAN;
        }
        let h = a * (cosh(x / a) - 1.0);
        if is_finite(h) {
            h
        } else {
            f64::NAN
        }
    }

    /// The wire's absolute height above the road at `x` metres from the span's midpoint: the catenary
    /// plus the clearance its lowest point holds.
    pub fn wire_z(&self, x: f64) -> f64 {
        let h = self.wire(x);
        if is_finite(h) {
            WIRE_CLEARANCE_M + h
        } else {
            f64::NAN
        }
    }

    /// The pole's total height, metres above the road.
    pub fn pole_height_m(&self) -> f64 {
        POLE_TOP_M
    }

    /// The house roof's ridge height, metres above the road: the eaves plus the rise the pitch gives
    /// over half the frontage.
    pub fn ridge_m(&self) -> f64 {
        HOUSE_EAVES_M + (HOUSE_FRONTAGE_M * 0.5) * roof_pitch_slope()
    }
}

/// The pitch of a roof as rise over run, computed from [`ROOF_PITCH_DEG`].
///
/// Cosine from `helicity_dmath` (the kernel's own, because `no_std` has no libm here), and the tangent
/// from the half-angle form so the module owns no second trigonometry. One function, so the shader's
/// ridge, the page's roof planes and this module's [`Street::ridge_m`] cannot disagree about what 35°
/// means.
pub fn roof_pitch_slope() -> f64 {
    let theta = ROOF_PITCH_DEG * core::f64::consts::PI / 180.0;
    let c = helicity_dmath::cos(theta);
    let s = helicity_dmath::sin(theta);
    if fabs(c) < 1e-12 {
        f64::NAN
    } else {
        s / c
    }
}

/// The design hash: every pinned constant above folded together, so a street built under different
/// dimensions is detectable from a replay (`VISION.md` §5.2's rule for authored constants).
pub fn street_design_hash() -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in [
        WIRE_CLEARANCE_M,
        WIRE_ATTACH_M,
        POLE_TOP_M,
        POLE_SPAN_M,
        POLE_OFFSET_M,
        POLE_SETBACK_M,
        VERGE_M,
        ROAD_W_M,
        FAR_PAVEMENT_M,
        FRONT_GARDEN_M,
        HOUSE_FRONTAGE_M,
        HOUSE_EAVES_M,
        ROOF_PITCH_DEG,
    ] {
        // The constants are decimal metres and degrees, so a fixed-point scale of 1e6 folds them exactly;
        // `no_std` has no `round`, and truncation of a scaled decimal is the same integer for every
        // constant here (all of them are given to at most six places).
        h ^= (v * 1_000_000.0) as i64 as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^= HOUSES_ALONG as u64;
    h.wrapping_mul(0x0000_0100_0000_01b3)
}
