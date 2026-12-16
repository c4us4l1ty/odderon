//! ENDF-6: the number format, and the interpolation law a file states.
//!
//! `BLOCKS.md` B4 ingests evaluated cross-sections, and **ENDF/B-VIII.0 is the one dataset that may ship** —
//! `DATA-LICENSING.md` §6.1 classed it `OPEN` on a US-government-work basis while AME, NUBASE and REACLIB went
//! behind the seam. So this is the first module in the repository whose input is a real evaluation.
//!
//! What it is *not* is a file reader. It handles the two things that decide whether the numbers a rate is built
//! from are right:
//!
//! * **ENDF's eleven-character float**, `±1.234567±e`, with the `E` implied. Parsed strictly, because a file
//!   that arrives containing `1.0E+5` has been rewritten on the way, and a parser that accepts both readings
//!   cannot tell you which one it got.
//! * **The interpolation law (`INT`)** that says what the table means *between* its points. A network asks for
//!   σ at an energy it chose; taking the nearest tabulated value instead of interpolating is the difference
//!   between a rate and an average of nearby rates, and the evaluator already said which law the data follows.
//!
//! Three refusals carry the weight: a number in any form but ENDF's own; a table whose energies do not increase,
//! because the search assumes they do; and **a log axis over a non-positive point**, because `ln 0` is not a
//! very negative number but an undefined one, and a threshold reaction's first point is exactly where a log-log
//! region begins.
//!
//! The region table is the file's own structure — ENDF says "points 1..NBT follow law INT, the next points
//! another law" — and it is kept as structure rather than flattened, because flattening would silently pick one
//! law for points the evaluator gave another.

use helicity_dmath::{exp, is_finite, ln};

/// Why an ENDF number or table was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EndfError {
    /// A number that is not in ENDF's eleven-character form.
    BadNumber,
    /// An interpolation law outside `1..=5`.
    UnknownLaw(i32),
    /// Energies that do not strictly increase, so the table cannot be searched.
    NotMonotonic,
    /// A region boundary that does not increase, or that does not land on the last point.
    BadRegionBoundary(usize),
    /// A log axis over a point that is not positive: the logarithm does not exist there.
    BadLogAxis(usize),
    /// A table with no points, or no regions.
    Empty,
}

/// Parse one ENDF number: `±1.234567±e`, with the exponent sign in place of an `E`.
///
/// The exponent is applied by repeated multiplication by ten rather than through a `pow`, so the same field
/// gives the same bits on every platform — and ENDF exponents are two-digit, where that is exact enough to be
/// preferable to a library call.
///
/// # Errors
///
/// [`EndfError::BadNumber`] for anything else — including `1.0E+5`, which is a fine number and not the format.
pub fn number(field: &str) -> Result<f64, EndfError> {
    let text = field.trim();
    if text.is_empty() || text.contains('e') || text.contains('E') {
        // An `E` is the one difference between ENDF's format and everything else's, so it is checked by name
        // rather than left to the mantissa's parser -- `1.0e5` parses perfectly well as an f64, and accepting it
        // would mean a file had been rewritten before it reached us.
        return Err(EndfError::BadNumber);
    }
    // The first sign after the leading character is the exponent's: ENDF writes `-1.234567-5`, where the second
    // minus is `×10⁻⁵`. Scanning from index one is what keeps the mantissa's sign out of it.
    let bytes = text.as_bytes();
    let mut split = text.len();
    for (i, byte) in bytes.iter().enumerate().skip(1) {
        if *byte == b'+' || *byte == b'-' {
            split = i;
            break;
        }
    }
    let mantissa: f64 = match text[..split].parse() {
        Ok(value) => value,
        Err(_) => return Err(EndfError::BadNumber),
    };
    if split == text.len() {
        return Ok(mantissa);
    }
    let exponent: i32 = match text[split..].parse() {
        Ok(value) => value,
        Err(_) => return Err(EndfError::BadNumber),
    };
    let mut scale = 1.0f64;
    let steps = exponent.unsigned_abs();
    for _ in 0..steps {
        scale *= 10.0;
    }
    if exponent < 0 {
        Ok(mantissa / scale)
    } else {
        Ok(mantissa * scale)
    }
}

/// The interpolation laws ENDF's `INT` codes name, in the order the standard lists them.
///
/// The name is `<x>-<y>`: `LinLog` is linear in energy and logarithmic in cross-section, which is INT=3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interp {
    /// INT=1: the value holds until the next point.
    Histogram,
    /// INT=2: linear in both.
    LinLin,
    /// INT=3: linear in energy, logarithmic in cross-section.
    LinLog,
    /// INT=4: logarithmic in energy, linear in cross-section.
    LogLin,
    /// INT=5: logarithmic in both, which is what a resonance-free capture tail actually looks like.
    LogLog,
}

