// Already test-only via the parent's `mod tests;`; repeated because `ci/kernel-policy.sh` R6 reads file by file.
#[cfg(test)]
extern crate std;

use super::*;
use crate::nuclear::endf::{cross_section, section};
use crate::nuclear::{admits, BuildProfile, Chain};
use helicity_state::Nuclide;

/// The mean speed, recomputed in the tests from the constants, so a prefactor with the wrong root in it
/// cannot agree with itself.
fn prefactor(kt_ev: f64, mu_u: f64) -> f64 {
    sqrt(8.0 * kt_ev * ELEMENTARY_CHARGE / (PI * mu_u * ATOMIC_MASS_UNIT.value()))
}

/// The real `MF=3 / MT=102` section of the ENDF/B-VIII.0 ⁵⁶Fe evaluation, in electronvolts and barns, as
/// `endf`'s tests read it (`tests/fixtures/README.md` has the provenance and the hash).
const FE56: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fe56-mt102.endf"
));

/// Hand-authored ENDF-format seed table for MT=16 and the synthetic light-ejectile mappings below. It is not
/// evaluated nuclear data; explicit synthetic source provenance says so. Its shape gives a threshold plus
/// enough high-energy coverage to exercise the 40 kT source gate.
const SYNTHETIC_FE56_MT16: &str = concat!(
    "      26056         55          0          0          0          02631 3 16    0\n",
    "          0          0          0          0          1          42631 3 16    0\n",
    "          4          2          0          0          0          02631 3 16    0\n",
    " 1.000000-5          0   11500000          0   12000000 1.000000-12631 3 16    0\n",
    "  150000000 1.000000-2          0          0          0          02631 3 16    0\n",
);

/// Reuse the synthetic table while changing only its fixed-width MAT/MF/MT identity field.
fn synthetic_section(mt: i32) -> std::string::String {
    let mt_field = std::format!("{mt:3}");
    let mut section = std::string::String::new();
    for line in SYNTHETIC_FE56_MT16.lines() {
        let mut card = std::string::String::from(line);
        card.replace_range(72..75, &mt_field);
        section.push_str(&card);
        section.push('\n');
    }
    section
}

/// The provenance every rate table in these tests carries: the dataset `src/classes.json` calls
/// `endf-b-viii`, at the revision the archive names.
const ENDF: Provenance = Provenance::new("endf-b-viii", "VIII.0");
const FE56_REACTANTS: [Nuclide; 2] = [Nuclide::NEUTRON, Nuclide::new(56, 26)];
const FE57_PRODUCT: [Nuclide; 1] = [Nuclide::new(57, 26)];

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

/// The closed form a `1/v` cross-section averages to, `A·√(2e/μu)` in m³ s⁻¹, with `A` in barn·eV^{1/2}
/// and the reduced mass at one atomic mass unit.
fn one_over_v_rate(a: f64) -> f64 {
    a * BARN_M2 * sqrt(2.0 * ELEMENTARY_CHARGE / ATOMIC_MASS_UNIT.value())
}

/// `σ(E) = A·E^{-1/2}` — the `1/v` law a capture cross-section follows near threshold — tabulated once per
/// two decades so that `LogLog` reproduces the power law exactly and the table adds no error of its own. `A`
/// is in barn·eV^{1/2}.
const ONE_OVER_V_A: f64 = 2.0;

fn one_over_v() -> ([Point; 15], [Region; 1]) {
    let mut points = [Point::new(0.0, 0.0); 15];
    let mut e = 1.0e-8;
    for point in points.iter_mut() {
        *point = Point::new(e, ONE_OVER_V_A / sqrt(e));
        e *= 100.0;
    }
    let regions = [Region::new(15, Interp::LogLog)];
    (points, regions)
}

#[test]
fn a_thermal_average_refuses_negative_energy_or_cross_section_values() {
    let regions = [Region::new(2, Interp::LinLin)];
    let negative_energy = [Point::new(-1.0, 1.0), Point::new(1.0, 1.0)];
    let table =
        Table::new(&negative_energy, &regions).expect("linear interpolation permits signed axes");
    assert_eq!(
        thermal_average(&table, 1.0, 1.0),
        Err(RateError::BadCrossSection)
    );

    let negative_sigma = [Point::new(1.0, 1.0), Point::new(2.0, -1.0)];
    let table =
        Table::new(&negative_sigma, &regions).expect("linear interpolation permits signed values");
    assert_eq!(
        thermal_average(&table, 1.0, 1.0),
        Err(RateError::BadCrossSection)
    );

    let above_cutoff = [Point::new(45.0, 1.0), Point::new(100.0, 1.0)];
    let table = Table::new(&above_cutoff, &regions).expect("valid positive-energy table");
    assert_eq!(
        thermal_average(&table, 1.0, 1.0),
        Err(RateError::SupportBeyondCutoff {
            cutoff_ev: MAX_REDUCED_ENERGY,
            first_positive_ev: 45.0,
        })
    );
    let mut output = [Point::new(7.0, 8.0)];
    assert_eq!(
        rate_nodes(&table, 1.0, &[1.0], &mut output),
        Err(RateError::SupportBeyondCutoff {
            cutoff_ev: MAX_REDUCED_ENERGY,
            first_positive_ev: 45.0,
        })
    );
    assert_eq!(output, [Point::new(7.0, 8.0)]);
}

