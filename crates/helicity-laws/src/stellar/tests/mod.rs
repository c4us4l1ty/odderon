// Already test-only via the parent's `mod tests;`; repeated because `ci/kernel-policy.sh` R6 reads file by file.
#[cfg(test)]
extern crate std;

use super::*;
use crate::nuclear::endf::{Interp, Point as EndfPoint, Region, Table};
use core::cell::Cell;
use helicity_dmath::fabs;

const DEUTERIUM: Nuclide = Nuclide::new(2, 1);
const TRITIUM: Nuclide = Nuclide::new(3, 1);
const HELIUM4: Nuclide = Nuclide::new(4, 2);
const NEUTRON: Nuclide = Nuclide::NEUTRON;
const DT_REACTANTS: [Nuclide; 2] = [DEUTERIUM, TRITIUM];
const DT_PRODUCTS: [Nuclide; 2] = [HELIUM4, NEUTRON];
const DD_REACTANTS: [Nuclide; 2] = [DEUTERIUM, DEUTERIUM];
const DD_PRODUCTS: [Nuclide; 1] = [HELIUM4];
const REVERSED_DT_REACTANTS: [Nuclide; 2] = [HELIUM4, NEUTRON];
const REVERSED_DT_PRODUCTS: [Nuclide; 2] = [DEUTERIUM, TRITIUM];
const XS_POINTS: [EndfPoint; 2] = [EndfPoint::new(1e-12, 1.0), EndfPoint::new(1e8, 1.0)];
const SHORT_XS_POINTS: [EndfPoint; 2] = [EndfPoint::new(1e-12, 1.0), EndfPoint::new(1e2, 1.0)];
const NEGATIVE_XS_POINTS: [EndfPoint; 2] = [EndfPoint::new(1e-12, 1.0), EndfPoint::new(1e8, -1.0)];
const XS_REGIONS: [Region; 1] = [Region::new(2, Interp::LinLin)];

struct FakeMasses {
    redistributable: bool,
    reads: Cell<usize>,
}

impl Licenced for FakeMasses {
    fn redistributable(&self) -> bool {
        self.redistributable
    }
}

impl NuclideSource for FakeMasses {
    fn dataset(&self) -> &'static str {
        "synthetic-masses"
    }

    fn revision(&self) -> &'static str {
        "test-1"
    }

    fn mass_u(&self, nuclide: Nuclide) -> Option<f64> {
        self.reads.set(self.reads.get() + 1);
        match nuclide {
            DEUTERIUM => Some(2.014_101_78),
            TRITIUM => Some(3.016_049_28),
            HELIUM4 => Some(4.002_603_25),
            NEUTRON => Some(1.008_664_916),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
enum FakeMapping {
    Dt,
    Dd,
    ReversedDt,
    Missing,
}

struct FakeCrossSections {
    redistributable: bool,
    negative: bool,
    short_range: bool,
    low_energy_tail: LowEnergyTail,
    high_energy_tail: HighEnergyTail,
    mapping: FakeMapping,
    reads: Cell<usize>,
}

impl Licenced for FakeCrossSections {
    fn redistributable(&self) -> bool {
        self.redistributable
    }
}

impl CrossSectionSource for FakeCrossSections {
    fn dataset(&self) -> &'static str {
        "synthetic-cross-sections"
    }

    fn revision(&self) -> &'static str {
        "test-2"
    }

    fn section(&self, _mat: i32, _mt: i32) -> Option<Table<'_>> {
        self.reads.set(self.reads.get() + 1);
        let points = if self.negative {
            &NEGATIVE_XS_POINTS
        } else if self.short_range {
            &SHORT_XS_POINTS
        } else {
            &XS_POINTS
        };
        Table::new(points, &XS_REGIONS).ok()
    }

    fn metadata(&self, _mat: i32, _mt: i32) -> Option<crate::nuclear::rate::SectionMetadata<'_>> {
        let reaction = match self.mapping {
            FakeMapping::Dt => Reaction::new(&DT_REACTANTS, &DT_PRODUCTS).ok()?,
            FakeMapping::Dd => Reaction::new(&DD_REACTANTS, &DD_PRODUCTS).ok()?,
            FakeMapping::ReversedDt => {
                Reaction::new(&REVERSED_DT_REACTANTS, &REVERSED_DT_PRODUCTS).ok()?
            }
            FakeMapping::Missing => return None,
        };
        Some(crate::nuclear::rate::SectionMetadata::new(
            reaction,
            self.low_energy_tail,
            self.high_energy_tail,
        ))
    }
}

fn fake_masses(redistributable: bool) -> FakeMasses {
    FakeMasses {
        redistributable,
        reads: Cell::new(0),
    }
}

fn fake_cross_sections(redistributable: bool) -> FakeCrossSections {
    fake_cross_sections_with_mapping(redistributable, FakeMapping::Dt)
}