impl Interp {
    /// The law an `INT` code names, or `None` for a code this code does not implement.
    pub fn from_int(int: i32) -> Option<Interp> {
        match int {
            1 => Some(Interp::Histogram),
            2 => Some(Interp::LinLin),
            3 => Some(Interp::LinLog),
            4 => Some(Interp::LogLin),
            5 => Some(Interp::LogLog),
            _ => None,
        }
    }

    /// The `INT` code this law is.
    pub fn to_int(self) -> i32 {
        match self {
            Interp::Histogram => 1,
            Interp::LinLin => 2,
            Interp::LinLog => 3,
            Interp::LogLin => 4,
            Interp::LogLog => 5,
        }
    }

    /// Whether this law takes a logarithm of the energy, and therefore needs `e > 0`.
    fn logs_energy(self) -> bool {
        matches!(self, Interp::LogLin | Interp::LogLog)
    }

    /// Whether this law takes a logarithm of the cross-section, and therefore needs `sigma > 0`.
    fn logs_sigma(self) -> bool {
        matches!(self, Interp::LinLog | Interp::LogLog)
    }

    /// The value at `e`, given the bracketing points. The caller has already established `e1 <= e <= e2`.
    ///
    /// Exact at both ends by construction: the fraction is `0` or `1`, and the arithmetic is arranged so that
    /// both give the tabulated value rather than its logarithm's exponential. That matters because
    /// `exp(ln σ)` is not `σ` to the last bit, and a rate built from many lookups would inherit the difference.
    fn between(self, e1: f64, s1: f64, e2: f64, s2: f64, e: f64) -> f64 {
        if e == e1 {
            return s1;
        }
        if e == e2 {
            return s2;
        }
        match self {
            Interp::Histogram => s1,
            Interp::LinLin => s1 + (s2 - s1) * ((e - e1) / (e2 - e1)),
            Interp::LinLog => exp(ln(s1) + (ln(s2) - ln(s1)) * ((e - e1) / (e2 - e1))),
            Interp::LogLin => s1 + (s2 - s1) * ((ln(e) - ln(e1)) / (ln(e2) - ln(e1))),
            Interp::LogLog => {
                let x = (ln(e) - ln(e1)) / (ln(e2) - ln(e1));
                exp(ln(s1) + (ln(s2) - ln(s1)) * x)
            }
        }
    }
}

/// One tabulated point: an energy and the cross-section there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Energy, in the file's units (eV for ENDF, and the caller's problem to convert).
    pub e: f64,
    /// Cross-section at that energy, in barns for ENDF.
    pub sigma: f64,
}

impl Point {
    /// A point. A constructor rather than a literal so that a table reads as a table.
    pub const fn new(e: f64, sigma: f64) -> Self {
        Point { e, sigma }
    }
}

/// One interpolation region: the points up to `nbt` (1-based, as ENDF counts them) follow `law`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// The last point of the region, 1-based and inclusive — ENDF's `NBT`.
    pub nbt: usize,
    /// The law the region follows — ENDF's `INT`.
    pub law: Interp,
}

impl Region {
    /// A region from its boundary and its law.
    pub const fn new(nbt: usize, law: Interp) -> Self {
        Region { nbt, law }
    }
}

/// A tabulated cross-section with its regions, borrowing the caller's storage.
///
/// `no_std` means the kernel cannot own a table it parsed, so a table is a view: the caller parses into its own
/// arrays and hands them here, and [`Table::new`] refuses a view that does not describe a table.
#[derive(Clone, Copy, Debug)]
pub struct Table<'a> {
    points: &'a [Point],
    regions: &'a [Region],
}