#[test]
fn clipping_the_cutoff_interpolates_the_cross_section_at_the_cutoff() {
    // The threshold ramps from zero at 39 kT to one barn at 41 kT. The finite integral must use the
    // interpolated 0.5-barn value at its clipped endpoint (40 kT), not the 1-barn value at 41 kT.
    let points = [
        Point::new(1.0e-6, 0.0),
        Point::new(39.0, 0.0),
        Point::new(41.0, 1.0),
        Point::new(100.0, 1.0),
    ];
    let regions = [Region::new(4, Interp::LinLin)];
    let table = Table::new(&points, &regions).expect("a valid table");
    let average =
        thermal_average(&table, 1.0, 1.0).expect("the window has partial threshold support");
    let independent = brute_force(&table, 1.0, 1.0);
    assert!(average.sigma_v > 0.0);
    assert!(
        fabs(average.sigma_v / independent - 1.0) < 1.0e-6,
        "{} against {independent}",
        average.sigma_v
    );
    assert!(average.relative_tail_bound > 0.1);
}

#[test]
fn non_finite_rate_arithmetic_is_refused_without_writing_nodes() {
    let points = [Point::new(1.0e-6, 1.0e308), Point::new(1.0e8, 1.0e308)];
    let regions = [Region::new(2, Interp::LinLin)];
    let table = Table::new(&points, &regions).expect("finite table inputs");
    let mut output = [Point::new(7.0, 8.0)];
    assert_eq!(
        rate_nodes(&table, 1.0, &[1.0], &mut output),
        Err(RateError::NotConverged)
    );
    assert_eq!(output, [Point::new(7.0, 8.0)]);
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
    // For a constant σ, the declared constant extension makes the analytic omitted tail exactly
    // proportional to 41·exp(-40); the reported relative bound is conservative and tiny.
    assert!(average.relative_tail_bound > 0.0);
    assert!(average.relative_tail_bound < 2.0e-16);
}

#[test]
fn a_late_tail_bound_refusal_leaves_rate_nodes_untouched() {
    let points = [
        Point::new(1.0e-6, 0.0),
        Point::new(39.0, 0.0),
        Point::new(41.0, 1.0),
        Point::new(1.0e3, 1.0),
    ];
    let regions = [Region::new(4, Interp::LinLin)];
    let table = Table::new(&points, &regions).expect("a valid table");
    let temperatures = [3.0, 1.0];
    let mut output = [Point::new(7.0, 8.0); 2];
    assert_eq!(
        rate_nodes(&table, 1.0, &temperatures, &mut output),
        Err(RateError::NotConverged)
    );
    assert_eq!(output, [Point::new(7.0, 8.0); 2]);
}

#[test]
fn the_omitted_tail_bound_uses_the_largest_tabulated_cross_section_above_cutoff() {
    let points = [
        Point::new(1.0e-6, 1.0),
        Point::new(40.0, 1.0),
        Point::new(41.0, 100.0),
        Point::new(1.0e8, 100.0),
    ];
    let regions = [Region::new(4, Interp::LinLin)];
    let table = Table::new(&points, &regions).expect("a valid table");
    let average = thermal_average(&table, 1.0, 1.0).expect("the table covers 40 kT");
    // The bound must use 100 barns, not the 1 barn value exactly at the cutoff; otherwise this would be
    // smaller by two orders of magnitude and would not enclose the declared constant tail after 41 kT.
    assert!(average.relative_tail_bound > 1.0e-14);
    assert!(average.relative_tail_bound < 2.0e-14);
}

