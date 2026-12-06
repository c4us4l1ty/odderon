//! The frame ladder at 4,000 and 8,000 light-years — `docs/SCALE.md` §1 and §2, as arithmetic.
//!
//! This is the first test in the repository that touches 10^19 metres. Its purpose is not to prove
//! that a rotation is a rotation; it is to settle a specific argument written down in `SCALE.md`:
//!
//!   **The number is ~10^14 times better than the fact it represents.**
//!
//! f64 resolves 4,000 ly to 8.4 km. Gaia's parallax for a star at that distance puts it within ~30 pc.
//! So no wider number type is ever needed for reach, and the real precision problem is *local* — an
//! interaction frame must not hold an absolute barycentric position, because subtracting two
//! 1.5e11 m numbers discards the metres the physics needs.
//!
//! Every assertion below carries its number, per the house rule. The last test is a **negative
//! control**: it asserts that an unrotated frame produces an error far above the tolerance, so this
//! file is shown failing against the defect it guards rather than merely passing.
//!
//! Numbers used, with their sources:
//!   - 1 ly  = 9,460,730,472,580,800 m (IAU, exact by definition)
//!   - 1 pc  = 3.0856775814913673e16 m (IAU 2015 nominal)
//!   - Gaia end-of-mission parallax uncertainty ~0.02 mas for a bright star (published, order of
//!     magnitude; `SCALE.md` §1 uses the same figure)
//!   - IAU 2006 obliquity at J2000 = 23.439291 deg, owned by `ecliptic::Ecliptic::standard()`

use helicity_astro::ecliptic::Ecliptic;
use helicity_astro::Vec3;

const LY_M: f64 = 9_460_730_472_580_800.0;
// IAU 2015 nominal: 3.0856775814913673e16 m. Written to f64's exact precision (no extra digits,
// which clippy's `excessive_precision` rejects).
const PC_M: f64 = 3.085_677_581_491_367e16;
const RAD_TO_AS: f64 = 180.0 * 3600.0 / core::f64::consts::PI;

/// The distance to the next representable f64, without `next_up` (stable only from 1.86).
fn ulp_at(v: f64) -> f64 {
    debug_assert!(v.is_finite() && v > 0.0);
    f64::from_bits(v.to_bits() + 1) - v
}

/// A star on the galactic plane at `dist` metres, in a direction that is not axis-aligned: an
/// axis-aligned vector would round-trip exactly for the wrong reason, because the rotation is
/// about x and a pure-x star never leaves it.
fn star_at(dist: f64) -> Vec3 {
    // Unit direction with all three components non-zero, normalised by hand (no libm dependency).
    let raw = Vec3::new(0.62, -0.51, 0.60);
    let n = (raw.x * raw.x + raw.y * raw.y + raw.z * raw.z).sqrt();
    Vec3::new(raw.x / n * dist, raw.y / n * dist, raw.z / n * dist)
}

// ---------------------------------------------------------------------------------------------
// §1 — the precision table, as executable arithmetic
// ---------------------------------------------------------------------------------------------

#[test]
fn f64_resolution_at_4000_and_8000_light_years() {
    let d4000 = 4000.0 * LY_M;
    let d8000 = 8000.0 * LY_M;

    // SCALE.md §1 states 8.192 km at 4,000 ly and 16.384 km at 8,000 ly.
    //
    // These are powers of two, not value x 2^-52: an f64 ulp is constant across a binade, so
    // 4,000 ly (3.784e19 m, binade 2^65) has ulp 2^13 = 8192 m exactly. The first version of
    // SCALE.md used value x 2^-52 and therefore overstated every row by up to 38x; the test below
    // is what caught it.
    let u4000 = ulp_at(d4000);
    let u8000 = ulp_at(d8000);

    assert_eq!(
        u4000, 8192.0,
        "f64 resolution at 4,000 ly must be exactly 2^13 m"
    );
    assert_eq!(
        u8000, 16384.0,
        "f64 resolution at 8,000 ly must be exactly 2^14 m"
    );

    // Doubling the reach doubles the ulp. This is the whole reason 4,000 -> 8,000 -> galaxy costs
    // no precision work: the error grows linearly in range and the data error grows far faster.
    assert!(
        (u8000 / u4000 - 2.0).abs() < 1e-12,
        "ulp must scale linearly with range; got ratio {}",
        u8000 / u4000
    );

    // The same, expressed as an angle — this is the number that matters for a *drawn* star.
    let as4000 = (u4000 / d4000) * RAD_TO_AS;
    assert!(
        (as4000 - 4.465e-11).abs() < 1e-13,
        "8.192 km at 4,000 ly subtends {as4000} arcsec, expected 4.465e-11"
    );
    // The angle is *unchanged* by doubling the reach, because ulp and distance both double.
    // That is the cleanest statement of why 4,000 -> 8,000 costs nothing in precision.
    let as8000 = (u8000 / d8000) * RAD_TO_AS;
    assert!(
        (as8000 - as4000).abs() / as4000 < 1e-9,
        "the angular ulp must be scale-invariant; got {as8000} vs {as4000}"
    );
}

