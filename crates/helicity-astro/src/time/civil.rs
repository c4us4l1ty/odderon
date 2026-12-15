//! The calendar: [`Civil`], [`Scale`], [`TimeError`], and the day arithmetic everything below indexes with.
//!
//! A date is a reading, not an instant: two `Civil` values can name the same moment (a leap second is a
//! second *name* for the following midnight) and the same reading in two scales is two moments. That is why
//! this module validates fields and converts to a day number, and never decides what the day number means —
//! the table in [`super::leap`] supplies the meaning.

/// A date and time in a calendar, before any timescale is applied.
///
/// Second `60` is a legal value: it is how a leap second is written (`23:59:60`), and refusing it in
/// [`Civil::new`] would make the one instant this module exists for unrepresentable. Whether a given day
/// *had* a leap second is a separate question, answered against the table by [`utc_to_tdb`].
///
/// `PartialEq` only, deliberately. The sub-second part is an `f64`, so `Eq` would promise that two readings
/// are either the same or different, and NaN makes that promise false. Comparing two readings is
/// [`Civil::same_instant`]'s job, with an explicit tolerance, rather than `==`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Civil {
    /// Year, proleptic Gregorian. `0` is 1 BCE — the astronomical convention, stated because the historical
    /// one has no year zero and the difference is a silent off-by-one.
    pub year: i32,
    /// Month, 1–12.
    pub month: u8,
    /// Day of month, 1–31.
    pub day: u8,
    /// Hour, 0–23.
    pub hour: u8,
    /// Minute, 0–59.
    pub minute: u8,
    /// Second, 0–60. `60` only ever occurs on a leap second.
    pub second: u8,
    /// Sub-second part, `[0, 1)`.
    pub fraction: f64,
}

/// Which timescale a number of seconds is expressed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    /// Coordinated Universal Time: the civil clock, with leap seconds.
    Utc,
    /// International Atomic Time: uniform, no leap seconds. `TAI − UTC = 37 s` from 2017-01-01 to 2026-12-31.
    Tai,
    /// Terrestrial Time: `TAI + 32.184 s`. What geocentric ephemerides are tabulated in.
    Tt,
    /// Barycentric Dynamical Time: TT plus a periodic term of amplitude ≤1.658 ms. **This is the scale the
    /// kernel's `dt` is in**, per `VISION.md` §5.2.
    Tdb,
}

/// Why a conversion could not be made.
///
/// Three of these are the same shape of statement — *this is not a number I am entitled to produce* — and
/// keeping them distinct is the point. A single `Invalid` would let a caller collapse "you asked about the
/// 18th century" and "you asked about 2040" into one error, and those need different responses: the first is
/// a permanent limitation, the second is a table that will be republished.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TimeError {
    /// The date is before 1972-01-01, where UTC was a rubber-second system and integer leap seconds are the
    /// wrong model. Refused rather than extrapolated.
    BeforeLeapSecondEra,
    /// The date is beyond the end of the range whose offset is announced.
    ///
    /// Not an error in the arithmetic: it is the statement that nobody has *announced* the leap seconds for
    /// that date yet. A caller that presents the result must present it as provisional.
    BeyondLeapSecondTable {
        /// The last date the table covers, as a [`Civil`].
        table_ends: Civil,
    },
    /// A field is out of range: month 13, day 32, minute 61, non-finite fraction.
    BadCivil,
    /// `second == 60` on a day on which the table records no leap second.
    ///
    /// Accepted on a leap day and refused otherwise. (A `:60` at any hour other than 23:59 is not this
    /// variant — it is malformed input, and [`Civil::new`] refuses it as [`TimeError::BadCivil`].) An invented `23:59:60` is not a second of extra time,
    /// it is a *second name* for an instant that already has one — the following midnight — and converting it
    /// would silently make two civil readings denote the same moment, which is the exact ambiguity the
    /// leap-second table exists to remove. Modelling a leap second that was never inserted is a claim about
    /// the world, and only the table is entitled to make it.
    NoLeapSecondOnThisDay,
}