#[test]
fn a_one_over_v_cross_section_averages_to_no_temperature_at_all() {
    // σ(E) = A·E^{-1/2} is `σ₀/v`, and σv is then constant, so ⟨σv⟩ = A·√(2e/μu) at every temperature.
    // LogLog interpolation reproduces a power law exactly, so the table adds no error of its own; the
    // decades start at 1e-8 eV so the missing 1/v tail below the first point is far below 1e-8 of the sum.
    let (points, regions) = one_over_v();
    let table = Table::new(&points, &regions).expect("a valid table");
    let want = one_over_v_rate(ONE_OVER_V_A);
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

#[test]
fn a_one_over_v_rate_table_is_flat_between_its_nodes() {
    let (points, regions) = one_over_v();
    let table = Table::new(&points, &regions).expect("a valid table");
    let want = one_over_v_rate(ONE_OVER_V_A);
    let temperatures = [1.0e3, 3.0e3, 1.0e4, 3.0e4, 1.0e5];
    let mut nodes = [Point::new(0.0, 0.0); 5];
    assert_eq!(
        rate_nodes(&table, 1.0, &temperatures, &mut nodes).expect("five nodes"),
        5
    );
    let rates = RateTable::new(&nodes, Interp::LogLog, ENDF).expect("a valid table");
    // Every node carries the same number, so the interpolation between two of them must carry it too. That
    // flatness is the property a network leans on, so it is checked *between* the nodes and not only at them.
    for &kt in &temperatures {
        let at = rates.at(kt).expect("a node is inside the table");
        assert!(
            fabs(at / want - 1.0) < 1e-10,
            "kT {kt}: {at} against {want}"
        );
    }
    let between = rates.at(5_500.0).expect("between two nodes");
    assert!(
        fabs(between / want - 1.0) < 1e-10,
        "{between} against {want}"
    );
}

#[test]
fn the_real_fe56_rate_table_cannot_see_a_peak_between_its_nodes() {
    let (points, regions, count) = fe56();
    let table = Table::new(&points[..count], &regions[..1]).expect("a valid table");
    let mu = reduced_mass(1.0, 56.0).expect("mass numbers");
    let temperatures = [1.0e4, 3.0e4];
    let mut nodes = [Point::new(0.0, 0.0); 2];
    assert_eq!(
        rate_nodes(&table, mu, &temperatures, &mut nodes).expect("two nodes"),
        2
    );
    let rates = RateTable::new(&nodes, Interp::LogLog, ENDF).expect("a valid table");
    // At a node the table returns the node: the interpolation is exact at its ends by construction.
    assert_eq!(rates.at(1.0e4).expect("a node"), nodes[0].sigma);
    // Between 10 and 30 keV the capture rate *peaks*, because that is where the resonance ladder meets the
    // Maxwellian. Two nodes cannot represent a peak; the interpolation stays inside its bracket, which is
    // what log-log guarantees, and misses the directly computed value by percent — the grid is the caller's
    // decision, and this is what a coarse one costs.
    let between = rates.at(2.0e4).expect("between the nodes");
    let (low, high) = if nodes[0].sigma < nodes[1].sigma {
        (nodes[0].sigma, nodes[1].sigma)
    } else {
        (nodes[1].sigma, nodes[0].sigma)
    };
    assert!(
        between >= low && between <= high,
        "{between} outside [{low}, {high}]"
    );
    let direct = thermal_average(&table, mu, 2.0e4).expect("a temperature");
    let miss = fabs(between / direct.sigma_v - 1.0);
    assert!(miss > 1e-2, "the coarse grid missed the peak by {miss}");
}

#[test]
fn a_temperature_the_table_does_not_cover_is_refused() {
    let nodes = [Point::new(1.0e4, 1.0e-25), Point::new(3.0e4, 2.0e-25)];
    let rates = RateTable::new(&nodes, Interp::LogLog, ENDF).expect("a valid table");
    assert_eq!(rates.at(1.0e4).expect("a node"), 1.0e-25);
    for kt in [5.0e3, 1.0e5, f64::NAN] {
        assert_eq!(rates.at(kt).err(), Some(RateError::OutsideRange), "{kt}");
    }
}

#[test]
fn a_refused_fill_writes_nothing() {
    let (points, regions, count) = fe56();
    let table = Table::new(&points[..count], &regions[..1]).expect("a valid table");
    let mu = reduced_mass(1.0, 56.0).expect("mass numbers");
    let temperatures = [1.0e4, 3.0e4, 1.0e5];
    let mut short = [Point::new(0.0, 0.0); 2];
    assert_eq!(
        rate_nodes(&table, mu, &temperatures, &mut short).err(),
        Some(RateError::ShortBuffer(3))
    );
    assert_eq!(
        short[0],
        Point::new(0.0, 0.0),
        "a short buffer is not half filled"
    );

    let mut room = [Point::new(0.0, 0.0); 3];
    let bad_temperature = [1.0e4, 0.0, 1.0e5];
    assert_eq!(
        rate_nodes(&table, mu, &bad_temperature, &mut room).err(),
        Some(RateError::BadTemperature)
    );
    assert_eq!(
        room[0],
        Point::new(0.0, 0.0),
        "a refused fill writes nothing"
    );
    assert_eq!(
        rate_nodes(&table, 0.0, &temperatures, &mut room).err(),
        Some(RateError::BadMass)
    );
    let good = [1.0e4, 3.0e4, 1.0e5, 3.0e5, 1.0e6];
    let mut five = [Point::new(0.0, 0.0); 5];
    assert_eq!(
        rate_nodes(&table, mu, &good, &mut five).expect("five nodes"),
        5
    );
}

/// A source holding one section of one file, which is all a test needs: the seam takes the provenance from
/// the source, so the source is the only thing that has to know where its bytes came from.
struct Fixture {
    points: [Point; 200],
    regions: [Region; 4],
    count: usize,
    distributable: bool,
    low_energy_tail: LowEnergyTail,
    high_energy_tail: HighEnergyTail,
}

impl Licenced for Fixture {
    fn redistributable(&self) -> bool {
        self.distributable
    }
}

impl CrossSectionSource for Fixture {
    fn dataset(&self) -> &'static str {
        ENDF.dataset
    }

    fn revision(&self) -> &'static str {
        ENDF.revision
    }

    fn section(&self, mat: i32, mt: i32) -> Option<Table<'_>> {
        if (mat, mt) != (2631, 102) {
            return None;
        }
        Table::new(&self.points[..self.count], &self.regions[..1]).ok()
    }

    fn metadata(&self, mat: i32, mt: i32) -> Option<SectionMetadata<'_>> {
        if (mat, mt) != (2631, 102) {
            return None;
        }
        let reaction = Reaction::new(&FE56_REACTANTS, &FE57_PRODUCT).ok()?;
        Some(SectionMetadata::new(
            reaction,
            self.low_energy_tail,
            self.high_energy_tail,
        ))
    }
}

fn fixture(distributable: bool) -> Fixture {
    let (points, regions, count) = fe56();
    Fixture {
        points,
        regions,
        count,
        distributable,
        low_energy_tail: LowEnergyTail::ZeroBelowFirst,
        high_energy_tail: HighEnergyTail::ConstantAboveLast,
    }
}

