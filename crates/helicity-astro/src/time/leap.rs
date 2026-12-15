//! The leap-second table, and the two constants that say how far its authority reaches.
//!
//! The table is data, not physics: it is short, it is stable, and it **expires**. A row marks an instant at
//! which `TAI − UTC` changed; it cannot state that nothing changed afterwards, which is why coverage
//! ([`TAI_UTC_COVERED_THROUGH`]) and pinning ([`TAI_UTC_PINNED_THROUGH`]) are separate claims from the last
//! row. Every lookup here takes a day number, never a time of day, because an offset change happens at
//! midnight and a day is therefore entirely before or entirely after it.

use super::TimeError;
use super::civil::{days_from_civil, Civil, SECONDS_PER_DAY};

// ---------------------------------------------------------------------------------------------
// The leap-second table
// ---------------------------------------------------------------------------------------------

/// One row of the leap-second table: from this UTC date onwards, `TAI − UTC` is [`LeapSecond::tai_minus_utc`].
///
/// Public, because the table is *data the caller may need to present*, not an implementation detail.
/// Anything that shows a UTC clock has to be able to say "this conversion is authoritative through
/// 2026-12-31 and provisional after", and it cannot say that if the table is private.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeapSecond {
    /// Year the offset took effect, UTC.
    pub year: i32,
    /// Month the offset took effect, UTC.
    pub month: u8,
    /// Day of the month the offset took effect, UTC.
    pub day: u8,
    /// `TAI − UTC` in seconds, from this date onwards.
    pub tai_minus_utc: i32,
}

/// The leap-second table, as published by the IERS.
///
/// Each row reads "from this UTC date onwards, `TAI − UTC` is this many seconds". The first row is the 1972
/// baseline of 10 s, and the last is 2017-01-01, where the offset became 37 s. Twenty-seven leap seconds have
/// been inserted since the baseline, so there are 28 rows.
///
/// **A row marks an instant, not a span.** The last row says 37 s became current on 2017-01-01; it does not
/// say 37 s stayed current, because a table of changes cannot state an absence of changes. That the value did
/// stay current to the end of 2026 comes from the IERS announcement and is recorded in
/// [`TAI_UTC_COVERED_THROUGH`] and [`TAI_UTC_PINNED_THROUGH`]. Reading the last row as the end of the table's
/// authority — which this file did until it was noticed — makes the module refuse every date after 2017-01-01,
/// including the present.
///
/// **This is data, not physics.** It ships as a constant because it is short and stable, but it expires: the
/// module treats "beyond the announced range" as a distinct answer from "in the range", never as an
/// extrapolation.
// Skipped by rustfmt on purpose: one row per line is the whole point of this table, and the alternative the
// formatter prefers (a row's fields across four lines) makes 28 dates unreadable and any typo invisible.
#[rustfmt::skip]
pub const LEAP_SECONDS: [LeapSecond; 28] = [
    LeapSecond { year: 1972, month: 1, day: 1, tai_minus_utc: 10 },
    LeapSecond { year: 1972, month: 7, day: 1, tai_minus_utc: 11 },
    LeapSecond { year: 1973, month: 1, day: 1, tai_minus_utc: 12 },
    LeapSecond { year: 1974, month: 1, day: 1, tai_minus_utc: 13 },
    LeapSecond { year: 1975, month: 1, day: 1, tai_minus_utc: 14 },
    LeapSecond { year: 1976, month: 1, day: 1, tai_minus_utc: 15 },
    LeapSecond { year: 1977, month: 1, day: 1, tai_minus_utc: 16 },
    LeapSecond { year: 1978, month: 1, day: 1, tai_minus_utc: 17 },
    LeapSecond { year: 1979, month: 1, day: 1, tai_minus_utc: 18 },
    LeapSecond { year: 1980, month: 1, day: 1, tai_minus_utc: 19 },
    LeapSecond { year: 1981, month: 7, day: 1, tai_minus_utc: 20 },
    LeapSecond { year: 1982, month: 7, day: 1, tai_minus_utc: 21 },
    LeapSecond { year: 1983, month: 7, day: 1, tai_minus_utc: 22 },
    LeapSecond { year: 1985, month: 7, day: 1, tai_minus_utc: 23 },
    LeapSecond { year: 1988, month: 1, day: 1, tai_minus_utc: 24 },
    LeapSecond { year: 1990, month: 1, day: 1, tai_minus_utc: 25 },
    LeapSecond { year: 1991, month: 1, day: 1, tai_minus_utc: 26 },
    LeapSecond { year: 1992, month: 7, day: 1, tai_minus_utc: 27 },
    LeapSecond { year: 1993, month: 7, day: 1, tai_minus_utc: 28 },
    LeapSecond { year: 1994, month: 7, day: 1, tai_minus_utc: 29 },
    LeapSecond { year: 1996, month: 1, day: 1, tai_minus_utc: 30 },
    LeapSecond { year: 1997, month: 7, day: 1, tai_minus_utc: 31 },
    LeapSecond { year: 1999, month: 1, day: 1, tai_minus_utc: 32 },
    LeapSecond { year: 2006, month: 1, day: 1, tai_minus_utc: 33 },
    LeapSecond { year: 2009, month: 1, day: 1, tai_minus_utc: 34 },
    LeapSecond { year: 2012, month: 7, day: 1, tai_minus_utc: 35 },
    LeapSecond { year: 2015, month: 7, day: 1, tai_minus_utc: 36 },
    LeapSecond { year: 2017, month: 1, day: 1, tai_minus_utc: 37 },
];

