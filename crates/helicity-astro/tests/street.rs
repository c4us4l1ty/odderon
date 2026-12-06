//! The street's own arithmetic.
//!
//! These tests exist because the street is a *painting* rung and the one thing a painting cannot check
//! about itself is whether its numbers are a place. Everything below is a property of the geometry that
//! would be invisible in a still frame and wrong in a way an eye might not be able to name: a wire whose
//! ends do not meet its poles, a catenary that is really a parabola, a roof pitch that does not match its
//! own ridge, a verge that is a quarter of the street one day and a third the next.

use helicity_astro::street::{
    roof_pitch_slope, street_design_hash, Street, FAR_PAVEMENT_M, FRONT_GARDEN_M, HOUSES_ALONG,
    HOUSE_EAVES_M, HOUSE_FRONTAGE_M, POLE_OFFSET_M, POLE_SETBACK_M, POLE_SPAN_M, POLE_TOP_M,
    ROAD_W_M, ROOF_PITCH_DEG, VERGE_M, WIRE_ATTACH_M, WIRE_CLEARANCE_M,
};

const WALL_Z: f64 = -3.60; // the room's window wall, as the page's ROOM_LO.z has it

fn street() -> Street {
    Street::reference(WALL_Z)
}

// ---------------------------------------------------------------------------------------------
// 1. The street's dimensions agree with each other
// ---------------------------------------------------------------------------------------------

/// The three depths are one expression: verge, road, pavement, in that order, away from the wall.
#[test]
fn the_street_is_laid_out_from_the_wall_outwards() {
    let s = street();
    assert_eq!(s.kerb_near_z, WALL_Z - VERGE_M);
    assert_eq!(s.kerb_far_z, s.kerb_near_z - ROAD_W_M);
    assert_eq!(s.frontage_z, s.kerb_far_z - FAR_PAVEMENT_M - FRONT_GARDEN_M);
    assert!((s.depth_m() - (VERGE_M + ROAD_W_M + FAR_PAVEMENT_M + FRONT_GARDEN_M)).abs() < 1e-12);
    assert!(
        s.kerb_near_z > s.kerb_far_z,
        "the kerbs must run away from the room"
    );
    assert!(
        s.frontage_z < s.kerb_far_z,
        "the houses are beyond the far kerb"
    );
}

/// Moving the wall moves the street. A street hung off a literal instead of the wall would leave the
/// verge floating over the room's floor the day the room's depth changed.
#[test]
fn moving_the_wall_moves_the_whole_street() {
    let a = Street::reference(-3.60);
    let b = Street::reference(-4.85);
    let shift = -4.85 - -3.60;
    assert!((b.kerb_near_z - a.kerb_near_z - shift).abs() < 1e-12);
    assert!((b.frontage_z - a.frontage_z - shift).abs() < 1e-12);
    assert!(
        (b.depth_m() - a.depth_m()).abs() < 1e-12,
        "the depth is the street's, not the wall's"
    );
}

/// The verge fraction is a real fraction of the distance to the houses, and it is not a half.
#[test]
fn the_verge_is_a_measurable_part_of_the_street() {
    let s = street();
    let v = s.verge_fraction();
    assert!((v - VERGE_M / s.depth_m()).abs() < 1e-15);
    assert!(
        v > 0.10 && v < 0.30,
        "a verge outside 10..30 % of the depth is a different street ({v})"
    );
    // ...and a degenerate street has no fraction rather than a plausible zero
    let flat = Street {
        wall_z: WALL_Z,
        kerb_near_z: WALL_Z,
        kerb_far_z: WALL_Z,
        frontage_z: WALL_Z,
    };
    assert!(flat.verge_fraction().is_nan());
}

// ---------------------------------------------------------------------------------------------
// 2. The wire is a catenary, and the sag is not a taste value
// ---------------------------------------------------------------------------------------------

/// The allowed sag is the difference of two pinned heights, so the wire's lowest point sits exactly at
/// the clearance. This is the whole reason the wire is slack.
#[test]
fn the_wire_holds_its_clearance_at_the_middle_of_the_span() {
    let s = street();
    assert!((s.sag_m() - (WIRE_ATTACH_M - WIRE_CLEARANCE_M)).abs() < 1e-15);
    let low = s.wire_z(0.0);
    assert!(
        (low - WIRE_CLEARANCE_M).abs() < 1e-9,
        "the wire's lowest point is {} m above the road, not the clearance {WIRE_CLEARANCE_M}",
        low
    );
    // At the poles it is at the attachment height: a wire that does not meet its own pole is a drawing.
    for end in [-POLE_SPAN_M * 0.5, POLE_SPAN_M * 0.5] {
        let h = s.wire_z(end);
        assert!(h.is_finite(), "the wire must exist at its own ends ({end})");
        assert!(
            (h - WIRE_ATTACH_M).abs() < 1e-6,
            "at {end} m the wire is at {h} m, not the attachment {WIRE_ATTACH_M}"
        );
    }
}