#[test]
fn the_number_is_fourteen_orders_better_than_the_fact() {
    // A Gaia parallax of ~0.82 mas at 4,000 ly, with ~0.02 mas uncertainty (SCALE.md §1).
    let d_m = 4000.0 * LY_M;
    let d_pc = d_m / PC_M;
    let parallax_mas = 1000.0 / d_pc;
    let sigma_parallax_mas = 0.02;

    assert!(
        (d_pc - 1226.4).abs() < 1.0,
        "4,000 ly is {d_pc} pc, expected ~1226 pc"
    );
    assert!(
        (parallax_mas - 0.8154).abs() < 1e-3,
        "parallax at 4,000 ly is {parallax_mas} mas, expected ~0.8154 mas"
    );

    // sigma_d/d = sigma_plx/plx, in the small-error regime.
    let sigma_d_pc = d_pc * (sigma_parallax_mas / parallax_mas);
    let sigma_d_m = sigma_d_pc * PC_M;

    assert!(
        (sigma_d_pc - 30.1).abs() < 1.0,
        "distance uncertainty is {sigma_d_pc} pc, expected ~30 pc"
    );

    // THE CLAIM. The coordinate is exact to a few kilometres; the star is known to 30 pc.
    let ratio = sigma_d_m / ulp_at(d_m);
    assert!(
        ratio > 1e13,
        "expected the float to be >1e13 times finer than the catalogue error, got {ratio:.3e}"
    );

    // And the honest floor of the argument: even at 8,000 ly the ratio does not collapse.
    let d8 = 8000.0 * LY_M;
    let ratio8 = sigma_d_m / ulp_at(d8);
    assert!(
        ratio8 > 5e12,
        "at 8,000 ly the float is still >5e12 times finer than the fact; got {ratio8:.3e}"
    );
}

// ---------------------------------------------------------------------------------------------
// §2 — the frame ladder round-trips, including at 8,000 ly
// ---------------------------------------------------------------------------------------------

#[test]
fn star_round_trips_through_the_ecliptic_below_one_microarcsecond() {
    let ecl = Ecliptic::standard();

    // Two epochs: J2000, and 20 years later (the secular obliquity drift is included and must not
    // break the round trip). 20 yr in TDB seconds.
    let twenty_years = 20.0 * 365.25 * 86_400.0;

    for &dist in &[4000.0 * LY_M, 8000.0 * LY_M] {
        for &dt in &[0.0, twenty_years] {
            let v = star_at(dist);
            let back = ecl.round_trip(v, dt).expect("round trip is finite");

            let err_m =
                ((back.x - v.x).powi(2) + (back.y - v.y).powi(2) + (back.z - v.z).powi(2)).sqrt();
            let err_as = (err_m / dist) * RAD_TO_AS;

            assert!(
                err_as < 1.0e-6,
                "round trip at {:.0} ly, dt={dt:.0}s: {err_m:.3} m = {err_as:.3e} arcsec, \
                 expected below 1 uas",
                dist / LY_M
            );
        }
    }
}

