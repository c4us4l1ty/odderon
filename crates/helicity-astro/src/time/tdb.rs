//! The conversions: UTC in, TDB out, and the way back.
//!
//! The epoch is a single subtraction and the periodic term is four lines; what this file is for is the
//! *order* of the operations. The offset is added once, in TAI, because `TAI − UTC` is already inside the TAI
//! count — adding it again is the classic double-count that a round-trip test cannot see, since a conversion
//! and its inverse sharing a wrong constant cancel. The absolute anchor in `tests/time.rs` is what catches it.

use super::civil::{civil_from_days, days_from_civil, SECONDS_PER_DAY};
use super::leap::{
    beyond_table, leap_seconds_on, tai_minus_utc_at, tai_start_of_day, TAI_UTC_COVERED_THROUGH_DAY,
};
use super::{Civil, Scale, TimeError, TAI_UTC_COVERED_THROUGH};
use helicity_dmath::sin;

/// Seconds from 1970-01-01T00:00:00 to J2000 in **TT**.
///
/// This is the whole epoch conversion, and it is a single subtraction because TT is the scale on which the
/// offset is a definition rather than an observation. `946 728 000` s is 2000-01-01T12:00:00 — which is
/// 12:00:00 **TT**, since J2000 is defined in TT.
///
/// **Do not "simplify" this constant.** Two plausible-looking variants are both wrong, and both were shipped
/// before being caught:
///
/// * `946_728_000.0 - 32.184` — subtracts TT − TAI here *and* applies it in the conversion, so every date is
///   32.184 s off J2000.
/// * `946_728_000.0` with `TT = TAI + 32.184 + (TAI − UTC)` — adds the leap-second offset twice, because
///   `TAI − UTC` is already inside the TAI count.
///
/// Both variants leave the round trip agreeing with itself to 0.1 µs, because a conversion and its inverse
/// that share a wrong constant cancel. **Only an absolute anchor catches either**: the test
/// `j2000_in_utc_is_tdb_zero` asserts that `utc_to_tdb(2000-01-01T11:58:55.816)` is within a millisecond of
/// zero, and it is the only reason these were found.
const SECONDS_1970_TO_J2000_TT: f64 = 946_728_000.0;

/// `TT − TAI` in seconds, by definition.
const TT_MINUS_TAI: f64 = 32.184;

/// `TDB − TT` in seconds, to the leading periodic term.
///
/// Amplitude **1.6570 ms**, which is 12.7 m of along-track motion at low Earth orbit — 2.7× the 4.7 m
/// constant-precision residual in `tests/observe.rs`, which is the whole argument for this function existing.
///
/// The argument is **seconds since J2000 in TT**. Passing TDB or UTC instead moves the result by well under
/// the term's own size, but the distinction is the reason the parameter is named rather than anonymous.
///
/// The phase is the part worth stating, because it is the opposite of the obvious guess. The term is
/// proportional to the Earth's *radial velocity*, not to its distance from the barycentre, so its extremes
/// fall **near the equinoxes** — a quarter of an orbit away from perihelion and aphelion — and it is close to
/// zero at both apsides. Measured against this implementation: maximum `+1.6570 ms` at day 92.85 (early
/// April), minimum `−1.6570 ms` at day 277.42 (early October), and `−0.0726 ms` at day 0, i.e. almost
/// nothing on January 1, which is within a day of perihelion.
///
/// This is the standard engineering form (Fairhead & Bretagnon 1990, truncated). The omitted terms are tens of
/// microseconds — under a metre at LEO — and they are omitted because the full series is several hundred terms
/// for a correction below the noise of the positions it feeds.
pub fn tdb_minus_tt(seconds_since_j2000_tt: f64) -> f64 {
    let days = seconds_since_j2000_tt / SECONDS_PER_DAY;
    let mean_anomaly_deg = 357.53 + 0.985_600_3 * days;
    // `mean_anomaly_deg` grows without bound — 0.9856°/day is a full turn per year — so reduce it before
    // taking the sine. The kernel's `sin` reduces internally, but the *argument* is what loses precision first:
    // a century out, the angle is 3.6e4 rad and its fractional part carries only twelve digits.
    let g = reduce_degrees(mean_anomaly_deg) * core::f64::consts::PI / 180.0;
    // 0.0167 is the Earth's orbital eccentricity: the `e·sin g` term is the equation of the centre, the
    // first-order correction that makes this an ellipse rather than a circle.
    0.001_657 * sin(g + 0.016_7 * sin(g))
}

/// Reduce an angle in degrees to `[0, 360)`.
///
/// An exact identity for angles already in range, which is the common case (every date within a year of
/// J2000) and keeps the periodic term bit-for-bit predictable there.
fn reduce_degrees(degrees: f64) -> f64 {
    if (0.0..360.0).contains(&degrees) {
        return degrees;
    }
    let reduced = degrees - floor_div(degrees, 360.0) * 360.0;
    // `floor_div` guarantees `[0, 360)` up to rounding, so these are not expected to fire; they are here so
    // that a rounding edge cannot return an angle outside the range the caller was promised.
    if reduced >= 360.0 {
        reduced - 360.0
    } else if reduced < 0.0 {
        reduced + 360.0
    } else {
        reduced
    }
}