/// The last **date** whose `TAI − UTC` offset is announced: the end of 2026.
///
/// Every date up to and including this one converts; the day after does not. Two different facts used to be
/// conflated in this constant, and separating them is what lets the clock work in the game's own present:
///
/// * [`LEAP_SECONDS`]'s last row is 2017-01-01, and a table row is an **instant** — the moment an offset
///   took effect — not a span. So the table's last row says nothing about the offset on 2017-01-02, even
///   though the value happens to be the same.
/// * That the offset *went on being* 37 s is a separate fact, and it is announced, not assumed: IERS
///   Bulletin C 72 (2026-07-06) states no leap second at the end of December 2026 and records
///   `UTC − TAI = −37 s` from 2017-01-01 "until further notice". Nine years elapsed with no leap second,
///   which is the longest such gap since the system began.
///
/// So this constant is bounded by **coverage of the announcement**, not by the last leap second. Bounding it
/// at 2017 would refuse every date in the present, and this project's own rule forbids passing a number off
/// as measured when nobody measured it — but it equally forbids calling an announced value a guess.
///
/// 2026-12-31 is a *real* boundary rather than a convenient one: the next possible insertion date after it is
/// 2027-06-30, and continuous UTC takes effect 2027-05-20 (CGPM Resolution 5, 2026), so 2027-01-01 is the day
/// after which the leap-second question stops being askable in this form. Whoever extends this must re-derive
/// [`TAI_UTC_PINNED_THROUGH`] rather than assuming the pinning continues.
pub const TAI_UTC_COVERED_THROUGH: Civil = Civil {
    year: 2026,
    month: 12,
    day: 31,
    hour: 0,
    minute: 0,
    second: 0,
    fraction: 0.0,
};

/// The last date of the announced **zero-leap-second span**, 2017-01-01 through 2026-12-31.
///
/// At the time of writing the offset is the same on every date in that span (37 s), which is why the entry in
/// [`LEAP_SECONDS`] for 2017-01-01 serves the whole of it. That is a property someone observed and recorded
/// here, not one the table encodes: a table row cannot say "and nothing changed for ten years".
///
/// Split from [`TAI_UTC_COVERED_THROUGH`] on purpose. If an announcement ever inserts a leap second inside a
/// pinned span, this constant is the one that is *false*, and it is a compile error two lines below rather
/// than a wrong second handed to a player. If the span simply ends — as it does after 2026 — the other
/// constant moves and this one does not.
pub const TAI_UTC_PINNED_THROUGH: Civil = Civil {
    year: 2026,
    month: 12,
    day: 31,
    hour: 0,
    minute: 0,
    second: 0,
    fraction: 0.0,
};

