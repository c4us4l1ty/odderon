//! What a tabulated cross-section is worth at a temperature: ⟨σv⟩, and the error the number carries.
//!
//! `docs/BLOCKS.md` B4 ends at a rate, and a rate is not a cross-section. `endf::Table` answers "σ at this
//! energy", which is the right question for a beam and the wrong one for a star: the star has a Maxwellian
//! distribution of relative speeds and asks for the average of σv over it. With `x = E/kT`,
//!
//! ```text
//! ⟨σv⟩ = √(8kT/πμ) · ∫₀^∞ σ(x·kT) · x · e^{-x} dx
//! ```
//!
//! which is the whole content of this module — the prefactor is the mean speed `√(8kT/πμ)` and everything else
//! is the integral the table has to be asked.
//!
//! **The units are the file's, not a choice.** ENDF's `MF=3` writes energies in electronvolts and
//! cross-sections in barns, so `kt_ev` is in electronvolts and the table's energies are in electronvolts:
//! feeding a table in MeV to a function that believes it is in eV is a silent factor of ten to the sixth in the
//! exponent. The result is in m³ s⁻¹, one barn being 1e-28 m², and the prefactor is computed from
//! `helicity-units`' constants rather than from a memory of 931.5.
//!
//! **The integral is taken in `u = √x`, not in `x`.** That is not cosmetic: a `1/v` cross-section — which is
//! what a capture cross-section *is* near threshold — makes `σ·x` behave as `√x` at the origin, where Simpson's
//! error falls as `√h` rather than `h⁴` and the refinement stalls a long way from any useful tolerance. In `u`
//! the integrand is `2·σ(u²kT)·u³·e^{-u²}`, smooth wherever the table is, and the two closed forms below are met
//! to the tolerances the tests name.
//!
//! **The partition is the table's own.** Simpson's rule is applied separately between consecutive tabulated
//! energies, so a discontinuity in the evaluation — ⁵⁶Fe capture repeats 850 keV, and the repeated energy is a
//! step — lands on a boundary instead of inside a panel. Each piece also carries its endpoints' cross-sections
//! *one-sidedly*, taken from the table's points rather than from `xs`: at a repeated energy `xs` returns the
//! value above the step, and using that as the left-hand piece's right end would put the discontinuity back
//! inside the panel, where it never converges. The refinement doubles the sampling, and the **measured**
//! relative change between refinements is returned beside the value rather than left to a reader to hope for.
//!
//! **Two closed forms anchor the arithmetic, and both are tests.** A constant cross-section must average to
//! `σ·√(8kT/πμ)`, and a `1/v` cross-section must average to a **constant, independent of temperature** — the
//! reason `(n,γ)` rates look flat over decades of kT. Neither needs a table from outside the repository, which is
//! what makes them usable as checks rather than as citations.

use core::f64::consts::PI;

use helicity_dmath::{exp, fabs, is_finite, sqrt};
use helicity_units::{ATOMIC_MASS_UNIT, ELEMENTARY_CHARGE};

use super::endf::Table;

/// One barn in square metres.
const BARN_M2: f64 = 1.0e-28;

/// Where the integral stops, in units of `x = E/kT`.
///
/// The tail left behind is `(1 + X_MAX)·e^{-X_MAX}` of the integrand's own integral — 41·e⁻⁴⁰ = 1.7e-16 at
/// forty — which is below the rounding of the sum for any table whose cross-section does not grow faster than
/// `e^x` at high energy, and a cross-section that did would not be one.
const X_MAX: f64 = 40.0;

/// The relative change between refinements below which the answer is taken as converged.
const TOLERANCE: f64 = 1.0e-12;

/// How many doublings of the sampling the refinement is allowed before it reports what it has.
const MAX_LEVEL: u32 = 8;

/// Why a thermal average was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RateError {
    /// A temperature that is not a positive finite number of electronvolts.
    BadTemperature,
    /// A reduced mass that is not a positive finite number of atomic mass units.
    BadMass,
}

/// ⟨σv⟩ at one temperature, with the error it carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Average {
    /// ⟨σv⟩ in m³ s⁻¹.
    pub sigma_v: f64,
    /// The **relative** change between the last two refinements of the quadrature: the error this number
    /// actually carries, measured rather than taken from an error formula that assumes the integrand is smooth
    /// and the tabulated data has no steps.
    pub error: f64,
}