#[test]
fn the_endf_adapter_derives_capture_mapping_from_section_identity_and_za() {
    let raw = section(FE56, 2631, 3, 102).expect("the Fe-56 capture section exists");
    let mut points = [Point::new(0.0, 0.0); 200];
    let mut regions = [Region::new(0, Interp::LinLin); 4];
    let source = EndfCrossSectionSource::parse(
        BuildProfile::Release,
        raw,
        Nuclide::NEUTRON,
        2631,
        102,
        ENDF.dataset,
        ENDF.revision,
        true,
        LowEnergyTail::ZeroBelowFirst,
        HighEnergyTail::ConstantAboveLast,
        &mut points,
        &mut regions,
    )
    .expect("the exact MF=3/MT=102 section parses");
    let metadata = source.metadata(2631, 102).expect("mapping is derived");
    assert_eq!(metadata.low_energy_tail, LowEnergyTail::ZeroBelowFirst);
    assert_eq!(
        metadata.reaction.reactants(),
        &[Nuclide::NEUTRON, Nuclide::new(56, 26)]
    );
    assert_eq!(metadata.reaction.products(), &[Nuclide::new(57, 26)]);
    assert_eq!(
        Reaction::deltas(metadata.reaction.reactants(), metadata.reaction.products()),
        (0, 0),
        "n + (A,Z) → (A+1,Z) closes both tracked books"
    );
    assert_eq!(source.dataset(), ENDF.dataset);
    assert_eq!(source.revision(), ENDF.revision);
    assert!(source.redistributable());
    let mut rates = [Point::new(0.0, 0.0); 2];
    let rate_table = rate_table_from(
        BuildProfile::Release,
        &source,
        2631,
        102,
        reduced_mass(1.0, 56.0).expect("neutron and Fe-56 masses"),
        &[1.0e4, 3.0e4],
        Interp::LogLog,
        &mut rates,
    )
    .expect("the table covers both full 40 kT quadrature windows");
    assert_eq!(rate_table.provenance(), ENDF);
    assert_eq!(
        rate_table_from(
            BuildProfile::Release,
            &source,
            2631,
            102,
            reduced_mass(1.0, 56.0).expect("neutron and Fe-56 masses"),
            &[4.0e6],
            Interp::LogLog,
            &mut rates,
        )
        .err(),
        Some(RateError::InsufficientCoverage {
            temperature_ev: 4.0e6,
            required_ev: 160.0e6,
            available_ev: 150.0e6,
        })
    );
    assert!(source.section(2631, 102).is_some());
    assert!(source.section(2631, 103).is_none());
    assert!(source.metadata(2631, 103).is_none());
}

#[test]
fn the_endf_adapter_derives_and_checks_the_mt16_two_neutron_mapping() {
    // ENDF-102 Appendix B defines MT=16 as production of two neutrons plus a residual; Appendix B also
    // defines MT=102 as radiative capture. These semantics are independently stated by the NNDC MT table
    // (https://www.nndc.bnl.gov/endf/help.html) and ENDF-102, not inferred from the file name.
    // The bytes here are a synthetic caller-supplied section, not an evaluated cross-section fixture.
    const DATASET: &str = "synthetic-endf-format-test-section";
    const REVISION: &str = "hand-authored-v1";
    let mut points = [Point::new(0.0, 0.0); 4];
    let mut regions = [Region::new(0, Interp::LinLin); 1];
    let source = EndfCrossSectionSource::parse(
        BuildProfile::Release,
        SYNTHETIC_FE56_MT16,
        Nuclide::NEUTRON,
        2631,
        16,
        DATASET,
        REVISION,
        true,
        LowEnergyTail::ZeroBelowFirst,
        HighEnergyTail::ConstantAboveLast,
        &mut points,
        &mut regions,
    )
    .expect("the exact synthetic MF=3/MT=16 section parses");
    let metadata = source
        .metadata(2631, 16)
        .expect("MT=16 semantics are derived");
    assert_eq!(
        metadata.reaction.reactants(),
        &[Nuclide::NEUTRON, Nuclide::new(56, 26)]
    );
    assert_eq!(
        metadata.reaction.products(),
        &[Nuclide::NEUTRON, Nuclide::NEUTRON, Nuclide::new(55, 26),]
    );
    assert_eq!(
        Reaction::deltas(metadata.reaction.reactants(), metadata.reaction.products()),
        (0, 0),
        "n + (A,Z) must balance as 2n + (A−1,Z)"
    );
    assert_eq!(metadata.low_energy_tail, LowEnergyTail::ZeroBelowFirst);
    assert_eq!(metadata.high_energy_tail, HighEnergyTail::ConstantAboveLast);
    assert_eq!(source.dataset(), DATASET);
    assert_eq!(source.revision(), REVISION);
    assert!(source.redistributable());

    // 40 kT=120 MeV is within the supplied 150 MeV table; a 160 MeV request must fail before a rate is
    // produced. This checks source-backed coverage, not just the lower-level quadrature's local rules.
    let mut rates = [Point::new(0.0, 0.0); 2];
    let rate = rate_table_from(
        BuildProfile::Release,
        &source,
        2631,
        16,
        reduced_mass(1.0, 56.0).expect("neutron and Fe-56 masses"),
        &[2.0e6, 3.0e6],
        Interp::LogLog,
        &mut rates,
    )
    .expect("the supplied table covers 40 kT");
    assert_eq!(rate.provenance(), Provenance::new(DATASET, REVISION));
    assert_eq!(
        rate_table_from(
            BuildProfile::Release,
            &source,
            2631,
            16,
            reduced_mass(1.0, 56.0).expect("neutron and Fe-56 masses"),
            &[4.0e6],
            Interp::LogLog,
            &mut rates,
        )
        .err(),
        Some(RateError::InsufficientCoverage {
            temperature_ev: 4.0e6,
            required_ev: 160.0e6,
            available_ev: 150.0e6,
        })
    );

    let mut gated_points = [Point::new(7.0, 8.0); 4];
    let mut gated_regions = [Region::new(7, Interp::LinLin); 1];
    assert_eq!(
        EndfCrossSectionSource::parse(
            BuildProfile::Release,
            SYNTHETIC_FE56_MT16,
            Nuclide::NEUTRON,
            2631,
            16,
            DATASET,
            REVISION,
            false,
            LowEnergyTail::ZeroBelowFirst,
            HighEnergyTail::ConstantAboveLast,
            &mut gated_points,
            &mut gated_regions,
        )
        .err(),
        Some(EndfSourceError::NotRedistributable(DATASET))
    );
    assert_eq!(gated_points[0], Point::new(7.0, 8.0));
    assert_eq!(gated_regions[0], Region::new(7, Interp::LinLin));
}