fn fake_cross_sections_with_mapping(
    redistributable: bool,
    mapping: FakeMapping,
) -> FakeCrossSections {
    FakeCrossSections {
        redistributable,
        negative: false,
        short_range: false,
        low_energy_tail: LowEnergyTail::ZeroBelowFirst,
        high_energy_tail: HighEnergyTail::ConstantAboveLast,
        mapping,
        reads: Cell::new(0),
    }
}

fn fake_negative_cross_sections() -> FakeCrossSections {
    FakeCrossSections {
        redistributable: true,
        negative: true,
        short_range: false,
        low_energy_tail: LowEnergyTail::ZeroBelowFirst,
        high_energy_tail: HighEnergyTail::ConstantAboveLast,
        mapping: FakeMapping::Dt,
        reads: Cell::new(0),
    }
}

#[test]
fn fully_ionized_hydrogen_helium_mixture_sets_mu_and_polytropic_k() {
    const MIXTURE: [SpeciesFraction; 2] = [
        SpeciesFraction {
            mass_number: 1,
            proton_number: 1,
            mass_fraction: 0.7,
        },
        SpeciesFraction {
            mass_number: 4,
            proton_number: 2,
            mass_fraction: 0.3,
        },
    ];
    let composition = Composition::new("synthetic-mixture", "test-1", true, &MIXTURE);
    let temperature = 1.5e7;
    let density = 1.0e5;
    let eos = ideal_gas_polytrope(
        BuildProfile::Release,
        1.5,
        temperature,
        density,
        composition,
    )
    .expect("valid open composition");
    let expected_mu = 1.0 / (0.7 * 2.0 + 0.3 * 3.0 / 4.0);
    let expected_k =
        K_B * temperature / (expected_mu * ATOMIC_MASS_UNIT.value() * pow(density, 1.0 / 1.5));

    assert!(fabs(eos.mean_molecular_weight() / expected_mu - 1.0) < 1e-15);
    assert!(fabs(eos.polytropic_constant_si() / expected_k - 1.0) < 1e-15);
    assert_eq!(eos.composition_dataset(), "synthetic-mixture");
    assert_eq!(eos.composition_revision(), "test-1");
    assert!(eos.composition_redistributable());
    assert_eq!(eos.atomic_mass_unit().dataset(), ATOMIC_MASS_UNIT.dataset());
}

#[test]
fn ideal_gas_profile_maps_temperature_radius_and_density_without_fitting() {
    const MIXTURE: [SpeciesFraction; 2] = [
        SpeciesFraction {
            mass_number: 1,
            proton_number: 1,
            mass_fraction: 0.7,
        },
        SpeciesFraction {
            mass_number: 4,
            proton_number: 2,
            mass_fraction: 0.3,
        },
    ];
    let eos = ideal_gas_polytrope(
        BuildProfile::Release,
        1.0,
        1.0e7,
        1.0e5,
        Composition::new("synthetic-mixture", "test-1", true, &MIXTURE),
    )
    .expect("the open mixture defines an EOS");
    let mut lane_points = [Point::default(); 500];
    let lane = integrate(1.0, 0.01, &mut lane_points).expect("index-one profile");
    let mut thermal = [ThermalPoint::default(); 500];
    let result = ideal_gas_profile(BuildProfile::Release, lane, &lane_points, eos, &mut thermal)
        .expect("EOS and Lane-Emden index agree");

    assert_eq!(result.points, lane.points);
    assert_eq!(result.eos.composition_dataset(), "synthetic-mixture");
    assert_eq!(result.dimensional.index, lane.index);
    for i in 0..lane.points {
        assert_eq!(
            thermal[i].temperature_k,
            eos.central_temperature_k() * lane_points[i].theta
        );
        assert_eq!(
            thermal[i].radius_m,
            result.dimensional.length_scale_m * lane_points[i].xi
        );
        let density = if lane_points[i].theta == 0.0 {
            0.0
        } else {
            eos.central_density_kg_m3() * pow(lane_points[i].theta, lane.index)
        };
        assert_eq!(thermal[i].density_kg_m3, density);
    }
    assert_eq!(thermal[0].temperature_k, eos.central_temperature_k());
    assert_eq!(thermal[lane.points - 1].temperature_k, 0.0);
    let mut short = [ThermalPoint {
        radius_m: 7.0,
        density_kg_m3: 11.0,
        temperature_k: 13.0,
    }; 2];
    let before = short;
    assert_eq!(
        ideal_gas_profile(BuildProfile::Release, lane, &lane_points, eos, &mut short),
        Err(Error::ThermalOutputTooSmall {
            needed: lane.points
        })
    );
    assert_eq!(short, before);
}