impl<'a> Table<'a> {
    /// Validate and take a view of a tabulated cross-section.
    ///
    /// # Errors
    ///
    /// [`EndfError::Empty`] for no points or no regions; [`EndfError::BadNumber`] for a non-finite point;
    /// [`EndfError::NotMonotonic`] for energies that do not strictly increase; [`EndfError::BadRegionBoundary`]
    /// for boundaries that do not increase or that do not end on the last point; and
    /// [`EndfError::BadLogAxis`] for a log region over a non-positive energy or cross-section.
    pub fn new(points: &'a [Point], regions: &'a [Region]) -> Result<Self, EndfError> {
        if points.is_empty() || regions.is_empty() {
            return Err(EndfError::Empty);
        }
        for (i, point) in points.iter().enumerate() {
            if !is_finite(point.e) || !is_finite(point.sigma) {
                return Err(EndfError::BadNumber);
            }
            if i > 0 && point.e <= points[i - 1].e {
                return Err(EndfError::NotMonotonic);
            }
        }
        // A region covers the points *after* the previous boundary up to and including its own, so the check is
        // that the boundaries climb and that the last one lands exactly on the last point: a table whose last
        // region stops short leaves points with no law, and one that overshoots has a region with no points.
        let mut previous = 0usize;
        for region in regions {
            if region.nbt <= previous || region.nbt > points.len() {
                return Err(EndfError::BadRegionBoundary(region.nbt));
            }
            for (offset, point) in points[previous..region.nbt].iter().enumerate() {
                if region.law.logs_energy() && point.e <= 0.0 {
                    return Err(EndfError::BadLogAxis(previous + offset));
                }
                if region.law.logs_sigma() && point.sigma <= 0.0 {
                    return Err(EndfError::BadLogAxis(previous + offset));
                }
            }
            previous = region.nbt;
        }
        if previous != points.len() {
            return Err(EndfError::BadRegionBoundary(previous));
        }
        Ok(Table { points, regions })
    }