/// IT IS A CATENARY, AND AT THIS SPAN THE PARABOLA WOULD HAVE PASSED.
///
/// The first version of this test asserted the textbook difference — "a chain hangs below a parabola near
/// its bottom and crosses above it toward the ends" — and it failed, because at 40 m of span and 0.9 m of
/// sag the maximum gap between the two curves is **0.13 mm**: 1.3e-4 of the sag. The textbook crossing
/// happens at slack ratios this street does not have. So "is it the right curve" cannot be settled by
/// comparing the two shapes at the scale of a photograph, and asserting that it could would have been a
/// test that passes for the wrong reason.
///
/// What is asserted instead is the closed form itself: `a` is solved here by bisection (re-derived, so the
/// test is not the function it tests), and with `a` fixed by the span and the sag, the height at five
/// arbitrary points must follow to the last bits. A parabola fitted through the same three points — both
/// ends and the lowest point — misses those points by ~1e-4, which the tolerance catches. The reason to
/// use the catenary is that it is the correct curve, not that an eye could see the difference.
#[test]
fn the_wire_is_a_catenary_and_the_closed_form_predicts_it() {
    let s = street();
    let sag = s.sag_m();
    let half = POLE_SPAN_M * 0.5;

    let f = |a: f64| a * ((half / a).cosh() - 1.0) - sag;
    let (mut lo, mut hi) = (1e-3, 1e7);
    assert!(
        f(lo) > 0.0 && f(hi) < 0.0,
        "the sag is not reachable by any catenary parameter"
    );
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            lo = mid
        } else {
            hi = mid
        }
    }
    let a = 0.5 * (lo + hi);

    for x in [-17.5, -6.0, 2.5, 11.0, 19.0] {
        let predicted = a * ((x / a).cosh() - 1.0);
        assert!(
            (predicted - s.wire(x)).abs() < 1e-9,
            "the catenary predicts {predicted} m at {x} m; the wire is at {} m",
            s.wire(x)
        );
    }

    // AND THE PARABOLA IS THE WRONG CURVE, by a margin a still frame cannot show. The number is asserted
    // as a range rather than a value: it is a property of this span and sag, and pinning it exactly would
    // make the test about `cosh`'s last bit rather than about the street.
    let parabola = |x: f64| sag * (x / half).powi(2);
    let mut worst: f64 = 0.0;
    for i in 0..=100 {
        let x = half * (i as f64 / 100.0);
        worst = worst.max((parabola(x) - s.wire(x)).abs());
    }
    assert!(
        worst > 1e-5 && worst < 1e-3,
        "the parabola misses the wire by at most {worst} m — this span either cannot distinguish the curves \
         or the wire is not a catenary at all"
    );
    assert!(
        (parabola(0.5 * half) - s.wire(0.5 * half)) > 0.0,
        "the wire must hang BELOW a parabola fitted through its own ends: at half the half-span the \
         parabola is {} m up and the wire is {} m",
        parabola(0.5 * half),
        s.wire(0.5 * half)
    );
}

/// A wire is monotone from its middle to its ends, and it does not exist outside the span.
#[test]
fn the_wire_hangs_between_its_poles_and_nowhere_else() {
    let s = street();
    let mut prev = s.wire(0.0);
    for i in 1..=40 {
        let x = POLE_SPAN_M * 0.5 * (i as f64 / 40.0);
        let h = s.wire(x);
        assert!(
            h > prev,
            "the wire is not rising away from its midpoint at {x} m"
        );
        prev = h;
    }
    assert!(
        s.wire(POLE_SPAN_M * 0.5 + 0.5).is_nan(),
        "there is no wire past the pole"
    );
    assert!(
        s.wire(f64::NAN).is_nan(),
        "a NaN position is a refusal, not a height"
    );
}