#[test]
fn the_endf_adapter_derives_and_checks_the_mt103_proton_emission_mapping() {
    // ENDF-102 Appendix B and the NNDC MT table identify MT=103 as neutron-induced proton emission.
    // The caller-supplied section below is synthetic and makes no evaluated-cross-section claim.
    const DATASET: &str = "synthetic-endf-mt103-test-section";
    const REVISION: &str = "hand-authored-v1";
    let raw = synthetic_section(103);
    let mut points = [Point::new(0.0, 0.0); 4];
    let mut regions = [Region::new(0, Interp::LinLin); 1];
    let source = EndfCrossSectionSource::parse(
        BuildProfile::Release,
        &raw,
        Nuclide::NEUTRON,
        2631,
        103,
        DATASET,
        REVISION,
        true,
        LowEnergyTail::ZeroBelowFirst,
        HighEnergyTail::ConstantAboveLast,
        &mut points,
        &mut regions,
    )
    .expect("the exact synthetic MF=3/MT=103 section parses");
    let metadata = source
        .metadata(2631, 103)
        .expect("MT=103 semantics are derived");
    assert_eq!(
        metadata.reaction.reactants(),
        &[Nuclide::NEUTRON, Nuclide::new(56, 26)]
    );
    assert_eq!(
        metadata.reaction.products(),
        &[Nuclide::PROTON, Nuclide::new(56, 25)]
    );
    assert_eq!(
        Reaction::deltas(metadata.reaction.reactants(), metadata.reaction.products()),
        (0, 0),
        "n + (A,Z) must balance as p + (A,Z−1)"
    );
    assert_eq!(source.dataset(), DATASET);
    assert_eq!(source.revision(), REVISION);
    assert!(source.redistributable());

    let mut rates = [Point::new(0.0, 0.0); 2];
    let rate = rate_table_from(
        BuildProfile::Release,
        &source,
        2631,
        103,
        reduced_mass(1.0, 56.0).expect("neutron and Fe-56 masses"),
        &[2.0e6, 3.0e6],
        Interp::LogLog,
        &mut rates,
    )
    .expect("the supplied table covers 40 kT");
    assert_eq!(rate.provenance(), Provenance::new(DATASET, REVISION));
    assert_eq!(
        rate_table_from(
            BuildProfile::Release,
            &source,
            2631,
            103,
            reduced_mass(1.0, 56.0).expect("neutron and Fe-56 masses"),
            &[4.0e6],
            Interp::LogLog,
            &mut rates,
        )
        .err(),
        Some(RateError::InsufficientCoverage {
            temperature_ev: 4.0e6,
            required_ev: 160.0e6,
            available_ev: 150.0e6,
        })
    );

    let mut gated_points = [Point::new(7.0, 8.0); 4];
    let mut gated_regions = [Region::new(7, Interp::LinLin); 1];
    assert_eq!(
        EndfCrossSectionSource::parse(
            BuildProfile::Release,
            &raw,
            Nuclide::NEUTRON,
            2631,
            103,
            DATASET,
            REVISION,
            false,
            LowEnergyTail::ZeroBelowFirst,
            HighEnergyTail::ConstantAboveLast,
            &mut gated_points,
            &mut gated_regions,
        )
        .err(),
        Some(EndfSourceError::NotRedistributable(DATASET))
    );
    assert_eq!(gated_points[0], Point::new(7.0, 8.0));
    assert_eq!(gated_regions[0], Region::new(7, Interp::LinLin));
}

#[test]
fn the_endf_adapter_maps_the_deuteron_triton_he3_and_alpha_ejectile_channels() {
    // ENDF-102 Appendix B and the NNDC ejectile table define MT=104–107 as production of d, t, 3He, and α
    // plus a residual. All sections are synthetic caller inputs; this test asserts reaction semantics, not data.
    const DATASET: &str = "synthetic-endf-mt104-107-test-sections";
    const REVISION: &str = "hand-authored-v1";
    let cases = [
        (104, Nuclide::new(2, 1), Nuclide::new(55, 25)),
        (105, Nuclide::new(3, 1), Nuclide::new(54, 25)),
        (106, Nuclide::new(3, 2), Nuclide::new(54, 24)),
        (107, Nuclide::new(4, 2), Nuclide::new(53, 24)),
    ];
    for (mt, ejectile, residual) in cases {
        let raw = synthetic_section(mt);
        let mut points = [Point::new(0.0, 0.0); 4];
        let mut regions = [Region::new(0, Interp::LinLin); 1];
        let source = EndfCrossSectionSource::parse(
            BuildProfile::Release,
            &raw,
            Nuclide::NEUTRON,
            2631,
            mt,
            DATASET,
            REVISION,
            true,
            LowEnergyTail::ZeroBelowFirst,
            HighEnergyTail::ConstantAboveLast,
            &mut points,
            &mut regions,
        )
        .expect("synthetic fixed-width section parses for the requested MT");
        let metadata = source
            .metadata(2631, mt)
            .expect("audited MT mapping is derived");
        assert_eq!(
            metadata.reaction.reactants(),
            &FE56_REACTANTS[..],
            "MT={mt}"
        );
        assert_eq!(
            metadata.reaction.products(),
            &[ejectile, residual],
            "MT={mt}"
        );
        assert_eq!(
            Reaction::deltas(metadata.reaction.reactants(), metadata.reaction.products()),
            (0, 0),
            "MT={mt} must conserve nucleons and charge"
        );
        assert_eq!(source.dataset(), DATASET);
        assert_eq!(source.revision(), REVISION);
        assert!(source.redistributable());

        let mut rates = [Point::new(0.0, 0.0); 2];
        let rate = rate_table_from(
            BuildProfile::Release,
            &source,
            2631,
            mt,
            reduced_mass(1.0, 56.0).expect("neutron and Fe-56 masses"),
            &[2.0e6, 3.0e6],
            Interp::LogLog,
            &mut rates,
        )
        .expect("the supplied table covers 40 kT");
        assert_eq!(rate.provenance(), Provenance::new(DATASET, REVISION));
        assert_eq!(
            rate_table_from(
                BuildProfile::Release,
                &source,
                2631,
                mt,
                reduced_mass(1.0, 56.0).expect("neutron and Fe-56 masses"),
                &[4.0e6],
                Interp::LogLog,
                &mut rates,
            )
            .err(),
            Some(RateError::InsufficientCoverage {
                temperature_ev: 4.0e6,
                required_ev: 160.0e6,
                available_ev: 150.0e6,
            }),
            "MT={mt}"
        );

        let mut gated_points = [Point::new(7.0, 8.0); 4];
        let mut gated_regions = [Region::new(7, Interp::LinLin); 1];
        assert_eq!(
            EndfCrossSectionSource::parse(
                BuildProfile::Release,
                &raw,
                Nuclide::NEUTRON,
                2631,
                mt,
                DATASET,
                REVISION,
                false,
                LowEnergyTail::ZeroBelowFirst,
                HighEnergyTail::ConstantAboveLast,
                &mut gated_points,
                &mut gated_regions,
            )
            .err(),
            Some(EndfSourceError::NotRedistributable(DATASET)),
            "MT={mt}"
        );
        assert_eq!(gated_points[0], Point::new(7.0, 8.0));
        assert_eq!(gated_regions[0], Region::new(7, Interp::LinLin));
    }
}