    /// The tabulated points, as given.
    pub fn points(&self) -> &'a [Point] {
        self.points
    }

    /// The regions, as given.
    pub fn regions(&self) -> &'a [Region] {
        self.regions
    }

    /// The index of the interval containing `e`, or `None` if `e` is outside the tabulated range.
    fn interval(&self, e: f64) -> Option<usize> {
        let last = self.points.len() - 1;
        if !is_finite(e) || e < self.points[0].e || e > self.points[last].e {
            return None;
        }
        let mut low = 0usize;
        let mut high = last;
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if self.points[middle].e <= e {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(low)
    }

    /// The cross-section at `e`, or `None` if `e` is outside the table.
    pub fn at(&self, e: f64) -> Option<f64> {
        let i = self.interval(e)?;
        let (a, b) = (self.points[i], self.points[i + 1]);
        // The interval belongs to the first region whose boundary is past its lower point (ENDF counts points
        // from one, so interval `i` sits inside a region when `nbt > i + 1`).
        let mut law = None;
        for region in self.regions {
            if region.nbt > i + 1 {
                law = Some(region.law);
                break;
            }
        }
        // `new` guarantees a region for every interval, so the fallback is unreachable in a validated table.
        let law = law?;
        Some(law.between(a.e, a.sigma, b.e, b.sigma, e))
    }

    /// The cross-section at `e`, with the two conventions a reaction table needs made visible rather than
    /// assumed: **below the first point it is zero** — a threshold reaction has not opened — and **above the
    /// last it is the last value**, which is what the file's log-log tail means when the table stops.
    ///
    /// A non-finite energy is not a query, and gets zero.
    pub fn xs(&self, e: f64) -> f64 {
        if !is_finite(e) {
            return 0.0;
        }
        match self.at(e) {
            Some(sigma) => sigma,
            None => {
                let first = self.points[0];
                let last = self.points[self.points.len() - 1];
                if e < first.e {
                    0.0
                } else {
                    last.sigma
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use helicity_dmath::fabs;

    #[test]
    fn endf_numbers_are_eleven_character_fields_with_the_exponent_sign_standing_in_for_the_e() {
        // `1.234567+5` is 123456.7, and the multiplication by ten is what makes it that rather than 123456.699…
        assert!(fabs(number("1.234567+5").unwrap() / 123456.7 - 1.0) < 1e-15);
        assert!(fabs(number("-1.234567-5").unwrap() * 1.0e5 + 1.234567) < 1e-12);
        assert_eq!(number(" 1.0").unwrap(), 1.0);
        assert_eq!(number("0.0").unwrap(), 0.0);
        assert_eq!(number("-0.0").unwrap(), -0.0);
        assert_eq!(number("+2.5").unwrap(), 2.5);
    }

    #[test]
    fn a_number_in_any_other_form_is_refused() {
        // `1.0E+5` is a perfectly good number and not the format: a file containing it has been rewritten.
        for field in ["1.0E+5", "1.0e5", "", "   ", "abc", "--1.0", "1.0x5"] {
            assert_eq!(number(field), Err(EndfError::BadNumber), "{field}");
        }
    }

    #[test]
    fn the_five_laws_round_trip_through_their_int_codes() {
        for int in 1..=5 {
            let law = Interp::from_int(int).expect("1..=5 are the laws");
            assert_eq!(law.to_int(), int);
        }
        assert_eq!(Interp::from_int(0), None);
        assert_eq!(Interp::from_int(6), None);
    }

    #[test]
    fn each_law_interpolates_the_way_its_name_says() {
        // LinLin: the midpoint of (1,1)-(2,4) is 2.5.
        assert_eq!(Interp::LinLin.between(1.0, 1.0, 2.0, 4.0, 1.5), 2.5);
        // LinLog: (1,1)-(3,4) at 2 is sqrt(1*4) = 2, because the cross-section is logarithmic in energy.
        assert!(fabs(Interp::LinLog.between(1.0, 1.0, 3.0, 4.0, 2.0) / 2.0 - 1.0) < 1e-12);
        // LogLin: (1,1)-(100,3) at 10 is 2, because log10 is halfway between log1 and log100.
        assert!(fabs(Interp::LogLin.between(1.0, 1.0, 100.0, 3.0, 10.0) / 2.0 - 1.0) < 1e-12);
        // LogLog: (1,1)-(100,0.01) at 10 is 0.1, the geometric mean.
        assert!(fabs(Interp::LogLog.between(1.0, 1.0, 100.0, 0.01, 10.0) / 0.1 - 1.0) < 1e-12);
        // Histogram: the left value holds.
        assert_eq!(Interp::Histogram.between(1.0, 5.0, 3.0, 9.0, 2.5), 5.0);
    }

    #[test]
    fn both_ends_of_an_interval_are_exact() {
        // A logarithm and its exponential is not the identity in floating point, so a table that ends on a
        // tabulated point must return that point and not exp(ln(that point)).
        let law = Interp::LogLog;
        assert_eq!(law.between(1.0, 1.0, 100.0, 0.01, 1.0), 1.0);
        assert_eq!(law.between(1.0, 1.0, 100.0, 0.01, 100.0), 0.01);
    }

    const CAPTURE: [Point; 3] = [
        Point::new(1.0, 1.0),
        Point::new(2.0, 4.0),
        Point::new(8.0, 16.0),
    ];

    #[test]
    fn the_region_boundaries_decide_the_law() {
        // Points 1..2 are LinLin and 2..3 are LogLog, so the same table answers differently either side of the
        // boundary -- which is the whole reason the regions are kept rather than flattened.
        let regions = [
            Region::new(2, Interp::LinLin),
            Region::new(3, Interp::LogLog),
        ];
        let table = Table::new(&CAPTURE, &regions).expect("a valid table");
        assert_eq!(table.at(1.5), Some(2.5));
        // In the second region, (2,4)-(8,16) at 4 is 8 on a log-log law and would be 10 on a linear one.
        // `helicity-dmath`'s ln and exp are series, so a geometric mean lands within a few ulp rather than
        // exactly; the bound is 1e-12 relative because the claim under test is the law, not the last bit.
        let at_four = table.at(4.0).expect("inside the table");
        assert!(fabs(at_four / 8.0 - 1.0) < 1e-12, "{at_four}");
    }

    #[test]
    fn the_two_conventions_at_the_edges_are_visible() {
        let regions = [Region::new(3, Interp::LinLin)];
        let table = Table::new(&CAPTURE, &regions).expect("a valid table");
        assert_eq!(table.at(0.5), None);
        assert_eq!(table.at(9.0), None);
        // Below the threshold: nothing has opened. Above the table: the last value, which is what a flat tail
        // means. Both are conventions, and both are named in the signature's documentation.
        assert_eq!(table.xs(0.5), 0.0);
        assert_eq!(table.xs(9.0), 16.0);
        assert_eq!(table.xs(f64::NAN), 0.0);
        assert_eq!(table.xs(8.0), 16.0);
    }

    #[test]
    fn a_table_that_is_not_a_table_is_refused() {
        let regions = [Region::new(3, Interp::LinLin)];
        assert_eq!(Table::new(&[], &regions).err(), Some(EndfError::Empty));
        assert_eq!(Table::new(&CAPTURE, &[]).err(), Some(EndfError::Empty));

        let backwards = [Point::new(1.0, 1.0), Point::new(1.0, 2.0)];
        let one = [Region::new(2, Interp::LinLin)];
        assert_eq!(
            Table::new(&backwards, &one).err(),
            Some(EndfError::NotMonotonic)
        );

        // A boundary that stops short of the last point leaves points without a law.
        let short = [Region::new(2, Interp::LinLin)];
        assert_eq!(
            Table::new(&CAPTURE, &short).err(),
            Some(EndfError::BadRegionBoundary(2))
        );

        // A log axis over a zero cross-section: `ln 0` is undefined, and a threshold point is exactly zero.
        let zero_sigma = [Point::new(1.0, 0.0), Point::new(2.0, 1.0)];
        let log = [Region::new(2, Interp::LogLog)];
        assert_eq!(
            Table::new(&zero_sigma, &log).err(),
            Some(EndfError::BadLogAxis(0))
        );
    }
}