#[test]
fn gross_reaction_power_uses_the_balanced_q_value_rate_and_number_densities() {
    const MIXTURE: [SpeciesFraction; 2] = [
        SpeciesFraction {
            mass_number: 2,
            proton_number: 1,
            mass_fraction: 0.5,
        },
        SpeciesFraction {
            mass_number: 3,
            proton_number: 1,
            mass_fraction: 0.5,
        },
    ];
    let reactants = [DEUTERIUM, TRITIUM];
    let products = [HELIUM4, NEUTRON];
    let reaction = Reaction::new(&reactants, &products).expect("D + T balances");
    let channel = ReactionChannel::new(reaction, 1, 102);
    let composition = Composition::new("synthetic-mixture", "test-1", true, &MIXTURE);
    let masses = fake_masses(true);
    let cross_sections = fake_cross_sections(true);
    let state = ThermalPoint {
        radius_m: 0.0,
        density_kg_m3: 1.0e5,
        temperature_k: 1.0e7,
    };
    let power = gross_reaction_power(
        BuildProfile::Release,
        channel,
        state,
        &masses,
        &cross_sections,
        composition,
    )
    .expect("all synthetic sources are explicitly open");

    let mu = 2.0 * 3.0 / 5.0;
    let thermal_energy_j = K_B * state.temperature_k;
    let reduced_mass_kg = mu * ATOMIC_MASS_UNIT.value();
    let closed_sigma_v = 1.0e-28 * sqrt(8.0 * thermal_energy_j / (PI * reduced_mass_kg));
    let first_density = state.density_kg_m3 * 0.5 / (2.0 * ATOMIC_MASS_UNIT.value());
    let second_density = state.density_kg_m3 * 0.5 / (3.0 * ATOMIC_MASS_UNIT.value());
    let closed_events = first_density * second_density * closed_sigma_v;
    let closed_power =
        closed_events * power.q_value.mev * 1.0e6 * ELEMENTARY_CHARGE / state.density_kg_m3;

    assert!(power.q_value.mev > 0.0);
    assert!(fabs(power.sigma_v_m3_s / closed_sigma_v - 1.0) < 1e-6);
    assert!(fabs(power.events_m3_s / closed_events - 1.0) < 1e-6);
    assert!(fabs(power.gross_specific_power_w_kg / closed_power - 1.0) < 1e-6);
    assert!(power.relative_quadrature_error <= NODE_TOLERANCE);
    assert_eq!(power.q_value.prov.dataset, "synthetic-masses");
    assert_eq!(power.rate_provenance.dataset, "synthetic-cross-sections");
    assert_eq!(power.cross_section_energy_range_ev, [1e-12, 1e8]);
    assert_eq!(power.low_energy_tail, LowEnergyTail::ZeroBelowFirst);
    assert_eq!(power.high_energy_tail, HighEnergyTail::ConstantAboveLast);
    assert!(power.relative_tail_bound <= NODE_TOLERANCE);
    assert_eq!(power.composition_dataset, "synthetic-mixture");
    assert_eq!(power.reactants, [DEUTERIUM, TRITIUM]);
    assert!(power.rate_redistributable);
    assert!(power.mass_redistributable);
    assert!(power.composition_redistributable);

    let negative = fake_negative_cross_sections();
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &fake_masses(true),
            &negative,
            composition,
        ),
        Err(Error::BadCrossSection)
    );

    let reversed_mapping = fake_cross_sections_with_mapping(true, FakeMapping::ReversedDt);
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &fake_masses(true),
            &reversed_mapping,
            composition,
        ),
        Err(Error::ChannelMappingMismatch { mat: 1, mt: 102 })
    );
    assert_eq!(reversed_mapping.reads.get(), 0);

    let missing_mapping = fake_cross_sections_with_mapping(true, FakeMapping::Missing);
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &fake_masses(true),
            &missing_mapping,
            composition,
        ),
        Err(Error::MissingChannelMapping { mat: 1, mt: 102 })
    );
    assert_eq!(missing_mapping.reads.get(), 0);

    let mut unknown_tail = fake_cross_sections(true);
    unknown_tail.low_energy_tail = LowEnergyTail::RequiresModel;
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &fake_masses(true),
            &unknown_tail,
            composition,
        ),
        Err(Error::UnsupportedLowEnergyTail { mat: 1, mt: 102 })
    );
    assert_eq!(unknown_tail.reads.get(), 0);

    let mut unknown_high_tail = fake_cross_sections(true);
    unknown_high_tail.high_energy_tail = HighEnergyTail::RequiresModel;
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &fake_masses(true),
            &unknown_high_tail,
            composition,
        ),
        Err(Error::UnsupportedHighEnergyTail { mat: 1, mt: 102 })
    );
    assert_eq!(unknown_high_tail.reads.get(), 0);

    let mut short_range = fake_cross_sections(true);
    short_range.short_range = true;
    let required_ev = MAX_REDUCED_ENERGY * (K_B * state.temperature_k / ELEMENTARY_CHARGE);
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &fake_masses(true),
            &short_range,
            composition,
        ),
        Err(Error::CrossSectionCoverage {
            mat: 1,
            mt: 102,
            required_ev,
            available_ev: 100.0,
        })
    );
    assert_eq!(short_range.reads.get(), 1);
}