#[test]
fn a_light_ejectile_channel_without_a_residual_keeps_only_the_ejectile_product() {
    // n + deuterium -> triton is a conservation edge case: MT=105's residual has A=0, Z=0 and must not be
    // represented as a fake nuclide. The synthetic section has ZA=1002 instead of Fe-56's 26056.
    let mut raw = synthetic_section(105);
    raw.replace_range(0..11, &std::format!("{:11}", 1002));
    let mut points = [Point::new(0.0, 0.0); 4];
    let mut regions = [Region::new(0, Interp::LinLin); 1];
    let source = EndfCrossSectionSource::parse(
        BuildProfile::Development,
        &raw,
        Nuclide::NEUTRON,
        2631,
        105,
        "synthetic-no-residual-test",
        "hand-authored-v1",
        true,
        LowEnergyTail::ZeroBelowFirst,
        HighEnergyTail::ConstantAboveLast,
        &mut points,
        &mut regions,
    )
    .expect("the synthetic MF=3/MT=105 section parses");
    let reaction = source.metadata(2631, 105).expect("MT=105 maps").reaction;
    assert_eq!(
        reaction.reactants(),
        &[Nuclide::NEUTRON, Nuclide::new(2, 1)]
    );
    assert_eq!(reaction.products(), &[Nuclide::new(3, 1)]);
    assert_eq!(
        Reaction::deltas(reaction.reactants(), reaction.products()),
        (0, 0)
    );
}

#[test]
fn the_endf_adapter_refuses_wrong_identity_and_unsupported_mt() {
    let raw = section(FE56, 2631, 3, 102).expect("the Fe-56 capture section exists");
    let mut points = [Point::new(9.0, 8.0); 200];
    let mut regions = [Region::new(7, Interp::LinLin); 4];
    assert_eq!(
        EndfCrossSectionSource::parse(
            BuildProfile::Release,
            raw,
            Nuclide::NEUTRON,
            2631,
            102,
            "gated-evaluation",
            "v1",
            false,
            LowEnergyTail::ZeroBelowFirst,
            HighEnergyTail::ConstantAboveLast,
            &mut points,
            &mut regions,
        )
        .err(),
        Some(EndfSourceError::NotRedistributable("gated-evaluation"))
    );
    assert_eq!(points[0], Point::new(9.0, 8.0));
    assert_eq!(regions[0], Region::new(7, Interp::LinLin));
    assert_eq!(
        EndfCrossSectionSource::parse(
            BuildProfile::Development,
            raw,
            Nuclide::PROTON,
            2631,
            102,
            ENDF.dataset,
            ENDF.revision,
            true,
            LowEnergyTail::ZeroBelowFirst,
            HighEnergyTail::ConstantAboveLast,
            &mut points,
            &mut regions,
        )
        .err(),
        Some(EndfSourceError::UnsupportedProjectile(Nuclide::PROTON))
    );
    assert_eq!(points[0], Point::new(9.0, 8.0));
    assert_eq!(regions[0], Region::new(7, Interp::LinLin));
    assert_eq!(
        EndfCrossSectionSource::parse(
            BuildProfile::Development,
            raw,
            Nuclide::NEUTRON,
            2631,
            103,
            ENDF.dataset,
            ENDF.revision,
            true,
            LowEnergyTail::ZeroBelowFirst,
            HighEnergyTail::ConstantAboveLast,
            &mut points,
            &mut regions,
        )
        .err(),
        Some(EndfSourceError::BadIdentity)
    );
    let negative_cross_section = raw.replace("1.000000-5 0.000000+0", "1.000000-5-1.000000+0");
    assert_ne!(negative_cross_section, raw);
    assert_eq!(
        EndfCrossSectionSource::parse(
            BuildProfile::Development,
            &negative_cross_section,
            Nuclide::NEUTRON,
            2631,
            102,
            ENDF.dataset,
            ENDF.revision,
            true,
            LowEnergyTail::ZeroBelowFirst,
            HighEnergyTail::ConstantAboveLast,
            &mut points,
            &mut regions,
        )
        .err(),
        Some(EndfSourceError::BadCrossSection)
    );
    let relabelled = raw.replace("3102", "3108");
    assert_eq!(
        EndfCrossSectionSource::parse(
            BuildProfile::Development,
            &relabelled,
            Nuclide::NEUTRON,
            2631,
            108,
            ENDF.dataset,
            ENDF.revision,
            true,
            LowEnergyTail::ZeroBelowFirst,
            HighEnergyTail::ConstantAboveLast,
            &mut points,
            &mut regions,
        )
        .err(),
        Some(EndfSourceError::UnsupportedReaction(108))
    );
}