/// The reduced mass of two bodies, `m₁m₂/(m₁+m₂)`, in atomic mass units.
///
/// # Errors
///
/// [`RateError::BadMass`] for a mass that is not positive and finite.
pub fn reduced_mass(first_u: f64, second_u: f64) -> Result<f64, RateError> {
    if !is_finite(first_u) || !is_finite(second_u) || first_u <= 0.0 || second_u <= 0.0 {
        return Err(RateError::BadMass);
    }
    Ok(first_u * second_u / (first_u + second_u))
}

/// The mean relative speed `√(8kT/πμ)`, in metres per second, for a temperature in electronvolts and a
/// reduced mass in atomic mass units.
fn mean_speed(kt_ev: f64, reduced_mass_u: f64) -> f64 {
    let kt_j = kt_ev * ELEMENTARY_CHARGE;
    let mu_kg = reduced_mass_u * ATOMIC_MASS_UNIT.value();
    sqrt(8.0 * kt_j / (PI * mu_kg))
}

/// How finely one piece is sampled at a given refinement level.
///
/// Four sub-intervals per unit of `u`, plus one, and **every level doubles the whole grid** — the doubling is
/// what makes the convergence test meaningful: a piece whose sampling did not change could make two successive
/// totals agree by accident, and "no change" would then be read as convergence.
fn subdivisions(width: f64, level: u32) -> usize {
    let units = 1 + (width * 4.0) as usize;
    // The associated function rather than the method: the kernel policy greps for host float methods by shape,
    // and a method call on an integer looks the same to a grep as one on a float.
    let sub = 2 * (1usize << level) * usize::min(units, 1 << 12);
    usize::min(sub, 1 << 18)
}

/// Simpson's rule on one piece, in `u = √(E/kT)`, with the piece's endpoint values given one-sidedly.
fn simpson(
    table: &Table,
    kt_ev: f64,
    a: f64,
    b: f64,
    sigma_a: f64,
    sigma_b: f64,
    sub: usize,
) -> f64 {
    if b <= a {
        return 0.0;
    }
    let h = (b - a) / sub as f64;
    // One `u` from the substitution's Jacobian twice over, one from the Maxwellian's `√E`.
    let weight = |u: f64| u * u * u * exp(-u * u);
    let mut sum = sigma_a * weight(a) + sigma_b * weight(b);
    for i in 1..sub {
        let u = a + h * i as f64;
        let share = if i % 2 == 0 { 2.0 } else { 4.0 };
        sum += share * table.xs(u * u * kt_ev) * weight(u);
    }
    sum * h / 3.0
}

/// The integral over `[0, X_MAX]` in `u`, split at every tabulated energy so a step is a boundary.
fn integral(table: &Table, kt_ev: f64, level: u32) -> f64 {
    let u_max = sqrt(X_MAX);
    let points = table.points();
    let mut total = 0.0;
    // Below the first tabulated energy the cross-section is zero, so the piece from `u = 0` to the first point
    // contributes nothing: nothing opens a threshold but the threshold.
    let mut previous = points[0];
    let mut low = sqrt(previous.e / kt_ev);
    for point in &points[1..] {
        if low >= u_max {
            break;
        }
        let edge = sqrt(point.e / kt_ev);
        let high = if edge > u_max { u_max } else { edge };
        let width = high - low;
        total += simpson(
            table,
            kt_ev,
            low,
            high,
            previous.sigma,
            point.sigma,
            subdivisions(width, level),
        );
        previous = *point;
        low = high;
    }
    if low < u_max {
        // Above the last tabulated energy the cross-section is the last value, which is what a file's tail
        // means when the table stops.
        let width = u_max - low;
        total += simpson(
            table,
            kt_ev,
            low,
            u_max,
            previous.sigma,
            previous.sigma,
            subdivisions(width, level),
        );
    }
    2.0 * total
}