/// The day number of [`TAI_UTC_COVERED_THROUGH`]: 2026-12-31 is 20 818 days after 1970-01-01.
///
/// A literal, not a call to [`days_from_civil`], so that the two can disagree and a check can notice. A
/// constant that derives its own index cannot be wrong in a way anything detects; this one is cross-checked
/// against the calendar by the `const _` block below *and* by a test.
pub(super) const TAI_UTC_COVERED_THROUGH_DAY: i64 = 20_818;

// The pinned span's two day numbers are asserted inline in the `const _` block below rather than given named
// constants, because nothing at run time consults them: `beyond_table` and the inverse both use the *covered*
// boundary. A named constant with no consumer is dead code, which this crate denies, and the property worth
// keeping is only that the literals be checked against the calendar — which a literal in an `assert!` does.

/// The first day of the announced zero-leap-second span: the date `LEAP_SECONDS`'s last row takes effect.
///
/// Named because the compile-time checks below need it as a *date* rather than as "the table's last row",
/// and because the distinction is the whole point of this section: a row is an instant, a span is a claim.
///
/// Public so a test can assert that the span starts where the table's last row does, and so a UI can describe
/// the range it is showing. It has no run-time consumer inside the module, which is why the two day-number
/// literals below it stay literals: a named constant nothing calls is dead code.
pub const TAI_UTC_PINNED_START: Civil = Civil {
    year: 2017,
    month: 1,
    day: 1,
    hour: 0,
    minute: 0,
    second: 0,
    fraction: 0.0,
};

/// A calendar date's day number, at compile time — used only to check the table while the compiler is running.
const fn day_of(year: i32, month: u8, day: u8) -> i64 {
    days_from_civil(year, month, day)
}

// The table must be strictly increasing in both date and offset, for the same reason a sorted array must be
// sorted: a duplicated or out-of-order row produces a step function that goes backwards, and the failure
// would surface as one wrong second on one date, years later, long after anyone remembers this file. Checking
// it here costs nothing at run time, cannot be skipped by a disabled test, and turns the mistake into a
// compile error in the file that made it.
//
// `tests/time.rs` asserts the same properties with readable messages; this is the version that fails the
// *build*.
const _: () = {
    let mut i = 1;
    while i < 28 {
        let (prev, this) = (LEAP_SECONDS[i - 1], LEAP_SECONDS[i]);
        assert!(day_of(this.year, this.month, this.day) > day_of(prev.year, prev.month, prev.day));
        assert!(this.tai_minus_utc > prev.tai_minus_utc);
        i += 1;
    }
    let last = LEAP_SECONDS[27];
    let last_row_day = day_of(last.year, last.month, last.day);

    // The table's last row is 2017-01-01, the first day of the pinned span.
    assert!(last_row_day == day_of(2017, 1, 1));

    // THE STALE-ASSUMPTION CHECK. The pinning below is only true while the table's last row is the *start* of
    // the span — i.e. while no leap second was inserted inside it. Appending a row dated within the span makes
    // the last row later than the span's start, and this stops compiling. The fix when that happens is to
    // shorten `TAI_UTC_PINNED_THROUGH` to the day before the new row, never to delete this assertion: an
    // inserted second is exactly the event that makes a "nothing changed here" claim false.
    assert!(
        last_row_day
            == day_of(
                TAI_UTC_PINNED_START.year,
                TAI_UTC_PINNED_START.month,
                TAI_UTC_PINNED_START.day
            )
    );

    // Coverage cannot end before the pinning does, or a date known to be pinned would be refused. Coverage may
    // end later: an announced no-change extends it without adding a row.
    assert!(
        day_of(
            TAI_UTC_COVERED_THROUGH.year,
            TAI_UTC_COVERED_THROUGH.month,
            TAI_UTC_COVERED_THROUGH.day
        ) >= day_of(
            TAI_UTC_PINNED_START.year,
            TAI_UTC_PINNED_START.month,
            TAI_UTC_PINNED_START.day
        )
    );

    // The hand-written day numbers the converter compares against are the documented dates.
    assert!(
        day_of(
            TAI_UTC_COVERED_THROUGH.year,
            TAI_UTC_COVERED_THROUGH.month,
            TAI_UTC_COVERED_THROUGH.day
        ) == TAI_UTC_COVERED_THROUGH_DAY
    );
    assert!(last_row_day == 17_167);
    assert!(
        day_of(
            TAI_UTC_PINNED_THROUGH.year,
            TAI_UTC_PINNED_THROUGH.month,
            TAI_UTC_PINNED_THROUGH.day
        ) == 20_818
    );
};