#[test]
fn gross_reaction_power_profile_is_channel_major_and_atomic_on_refusal() {
    const MIXTURE: [SpeciesFraction; 2] = [
        SpeciesFraction {
            mass_number: 2,
            proton_number: 1,
            mass_fraction: 0.5,
        },
        SpeciesFraction {
            mass_number: 3,
            proton_number: 1,
            mass_fraction: 0.5,
        },
    ];
    let reaction =
        Reaction::new(&[DEUTERIUM, TRITIUM], &[HELIUM4, NEUTRON]).expect("D + T balances");
    let channel = ReactionChannel::new(reaction, 1, 102);
    let composition = Composition::new("synthetic-fuel", "v1", true, &MIXTURE);
    let eos = ideal_gas_polytrope(BuildProfile::Release, 1.0, 1.0e7, 1.0e5, composition)
        .expect("the channel mixture defines an ideal-gas EOS");
    let mut lane_points = [Point::default(); 128];
    let solution = integrate(1.0, 0.05, &mut lane_points).expect("index-one profile");
    let mut thermal = [ThermalPoint::default(); 128];
    let stellar = ideal_gas_profile(
        BuildProfile::Release,
        solution,
        &lane_points,
        eos,
        &mut thermal,
    )
    .expect("dimensioned thermal profile");

    let masses0 = fake_masses(true);
    let xsections0 = fake_cross_sections(true);
    let masses1 = fake_masses(true);
    let xsections1 = fake_cross_sections(true);
    let channels = [
        SourcedReactionChannel::new(channel, &masses0, &xsections0, composition),
        SourcedReactionChannel::new(channel, &masses1, &xsections1, composition),
    ];
    let mut output = [ReactionPowerProfilePoint {
        radius_m: 7.0,
        channel_index: 99,
        power: None,
    }; 256];
    let result = gross_reaction_power_profile(
        BuildProfile::Release,
        stellar,
        &thermal,
        &channels,
        &mut output,
    )
    .expect("each channel is evaluated at each interior radius");
    assert_eq!(result.channels, 2);
    assert_eq!(result.radial_points, solution.points);
    assert_eq!(result.written, 2 * solution.points);
    assert_eq!(output[0].channel_index, 0);
    assert!(output[0].power.is_some());
    assert_eq!(output[solution.points - 1].channel_index, 0);
    assert!(output[solution.points - 1].power.is_none());
    assert_eq!(output[solution.points].channel_index, 1);
    assert_eq!(
        output[solution.points].power.unwrap().composition_dataset,
        "synthetic-fuel"
    );
    assert_eq!(
        output[2 * solution.points - 1].radius_m,
        stellar.dimensional.surface_radius_m
    );

    // End-to-end: solved structure → sourced local rates → channel-major powers → spherical integral.
    let mut cumulative = [LuminosityPoint::default(); 128];
    let mut channel_totals = [ChannelLuminosity::EMPTY; 2];
    let integrated = integrate_gross_luminosity(
        &thermal,
        result,
        &output[..result.written],
        &mut cumulative,
        &mut channel_totals,
    )
    .expect("the complete source-backed profile integrates to gross luminosity");
    assert!(integrated.gross_luminosity_w > 0.0);
    assert!(integrated.mass_kg > 0.0);
    assert_eq!(integrated.channels, 2);
    assert_eq!(integrated.radial_points, solution.points);
    assert_eq!(
        cumulative[solution.points - 1].gross_luminosity_w,
        integrated.gross_luminosity_w
    );
    assert_eq!(
        cumulative[solution.points - 1].enclosed_mass_kg,
        integrated.mass_kg
    );
    assert_eq!(channel_totals[0].mat, 1);
    assert_eq!(channel_totals[0].mt, 102);
    assert_eq!(
        channel_totals[0].mass_provenance.dataset,
        "synthetic-masses"
    );
    assert_eq!(
        channel_totals[0].rate_provenance.dataset,
        "synthetic-cross-sections"
    );
    assert_eq!(channel_totals[0].composition_dataset, "synthetic-fuel");
    assert!(
        fabs(
            integrated.gross_luminosity_w
                - channel_totals[0].gross_luminosity_w
                - channel_totals[1].gross_luminosity_w
        ) < 1e-12 * integrated.gross_luminosity_w
    );

    let mut drifted = output;
    let drift_index = solution.points + 1;
    let mut drifted_power = drifted[drift_index].power.expect("interior sourced point");
    drifted_power.rate_provenance = Provenance::new("other-rates", "test");
    drifted[drift_index].power = Some(drifted_power);
    let before_cumulative = cumulative;
    let before_channels = channel_totals;
    assert_eq!(
        integrate_gross_luminosity(
            &thermal,
            result,
            &drifted[..result.written],
            &mut cumulative,
            &mut channel_totals,
        ),
        Err(Error::BadReactionPowerProfile)
    );
    assert_eq!(cumulative, before_cumulative);
    assert_eq!(channel_totals, before_channels);

    assert_eq!(masses0.reads.get(), 8 * (solution.points - 1));
    assert_eq!(xsections0.reads.get(), 2 * (solution.points - 1));

    let mut short = [output[0]; 1];
    let before_short = short;
    assert_eq!(
        gross_reaction_power_profile(
            BuildProfile::Release,
            stellar,
            &thermal,
            &channels,
            &mut short,
        ),
        Err(Error::ReactionPowerOutputTooSmall {
            needed: 2 * solution.points
        })
    );
    assert_eq!(short, before_short);

    let mut malformed_thermal = thermal;
    malformed_thermal[1].density_kg_m3 *= 0.5;
    let before_output = output;
    assert_eq!(
        gross_reaction_power_profile(
            BuildProfile::Release,
            stellar,
            &malformed_thermal,
            &channels,
            &mut output,
        ),
        Err(Error::BadProfile)
    );
    assert_eq!(output, before_output);

    let gated = fake_cross_sections(false);
    let gated_channels = [SourcedReactionChannel::new(
        channel,
        &masses0,
        &gated,
        composition,
    )];
    assert_eq!(
        gross_reaction_power_profile(
            BuildProfile::Release,
            stellar,
            &thermal,
            &gated_channels,
            &mut output,
        ),
        Err(Error::NotRedistributable("synthetic-cross-sections"))
    );
    assert_eq!(gated.reads.get(), 0);
    assert_eq!(output, before_output);
}