/// ⟨σv⟩ for a Maxwellian at `kt_ev`, from a table whose energies are in electronvolts.
///
/// # Errors
///
/// [`RateError::BadTemperature`] for a temperature that is not positive and finite,
/// [`RateError::BadMass`] for a reduced mass that is not.
pub fn thermal_average(
    table: &Table,
    reduced_mass_u: f64,
    kt_ev: f64,
) -> Result<Average, RateError> {
    if !is_finite(kt_ev) || kt_ev <= 0.0 {
        return Err(RateError::BadTemperature);
    }
    if !is_finite(reduced_mass_u) || reduced_mass_u <= 0.0 {
        return Err(RateError::BadMass);
    }
    let prefactor = mean_speed(kt_ev, reduced_mass_u);
    let mut last = integral(table, kt_ev, 0);
    let mut error = 1.0;
    let mut level = 0;
    while level < MAX_LEVEL {
        level += 1;
        let current = integral(table, kt_ev, level);
        error = if current == 0.0 {
            0.0
        } else {
            fabs((current - last) / current)
        };
        last = current;
        if error < TOLERANCE {
            break;
        }
    }
    Ok(Average {
        sigma_v: BARN_M2 * prefactor * last,
        error,
    })
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::nuclear::endf::{cross_section, section, Interp, Point, Region};

    /// The mean speed, recomputed in the tests from the constants, so a prefactor with the wrong root in it
    /// cannot agree with itself.
    fn prefactor(kt_ev: f64, mu_u: f64) -> f64 {
        sqrt(8.0 * kt_ev * ELEMENTARY_CHARGE / (PI * mu_u * ATOMIC_MASS_UNIT.value()))
    }

    /// The real `MF=3 / MT=102` section of the ENDF/B-VIII.0 ⁵⁶Fe evaluation, in electronvolts and barns, as
    /// `endf`'s tests read it (`tests/fixtures/README.md` has the provenance and the hash).
    const FE56: &str = include_str!("../../tests/fixtures/fe56-mt102.endf");

    fn fe56() -> ([Point; 200], [Region; 4], usize) {
        let text = section(FE56, 2631, 3, 102).expect("the capture section is in the file");
        let mut points = [Point::new(0.0, 0.0); 200];
        let mut regions = [Region::new(0, Interp::LinLin); 4];
        let tab = cross_section(text, &mut points, &mut regions).expect("a valid TAB1");
        (points, regions, tab.points)
    }

    /// A second, deliberately dumb quadrature: a uniform midpoint rule in `x` over the same range, sharing no
    /// code with the piecewise Simpson above. Two schemes that agree are evidence; one scheme agreeing with
    /// itself is not.
    fn brute_force(table: &Table, mu_u: f64, kt_ev: f64) -> f64 {
        const STEPS: usize = 400_000;
        let h = X_MAX / STEPS as f64;
        let mut sum = 0.0;
        for tick in 0..STEPS {
            let x = (tick as f64 + 0.5) * h;
            sum += table.xs(x * kt_ev) * x * exp(-x);
        }
        BARN_M2 * mean_speed(kt_ev, mu_u) * sum * h
    }

    #[test]
    fn a_constant_cross_section_averages_to_its_mean_speed() {
        // σ = 5 barns at every energy, so ⟨σv⟩ = 5 barns × √(8kT/πμ) exactly.
        let points = [Point::new(1.0e-2, 5.0), Point::new(1.0e8, 5.0)];
        let regions = [Region::new(2, Interp::LinLin)];
        let table = Table::new(&points, &regions).expect("a valid table");
        let average = thermal_average(&table, 1.0, 1.0e4).expect("a temperature");
        let want = 5.0 * BARN_M2 * prefactor(1.0e4, 1.0);
        assert!(
            fabs(average.sigma_v / want - 1.0) < 1e-10,
            "{}",
            average.sigma_v
        );
        assert!(average.error < 1e-10, "measured error {}", average.error);
    }

    #[test]
    fn a_one_over_v_cross_section_averages_to_no_temperature_at_all() {
        // σ(E) = A·E^{-1/2} is `σ₀/v`, and σv is then constant, so ⟨σv⟩ = A·√(2e/μu) at every temperature.
        // LogLog interpolation reproduces a power law exactly, so the table adds no error of its own; the
        // decades start at 1e-8 eV so the missing 1/v tail below the first point is far below 1e-8 of the sum.
        const A: f64 = 2.0;
        let mut points = [Point::new(0.0, 0.0); 15];
        let mut e = 1.0e-8;
        for point in points.iter_mut() {
            *point = Point::new(e, A / sqrt(e));
            e *= 100.0;
        }
        let regions = [Region::new(15, Interp::LogLog)];
        let table = Table::new(&points, &regions).expect("a valid table");
        let want = A * BARN_M2 * sqrt(2.0 * ELEMENTARY_CHARGE / ATOMIC_MASS_UNIT.value());
        for kt in [1.0e3, 1.0e5] {
            let average = thermal_average(&table, 1.0, kt).expect("a temperature");
            assert!(
                fabs(average.sigma_v / want - 1.0) < 1e-10,
                "kT {kt}: {} against {want}",
                average.sigma_v
            );
            assert!(average.error < 1e-10, "measured error {}", average.error);
        }
    }

    #[test]
    fn the_real_fe56_capture_table_averages_at_thirty_kev() {
        let (points, regions, count) = fe56();
        let table = Table::new(&points[..count], &regions[..1]).expect("a valid table");
        // Neutron on ⁵⁶Fe at the s-process thermal energy. The masses are the *A* values (1 and 56), not a
        // table's: the average moves in the fourth digit and this test is about the quadrature.
        let mu = reduced_mass(1.0, 56.0).expect("mass numbers");
        let average = thermal_average(&table, mu, 3.0e4).expect("a temperature");
        assert!(average.error < 1e-10, "measured error {}", average.error);
        // The effective cross-section the rate implies: 0.01 to 100 millibarn. A wide band, because this is a
        // check that the ladder is *in* the answer, not a comparison with an evaluation that is not in the
        // tree — and the table's own values sit near 3 millibarn, so a dropped prefactor or a table read as
        // MeV would leave the band immediately.
        let sigma_bar = average.sigma_v / (BARN_M2 * mean_speed(3.0e4, mu));
        assert!(sigma_bar > 1e-5 && sigma_bar < 1e-1, "{sigma_bar} barns");
        let reference = brute_force(&table, mu, 3.0e4);
        assert!(
            fabs(average.sigma_v / reference - 1.0) < 1e-6,
            "{} against {reference}",
            average.sigma_v
        );
    }

    #[test]
    fn a_step_on_a_piece_boundary_costs_the_quadrature_nothing() {
        // At 300 keV the 850 keV step sits at u = 1.68, well inside the range, and the piece that ends there
        // carries 3.156 mbarn while the piece that starts there carries 5.511: the discontinuity is a boundary,
        // twice over, and no panel integrates across it. At 30 keV the same step is 28 thermal widths out, where
        // the Maxwellian is 5e-13 of its peak.
        let (points, regions, count) = fe56();
        let table = Table::new(&points[..count], &regions[..1]).expect("a valid table");
        let mu = reduced_mass(1.0, 56.0).expect("mass numbers");
        let average = thermal_average(&table, mu, 3.0e5).expect("a temperature");
        assert!(average.error < 1e-10, "measured error {}", average.error);
        // The reference is the inaccurate one here: a uniform midpoint rule integrates across the step, so it
        // cannot do better than the step's own weight times the step — which is what this tolerance allows for.
        let reference = brute_force(&table, mu, 3.0e5);
        assert!(
            fabs(average.sigma_v / reference - 1.0) < 1e-4,
            "{} against {reference}",
            average.sigma_v
        );
    }

    #[test]
    fn the_reduced_mass_and_the_refusals() {
        let mu = reduced_mass(1.0, 56.0).expect("mass numbers");
        assert!(fabs(mu / (56.0 / 57.0) - 1.0) < 1e-15, "{mu}");
        // Equal masses: half of one, the textbook case.
        assert!(fabs(reduced_mass(2.0, 2.0).expect("masses") - 1.0) < 1e-15);
        assert_eq!(reduced_mass(0.0, 1.0).err(), Some(RateError::BadMass));
        assert_eq!(reduced_mass(1.0, -1.0).err(), Some(RateError::BadMass));

        let points = [Point::new(1.0, 1.0), Point::new(1.0e6, 1.0)];
        let regions = [Region::new(2, Interp::LinLin)];
        let table = Table::new(&points, &regions).expect("a valid table");
        for kt in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            assert_eq!(
                thermal_average(&table, 1.0, kt).err(),
                Some(RateError::BadTemperature),
                "kT {kt}"
            );
        }
        assert_eq!(
            thermal_average(&table, 0.0, 1e4).err(),
            Some(RateError::BadMass)
        );
        assert_eq!(
            thermal_average(&table, f64::NAN, 1e4).err(),
            Some(RateError::BadMass)
        );
    }
}