#[test]
fn a_rate_table_carries_the_table_it_came_from() {
    let source = fixture(true);
    let kts = [1.0e4, 3.0e4, 1.0e5];
    let mut nodes = [Point::new(0.0, 0.0); 3];
    let mu = reduced_mass(1.0, 56.0).expect("mass numbers");
    let built = rate_table_from(
        BuildProfile::Development,
        &source,
        2631,
        102,
        mu,
        &kts,
        Interp::LogLog,
        &mut nodes,
    );
    let rates = built.expect("the capture section is in the source");
    // The provenance came from the source, not from this test: there is no argument to get it wrong.
    assert_eq!(rates.provenance(), ENDF);
    assert_eq!(rates.nodes().len(), 3);
    let between = rates.at(2.0e4).expect("between the nodes");
    assert!(between > 0.0);
    // And the licence gate closes over the rate path for the same reason as the rate: a field on the source,
    // not a sentence in a document. ENDF/B-VIII.0 is OPEN, so a release build may use it.
    assert!(admits(BuildProfile::Release, &source));
}

#[test]
fn a_gated_source_is_refused_by_a_release_build_and_named_anyway() {
    let source = fixture(false);
    assert!(!admits(BuildProfile::Release, &source));
    assert!(admits(BuildProfile::Development, &source));
    let kts = [1.0e4, 3.0e4];
    let mut nodes = [Point::new(0.0, 0.0); 2];
    let refused = rate_table_from(
        BuildProfile::Release,
        &source,
        2631,
        102,
        1.0,
        &kts,
        Interp::LogLog,
        &mut nodes,
    );
    assert_eq!(
        refused.err(),
        Some(RateError::NotRedistributable("endf-b-viii"))
    );
    assert_eq!(nodes, [Point::new(0.0, 0.0); 2], "refusal writes nothing");

    // Development may use a player-owned copy. Provenance is still retained so the caller can credit it.
    let rates = rate_table_from(
        BuildProfile::Development,
        &source,
        2631,
        102,
        1.0,
        &kts,
        Interp::LogLog,
        &mut nodes,
    )
    .expect("the section is there in development");
    assert_eq!(rates.provenance(), ENDF);
}

#[test]
fn a_rate_table_refuses_unstated_tails_and_short_energy_coverage_atomically() {
    let mut source = fixture(true);
    let temperatures = [1.0e4];
    let mut nodes = [Point::new(9.0, 8.0); 1];
    let sentinel = nodes;
    source.low_energy_tail = LowEnergyTail::RequiresModel;
    assert_eq!(
        rate_table_from(
            BuildProfile::Release,
            &source,
            2631,
            102,
            1.0,
            &temperatures,
            Interp::LinLin,
            &mut nodes,
        )
        .err(),
        Some(RateError::UnsupportedLowEnergyTail)
    );
    assert_eq!(nodes, sentinel);

    source.low_energy_tail = LowEnergyTail::ZeroBelowFirst;
    source.high_energy_tail = HighEnergyTail::RequiresModel;
    assert_eq!(
        rate_table_from(
            BuildProfile::Release,
            &source,
            2631,
            102,
            1.0,
            &temperatures,
            Interp::LinLin,
            &mut nodes,
        )
        .err(),
        Some(RateError::UnsupportedHighEnergyTail)
    );
    assert_eq!(nodes, sentinel);

    source.high_energy_tail = HighEnergyTail::ConstantAboveLast;
    let available_ev = source
        .section(2631, 102)
        .expect("capture table")
        .points()
        .last()
        .expect("nonempty table")
        .e;
    let hot = [1.0e9];
    assert_eq!(
        rate_table_from(
            BuildProfile::Release,
            &source,
            2631,
            102,
            1.0,
            &hot,
            Interp::LinLin,
            &mut nodes,
        )
        .err(),
        Some(RateError::InsufficientCoverage {
            temperature_ev: hot[0],
            required_ev: MAX_REDUCED_ENERGY * hot[0],
            available_ev,
        })
    );
    assert_eq!(nodes, sentinel);
}

#[test]
fn a_section_the_source_does_not_hold_is_refused() {
    let source = fixture(true);
    let kts = [1.0e4, 3.0e4];
    let mut nodes = [Point::new(0.0, 0.0); 2];
    let built = rate_table_from(
        BuildProfile::Development,
        &source,
        2631,
        1,
        1.0,
        &kts,
        Interp::LogLog,
        &mut nodes,
    );
    assert_eq!(built.err(), Some(RateError::NoSuchSection));
    assert_eq!(
        nodes[0],
        Point::new(0.0, 0.0),
        "nothing is written when the section is absent"
    );
}