// ---------------------------------------------------------------------------------------------
// Lookups into the table: day number in, offset out
// ---------------------------------------------------------------------------------------------

/// `TAI − UTC` in seconds, for a UTC **day number**.
///
/// The table is a step function of the calendar date, so the date is a complete index into it and the time of
/// day never enters. That is not a shortcut, it is why the conversion can be exact: an offset change happens
/// at midnight, so a day is *entirely* before or *entirely* after it. Indexing instead by a naive scalar of
/// elapsed seconds is the mistake that puts `23:59:60` and the following midnight on the same integer.
fn tai_minus_utc_at(days: i64) -> Result<i32, TimeError> {
    // The 1972 baseline, by day number. Anything earlier is refused, not clamped: UTC before 1972 used
    // fractional offsets, and clamping would silently apply a 10 s step to a date where no such step existed.
    if days < days_from_civil(1972, 1, 1) {
        return Err(TimeError::BeforeLeapSecondEra);
    }
    let mut offset = LEAP_SECONDS[0].tai_minus_utc;
    // Iterating by value: `LeapSecond` is `Copy`, so this needs no index and cannot go out of bounds.
    for row in LEAP_SECONDS {
        if day_of(row.year, row.month, row.day) <= days {
            offset = row.tai_minus_utc;
        }
    }
    Ok(offset)
}

/// True when the date is beyond the range whose offset is announced.
///
/// The last covered date is inclusive: at 2026-12-31T00:00:00 the announced offset is in force, and that is a
/// fact the IERS states. What is unknown is any date after it, because no later leap second has been
/// announced. The comparison is therefore `>` and not `>=`; `>=` would make the announced
/// last date unconvertible, which is the sort of off-by-one that reads as "the table is stale" rather than as
/// a bug.
fn beyond_table(days: i64) -> bool {
    days > TAI_UTC_COVERED_THROUGH_DAY
}

/// The TAI count — seconds since 1970-01-01T00:00:00 TAI — at the start of a UTC day.
///
/// This is the index the inverse searches on, and it is what makes the leap second representable:
/// `23:59:60` on a leap day and `00:00:00` on the following day are the *same* TAI instant, so the day they
/// are filed under is the only thing that distinguishes them. `None` before 1972, where there is no answer to
/// give.
fn tai_start_of_day(day: i64) -> Option<f64> {
    let offset = tai_minus_utc_at(day).ok()?;
    Some(day as f64 * SECONDS_PER_DAY + offset as f64)
}

/// How much longer than 24 hours the day is: `0`, or `1` on a day that ends in a leap second.
///
/// Asked as a difference rather than looked up, because "did this day have a leap second" is exactly "did the
/// offset grow at the next midnight", and deriving it keeps the two facts from disagreeing.
fn leap_seconds_on(day: i64) -> u8 {
    let here = tai_minus_utc_at(day).unwrap_or(0);
    let next = tai_minus_utc_at(day + 1).unwrap_or(here);
    if next > here {
        (next - here) as u8
    } else {
        0
    }
}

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