/// `floor(a / b)` for finite `b != 0`, without `f64::floor` — which is a `std` method and unavailable to a
/// `no_std` crate.
///
/// The sign test is `truncated > quotient`, not `quotient < 0.0`. Those look equivalent and are not: the
/// second is wrong for any quotient in `(-1, 0)`, where truncation gives `0` and the true floor is `-1`. That
/// bug is invisible for positive dates, which is every date this module was first tested against, and then
/// silently moves the day boundary by one second for dates before 1970.
fn floor_div(numerator: f64, denominator: f64) -> f64 {
    let quotient = numerator / denominator;
    let truncated = quotient as i64 as f64;
    if truncated > quotient {
        truncated - 1.0
    } else {
        truncated
    }
}

/// Convert a UTC reading to **TDB seconds since J2000**.
///
/// This is the entry point a schedule uses: a game clock, a mission planner, a pass banner. The result is in
/// the same units as the kernel's `dt`, so it can be handed straight to [`crate::propagate`].
///
/// ## Errors, each a different statement
///
/// * [`TimeError::BeforeLeapSecondEra`] — before 1972-01-01. UTC then was a rubber-second system with
///   fractional offsets, and the integer table is the wrong model. Refused rather than extrapolated
///   backwards, because a plausible number is worse than no number.
/// * [`TimeError::BeyondLeapSecondTable`] — after 2026-12-31, the end of the announced range. **Deliberately
///   an error rather than an extrapolation.** Leap seconds are announced about six months ahead; a date past
///   the last announcement is not a computation, it is a guess, and a caller has to be able to see that in
///   order to present it as provisional. The variant carries the range's end so the message can say *when* it
///   stops.
/// * [`TimeError::NoLeapSecondOnThisDay`] — a `23:59:60` on a day the table records no leap second.
///
/// ## Why the arithmetic is in this order
///
/// The second-of-day is formed in the **UTC** calendar first, where `23:59:60` is exactly second 86 400 —
/// the next day's midnight is second 86 401 on that day, which is what makes the leap second a second rather
/// than a relabelling. Only then is the day's offset added, giving a TAI count that is monotone across the
/// boundary. Doing it the other way round (adding the offset per-second) is how implementations end up with
/// two instants sharing one scalar.
pub fn utc_to_tdb(civil: &Civil) -> Result<f64, TimeError> {
    let days = civil.days_since_1970();
    if beyond_table(days) {
        return Err(TimeError::BeyondLeapSecondTable {
            table_ends: TAI_UTC_COVERED_THROUGH,
        });
    }
    let offset = tai_minus_utc_at(days)?;
    if civil.second == 60 && leap_seconds_on(days) == 0 {
        return Err(TimeError::NoLeapSecondOnThisDay);
    }

    let second_of_day = civil.hour as f64 * 3600.0
        + civil.minute as f64 * 60.0
        + civil.second as f64
        + civil.fraction;
    let tai = days as f64 * SECONDS_PER_DAY + offset as f64 + second_of_day;

    // TAI -> TT is the definition; TT -> TDB is the periodic term. `S_J` is the *TT* reading of J2000, so one
    // subtraction is the entire epoch conversion — see the warning on the constant.
    let tt_since_j2000 = tai + TT_MINUS_TAI - SECONDS_1970_TO_J2000_TT;
    Ok(tt_since_j2000 + tdb_minus_tt(tt_since_j2000))
}