#[test]
fn identical_reactants_receive_the_one_half_pair_symmetry_factor() {
    const DEUTERIUM_ONLY: [SpeciesFraction; 1] = [SpeciesFraction {
        mass_number: 2,
        proton_number: 1,
        mass_fraction: 1.0,
    }];
    let reactants = [DEUTERIUM, DEUTERIUM];
    let products = [HELIUM4];
    let reaction =
        Reaction::new(&reactants, &products).expect("the two deuterons balance helium-4");
    let channel = ReactionChannel::new(reaction, 1, 102);
    let composition = Composition::new("synthetic-deuterium", "test", true, &DEUTERIUM_ONLY);
    let masses = fake_masses(true);
    let cross_sections = fake_cross_sections_with_mapping(true, FakeMapping::Dd);
    let state = ThermalPoint {
        radius_m: 0.0,
        density_kg_m3: 2.0e4,
        temperature_k: 2.0e7,
    };
    let power = gross_reaction_power(
        BuildProfile::Release,
        channel,
        state,
        &masses,
        &cross_sections,
        composition,
    )
    .expect("the identical-particle channel has explicit sources");
    let particles = state.density_kg_m3 / (2.0 * ATOMIC_MASS_UNIT.value());
    let expected_events = 0.5 * particles * particles * power.sigma_v_m3_s;
    assert!(fabs(power.events_m3_s / expected_events - 1.0) < 1e-15);
}

#[test]
fn gross_reaction_power_refuses_gated_sources_before_reading_them() {
    const MIXTURE: [SpeciesFraction; 2] = [
        SpeciesFraction {
            mass_number: 2,
            proton_number: 1,
            mass_fraction: 0.5,
        },
        SpeciesFraction {
            mass_number: 3,
            proton_number: 1,
            mass_fraction: 0.5,
        },
    ];
    let reaction =
        Reaction::new(&[DEUTERIUM, TRITIUM], &[HELIUM4, NEUTRON]).expect("D + T balances");
    let channel = ReactionChannel::new(reaction, 1, 102);
    let state = ThermalPoint {
        radius_m: 0.0,
        density_kg_m3: 1.0e5,
        temperature_k: 1.0e7,
    };
    let open_composition = Composition::new("open-mixture", "1", true, &MIXTURE);
    let gated_masses = fake_masses(false);
    let open_cross_sections = fake_cross_sections(true);
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &gated_masses,
            &open_cross_sections,
            open_composition,
        ),
        Err(Error::NuclearMass(MassError::NotRedistributable(
            "synthetic-masses"
        )))
    );
    assert_eq!(gated_masses.reads.get(), 0);
    assert_eq!(open_cross_sections.reads.get(), 0);

    let open_masses = fake_masses(true);
    let gated_cross_sections = fake_cross_sections(false);
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &open_masses,
            &gated_cross_sections,
            open_composition,
        ),
        Err(Error::NotRedistributable("synthetic-cross-sections"))
    );
    assert_eq!(gated_cross_sections.reads.get(), 0);

    let gated_composition = Composition::new("player-mixture", "1", false, &MIXTURE);
    let open_masses = fake_masses(true);
    let open_cross_sections = fake_cross_sections(true);
    assert_eq!(
        gross_reaction_power(
            BuildProfile::Release,
            channel,
            state,
            &open_masses,
            &open_cross_sections,
            gated_composition,
        ),
        Err(Error::NotRedistributable("player-mixture"))
    );
    assert_eq!(open_masses.reads.get(), 0);
    assert_eq!(open_cross_sections.reads.get(), 0);
}

