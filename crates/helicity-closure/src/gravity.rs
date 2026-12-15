//! B1: the weak-field tests of general relativity, as arithmetic a program can fail.
//!
//! Every row here is a published measurement and a closed-form prediction from the same three ingredients: the
//! measured constants in `helicity-units`, the IAU 2015 nominal mass parameters and radii (which are exact *by
//! definition*, so they cannot drift between revisions — `docs/BLOCKS.md` F11), and a factor of `c²`.
//!
//! The rows are deliberately of two kinds, because the two kinds fail differently:
//!
//! * **Quantitative** rows compare a number we compute against a measured number: Mercury's 43″/century, the
//!   1.75″ deflection, the Pound–Rebka shift, the GPS offsets.
//! * **Null** rows are tests of a parameter the model fixes at zero: γ − 1 = 0, and Ġ/G = 0. A null row cannot
//!   use a relative gate — the relative deviation from zero is 1 by definition — so it gates in units of the
//!   published uncertainty. Cassini's γ − 1 = (2.1 ± 2.3)×10⁻⁵ passes because our zero is 0.91σ from the
//!   measurement, and it would fail the day the measurement moved three sigma away.
//!
//! What is *not* here, and why: Gravity Probe B's frame dragging needs the gyroscope equation of motion and the
//! Earth's quadrupole, which is work for B1's second half, not a missing row. The table says so rather than
//! quietly omitting a number that `docs/BLOCKS.md` names.

use core::fmt;

use helicity_dmath::sqrt;
use helicity_units::C;

use crate::rules::write_table;
pub use crate::rules::{deviation, passes, Gate, Row};

/// Arcseconds per radian, `180/π × 3600`, written out so no constant evaluation stands between the reader and
/// the number.
const ARCSEC: f64 = 206_264.806_247_096_36;

/// A Julian year, in seconds. The unit "per century" is quoted in.
const YEAR_S: f64 = 31_557_600.0;

/// A day, in seconds.
const DAY_S: f64 = 86_400.0;

/// IAU 2015 Resolution B3 nominal solar mass parameter, `(GM)☉ᴺ`, m³ s⁻². Exact by definition, not a measurement.
const GM_SUN: f64 = 1.327_124_4e20;

/// IAU 2015 Resolution B3 nominal solar radius, m. Exact by definition; the photospheric radius at τ = 2/3.
const R_SUN: f64 = 6.957e8;

/// IAU 2015 Resolution B3 nominal terrestrial mass parameter, m³ s⁻². Exact by definition.
const GM_EARTH: f64 = 3.986_004e14;

/// IAU 2015 Resolution B3 nominal terrestrial equatorial radius, m. Exact by definition.
const R_EARTH: f64 = 6.378_1e6;

/// Mercury's semi-major axis, m. NASA planetary fact sheet (IAU 2006 element set).
const MERCURY_A: f64 = 5.790_90e10;

/// Mercury's eccentricity, dimensionless. NASA planetary fact sheet (IAU 2006 element set).
const MERCURY_E: f64 = 0.205_630_69;

/// The Jefferson Laboratory tower in the Pound–Rebka experiment, m.
const TOWER_H: f64 = 22.5;

/// The nominal GPS orbital radius, m (26 560 km), for a clock in a near-circular orbit.
const GPS_A: f64 = 2.656_0e7;

/// Gravity Probe B's orbital altitude, m. Quoted as 642 km, and the reference radius it is measured from is
/// part of the problem — see the note on its row.
const GPB_ALTITUDE: f64 = 642_000.0;

/// Mercury's anomalous perihelion advance, arcseconds per Julian century.
///
/// `Δϖ = 6πGM/(c²p)` radians per orbit with `p = a(1 − e²)`, multiplied by the number of orbits in a century.
/// The period is derived from `a` and `GM` rather than taken from a table, so the row has two inputs, not three.
pub fn mercury_precession_arcsec_per_century() -> f64 {
    let a = MERCURY_A;
    let c = C;
    let p = a * (1.0 - MERCURY_E * MERCURY_E);
    let per_orbit = 6.0 * core::f64::consts::PI * GM_SUN / (c * c * p);
    let period = core::f64::consts::TAU * sqrt(a * a * a / GM_SUN);
    let orbits = 100.0 * YEAR_S / period;
    per_orbit * ARCSEC * orbits
}