#[test]
fn a_rate_table_refuses_what_a_cross_section_table_refuses() {
    let backwards = [Point::new(3.0e4, 1.0e-25), Point::new(1.0e4, 2.0e-25)];
    assert_eq!(
        RateTable::new(&backwards, Interp::LogLog, ENDF).err(),
        Some(RateError::BadTable(EndfError::NotMonotonic))
    );
    let zero = [Point::new(1.0e4, 0.0), Point::new(3.0e4, 1.0e-25)];
    assert_eq!(
        RateTable::new(&zero, Interp::LogLog, ENDF).err(),
        Some(RateError::BadTable(EndfError::BadLogAxis(0)))
    );
    // A zero rate is a fact; only a logarithm of it is undefined, so a linear law keeps it.
    let linear = RateTable::new(&zero, Interp::LinLin, ENDF).expect("a linear law");
    assert_eq!(linear.at(1.0e4).expect("a node"), 0.0);
}

#[test]
fn a_bath_density_scales_the_rate_and_leaves_the_error_alone() {
    let average = Average {
        sigma_v: 3.733_044e-25,
        error: 4.1e-13,
        relative_tail_bound: 0.0,
    };
    let one = rate_constant(average, 1.0e30, ENDF).expect("a density");
    let two = rate_constant(average, 2.0e30, ENDF).expect("a density");
    // Two is a power of two, so the doubled density is bit-exact rather than nearly so: the multiplication is
    // the whole of the operation, and a scaling that only agreed to rounding would be a different one.
    assert_eq!(two.per_second, 2.0 * one.per_second);
    // A positive density scales the value and its relative error together, so the error is the average's,
    // unchanged — stated as identity, because a copied error that drifted would be an invented one.
    assert_eq!(one.relative_error, Some(4.1e-13));
    assert_eq!(one.provenance, ENDF);
    assert_eq!(two.relative_error, one.relative_error);
}

#[test]
fn the_rate_constant_a_table_gives_runs_a_chain() {
    let (points, regions, count) = fe56();
    let table = Table::new(&points[..count], &regions[..1]).expect("a valid table");
    let mu = reduced_mass(1.0, 56.0).expect("mass numbers");
    let temperatures = [1.0e4, 3.0e4, 1.0e5];
    let mut nodes = [Point::new(0.0, 0.0); 3];
    rate_nodes(&table, mu, &temperatures, &mut nodes).expect("three nodes");
    let rates = RateTable::new(&nodes, Interp::LogLog, ENDF).expect("a valid table");

    // A neutron bath, and the constant it makes of the node at 30 keV. The value is the node times the
    // density; the error is `None`, because a table answers between its nodes and nobody measured that
    // interval.
    let neutron_density = 1.0e30;
    let constant = rates
        .rate_constant(3.0e4, neutron_density)
        .expect("a node, and a density");
    let sigma_v = rates.at(3.0e4).expect("a node");
    assert_eq!(constant.per_second, sigma_v * neutron_density);
    assert_eq!(constant.relative_error, None);
    assert_eq!(constant.provenance, ENDF);

    // ⁵⁶Fe(n,γ)⁵⁷Fe with the neutron a reservoir rather than a species: the link moves a mass fraction from
    // the iron to its capture product, and the chain's books close because the flow that leaves is the flow
    // that arrives. dt·λ is 0.37 here, so the implicit step is visibly not the explicit one.
    let iron = Nuclide::new(56, 26);
    let captured = Nuclide::new(57, 26);
    let neutron = Nuclide::new(1, 0);
    let reactants = [neutron, iron];
    let products = [captured];
    let reaction =
        Reaction::new(&reactants, &products).expect("the nucleon and charge books close");
    let dt = 1.0e-6;
    assert!(
        dt * constant.per_second > 0.3,
        "{}",
        dt * constant.per_second
    );
    let link = constant.link(reaction, 0, 1);
    let mut chain = Chain::new([iron, captured], [0.9, 0.1], [link], dt).expect("a valid chain");
    chain.step().expect("the implicit rate network step");
    // Backward Euler's closed form for one link: the source is divided by exactly 1 + dt·λ.
    let want = 0.9 / (1.0 + dt * constant.per_second);
    assert!(
        fabs(chain.fractions()[0] / want - 1.0) < 1e-15,
        "{} against {want}",
        chain.fractions()[0]
    );
    assert!(fabs(chain.total() - 1.0) < 1e-15, "{}", chain.total());
    // The explicit step the same link would have taken, for the record: it is not what the chain did.
    let explicit = 0.9 * (1.0 - dt * constant.per_second);
    assert!(
        fabs(chain.fractions()[0] / explicit - 1.0) > 1e-2,
        "the chain took the explicit step: {}",
        chain.fractions()[0]
    );
}

#[test]
fn a_density_that_is_not_a_density_is_refused() {
    let average = Average {
        sigma_v: 1.0e-25,
        error: 1.0e-12,
        relative_tail_bound: 0.0,
    };
    for density in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert_eq!(
            rate_constant(average, density, ENDF).err(),
            Some(RateError::BadDensity),
            "n {density}"
        );
    }
    let nodes = [Point::new(1.0e4, 1.0e-25), Point::new(3.0e4, 2.0e-25)];
    let rates = RateTable::new(&nodes, Interp::LogLog, ENDF).expect("a valid table");
    assert_eq!(
        rates.rate_constant(2.0e4, 0.0).err(),
        Some(RateError::BadDensity)
    );
    // The table is asked first, so an uncovered temperature is refused as one rather than as a bad bath.
    assert_eq!(
        rates.rate_constant(5.0e4, 1.0e30).err(),
        Some(RateError::OutsideRange)
    );
    // Between two nodes, and the constant is that interpolated ⟨σv⟩ times the density — whatever log-log
    // says it is, which is the table's answer and not this test's.
    let between = rates.at(2.0e4).expect("between the nodes");
    assert_eq!(
        rates
            .rate_constant(2.0e4, 1.0e30)
            .expect("a density")
            .per_second,
        between * 1.0e30
    );
}