#[test]
fn ideal_gas_composition_gates_and_refuses_invalid_mixtures() {
    const HYDROGEN: [SpeciesFraction; 1] = [SpeciesFraction {
        mass_number: 1,
        proton_number: 1,
        mass_fraction: 1.0,
    }];
    const BAD_CHARGE: [SpeciesFraction; 1] = [SpeciesFraction {
        mass_number: 1,
        proton_number: 2,
        mass_fraction: 1.0,
    }];
    const NOT_NORMALIZED: [SpeciesFraction; 1] = [SpeciesFraction {
        mass_number: 1,
        proton_number: 1,
        mass_fraction: 0.9,
    }];
    let gated = Composition::new("player-composition", "v1", false, &HYDROGEN);
    assert_eq!(
        ideal_gas_polytrope(BuildProfile::Release, 1.0, 1.0, 1.0, gated),
        Err(Error::NotRedistributable("player-composition"))
    );
    let player_composition = Composition::new("player-composition", "v1", false, &HYDROGEN);
    let borrowed =
        ideal_gas_polytrope(BuildProfile::Development, 1.0, 1.0, 1.0, player_composition)
            .expect("development may read player data");
    assert!(!borrowed.composition_redistributable());
    let mut lane_points = [Point::default(); 128];
    let lane = integrate(1.0, 0.05, &mut lane_points).expect("index-one profile");
    let mut thermal = [ThermalPoint {
        radius_m: 7.0,
        density_kg_m3: 11.0,
        temperature_k: 13.0,
    }; 128];
    let before = thermal;
    assert_eq!(
        ideal_gas_profile(
            BuildProfile::Release,
            lane,
            &lane_points,
            borrowed,
            &mut thermal
        ),
        Err(Error::NotRedistributable("player-composition"))
    );
    assert_eq!(thermal, before);
    let open = |species| Composition::new("test", "v1", true, species);
    assert_eq!(
        ideal_gas_polytrope(BuildProfile::Development, 0.0, 1.0, 1.0, open(&HYDROGEN)),
        Err(Error::BadIndex)
    );
    assert_eq!(
        ideal_gas_polytrope(BuildProfile::Development, 1.0, 1.0, 1.0, open(&BAD_CHARGE)),
        Err(Error::BadComposition)
    );
    assert_eq!(
        ideal_gas_polytrope(
            BuildProfile::Development,
            1.0,
            1.0,
            1.0,
            open(&NOT_NORMALIZED)
        ),
        Err(Error::BadComposition)
    );
    assert_eq!(
        ideal_gas_polytrope(BuildProfile::Development, 1.0, 0.0, 1.0, open(&HYDROGEN)),
        Err(Error::BadScale)
    );
}

fn synthetic_reaction_power(density: f64, specific_power: f64) -> ReactionPower {
    let provenance = Provenance::new("synthetic", "test");
    ReactionPower {
        mat: 1,
        mt: 102,
        cross_section_energy_range_ev: [1.0, 2.0],
        low_energy_tail: LowEnergyTail::ZeroBelowFirst,
        high_energy_tail: HighEnergyTail::ConstantAboveLast,
        relative_tail_bound: 0.0,
        reactants: [DEUTERIUM, TRITIUM],
        temperature_k: 1.0,
        density_kg_m3: density,
        sigma_v_m3_s: 0.0,
        relative_quadrature_error: 0.0,
        events_m3_s: 0.0,
        gross_specific_power_w_kg: specific_power,
        q_value: QValue {
            mev: if specific_power < 0.0 { -1.0 } else { 1.0 },
            prov: provenance,
        },
        rate_provenance: provenance,
        rate_redistributable: true,
        mass_redistributable: true,
        composition_dataset: "synthetic",
        composition_revision: "test",
        composition_redistributable: true,
    }
}