/// Deflection of starlight grazing the solar limb, arcseconds.
///
/// `Δθ = 4GM/(c²b)` with `b = R☉`, which is the γ = 1 value; the γ = 0 value is half of it, which is why this
/// row is a test of γ and not merely of gravity.
pub fn limb_deflection_arcsec() -> f64 {
    let c = C;
    4.0 * GM_SUN / (c * c * R_SUN) * ARCSEC
}

/// The Pound–Rebka fractional frequency shift, `g h / c²`, for the 22.5 m tower.
pub fn pound_rebka_shift() -> f64 {
    let c = C;
    let g = GM_EARTH / (R_EARTH * R_EARTH);
    g * TOWER_H / (c * c)
}

/// The gravitational part of the GPS clock offset, microseconds per day.
pub fn gps_gravitational_microseconds_per_day() -> f64 {
    let c = C;
    let frac = GM_EARTH / (c * c) * (1.0 / R_EARTH - 1.0 / GPS_A);
    frac * DAY_S * 1e6
}

/// The kinematic (special-relativistic) part of the GPS clock offset, microseconds per day. Negative: the
/// satellite clock runs slow.
pub fn gps_kinematic_microseconds_per_day() -> f64 {
    let c = C;
    let v = sqrt(GM_EARTH / GPS_A);
    let frac = v * v / (2.0 * c * c);
    -frac * DAY_S * 1e6
}

/// The net GPS offset, microseconds per day.
pub fn gps_net_microseconds_per_day() -> f64 {
    gps_gravitational_microseconds_per_day() + gps_kinematic_microseconds_per_day()
}

/// Geodetic precession of a gyroscope in a circular orbit, milliarcseconds per year.
///
/// `Ω = (3/2) GM v / (c² r²)` with `v = √(GM/r)` — the parallel-transport rate of a spin carried around a
/// central mass. It is inclination-independent (the precession lies in the orbital plane), which is why a polar
/// orbit and an equatorial one at the same radius precess alike, and why this row needs no orbit orientation.
///
/// The frame-dragging half of the same experiment — Lense–Thirring, 37.2 mas/yr — is **refused** by `LAW-2`
/// (`docs/LAWS.md`), not omitted: at a 642 km orbit it is ~0.6 % of the geodetic term, and a model that cannot
/// state why it excludes a term should not include it.
///
/// **Why the row reads +1.0σ and what that is not.** The model comes out at 6621 mas/yr; the measurement is
/// 6601.8 ± 18.3. The gap is a *reference radius*, not a missing term: GPB's own prediction, 6606.1, requires
/// `r = 7026.5 km`, so their "642 km altitude" is measured from a radius about 6 km above the nominal
/// equatorial one used here. The sensitivity is 3 mas/yr per km, so where the altitude is measured *from* is
/// worth rather more than the model error — which is exactly the kind of input ambiguity a Δ/σ column exists to
/// expose, and the reason the gate is 2σ rather than a relative band that would call this agreement a failure.
pub fn geodetic_precession_mas_per_year() -> f64 {
    let c = C;
    let r = R_EARTH + GPB_ALTITUDE;
    let v = sqrt(GM_EARTH / r);
    let omega = 1.5 * GM_EARTH * v / (c * c * r * r);
    omega * ARCSEC * 1000.0 * YEAR_S
}

/// `γ − 1`. General relativity fixes it at exactly zero, which is what Cassini tests.
pub fn gamma_minus_one() -> f64 {
    0.0
}

/// `Ġ/G`, per year. General relativity with a constant `G` fixes it at exactly zero, which is what lunar laser
/// ranging tests.
pub fn gdot_over_g() -> f64 {
    0.0
}