/// Convert **TDB seconds since J2000** back to a UTC reading.
///
/// The inverse of [`utc_to_tdb`], and exact wherever the forward conversion is defined: every leap-second
/// boundary round-trips, `23:59:60` included, which `tests/time.rs` checks for all 28 table rows rather than
/// for the one date someone thought of.
///
/// ## The part that is easy to get wrong
///
/// `23:59:60` on a leap day and `00:00:00` the following day are the **same TAI instant**. A naive inverse
/// therefore has two civil readings for one scalar, and whichever it picks, the other becomes unreachable —
/// the first version of this function oscillated between them and produced `hour: 24`. The fix is to search
/// candidate days **earliest first** and to accept a second-of-day up to 86 401 on a leap day: asking the
/// earlier day first reports the leap second, and the duplicate midnight is then simply never returned. The
/// function is a bijection on the instants it can produce, which is the property the tests pin.
///
/// The refusals are the same three the forward conversion makes, and for the same reasons: `BeforeLeapSecondEra`
/// outside 1972–2026, `BeyondLeapSecondTable` past the covered range (carrying its end date so a UI can show it), and
/// `BadCivil` for a non-finite input or an instant that cannot be represented. The directions are symmetric on
/// purpose — an inverse that could produce a civil reading the forward conversion refuses would let a caller
/// manufacture a date the module claims not to support.
pub fn tdb_to_utc(tdb_seconds_since_j2000: f64) -> Result<Civil, TimeError> {
    if !tdb_seconds_since_j2000.is_finite() {
        return Err(TimeError::BadCivil);
    }

    // TDB = TT + periodic(TT), so invert: TT = TDB − periodic(TT). A fixed three passes of a 1.658 ms
    // correction converges past the last bit that matters, and a fixed count cannot make the answer depend on
    // a rounding comparison — which is how inverse functions acquire a one-ulp discontinuity nobody can debug.
    let mut tt = tdb_seconds_since_j2000;
    for _ in 0..3 {
        tt = tdb_seconds_since_j2000 - tdb_minus_tt(tt);
    }

    // Undo both offsets at once, since TT = TAI + 32.184 − S_J.
    let tai = tt + SECONDS_1970_TO_J2000_TT - TT_MINUS_TAI;
    let guess = floor_div(tai, SECONDS_PER_DAY) as i64;

    for day in [guess - 1, guess, guess + 1] {
        // A day beyond the announced range must be skipped, not converted. `tai_minus_utc_at` would happily
        // answer for a date past it — the last published offset is the best guess available — and the inverse
        // would then produce a civil reading for exactly the dates the forward conversion refuses, which is how
        // a module ends up with a gate that only works in one direction.
        if beyond_table(day) {
            continue;
        }
        let start = match tai_start_of_day(day) {
            Some(s) => s,
            // Before 1972 there is no offset, so there is no valid answer to fall back to.
            None => continue,
        };
        let second_of_day = tai - start;
        let limit = SECONDS_PER_DAY + leap_seconds_on(day) as f64;
        if (0.0..limit).contains(&second_of_day) {
            let (year, month, day_of_month) = civil_from_days(day);
            if second_of_day >= SECONDS_PER_DAY {
                // The leap second: `:60` of the last minute of the day, with its own fraction. This is the
                // branch that makes the identity hold at the boundary.
                return Ok(Civil {
                    year,
                    month,
                    day: day_of_month,
                    hour: 23,
                    minute: 59,
                    second: 60,
                    fraction: second_of_day - SECONDS_PER_DAY,
                });
            }
            let whole = second_of_day as i64;
            return Ok(Civil::from_days_and_second(
                day,
                whole,
                second_of_day - whole as f64,
            ));
        }
    }

    // No candidate day held this instant, so it is outside the representable range. Classify it against the two
    // ends of the table rather than by remembering which candidate failed: the search visits neighbours, so a
    // flag set during it depends on which of three days happened to be in range, and an instant one second past
    // the end would then be reported as malformed instead of as provisional.
    let first = tai_start_of_day(days_from_civil(1972, 1, 1)).unwrap_or(0.0);
    // The end of the *covered* span, not of the pinned one. `leap_seconds_on` answers 0 everywhere inside the
    // pinning, which is correct here: no leap second was inserted inside it. Using the covered boundary keeps
    // this consistent with `beyond_table`, so the inverse cannot answer for a date the forward refuses.
    let last = tai_start_of_day(TAI_UTC_COVERED_THROUGH_DAY).unwrap_or(first)
        + SECONDS_PER_DAY
        + leap_seconds_on(TAI_UTC_COVERED_THROUGH_DAY) as f64;
    if tai < first {
        Err(TimeError::BeforeLeapSecondEra)
    } else if tai >= last {
        Err(TimeError::BeyondLeapSecondTable {
            table_ends: TAI_UTC_COVERED_THROUGH,
        })
    } else {
        Err(TimeError::BadCivil)
    }
}

/// Convert a number of seconds between two scales whose offset is a constant, returning `None` where it is
/// not.
///
/// TAI and TT differ by 32.184 s by definition, so converting between them needs no date and no table. UTC
/// needs leap seconds and TDB needs the periodic term, both of which require a date — so both are refused
/// here rather than silently treated as TAI. This is the function a caller reaches for when they have a
/// duration rather than an instant; for an instant, use [`utc_to_tdb`].
pub fn convert_constant_offset(seconds: f64, from: Scale, to: Scale) -> Option<f64> {
    let offset_of = |scale: Scale| match scale {
        Scale::Tai => Some(0.0),
        Scale::Tt => Some(TT_MINUS_TAI),
        // Neither is a constant offset from an atomic count: UTC steps by whole seconds at unpredictable
        // dates, and TDB varies periodically with the date. Returning `seconds` here — the tempting
        // convenience — would be wrong by up to 69 s and 1.658 ms respectively, and wrong *silently*.
        Scale::Utc | Scale::Tdb => None,
    };
    let from_offset = offset_of(from)?;
    let to_offset = offset_of(to)?;
    Some(seconds + (to_offset - from_offset))
}