#[test]
fn gross_luminosity_integrates_shells_channels_and_mass_in_volume_coordinate() {
    let thermal = [
        ThermalPoint {
            radius_m: 0.0,
            density_kg_m3: 4.0,
            temperature_k: 3.0,
        },
        ThermalPoint {
            radius_m: 1.0,
            density_kg_m3: 2.0,
            temperature_k: 2.0,
        },
        ThermalPoint {
            radius_m: 2.0,
            density_kg_m3: 0.0,
            temperature_k: 0.0,
        },
    ];
    let powers = [
        ReactionPowerProfilePoint {
            radius_m: 0.0,
            channel_index: 0,
            power: Some(synthetic_reaction_power(4.0, 3.0)),
        },
        ReactionPowerProfilePoint {
            radius_m: 1.0,
            channel_index: 0,
            power: Some(synthetic_reaction_power(2.0, 3.0)),
        },
        ReactionPowerProfilePoint {
            radius_m: 2.0,
            channel_index: 0,
            power: None,
        },
        ReactionPowerProfilePoint {
            radius_m: 0.0,
            channel_index: 1,
            power: Some(synthetic_reaction_power(4.0, -1.0)),
        },
        ReactionPowerProfilePoint {
            radius_m: 1.0,
            channel_index: 1,
            power: Some(synthetic_reaction_power(2.0, -1.0)),
        },
        ReactionPowerProfilePoint {
            radius_m: 2.0,
            channel_index: 1,
            power: None,
        },
    ];
    let profile = ReactionPowerProfile {
        channels: 2,
        radial_points: 3,
        written: 6,
    };
    let mut cumulative = [LuminosityPoint::default(); 3];
    let mut by_channel = [ChannelLuminosity::EMPTY; 2];
    let integrated =
        integrate_gross_luminosity(&thermal, profile, &powers, &mut cumulative, &mut by_channel)
            .expect("consistent two-channel radial profile");
    let pi = core::f64::consts::PI;
    assert!(fabs(integrated.gross_luminosity_w / (80.0 * pi / 3.0) - 1.0) < 1e-14);
    assert!(fabs(integrated.mass_kg / (40.0 * pi / 3.0) - 1.0) < 1e-14);
    assert!(fabs(integrated.gross_specific_power_w_kg - 2.0) < 1e-14);
    assert!(fabs(by_channel[0].gross_luminosity_w / (40.0 * pi) - 1.0) < 1e-14);
    assert!(fabs(by_channel[1].gross_luminosity_w / (-40.0 * pi / 3.0) - 1.0) < 1e-14);
    assert!(
        fabs(
            integrated.gross_luminosity_w
                - by_channel[0].gross_luminosity_w
                - by_channel[1].gross_luminosity_w
        ) < 1e-13
    );
    assert_eq!(by_channel[0].channel_index, 0);
    assert_eq!(by_channel[0].mat, 1);
    assert_eq!(by_channel[0].mt, 102);
    assert_eq!(by_channel[0].mass_provenance.dataset, "synthetic");
    assert_eq!(by_channel[0].rate_provenance.dataset, "synthetic");
    assert_eq!(by_channel[0].composition_dataset, "synthetic");
    assert_eq!(cumulative[0].gross_luminosity_w, 0.0);
    assert!(fabs(cumulative[1].gross_luminosity_w / (8.0 * pi) - 1.0) < 1e-14);
    assert_eq!(
        cumulative[2].gross_luminosity_w,
        integrated.gross_luminosity_w
    );
    assert_eq!(cumulative[2].enclosed_mass_kg, integrated.mass_kg);

    let before_profile = cumulative;
    let before_channels = by_channel;
    assert_eq!(
        integrate_gross_luminosity(
            &thermal,
            profile,
            &powers,
            &mut cumulative[..2],
            &mut by_channel
        ),
        Err(Error::LuminosityOutputTooSmall { needed: 3 })
    );
    assert_eq!(cumulative, before_profile);
    assert_eq!(by_channel, before_channels);
    assert_eq!(
        integrate_gross_luminosity(
            &thermal,
            profile,
            &powers,
            &mut cumulative,
            &mut by_channel[..1]
        ),
        Err(Error::ChannelLuminosityOutputTooSmall { needed: 2 })
    );
    assert_eq!(cumulative, before_profile);
    assert_eq!(by_channel, before_channels);
    let mut short_channels = [ChannelLuminosity::EMPTY; 1];
    assert_eq!(
        integrate_gross_luminosity(
            &thermal,
            profile,
            &powers,
            &mut cumulative,
            &mut short_channels
        ),
        Err(Error::ChannelLuminosityOutputTooSmall { needed: 2 })
    );
    assert_eq!(cumulative, before_profile);
    assert_eq!(short_channels, [ChannelLuminosity::EMPTY; 1]);
    let mut malformed = powers;
    malformed[4].channel_index = 0;
    assert_eq!(
        integrate_gross_luminosity(
            &thermal,
            profile,
            &malformed,
            &mut cumulative,
            &mut by_channel
        ),
        Err(Error::BadReactionPowerProfile)
    );
    assert_eq!(cumulative, before_profile);
    assert_eq!(by_channel, before_channels);
}

#[test]
fn uniform_density_sphere_matches_its_closed_form() {
    let mut profile = [Point::default(); 32];
    let solution = integrate(0.0, 0.1, &mut profile).expect("finite uniform sphere");
    let exact = sqrt(6.0);
    assert!(fabs(solution.surface_xi - exact) < 1e-15);
    assert!(fabs(solution.mass_parameter - 2.0 * exact) < 1e-15);
    assert_eq!(profile[solution.points - 1].theta, 0.0);
    assert!(profile[solution.points - 2].theta > 0.0);
}

#[test]
fn index_one_matches_the_sine_over_radius_solution() {
    // For n = 1, θ = sin(ξ)/ξ, ξ₁ = π, and −ξ₁² θ'(ξ₁) = π.
    let mut profile = [Point::default(); 2_000];
    let solution = integrate(1.0, 0.002, &mut profile).expect("index-one polytrope");
    let pi = core::f64::consts::PI;
    assert!(
        fabs(solution.surface_xi - pi) < 2e-9,
        "ξ₁ = {}",
        solution.surface_xi
    );
    assert!(
        fabs(solution.mass_parameter - pi) < 2e-7,
        "ω = {}",
        solution.mass_parameter
    );
    assert_eq!(profile[solution.points - 1].theta, 0.0);
    assert!(profile[solution.points - 2].theta > 0.0);
    assert!(profile[solution.points - 1].derivative < 0.0);
}