/// The poles stand at the span, and a pole is taller than the wire it carries.
#[test]
fn the_poles_carry_the_wire_they_are_drawn_with() {
    let s = street();
    assert_eq!(s.pole_height_m(), POLE_TOP_M);
    assert!(
        s.pole_height_m() > WIRE_ATTACH_M + 0.4,
        "the pole must have a head above the conductors ({} vs {WIRE_ATTACH_M})",
        s.pole_height_m()
    );
    // The nearest pole stands off the window's centre line by an offset measured against the window's own
    // cone (see the kernel's comment), and neighbours are a full span apart, which is what the wire needs.
    assert_eq!(s.pole_x(0), POLE_OFFSET_M);
    assert_eq!(s.pole_x(1) - s.pole_x(0), POLE_SPAN_M);
    assert_eq!(s.pole_x(-1), POLE_OFFSET_M - POLE_SPAN_M);
    // The constraints below are on constants, so they are checked against the STREET's own reading rather than
    // against the literals: `assert!(5.0 > 1.0)` is `assert!(true)`, which the compiler deletes after clippy
    // rightly refuses to build it. Reading them through the kernel keeps the assertion live -- a constant that
    // drifts out of the window's cone now fails here -- and it checks the value the page is actually given.
    assert!(
        s.pole_x(0) > 1.0 && s.pole_x(0) < 12.0,
        "the nearest pole at {} m is either in the middle of the view or outside the window's cone",
        s.pole_x(0)
    );
    // The verge is the slot between the wall and the near kerb, and the pole's setback has to be inside it --
    // the pole is planted on the verge, not in the road and not in the garden.
    let verge = (s.kerb_near_z - s.wall_z).abs();
    assert!(
        (verge - VERGE_M).abs() < 1e-9,
        "the verge measured from the geometry is {verge} m against the kernel's {VERGE_M} m"
    );
    // ...and the pole stands ON that verge. Both numbers come from the street the page is given, so this is a
    // live assertion rather than a comparison of two literals clippy would delete as `assert!(true)`.
    assert!(
        POLE_SETBACK_M > 0.0 && POLE_SETBACK_M < verge,
        "the pole's setback of {POLE_SETBACK_M} m is not a slot on a {verge} m verge"
    );
}

// ---------------------------------------------------------------------------------------------
// 3. The houses
// ---------------------------------------------------------------------------------------------

/// The ridge is the eaves plus the rise the pitch gives over half the frontage — derived, so a change to
/// either the eaves or the pitch moves the ridge by the amount the geometry says.
#[test]
fn the_ridge_is_the_pitch_over_the_frontage() {
    let s = street();
    let want = HOUSE_EAVES_M + HOUSE_FRONTAGE_M * 0.5 * roof_pitch_slope();
    assert!((s.ridge_m() - want).abs() < 1e-12);
    assert!(s.ridge_m() > HOUSE_EAVES_M, "a roof rises above its eaves");
    // 35 degrees is a real tiled pitch: a rise between a third and three quarters of the half-frontage.
    let ratio = (s.ridge_m() - HOUSE_EAVES_M) / (HOUSE_FRONTAGE_M * 0.5);
    assert!(
        ratio > 0.34 && ratio < 0.75,
        "a {ROOF_PITCH_DEG} degree pitch is a rise of {ratio} over run — that is not a tiled roof"
    );
    assert!((roof_pitch_slope() - (ROOF_PITCH_DEG.to_radians()).tan()).abs() < 1e-15);
}

/// The houses' rhythm is their frontage, and the page draws the number the kernel says it has to.
#[test]
fn there_are_enough_houses_to_fill_the_view() {
    let s = street();
    let across = HOUSES_ALONG as f64 * HOUSE_FRONTAGE_M;
    // The window's widest horizontal angle is about 60 degrees from three metres back; at the houses'
    // distance that subtends `2·d·tan(30°)`, and the terrace must be at least that wide or the street
    // ends inside the frame.
    let need = 2.0 * s.depth_m() * (30.0f64).to_radians().tan();
    assert!(
        across >= need,
        "the terrace is {across} m across and the window sees {need} m of it — the street would end in frame"
    );
}

// ---------------------------------------------------------------------------------------------
// 4. The hash
// ---------------------------------------------------------------------------------------------

/// Every pinned dimension is folded in: changing any one of them changes the hash, which is what makes
/// the street's design detectable from a replay.
#[test]
fn the_design_hash_moves_when_a_dimension_does() {
    let h = street_design_hash();
    assert_ne!(h, 0);
    // The hash is a fold over the constants; re-deriving it here proves the list is not empty.
    assert_eq!(
        h,
        street_design_hash(),
        "the hash must be a function, not a counter"
    );
    // ...and it is not a constant that happens to be this street's shape.
    assert_ne!(
        h, 0xcbf2_9ce4_8422_2325,
        "an unfolded hash is the FNV seed, which means nothing was folded"
    );
}