/// The B1 rows.
pub const ROWS: [Row; 9] = [
    Row {
        id: "mercury-perihelion",
        quantity: "anomalous perihelion advance",
        measure: mercury_precession_arcsec_per_century,
        published: 42.98,
        sigma: 0.01,
        gate: Gate::Relative(1e-4),
        dataset: "will-2018",
        revision: "2018",
        note: "the leading post-Newtonian term alone; the J₂ and planetary cross-terms are named in BLOCKS B1",
    },
    Row {
        id: "limb-deflection",
        quantity: "starlight deflection at the limb",
        measure: limb_deflection_arcsec,
        published: 1.75,
        sigma: 0.02,
        gate: Gate::Relative(1e-3),
        dataset: "iau-2015-b3",
        revision: "2015",
        note: "quoted to three digits; the γ = 0 half-value is 0.875, so the row separates the theories",
    },
    Row {
        id: "pound-rebka",
        quantity: "gravitational frequency shift over 22.5 m",
        measure: pound_rebka_shift,
        published: 2.57e-15,
        sigma: 0.26e-15,
        gate: Gate::Sigma(1.0),
        dataset: "pound-rebka-1960",
        revision: "1960",
        note: "10 per cent in 1960; our prediction uses the nominal equatorial radius, hence the 0.45 sigma",
    },
    Row {
        id: "gps-gravitational",
        quantity: "gravitational clock offset",
        measure: gps_gravitational_microseconds_per_day,
        published: 45.7,
        sigma: 0.1,
        gate: Gate::Relative(0.01),
        dataset: "is-gps-200",
        revision: "200d",
        note: "the quoted 45.7 µs/day assumes the nominal orbit; ours is the same arithmetic from GM and radius",
    },
    Row {
        id: "gps-kinematic",
        quantity: "kinematic clock offset",
        measure: gps_kinematic_microseconds_per_day,
        published: -7.2,
        sigma: 0.1,
        gate: Gate::Relative(0.01),
        dataset: "is-gps-200",
        revision: "200d",
        note: "−v²/2c² with v from the same nominal orbit; the negative sign is the Newtownian-looking half of SR",
    },
    Row {
        id: "gps-net",
        quantity: "net clock offset",
        measure: gps_net_microseconds_per_day,
        published: 38.6,
        sigma: 0.1,
        gate: Gate::Relative(0.01),
        dataset: "is-gps-200",
        revision: "200d",
        note: "the sum of the two rows above; the quoted 38.6 is rounded and ignores the geoid's centrifugal term",
    },
    Row {
        id: "cassini-gamma",
        quantity: "PPN parameter γ − 1",
        measure: gamma_minus_one,
        published: 2.1e-5,
        sigma: 2.3e-5,
        gate: Gate::Sigma(1.0),
        dataset: "bertotti-2003",
        revision: "2003",
        note: "a null row: GR says exactly zero, and the measurement is 0.9σ from it",
    },
    Row {
        id: "llr-gdot",
        quantity: "Ġ/G, per year",
        measure: gdot_over_g,
        published: -5.0e-15,
        sigma: 9.6e-15,
        gate: Gate::Sigma(1.0),
        dataset: "biskupek-2021",
        revision: "2021",
        note: "a null row at the current LLR level; the 2018 value was 7.1e-14, which is F11 in the wild",
    },
    Row {
        id: "gpb-geodetic",
        quantity: "geodetic precession of a gyroscope",
        measure: geodetic_precession_mas_per_year,
        published: 6601.8,
        sigma: 18.3,
        gate: Gate::Sigma(2.0),
        dataset: "everitt-2011",
        revision: "2011",
        note: "GPB's geodetic result; the frame-dragging half (37.2) is a refusal, not a miss. The +1.0 sigma \
               is the reference radius, and the derivation above shows the arithmetic",
    },
];

/// Write the table.
pub fn write_report<W: fmt::Write>(w: &mut W) -> fmt::Result {
    let head = "B1 - general relativity, weak field (published values pinned per row)";
    write_table(w, head, &ROWS)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use helicity_dmath::fabs;

    use super::*;

    #[test]
    fn every_b1_row_is_inside_its_gate() {
        for row in &ROWS {
            let d = deviation(row);
            let ok = passes(row);
            assert!(ok, "{} deviates by {:e}", row.id, d);
        }
    }

    #[test]
    fn the_gate_can_fail() {
        // A checker that cannot fail is a checker that says nothing. Move a published value by ten per cent and
        // the row must report failure.
        let mut row = ROWS[0];
        row.published *= 1.1;
        assert!(!passes(&row));
    }

    #[test]
    fn a_null_row_gates_in_sigmas_not_in_relative_terms() {
        let row = ROWS[6];
        assert_eq!(row.id, "cassini-gamma");
        let d = deviation(&row);
        assert!(fabs(d) < 1.0);
    }

    #[test]
    fn the_mercury_number_matches_the_published_prediction() {
        // 42.98″/century is Will's number for the leading term; this pins our closed form to it to four digits.
        let ours = mercury_precession_arcsec_per_century();
        assert!(fabs(ours - 42.98) < 5e-3);
        assert!(ours > 42.97);
    }

    #[test]
    fn the_report_renders_every_row() {
        let mut out = std::string::String::new();
        write_report(&mut out).expect("writes to a String");
        for row in &ROWS {
            assert!(out.contains(row.id));
        }
    }
}