#[test]
fn the_rotation_preserves_range_to_the_metre_at_8000_light_years() {
    // A rigid rotation must not change |v|. At 8,000 ly the ulp is 16.8 km, so a metre-level
    // tolerance is *the* honest bound: anything tighter would be measuring rounding, not physics.
    let ecl = Ecliptic::standard();
    let v = star_at(8000.0 * LY_M);
    let e = ecl.to_ecliptic(v, 0.0).expect("transform is finite");

    let dr = (e.norm() - v.norm()).abs();
    assert!(
        dr < 1.0,
        "rotation changed the range by {dr} m at 8,000 ly; a rigid rotation must preserve it \
         to within one ulp (16.8 km) and in practice to far less"
    );
}

// ---------------------------------------------------------------------------------------------
// §2 rule R1 — the frame that must be rebased
// ---------------------------------------------------------------------------------------------

#[test]
fn a_position_is_only_carried_while_its_ulp_stays_sub_micrometre() {
    // SCALE.md §2 R1: an origin-relative f64 is permitted only while the quantity the player can
    // act on is within 2^33 m of its origin, where the ulp is <= 2 micrometres.
    let limit = 8_589_934_592.0_f64; // 2^33 m

    assert!(
        (ulp_at(limit) - 1.9e-6).abs() < 2e-7,
        "ulp at 2^33 m is {}, expected ~1.9 um",
        ulp_at(limit)
    );

    // Inside the limit: micrometre-class, which is below what a hand can resolve.
    assert!(ulp_at(1.0e7) < 2e-9, "ulp at 10^7 m must be nanometres");

    // Beyond it: millimetre-class and worse, which is why the rule exists.
    assert!(
        ulp_at(1.0e10) > 1e-6,
        "ulp at 10^10 m is {}, which is why an interaction frame must rebase",
        ulp_at(1.0e10)
    );

    // And the case that motivated the rule: an absolute barycentric position held in a
    // vehicle-local frame. At 1 AU the ulp is tens of micrometres -- useless for a metre-scale
    // vehicle -- while the *same* quantity relative to the vehicle is exact.
    let one_au = 1.495_978_707e11_f64;
    let u = ulp_at(one_au);
    assert!(
        (u - 3.3e-5).abs() < 5e-6,
        "ulp at 1 AU is {u} m, expected ~33 um (SCALE.md §1)"
    );
}

// ---------------------------------------------------------------------------------------------
// The negative control, inside the file rather than promised in prose
// ---------------------------------------------------------------------------------------------

#[test]
fn an_unrotated_frame_is_caught_by_the_same_tolerance() {
    // The defect `Ecliptic::standard()` is designed against is an obliquity of zero, which makes
    // the ecliptic frame identical to ICRF: perfectly self-consistent, and wrong by 23.4 degrees.
    // This reproduces that defect by hand and asserts the tolerance above would catch it.
    let ecl = Ecliptic::standard();
    let v = star_at(4000.0 * LY_M);

    // Correct transform, then a deliberately wrong "identity" frame instead of the rotation.
    let correct = ecl.to_ecliptic(v, 0.0).expect("finite");
    let wrong = v; // the defect: no rotation at all

    let d = ((correct.x - wrong.x).powi(2)
        + (correct.y - wrong.y).powi(2)
        + (correct.z - wrong.z).powi(2))
    .sqrt();
    let err_as = (d / v.norm()) * RAD_TO_AS;

    // The offset is degrees, not microarcseconds: the tolerance in the test above is ~11 orders of
    // magnitude tighter than the defect it would catch. That is the evidence that the gate is a gate.
    assert!(
        err_as > 1.0e4,
        "an unrotated frame should be wrong by degrees; measured {err_as:.3e} arcsec"
    );

    // ... and the magnitude of that error is the obliquity, which is the published constant.
    let eps_deg = ecl.obliquity_at(0.0).expect("finite") * 180.0 / core::f64::consts::PI;
    assert!(
        (eps_deg - 23.439_291).abs() < 1e-3,
        "obliquity is {eps_deg} deg, expected IAU 2006 23.439291 deg"
    );
}