#[test]
fn index_one_dimensional_scales_match_the_closed_forms_and_keep_g_provenance() {
    let mut profile = [Point::default(); 2_000];
    let lane_emden = integrate(1.0, 0.002, &mut profile).expect("index-one polytrope");
    let mut physical = [DimensionalPoint::default(); 2_000];
    let k = 1.0e7;
    let rho_c = 1.0e5;
    let dimensional = dimensionalize(lane_emden, &profile, k, rho_c, &mut physical)
        .expect("explicit EOS and central density");
    let pi = core::f64::consts::PI;
    let a = sqrt(k / (2.0 * pi * G.value()));
    let want_mass = 4.0 * pi * pi * a * a * a * rho_c;

    assert!(fabs(dimensional.length_scale_m / a - 1.0) < 1e-15);
    assert!(fabs(dimensional.surface_radius_m / (pi * a) - 1.0) < 2e-9);
    assert!(fabs(dimensional.mass_kg / want_mass - 1.0) < 2e-7);
    assert_eq!(dimensional.gravity, G);
    assert_eq!(dimensional.gravity.dataset(), "codata-2022");
    assert_eq!(physical[0].radius_m, 0.0);
    assert_eq!(physical[0].density_kg_m3, rho_c);
    assert_eq!(physical[lane_emden.points - 1].density_kg_m3, 0.0);
    assert_eq!(dimensional.points, lane_emden.points);
}

#[test]
fn dimensional_scaling_refuses_bad_inputs_and_leaves_output_untouched() {
    let mut profile = [Point::default(); 128];
    let lane_emden = integrate(1.0, 0.05, &mut profile).expect("index-one polytrope");
    let lane_profile = profile;
    let mut physical = [DimensionalPoint {
        radius_m: 7.0,
        density_kg_m3: 11.0,
    }; 128];
    let sentinel = physical;
    let n_zero = integrate(0.0, 0.05, &mut profile).expect("uniform sphere");
    assert_eq!(
        dimensionalize(n_zero, &profile, 1.0, 1.0, &mut physical),
        Err(Error::BadIndex)
    );
    assert_eq!(
        dimensionalize(lane_emden, &lane_profile, 0.0, 1.0, &mut physical),
        Err(Error::BadScale)
    );
    assert_eq!(
        dimensionalize(lane_emden, &lane_profile, 1.0, f64::NAN, &mut physical),
        Err(Error::BadScale)
    );
    assert_eq!(
        dimensionalize(
            lane_emden,
            &lane_profile[..lane_emden.points - 1],
            1.0,
            1.0,
            &mut physical
        ),
        Err(Error::ProfileTooShort {
            needed: lane_emden.points
        })
    );
    assert_eq!(
        dimensionalize(
            lane_emden,
            &lane_profile,
            1.0,
            1.0,
            &mut physical[..lane_emden.points - 1]
        ),
        Err(Error::DimensionalOutputTooSmall {
            needed: lane_emden.points
        })
    );
    let mut malformed = lane_profile;
    malformed[1].theta = -0.1;
    assert_eq!(
        dimensionalize(lane_emden, &malformed, 1.0, 1.0, &mut physical),
        Err(Error::BadProfile)
    );
    let mut inconsistent_solution = lane_emden;
    inconsistent_solution.mass_parameter *= 2.0;
    assert_eq!(
        dimensionalize(
            inconsistent_solution,
            &lane_profile,
            1.0,
            1.0,
            &mut physical
        ),
        Err(Error::BadProfile)
    );
    assert_eq!(
        dimensionalize(lane_emden, &lane_profile, f64::MAX, 1.0, &mut physical),
        Err(Error::NonFinite)
    );
    assert_eq!(physical, sentinel);
}

#[test]
fn refining_the_step_converges_to_the_closed_form_surface() {
    let mut coarse_profile = [Point::default(); 400];
    let mut fine_profile = [Point::default(); 800];
    let coarse = integrate(1.0, 0.02, &mut coarse_profile).expect("coarse profile");
    let fine = integrate(1.0, 0.01, &mut fine_profile).expect("fine profile");
    let pi = core::f64::consts::PI;
    let coarse_error = fabs(coarse.surface_xi - pi);
    let fine_error = fabs(fine.surface_xi - pi);
    assert!(
        fine_error < coarse_error / 8.0,
        "{coarse_error:e} → {fine_error:e}"
    );
}

#[test]
fn invalid_indices_steps_and_output_bounds_are_refused() {
    let mut profile = [Point::default(); 8];
    assert_eq!(integrate(-0.1, 0.01, &mut profile), Err(Error::BadIndex));
    assert_eq!(integrate(5.0, 0.01, &mut profile), Err(Error::BadIndex));
    assert_eq!(integrate(1.0, 0.0, &mut profile), Err(Error::BadStep));
    assert_eq!(integrate(1.0, 0.2, &mut profile), Err(Error::BadStep));
    assert_eq!(integrate(1.0, 0.01, &mut []), Err(Error::OutputTooSmall));
    assert!(matches!(
        integrate(1.0, 0.01, &mut profile),
        Err(Error::OutputFull { .. })
    ));
}