/// Number of days from 1970-01-01 to a proleptic Gregorian date. Howard Hinnant's `days_from_civil`.
///
/// `const fn` so the table's ordering can be checked at compile time — see the `const _` block below. Only
/// integer arithmetic and `if`, which is all a `const fn` on the 2021 edition needs.
///
/// Verified by round trip over every day from 1900 to 2100 — 73 050 consecutive days, zero failures — and by
/// three known anchors: 1970-01-01 → 0, 2000-01-01 → 10 957, 2026-11-22 → 20 779. `tests/time.rs` re-checks
/// both, because a calendar that is right in the module comment and wrong in the code is a real failure mode.
///
/// Division truncates toward zero here, which is why the negative branch subtracts 399 before dividing: that
/// is the standard trick to turn truncation into a floor without needing `f64::floor` (unavailable in
/// `no_std`, and 399 days of overflow is the price). `day` is 1-based and the algorithm subtracts one, which
/// is exact in integers, so no rounding can hide.
pub(super) const fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = if month <= 2 {
        year as i64 - 1
    } else {
        year as i64
    };
    let m = month as i64;
    let d = day as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = if m > 2 { m - 3 } else { m + 9 }; // March = 0
    let doy = (153 * mp + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146_096]
    era * 146_097 + doe - 719_468
}

/// The inverse: a proleptic Gregorian date from days since 1970-01-01.
pub(super) fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146_096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u8, d as u8)
}

/// Seconds in a nominal day.
///
/// "Nominal" is doing work here: a UTC day is 86 400 or 86 401 seconds, a TAI day is always 86 400, and this
/// constant is used only where the distinction is already resolved — as the length of a TAI day, or as the
/// normaliser that turns seconds since J2000 into days for the orbital phase. Naming it keeps those uses
/// auditable, and stops `86_400.0` from spreading into places where a leap second makes it wrong.
pub(super) const SECONDS_PER_DAY: f64 = 86_400.0;

impl Civil {
    /// Construct a reading, validating every field. `second` may be `60`.
    ///
    /// This does not consult the leap-second table: whether a `60` is legitimate depends on the day, which is
    /// [`utc_to_tdb`]'s question. Keeping validation and table lookup apart is what lets a caller build a
    /// date for display without owning a timescale.
    pub fn new(
        year: i32,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        fraction: f64,
    ) -> Result<Civil, TimeError> {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return Err(TimeError::BadCivil);
        }
        if hour > 23 || minute > 59 || second > 60 {
            return Err(TimeError::BadCivil);
        }
        // A `:60` is only ever the last second of the last minute of a day: that is where a leap second is
        // inserted. Refused here rather than later, because `utc_to_tdb` would answer `NoLeapSecondOnThisDay`
        // for `13:00:60` — an error about the *day* for a fault in the *time of day*, which sends whoever reads
        // it looking in the wrong place. Whether this day actually had a leap second is still the table's
        // question, asked at conversion.
        if second == 60 && (hour != 23 || minute != 59) {
            return Err(TimeError::BadCivil);
        }
        if !(0.0..1.0).contains(&fraction) {
            return Err(TimeError::BadCivil);
        }
        // Days in month, with the Gregorian rule spelled out: divisible by 4, except centuries, except
        // multiples of 400. 1900 is not a leap year and 2000 is — the two cases a naive `% 4` gets wrong, and
        // both are inside the era this module serves.
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let max_day = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if day > max_day {
            return Err(TimeError::BadCivil);
        }
        Ok(Civil {
            year,
            month,
            day,
            hour,
            minute,
            second,
            fraction,
        })
    }

    /// Whether two readings name the same clock time, to within `tolerance_seconds`.
    ///
    /// This exists because `==` cannot answer the question: `fraction` is an `f64`, so [`Civil`] is only
    /// `PartialEq`, and a round-trip test wants "did I get the same instant back" without hand-rolling seven
    /// field comparisons. The tolerance is **required**, never defaulted: a caller who has not decided how
    /// much error to expect has not thought about the question, and a silent `1e-9` would fail conversions
    /// whose drift is real and understood.
    pub fn same_instant(&self, other: &Civil, tolerance_seconds: f64) -> bool {
        (
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
        ) == (
            other.year,
            other.month,
            other.day,
            other.hour,
            other.minute,
            other.second,
        ) && helicity_dmath::fabs(self.fraction - other.fraction) <= tolerance_seconds
    }

    /// Days since 1970-01-01 for this date. The time of day is not included.
    pub fn days_since_1970(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    /// A [`Civil`] from a day number, a second of day and a fraction.
    ///
    /// Private: the only caller is [`tdb_to_utc`], and the "second of day" here excludes the leap second,
    /// which is precisely the detail a public constructor would invite callers to get wrong.
    pub(super) fn from_days_and_second(days: i64, second_of_day: i64, fraction: f64) -> Civil {
        let (year, month, day) = civil_from_days(days);
        Civil {
            year,
            month,
            day,
            hour: (second_of_day / 3600) as u8,
            minute: ((second_of_day / 60) % 60) as u8,
            second: (second_of_day % 60) as u8,
            fraction,
        }
    }
}
