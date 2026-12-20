//! The dimensionless structure of a polytropic star: Lane–Emden's equation, solved from its centre to its surface.
//!
//! This is an early structural rung toward B7, not a calibrated solar model. It assumes Newtonian self-gravity,
//! spherical hydrostatic equilibrium, and a polytropic equation of state `P = K ρ^(1 + 1/n)`. The caller supplies
//! the index and may either provide `K` and central density directly or derive `K` from an explicit composition and
//! central state using the ideal-gas helper below. It does **not** provide those inputs, opacity, an evaluated stellar
//! energy-generation law or network, radiative transport, or neutrino flux. A spherical integral of sourced local
//! gross power is available, but it is not an emergent surface luminosity or a calibrated solar model.
//!
//! The equation is
//!
//! ```text
//! θ'' + (2/ξ) θ' + θⁿ = 0,   θ(0) = 1,   θ'(0) = 0.
//! ```
//!
//! The caller supplies the index, the fixed integration step, and the output buffer. No allocation, hidden calibration,
//! table, or host math is involved. The centre is initialized with the regular series through `ξ⁶`; RK4 advances the
//! profile, and a cubic Hermite interpolant locates the first zero of `θ`. The reported dimensionless mass is
//! `−ξ₁² θ'(ξ₁)`. The domain is `0 ≤ n < 5`, where this model has a finite first zero.
//!
//! `n = 0` and `n = 1` have analytic solutions and are used as independent gates. The `n = 1` dimensional scale also
//! has a closed form and gates [`dimensionalize`]. That conversion accepts an explicit EOS constant and central
//! density, uses the measured CODATA `G`, and records that provenance; it does not choose or calibrate either input.

use core::f64::consts::PI;

use helicity_dmath::{fabs, is_finite, pow, sqrt};
use helicity_state::{Nuclide, Reaction};
use helicity_units::{Measured, ATOMIC_MASS_UNIT, ELEMENTARY_CHARGE, G, K_B};

use crate::nuclear::rate::{
    reduced_mass, thermal_average, CrossSectionSource, HighEnergyTail, LowEnergyTail, RateError,
    MAX_REDUCED_ENERGY, NODE_TOLERANCE,
};
use crate::nuclear::{
    admits, q_value_from, BuildProfile, Licenced, MassError, NuclideSource, Provenance, QValue,
};

/// One point on the dimensionless Lane–Emden profile.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Dimensionless radius `ξ`.
    pub xi: f64,
    /// Dimensionless density function `θ(ξ)`.
    pub theta: f64,
    /// `dθ/dξ`.
    pub derivative: f64,
}

/// The first surface crossing and the dimensionless mass enclosed there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solution {
    /// The polytropic index used for the solve.
    pub index: f64,
    /// The fixed integration step used for the solve.
    pub step: f64,
    /// The first zero of `θ`, `ξ₁`.
    pub surface_xi: f64,
    /// The dimensionless mass `−ξ₁² θ'(ξ₁)`.
    pub mass_parameter: f64,
    /// Number of entries written to the caller's buffer, including centre and surface.
    pub points: usize,
}

/// One dimensioned sample of a Lane–Emden profile in SI units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DimensionalPoint {
    /// Physical radius in metres.
    pub radius_m: f64,
    /// Mass density in kilograms per cubic metre.
    pub density_kg_m3: f64,
}

/// The dimensional scales implied by an explicit polytropic equation of state and central density.
///
/// This is conditional on the caller's `K` and `ρ_c`; it is not a stellar calibration. `gravity` is the measured
/// CODATA input used for the conversion, including its uncertainty and provenance. The output uses the central
/// value; uncertainty is not propagated into `mass_kg` or `surface_radius_m`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DimensionalSolution {
    /// The polytropic index used for the solve.
    pub index: f64,
    /// The caller-supplied polytropic constant in SI units for `P = K ρ^(1 + 1/n)`.
    pub polytropic_constant_si: f64,
    /// The caller-supplied central density in kg m⁻³.
    pub central_density_kg_m3: f64,
    /// The measured gravitational constant used, including uncertainty and provenance.
    pub gravity: Measured,
    /// The Lane–Emden length scale `a` in metres.
    pub length_scale_m: f64,
    /// The surface radius `a ξ₁` in metres.
    pub surface_radius_m: f64,
    /// The total mass `4π a³ ρ_c ω_n` in kilograms.
    pub mass_kg: f64,
    /// Number of entries written to the caller's physical-profile buffer.
    pub points: usize,
}

/// One physical radius, density, and temperature sample for a fully ionized ideal-gas polytrope.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThermalPoint {
    /// Physical radius in metres.
    pub radius_m: f64,
    /// Mass density in kg m⁻³.
    pub density_kg_m3: f64,
    /// Ideal-gas temperature in kelvins, `T_c θ` under the constant-μ assumptions.
    pub temperature_k: f64,
}

/// A dimensioned ideal-gas polytrope, with both structural and EOS provenance retained.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IdealGasProfile {
    /// The dimensioned radius and mass scales, with CODATA `G` provenance.
    pub dimensional: DimensionalSolution,
    /// The EOS and composition inputs used, with their source metadata.
    pub eos: IdealGasPolytrope,
    /// Number of thermal-profile samples written.
    pub points: usize,
}

/// A balanced two-body reaction tied to one evaluated cross-section section.
///
/// A source adapter must provide a semantic `(MAT, MT) → Reaction` mapping; the gross-power kernel compares that
/// source-provided mapping to this channel and refuses a missing or mismatched one. ENDF numeric cards alone do not
/// infer the full network reaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReactionChannel<'a> {
    reaction: Reaction<'a>,
    mat: i32,
    mt: i32,
}

impl<'a> ReactionChannel<'a> {
    /// Bind a balanced reaction to its ENDF `MAT` and `MT` identifiers.
    pub const fn new(reaction: Reaction<'a>, mat: i32, mt: i32) -> Self {
        Self { reaction, mat, mt }
    }
}

/// A reaction channel together with its independent, explicitly sourced inputs.
///
/// `MAT`/`MT` compatibility with the reaction remains a caller assertion; this struct keeps the mapping and all
/// three data inputs together so a radial calculation cannot accidentally reuse one channel's values for another.
pub struct SourcedReactionChannel<'reaction, 'source> {
    channel: ReactionChannel<'reaction>,
    mass_source: &'source dyn NuclideSource,
    cross_section_source: &'source dyn CrossSectionSource,
    composition: Composition<'source>,
}

impl<'reaction, 'source> SourcedReactionChannel<'reaction, 'source> {
    /// Bind a channel to the mass, cross-section, and composition sources used to evaluate it.
    pub const fn new(
        channel: ReactionChannel<'reaction>,
        mass_source: &'source dyn NuclideSource,
        cross_section_source: &'source dyn CrossSectionSource,
        composition: Composition<'source>,
    ) -> Self {
        Self {
            channel,
            mass_source,
            cross_section_source,
            composition,
        }
    }
}

/// One radial sample for one sourced channel. `power` is `None` only at the exact zero-density surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReactionPowerProfilePoint {
    /// Radius in metres from the supplied thermal profile.
    pub radius_m: f64,
    /// Index of the channel in the caller's channel slice.
    pub channel_index: usize,
    /// Gross local result; the exact surface has no Maxwellian rate evaluation and is represented by `None`.
    pub power: Option<ReactionPower>,
}

/// Summary of a flattened channel-major radial gross-power profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReactionPowerProfile {
    /// Number of distinct sourced channels.
    pub channels: usize,
    /// Number of radial states per channel, including the exact surface.
    pub radial_points: usize,
    /// Number of entries written, equal to `channels * radial_points`.
    pub written: usize,
}

/// One cumulative spherical integral of the gross source terms at a sampled radius.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LuminosityPoint {
    /// Radius in metres.
    pub radius_m: f64,
    /// Enclosed mass in kilograms, integrated from the supplied density profile.
    pub enclosed_mass_kg: f64,
    /// Enclosed gross power in watts, summed over the supplied reaction channels.
    pub gross_luminosity_w: f64,
}

/// Volume-integrated gross energy generation over a supplied stellar profile.
///
/// This is an integral of local gross release, not deposited heating or a calibrated stellar luminosity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrossLuminosity {
    /// Gross luminosity integrated to the model surface, in watts.
    pub gross_luminosity_w: f64,
    /// Total mass integrated from the supplied density profile, in kilograms.
    pub mass_kg: f64,
    /// Gross luminosity divided by integrated mass, in W kg⁻¹.
    pub gross_specific_power_w_kg: f64,
    /// Number of reaction channels integrated.
    pub channels: usize,
    /// Number of radial samples, including centre and surface.
    pub radial_points: usize,
}

/// One surface-integrated channel result with the input identity and provenance preserved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelLuminosity {
    /// Position of this channel in the supplied channel-major profile.
    pub channel_index: usize,
    /// ENDF material and reaction identifiers associated with the sourced channel.
    pub mat: i32,
    /// ENDF reaction identifier.
    pub mt: i32,
    /// Reactants whose locally evaluated gross power was integrated.
    pub reactants: [Nuclide; 2],
    /// Cross-section energy range used for the channel, in eV.
    pub cross_section_energy_range_ev: [f64; 2],
    /// Source-declared low-energy extension.
    pub low_energy_tail: LowEnergyTail,
    /// Source-declared high-energy extension.
    pub high_energy_tail: HighEnergyTail,
    /// Gross luminosity integrated for this channel, in watts.
    pub gross_luminosity_w: f64,
    /// Mass-table provenance for the channel Q-value.
    pub mass_provenance: Provenance,
    /// Whether the mass source permits redistribution.
    pub mass_redistributable: bool,
    /// Cross-section/rate source provenance.
    pub rate_provenance: Provenance,
    /// Whether the rate source permits redistribution.
    pub rate_redistributable: bool,
    /// Composition source name and revision used by the channel.
    pub composition_dataset: &'static str,
    /// Composition revision.
    pub composition_revision: &'static str,
    /// Whether the composition terms permit redistribution.
    pub composition_redistributable: bool,
}

impl ChannelLuminosity {
    /// Empty value useful for initializing caller-owned output buffers.
    pub const EMPTY: Self = Self {
        channel_index: 0,
        mat: 0,
        mt: 0,
        reactants: [Nuclide::NEUTRON; 2],
        cross_section_energy_range_ev: [0.0; 2],
        low_energy_tail: LowEnergyTail::RequiresModel,
        high_energy_tail: HighEnergyTail::RequiresModel,
        gross_luminosity_w: 0.0,
        mass_provenance: Provenance::new("", ""),
        mass_redistributable: false,
        rate_provenance: Provenance::new("", ""),
        rate_redistributable: false,
        composition_dataset: "",
        composition_revision: "",
        composition_redistributable: false,
    };
}

/// Gross rate of nuclear energy release for one two-body channel at one local stellar state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReactionPower {
    /// `MAT` section used for the thermal average.
    pub mat: i32,
    /// `MT` section used for the thermal average.
    pub mt: i32,
    /// First and last cross-section energies used to establish the range assumptions, in eV.
    pub cross_section_energy_range_ev: [f64; 2],
    /// Source-declared behavior below the first tabulated point.
    pub low_energy_tail: LowEnergyTail,
    /// Source-declared behavior above the last tabulated point.
    pub high_energy_tail: HighEnergyTail,
    /// Relative upper bound for the omitted tail beyond `40 kT`, under the declared high-energy extension.
    pub relative_tail_bound: f64,
    /// The two reactant nuclides in the cross-section reaction.
    pub reactants: [Nuclide; 2],
    /// Local temperature supplied to the rate integral, in kelvins.
    pub temperature_k: f64,
    /// Local mass density supplied to the rate law, in kg m⁻³.
    pub density_kg_m3: f64,
    /// Maxwellian average `⟨σv⟩` in m³ s⁻¹.
    pub sigma_v_m3_s: f64,
    /// Relative change between the final two quadrature refinements.
    pub relative_quadrature_error: f64,
    /// Reaction events per cubic metre per second, including the identical-particle factor.
    pub events_m3_s: f64,
    /// Gross energy release per mass in W kg⁻¹. Negative Q is an energy sink; no escape or deposition correction
    /// is applied.
    pub gross_specific_power_w_kg: f64,
    /// Q-value and mass-source provenance.
    pub q_value: QValue,
    /// Cross-section source provenance and redistribution status.
    pub rate_provenance: Provenance,
    /// Whether the cross-section source terms permit redistribution.
    pub rate_redistributable: bool,
    /// Whether the mass source terms permit redistribution.
    pub mass_redistributable: bool,
    /// Composition source name, revision, and redistribution status used for reactant number densities.
    pub composition_dataset: &'static str,
    /// Composition source revision.
    pub composition_revision: &'static str,
    /// Whether the composition terms permit redistribution.
    pub composition_redistributable: bool,
}

/// A species' mass fraction in a caller-supplied fully ionized composition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeciesFraction {
    /// Integer mass number `A`; the plasma approximation uses mass `A·m_u`.
    pub mass_number: u8,
    /// Proton number `Z`, with `0 ≤ Z ≤ A`.
    pub proton_number: u8,
    /// Mass fraction `X_i`, nonnegative; all entries must sum to one.
    pub mass_fraction: f64,
}

/// Composition data and its provenance/licence claim. No default mixture is shipped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Composition<'a> {
    dataset: &'static str,
    revision: &'static str,
    redistributable: bool,
    species: &'a [SpeciesFraction],
}

impl<'a> Composition<'a> {
    /// Wrap caller-owned fractions with the source and redistribution status that came with them.
    pub const fn new(
        dataset: &'static str,
        revision: &'static str,
        redistributable: bool,
        species: &'a [SpeciesFraction],
    ) -> Self {
        Self {
            dataset,
            revision,
            redistributable,
            species,
        }
    }
}

impl Licenced for Composition<'_> {
    fn redistributable(&self) -> bool {
        self.redistributable
    }
}

/// The fully ionized ideal-gas EOS implied by an explicit composition and central state.
///
/// Uses the transparent plasma approximation `m_i ≈ A_i·m_u`, so
/// `μ⁻¹ = Σ X_i(1 + Z_i)/A_i`. It assumes constant ionization and mean molecular weight, ideal-gas pressure only,
/// and no radiation pressure, degeneracy, or Coulomb corrections. This is an EOS input, not a stellar calibration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IdealGasPolytrope {
    index: f64,
    central_temperature_k: f64,
    central_density_kg_m3: f64,
    mean_molecular_weight: f64,
    polytropic_constant_si: f64,
    composition_dataset: &'static str,
    composition_revision: &'static str,
    composition_redistributable: bool,
    atomic_mass_unit: Measured,
}

impl IdealGasPolytrope {
    /// Polytropic index `n` in `P = Kρ^(1 + 1/n)`.
    pub const fn index(&self) -> f64 {
        self.index
    }

    /// Caller-supplied central temperature in kelvins.
    pub const fn central_temperature_k(&self) -> f64 {
        self.central_temperature_k
    }

    /// Caller-supplied central density in kg m⁻³.
    pub const fn central_density_kg_m3(&self) -> f64 {
        self.central_density_kg_m3
    }

    /// Fully ionized mean molecular weight in atomic mass units per free particle.
    pub const fn mean_molecular_weight(&self) -> f64 {
        self.mean_molecular_weight
    }

    /// Derived SI polytropic constant in `P = Kρ^(1 + 1/n)`.
    pub const fn polytropic_constant_si(&self) -> f64 {
        self.polytropic_constant_si
    }

    /// Composition source name.
    pub const fn composition_dataset(&self) -> &'static str {
        self.composition_dataset
    }

    /// Composition source revision.
    pub const fn composition_revision(&self) -> &'static str {
        self.composition_revision
    }

    /// Whether the composition source's terms permit redistribution.
    pub const fn composition_redistributable(&self) -> bool {
        self.composition_redistributable
    }

    /// Atomic mass unit used, including uncertainty and provenance; the EOS uses its central value.
    pub const fn atomic_mass_unit(&self) -> Measured {
        self.atomic_mass_unit
    }
}

impl Licenced for IdealGasPolytrope {
    fn redistributable(&self) -> bool {
        self.composition_redistributable
    }
}

/// Why a Lane–Emden integration or dimensional conversion was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// The Lane–Emden index must be finite and satisfy `0 ≤ n < 5`; dimensional scaling additionally requires `n > 0`.
    BadIndex,
    /// The fixed step must be finite and satisfy `0 < step ≤ 0.1`.
    BadStep,
    /// The output buffer needs at least three entries for centre, profile, and surface.
    OutputTooSmall,
    /// The output buffer filled before the first surface crossing. `written` is the number of
    /// valid points already in it.
    OutputFull {
        /// Number of valid points written before the refusal.
        written: usize,
    },
    /// The integration or dimensional conversion produced a non-finite state.
    NonFinite,
    /// A temperature, density, or polytropic constant is not positive and finite.
    BadScale,
    /// Composition fractions, mass numbers, or charges do not define a normalized physical mixture.
    BadComposition,
    /// A non-redistributable source was requested by a release build.
    NotRedistributable(&'static str),
    /// A radial reaction-power profile was requested without any channels.
    NoChannels,
    /// The channel count times radial-point count overflowed the output-index range.
    ProfileSizeOverflow,
    /// A reaction-power output buffer cannot hold every channel at every radial point.
    ReactionPowerOutputTooSmall {
        /// Number of entries required.
        needed: usize,
    },
    /// A reaction does not describe a two-ion channel compatible with this energy-rate kernel.
    BadReaction,
    /// A cross-section section contains a negative cross-section or energy, which is outside its physical domain.
    BadCrossSection,
    /// The section has no source-provided mapping from its MAT/MT identity to a balanced reaction.
    MissingChannelMapping {
        /// ENDF material identifier requested.
        mat: i32,
        /// ENDF reaction identifier requested.
        mt: i32,
    },
    /// The source's semantic reaction mapping does not match the reaction supplied for this channel.
    ChannelMappingMismatch {
        /// ENDF material identifier requested.
        mat: i32,
        /// ENDF reaction identifier requested.
        mt: i32,
    },
    /// The source does not assert that cross-section values vanish below the first tabulated energy.
    UnsupportedLowEnergyTail {
        /// ENDF material identifier requested.
        mat: i32,
        /// ENDF reaction identifier requested.
        mt: i32,
    },
    /// The source does not assert the supported constant extension above its final tabulated energy.
    UnsupportedHighEnergyTail {
        /// ENDF material identifier requested.
        mat: i32,
        /// ENDF reaction identifier requested.
        mt: i32,
    },
    /// The source table ends before the quadrature's required upper energy, so the kernel will not hold its tail
    /// constant.
    CrossSectionCoverage {
        /// ENDF material identifier requested.
        mat: i32,
        /// ENDF reaction identifier requested.
        mt: i32,
        /// Required upper energy in eV.
        required_ev: f64,
        /// Last tabulated energy in eV.
        available_ev: f64,
    },
    /// A reactant isotope has no positive mass fraction in the supplied composition.
    MissingReactant(Nuclide),
    /// The mass source refused the balanced reaction's Q-value.
    NuclearMass(MassError),
    /// The cross-section source or Maxwellian rate integral refused the channel.
    NuclearRate(RateError),
    /// The dimensionless solution or profile is inconsistent or outside its physical domain.
    BadProfile,
    /// The dimensionless profile does not contain all `solution.points` samples.
    ProfileTooShort {
        /// Number of samples required from the dimensionless profile.
        needed: usize,
    },
    /// The physical-profile buffer cannot hold every sample in the dimensionless solution.
    DimensionalOutputTooSmall {
        /// Number of output entries required.
        needed: usize,
    },
    /// The thermal-profile buffer cannot hold every sample in the dimensionless solution.
    ThermalOutputTooSmall {
        /// Number of output entries required.
        needed: usize,
    },
    /// A supplied channel-major reaction-power profile is malformed or inconsistent with the radial samples.
    BadReactionPowerProfile,
    /// The cumulative luminosity output cannot hold every radial sample.
    LuminosityOutputTooSmall {
        /// Number of output entries required.
        needed: usize,
    },
    /// The per-channel luminosity output cannot hold one result per reaction channel.
    ChannelLuminosityOutputTooSmall {
        /// Number of output entries required.
        needed: usize,
    },
}

/// Integrate a polytrope from its centre to the first surface crossing.
///
/// `out` is caller-owned and receives the centre, profile samples at multiples of `step`, and the interpolated
/// surface. The surface is always the last point on success and has `theta == 0.0`. A full buffer is a refusal,
/// never a truncated profile presented as complete.
///
/// # Errors
///
/// [`Error::BadIndex`], [`Error::BadStep`], [`Error::OutputTooSmall`], [`Error::OutputFull`], or
/// [`Error::NonFinite`] when the corresponding input or numerical condition occurs.
pub fn integrate(index: f64, step: f64, out: &mut [Point]) -> Result<Solution, Error> {
    if !is_finite(index) || !(0.0..5.0).contains(&index) {
        return Err(Error::BadIndex);
    }
    if !is_finite(step) || step <= 0.0 || step > 0.1 {
        return Err(Error::BadStep);
    }
    if out.len() < 3 {
        return Err(Error::OutputTooSmall);
    }

    out[0] = Point {
        xi: 0.0,
        theta: 1.0,
        derivative: 0.0,
    };

    if index == 0.0 {
        return uniform_sphere(step, out);
    }

    let h2 = step * step;
    let h3 = h2 * step;
    let h4 = h2 * h2;
    let h5 = h4 * step;
    let h6 = h3 * h3;
    let correction = index * (8.0 * index - 5.0);
    let mut current = Point {
        xi: step,
        theta: 1.0 - h2 / 6.0 + index * h4 / 120.0 - correction * h6 / 15_120.0,
        derivative: -step / 3.0 + index * h3 / 30.0 - correction * h5 / 2_520.0,
    };
    if !is_finite(current.theta) || !is_finite(current.derivative) {
        return Err(Error::NonFinite);
    }
    out[1] = current;
    let mut written = 2;

    loop {
        if written >= out.len() {
            return Err(Error::OutputFull { written });
        }
        let next = rk4(index, current, step);
        if !is_finite(next.theta) || !is_finite(next.derivative) {
            return Err(Error::NonFinite);
        }
        if next.theta <= 0.0 {
            let (xi, derivative) = surface(current, next);
            if !is_finite(xi) || !is_finite(derivative) || derivative >= 0.0 {
                return Err(Error::NonFinite);
            }
            out[written] = Point {
                xi,
                theta: 0.0,
                derivative,
            };
            return Ok(Solution {
                index,
                step,
                surface_xi: xi,
                mass_parameter: -xi * xi * derivative,
                points: written + 1,
            });
        }
        current = next;
        out[written] = current;
        written += 1;
    }
}

/// Derive a fully ionized, ideal-gas polytropic EOS from caller-sourced composition and a central state.
///
/// For species mass fractions `X_i`, integer mass numbers `A_i`, and proton numbers `Z_i`, the electron-plus-ion
/// particle count gives `μ⁻¹ = Σ X_i(1 + Z_i)/A_i`, using the stated approximation `m_i ≈ A_i m_u`. Equating
/// ideal-gas pressure `P = ρ k_B T/(μm_u)` to `P = Kρ^(1 + 1/n)` at the centre gives
/// `K = k_B T_c / (μm_u ρ_c^(1/n))`. The composition's dataset, revision, and redistribution claim are mandatory;
/// Release refuses a gated source before examining its fractions. No abundance dataset or default composition ships.
///
/// This is a fully ionized, non-degenerate ideal gas with constant `μ`; it omits radiation pressure, Coulomb terms,
/// and mass defects. Under these assumptions its temperature profile would be `T = T_c θ`, but this function only
/// derives and returns the EOS constant. It does not calibrate `T_c`, `ρ_c`, or the composition.
///
/// # Errors
///
/// [`Error::NotRedistributable`] for a gated Release input, [`Error::BadIndex`] outside `0 < n < 5`,
/// [`Error::BadScale`] for invalid central temperature or density, [`Error::BadComposition`] for invalid fractions,
/// charges, or provenance, and [`Error::NonFinite`] when a derived quantity is not representable.
pub fn ideal_gas_polytrope(
    profile: BuildProfile,
    index: f64,
    central_temperature_k: f64,
    central_density_kg_m3: f64,
    composition: Composition<'_>,
) -> Result<IdealGasPolytrope, Error> {
    if !admits(profile, &composition) {
        return Err(Error::NotRedistributable(composition.dataset));
    }
    if !is_finite(index) || index <= 0.0 || index >= 5.0 {
        return Err(Error::BadIndex);
    }
    if !is_finite(central_temperature_k)
        || central_temperature_k <= 0.0
        || !is_finite(central_density_kg_m3)
        || central_density_kg_m3 <= 0.0
    {
        return Err(Error::BadScale);
    }
    let mean_molecular_weight = composition_mean_molecular_weight(&composition)?;
    let density_power = pow(central_density_kg_m3, 1.0 / index);
    if !is_finite(mean_molecular_weight) || !is_finite(density_power) || density_power <= 0.0 {
        return Err(Error::NonFinite);
    }
    let polytropic_constant_si = K_B * central_temperature_k
        / (mean_molecular_weight * ATOMIC_MASS_UNIT.value() * density_power);
    if !is_finite(polytropic_constant_si) || polytropic_constant_si <= 0.0 {
        return Err(Error::NonFinite);
    }

    Ok(IdealGasPolytrope {
        index,
        central_temperature_k,
        central_density_kg_m3,
        mean_molecular_weight,
        polytropic_constant_si,
        composition_dataset: composition.dataset,
        composition_revision: composition.revision,
        composition_redistributable: composition.redistributable,
        atomic_mass_unit: ATOMIC_MASS_UNIT,
    })
}

/// Validate source-tagged composition and derive its fully ionized mean molecular weight.
fn composition_mean_molecular_weight(composition: &Composition<'_>) -> Result<f64, Error> {
    if composition.dataset.is_empty()
        || composition.revision.is_empty()
        || composition.species.is_empty()
    {
        return Err(Error::BadComposition);
    }
    let mut fraction_sum = 0.0;
    let mut particles_per_baryon = 0.0;
    for species in composition.species {
        if species.mass_number == 0
            || species.proton_number > species.mass_number
            || !is_finite(species.mass_fraction)
            || species.mass_fraction < 0.0
        {
            return Err(Error::BadComposition);
        }
        fraction_sum += species.mass_fraction;
        particles_per_baryon += species.mass_fraction * (1.0 + species.proton_number as f64)
            / species.mass_number as f64;
    }
    if !is_finite(fraction_sum)
        || !is_finite(particles_per_baryon)
        || fabs(fraction_sum - 1.0) > 1e-12
        || particles_per_baryon <= 0.0
    {
        return Err(Error::BadComposition);
    }
    let mean_molecular_weight = 1.0 / particles_per_baryon;
    if !is_finite(mean_molecular_weight) || mean_molecular_weight <= 0.0 {
        return Err(Error::NonFinite);
    }
    Ok(mean_molecular_weight)
}

/// Dimensionalise a solved Lane–Emden profile with explicit `K` and central density.
///
/// For `P = K ρ^(1 + 1/n)`, `0 < n < 5`, and `ρ_c > 0`, the length scale is
/// `a² = (n + 1) K ρ_c^((1 - n)/n) / (4πG)`. This returns `R = a ξ₁`,
/// `M = 4π a³ ρ_c ω_n`, and converts each supplied sample using `r = a ξ` and `ρ = ρ_c θⁿ`.
/// `K` is in SI units appropriate to the stated index, `ρ_c` is in kg m⁻³, and the measured `G` comes from
/// `helicity-units`' CODATA 2022 record. No equation-of-state parameter is fitted or inferred.
///
/// `dimensionless` must be the complete profile returned by [`integrate`] for `solution`; `out` is caller-owned.
/// Validation is completed before any output entry is written, so a refusal leaves `out` unchanged.
/// The incompressible `n = 0` sphere remains available from [`integrate`] but cannot use this polytropic scaling.
///
/// # Errors
///
/// [`Error::BadIndex`] for `n` outside `(0, 5)`, [`Error::BadScale`] for non-positive or non-finite `K` or `ρ_c`,
/// [`Error::BadProfile`] for an invalid solution/profile, the corresponding short-buffer errors, or
/// [`Error::NonFinite`] if a derived dimensional quantity overflows or is otherwise non-finite.
pub fn dimensionalize(
    solution: Solution,
    dimensionless: &[Point],
    polytropic_constant_si: f64,
    central_density_kg_m3: f64,
    out: &mut [DimensionalPoint],
) -> Result<DimensionalSolution, Error> {
    let dimensional = dimensional_scales(
        solution,
        dimensionless,
        polytropic_constant_si,
        central_density_kg_m3,
    )?;
    if out.len() < solution.points {
        return Err(Error::DimensionalOutputTooSmall {
            needed: solution.points,
        });
    }
    for (source, target) in dimensionless[..solution.points].iter().zip(out.iter_mut()) {
        target.radius_m = dimensional.length_scale_m * source.xi;
        target.density_kg_m3 = if source.theta == 0.0 {
            0.0
        } else {
            central_density_kg_m3 * pow(source.theta, solution.index)
        };
    }
    Ok(dimensional)
}

/// Build a radius-density-temperature profile from a dimensionless solution and a sourced ideal-gas EOS.
///
/// For constant mean molecular weight, equating the ideal-gas EOS to the polytrope gives `T/T_c = θ` throughout
/// the Lane–Emden profile. Radius and density use the same scales as [`dimensionalize`]. The source gate is checked
/// again here, so a development-created EOS cannot be carried into a Release calculation when its composition was
/// player-supplied. All validation, including output capacity, completes before any `out` entry is written.
///
/// # Errors
///
/// [`Error::NotRedistributable`] for a gated Release EOS, [`Error::BadIndex`] for an index outside `(0, 5)`,
/// [`Error::BadProfile`] if the EOS index does not match the dimensionless solution, the EOS contains invalid
/// composition metadata, scale/profile errors from [`dimensionalize`], or [`Error::ThermalOutputTooSmall`].
pub fn ideal_gas_profile(
    profile: BuildProfile,
    solution: Solution,
    dimensionless: &[Point],
    eos: IdealGasPolytrope,
    out: &mut [ThermalPoint],
) -> Result<IdealGasProfile, Error> {
    if !admits(profile, &eos) {
        return Err(Error::NotRedistributable(eos.composition_dataset()));
    }
    if !is_finite(eos.index()) || eos.index() <= 0.0 || eos.index() >= 5.0 {
        return Err(Error::BadIndex);
    }
    if eos.index() != solution.index {
        return Err(Error::BadProfile);
    }
    if !is_finite(eos.central_temperature_k()) || eos.central_temperature_k() <= 0.0 {
        return Err(Error::BadScale);
    }
    if !is_finite(eos.mean_molecular_weight())
        || eos.mean_molecular_weight() <= 0.0
        || eos.composition_dataset().is_empty()
        || eos.composition_revision().is_empty()
    {
        return Err(Error::BadComposition);
    }
    let dimensional = dimensional_scales(
        solution,
        dimensionless,
        eos.polytropic_constant_si(),
        eos.central_density_kg_m3(),
    )?;
    if out.len() < solution.points {
        return Err(Error::ThermalOutputTooSmall {
            needed: solution.points,
        });
    }
    for point in &dimensionless[..solution.points] {
        if !is_finite(eos.central_temperature_k() * point.theta) {
            return Err(Error::NonFinite);
        }
    }
    for (source, target) in dimensionless[..solution.points].iter().zip(out.iter_mut()) {
        target.radius_m = dimensional.length_scale_m * source.xi;
        target.density_kg_m3 = if source.theta == 0.0 {
            0.0
        } else {
            eos.central_density_kg_m3() * pow(source.theta, solution.index)
        };
        target.temperature_k = eos.central_temperature_k() * source.theta;
    }
    Ok(IdealGasProfile {
        dimensional,
        eos,
        points: solution.points,
    })
}

/// Gross nuclear energy release per mass from one sourced, balanced two-ion reaction channel.
///
/// This evaluates `⟨σv⟩` from the selected cross-section section at the local `ThermalPoint`, obtains `Q` from
/// the supplied mass source, and computes `r = n₁ n₂⟨σv⟩/(1 + δ₁₂)` followed by `ε = r Q/ρ`. Number densities
/// use the explicit composition's mass fractions and the approximation `m_i ≈ A_i m_u`; the reduced mass also uses
/// `A_i m_u`. `Q` is signed, so an endothermic channel is a negative gross source. This is **not** deposited heat:
/// neutrino escape, charged-particle transport, photon trapping, branches, and network depletion are not modeled.
///
/// All three data inputs are gated at the point of use: composition, cross-section source, and mass source. The
/// cross-section source must provide semantic reaction metadata for `(MAT, MT)`, explicitly assert zero below its
/// first point, explicitly accept a constant extension above its last point, and cover the finite integration window
/// through `40 kT` in eV. The omitted tail is bounded from the maximum cross-section at/above the cutoff; the bound
/// plus the empirical quadrature estimate must pass the rate-node tolerance. The result retains both tail claims,
/// the tail bound, and the tabulated range; physical-input uncertainties are not propagated.
///
/// # Errors
///
/// Licensing, invalid composition/reaction/local state, absent or mismatched section mapping, an unsupported
/// low-energy assumption, insufficient upper-energy coverage, missing reactant abundances, negative cross-sections,
/// or the wrapped nuclear mass and rate refusals. A GATED source is refused in Release before its data values are read.
pub fn gross_reaction_power(
    profile: BuildProfile,
    channel: ReactionChannel<'_>,
    state: ThermalPoint,
    mass_source: &dyn NuclideSource,
    cross_section_source: &dyn CrossSectionSource,
    composition: Composition<'_>,
) -> Result<ReactionPower, Error> {
    let composition_redistributable = composition.redistributable();
    let rate_redistributable = cross_section_source.redistributable();
    let mass_redistributable = mass_source.redistributable();
    if !admits(profile, &composition) {
        return Err(Error::NotRedistributable(composition.dataset));
    }
    if !admits(profile, cross_section_source) {
        return Err(Error::NotRedistributable(cross_section_source.dataset()));
    }
    if !admits(profile, mass_source) {
        return Err(Error::NuclearMass(MassError::NotRedistributable(
            mass_source.dataset(),
        )));
    }
    if channel.mat <= 0 || channel.mt <= 0 || channel.reaction.reactants().len() != 2 {
        return Err(Error::BadReaction);
    }
    if !is_finite(state.temperature_k)
        || state.temperature_k <= 0.0
        || !is_finite(state.density_kg_m3)
        || state.density_kg_m3 <= 0.0
    {
        return Err(Error::BadScale);
    }
    let _ = composition_mean_molecular_weight(&composition)?;
    let reactants = channel.reaction.reactants();
    let first_fraction = reactant_fraction(&composition, reactants[0])?;
    let second_fraction = reactant_fraction(&composition, reactants[1])?;
    let metadata = cross_section_source
        .metadata(channel.mat, channel.mt)
        .ok_or(Error::MissingChannelMapping {
            mat: channel.mat,
            mt: channel.mt,
        })?;
    if !same_reaction(metadata.reaction, channel.reaction) {
        return Err(Error::ChannelMappingMismatch {
            mat: channel.mat,
            mt: channel.mt,
        });
    }
    if metadata.low_energy_tail != LowEnergyTail::ZeroBelowFirst {
        return Err(Error::UnsupportedLowEnergyTail {
            mat: channel.mat,
            mt: channel.mt,
        });
    }
    if metadata.high_energy_tail != HighEnergyTail::ConstantAboveLast {
        return Err(Error::UnsupportedHighEnergyTail {
            mat: channel.mat,
            mt: channel.mt,
        });
    }
    let kt_ev = K_B * state.temperature_k / ELEMENTARY_CHARGE;
    if !is_finite(kt_ev) || kt_ev <= 0.0 {
        return Err(Error::NonFinite);
    }
    let required_max_ev = MAX_REDUCED_ENERGY * kt_ev;
    if !is_finite(required_max_ev) {
        return Err(Error::NonFinite);
    }
    let section = cross_section_source
        .section(channel.mat, channel.mt)
        .ok_or(Error::NuclearRate(RateError::NoSuchSection))?;
    if section
        .points()
        .iter()
        .any(|point| point.sigma < 0.0 || point.e < 0.0)
    {
        return Err(Error::BadCrossSection);
    }
    let cross_section_energy_range_ev = [
        section.points()[0].e,
        section.points()[section.points().len() - 1].e,
    ];
    let available_max_ev = cross_section_energy_range_ev[1];
    if available_max_ev < required_max_ev {
        return Err(Error::CrossSectionCoverage {
            mat: channel.mat,
            mt: channel.mt,
            required_ev: required_max_ev,
            available_ev: available_max_ev,
        });
    }
    let first_a = reactants[0].a as f64;
    let second_a = reactants[1].a as f64;
    let reduced_mass_u = reduced_mass(first_a, second_a).map_err(Error::NuclearRate)?;
    let average = thermal_average(&section, reduced_mass_u, kt_ev).map_err(Error::NuclearRate)?;
    let combined_rate_error = average.error + average.relative_tail_bound;
    if !is_finite(average.sigma_v)
        || !is_finite(average.error)
        || !is_finite(average.relative_tail_bound)
        || !is_finite(combined_rate_error)
    {
        return Err(Error::NonFinite);
    }
    if average.error < 0.0
        || average.relative_tail_bound < 0.0
        || combined_rate_error > NODE_TOLERANCE
    {
        return Err(Error::NuclearRate(RateError::NotConverged));
    }
    let q_value =
        q_value_from(profile, mass_source, &channel.reaction).map_err(Error::NuclearMass)?;
    if !is_finite(q_value.mev) {
        return Err(Error::NonFinite);
    }

    let first_number_density =
        state.density_kg_m3 * first_fraction / (first_a * ATOMIC_MASS_UNIT.value());
    let second_number_density =
        state.density_kg_m3 * second_fraction / (second_a * ATOMIC_MASS_UNIT.value());
    let symmetry = if reactants[0] == reactants[1] {
        2.0
    } else {
        1.0
    };
    let events_m3_s = first_number_density * second_number_density * average.sigma_v / symmetry;
    let energy_j = q_value.mev * 1.0e6 * ELEMENTARY_CHARGE;
    let gross_specific_power_w_kg = events_m3_s * energy_j / state.density_kg_m3;
    if !is_finite(first_number_density)
        || !is_finite(second_number_density)
        || !is_finite(events_m3_s)
        || !is_finite(energy_j)
        || !is_finite(gross_specific_power_w_kg)
    {
        return Err(Error::NonFinite);
    }

    Ok(ReactionPower {
        mat: channel.mat,
        mt: channel.mt,
        cross_section_energy_range_ev,
        low_energy_tail: metadata.low_energy_tail,
        high_energy_tail: metadata.high_energy_tail,
        relative_tail_bound: average.relative_tail_bound,
        reactants: [reactants[0], reactants[1]],
        temperature_k: state.temperature_k,
        density_kg_m3: state.density_kg_m3,
        sigma_v_m3_s: average.sigma_v,
        relative_quadrature_error: average.error,
        events_m3_s,
        gross_specific_power_w_kg,
        q_value,
        rate_provenance: Provenance::new(
            cross_section_source.dataset(),
            cross_section_source.revision(),
        ),
        rate_redistributable,
        mass_redistributable,
        composition_dataset: composition.dataset,
        composition_revision: composition.revision,
        composition_redistributable,
    })
}

/// Evaluate every sourced channel at every sample of an ideal-gas stellar profile.
///
/// Output is flattened channel-major: all radii for channel zero, followed by all radii for channel one, and so
/// on. The exact zero-density/zero-temperature surface is retained with `power: None`; the local kernel is not
/// called there because a Maxwellian at zero temperature and power per unit mass are not defined by this API.
/// Every interior point is evaluated by [`gross_reaction_power`], so the values remain gross generation and do
/// not imply deposition, transport, or depletion.
///
/// The full profile and buffer are preflighted before writing. To preserve all-or-nothing output on an evaluation
/// refusal without allocating, every channel/radius pair is evaluated once in a validation pass and again to fill
/// the caller's buffer. Sources are therefore required to return stable values for the duration of this call.
/// Their licensing metadata is checked before source data is read. Channel composition provenance must match the
/// composition used to construct the EOS. The source must identify the mapped reaction, assert zero below the first
/// point and explicitly accept a constant extension above the last. The table must cover `40 kT`; the omitted tail
/// is bounded and the sum of that bound and the quadrature estimate must pass the rate tolerance.
///
/// # Errors
///
/// [`Error::NoChannels`] for an empty channel list; [`Error::ProfileTooShort`] or [`Error::BadProfile`] for an
/// incomplete or inconsistent thermal profile; [`Error::ReactionPowerOutputTooSmall`] for a short output buffer;
/// or any refusal from [`gross_reaction_power`]. No output entry is changed on a returned error, assuming stable
/// source values as stated above.
pub fn gross_reaction_power_profile(
    build_profile: BuildProfile,
    stellar: IdealGasProfile,
    thermal: &[ThermalPoint],
    channels: &[SourcedReactionChannel<'_, '_>],
    out: &mut [ReactionPowerProfilePoint],
) -> Result<ReactionPowerProfile, Error> {
    if channels.is_empty() {
        return Err(Error::NoChannels);
    }
    if stellar.points < 3 || thermal.len() < stellar.points {
        return Err(Error::ProfileTooShort {
            needed: if stellar.points < 3 {
                3
            } else {
                stellar.points
            },
        });
    }
    validate_thermal_profile(stellar, &thermal[..stellar.points])?;

    for sourced in channels {
        if !admits(build_profile, &sourced.composition) {
            return Err(Error::NotRedistributable(sourced.composition.dataset));
        }
        if !admits(build_profile, sourced.cross_section_source) {
            return Err(Error::NotRedistributable(
                sourced.cross_section_source.dataset(),
            ));
        }
        if !admits(build_profile, sourced.mass_source) {
            return Err(Error::NuclearMass(MassError::NotRedistributable(
                sourced.mass_source.dataset(),
            )));
        }
        if sourced.composition.dataset != stellar.eos.composition_dataset()
            || sourced.composition.revision != stellar.eos.composition_revision()
            || sourced.composition.redistributable != stellar.eos.composition_redistributable()
        {
            return Err(Error::BadComposition);
        }
    }

    let needed = channels
        .len()
        .checked_mul(stellar.points)
        .ok_or(Error::ProfileSizeOverflow)?;
    if out.len() < needed {
        return Err(Error::ReactionPowerOutputTooSmall { needed });
    }

    for sourced in channels {
        for state in &thermal[..stellar.points - 1] {
            gross_reaction_power(
                build_profile,
                sourced.channel,
                *state,
                sourced.mass_source,
                sourced.cross_section_source,
                sourced.composition,
            )?;
        }
    }

    let mut written = 0;
    for (channel_index, sourced) in channels.iter().enumerate() {
        for state in &thermal[..stellar.points] {
            let power = if state.density_kg_m3 == 0.0 {
                None
            } else {
                Some(gross_reaction_power(
                    build_profile,
                    sourced.channel,
                    *state,
                    sourced.mass_source,
                    sourced.cross_section_source,
                    sourced.composition,
                )?)
            };
            out[written] = ReactionPowerProfilePoint {
                radius_m: state.radius_m,
                channel_index,
                power,
            };
            written += 1;
        }
    }

    Ok(ReactionPowerProfile {
        channels: channels.len(),
        radial_points: stellar.points,
        written,
    })
}

/// Integrate source-backed gross powers and density over a spherical stellar profile.
///
/// `reaction_profile` must be the channel-major result of [`gross_reaction_power_profile`] with the same radial
/// samples as `thermal`. On every shell, this integrates `ρ ε` and `ρ` as trapezoids in enclosed volume `r³`, so
/// the shell contribution is `4π/3 · (r_outer³ − r_inner³) · (q_inner + q_outer)/2`. The returned luminosity is
/// gross nuclear release only: it is not a deposited-heating profile, a transport solution, or a solar calibration.
///
/// Both output buffers are caller-owned. All inputs, output capacities, and intermediate integrals are preflighted
/// before either buffer is changed. The profile output has one cumulative entry per radial sample; each channel
/// result retains its reaction identity, source provenance, licence status, and integrated gross luminosity.
///
/// # Errors
///
/// Returns [`Error::BadReactionPowerProfile`] for inconsistent/malformed inputs, the corresponding short-buffer
/// errors for insufficient outputs, or [`Error::NonFinite`] if a spherical-volume integral overflows.
pub fn integrate_gross_luminosity(
    thermal: &[ThermalPoint],
    reaction_profile: ReactionPowerProfile,
    powers: &[ReactionPowerProfilePoint],
    out: &mut [LuminosityPoint],
    channel_luminosities: &mut [ChannelLuminosity],
) -> Result<GrossLuminosity, Error> {
    let points = reaction_profile.radial_points;
    if reaction_profile.channels == 0 || points < 3 || thermal.len() < points {
        return Err(Error::BadReactionPowerProfile);
    }
    let needed = reaction_profile
        .channels
        .checked_mul(points)
        .ok_or(Error::BadReactionPowerProfile)?;
    if reaction_profile.written != needed || powers.len() < needed {
        return Err(Error::BadReactionPowerProfile);
    }
    if out.len() < points {
        return Err(Error::LuminosityOutputTooSmall { needed: points });
    }
    if channel_luminosities.len() < reaction_profile.channels {
        return Err(Error::ChannelLuminosityOutputTooSmall {
            needed: reaction_profile.channels,
        });
    }

    let radial = &thermal[..points];
    if radial[0].radius_m != 0.0
        || radial[0].density_kg_m3 <= 0.0
        || radial[points - 1].density_kg_m3 != 0.0
    {
        return Err(Error::BadReactionPowerProfile);
    }
    for (i, point) in radial.iter().enumerate() {
        if !is_finite(point.radius_m)
            || !is_finite(point.density_kg_m3)
            || point.radius_m < 0.0
            || point.density_kg_m3 < 0.0
            || (i > 0 && point.radius_m <= radial[i - 1].radius_m)
            || (i > 0 && i + 1 < points && point.density_kg_m3 <= 0.0)
        {
            return Err(Error::BadReactionPowerProfile);
        }
    }
    for channel in 0..reaction_profile.channels {
        let reference = powers[channel * points]
            .power
            .ok_or(Error::BadReactionPowerProfile)?;
        for radius_index in 0..points {
            let entry = powers[channel * points + radius_index];
            if entry.channel_index != channel
                || entry.radius_m != radial[radius_index].radius_m
                || (radius_index + 1 == points) != entry.power.is_none()
            {
                return Err(Error::BadReactionPowerProfile);
            }
            if let Some(power) = entry.power {
                if power.density_kg_m3 != radial[radius_index].density_kg_m3
                    || !is_finite(power.gross_specific_power_w_kg)
                    || power.mat != reference.mat
                    || power.mt != reference.mt
                    || power.reactants != reference.reactants
                    || power.cross_section_energy_range_ev
                        != reference.cross_section_energy_range_ev
                    || power.low_energy_tail != reference.low_energy_tail
                    || power.high_energy_tail != reference.high_energy_tail
                    || power.q_value != reference.q_value
                    || power.rate_provenance != reference.rate_provenance
                    || power.rate_redistributable != reference.rate_redistributable
                    || power.mass_redistributable != reference.mass_redistributable
                    || power.composition_dataset != reference.composition_dataset
                    || power.composition_revision != reference.composition_revision
                    || power.composition_redistributable != reference.composition_redistributable
                {
                    return Err(Error::BadReactionPowerProfile);
                }
            }
        }
    }

    // Preflight every channel's integral and the total profile before writing either output.
    for channel in 0..reaction_profile.channels {
        let mut luminosity = 0.0;
        for shell in 1..points {
            let volume = shell_volume(radial[shell - 1].radius_m, radial[shell].radius_m)?;
            let q_inner = channel_volumetric_power(powers, points, channel, shell - 1, radial)?;
            let q_outer = channel_volumetric_power(powers, points, channel, shell, radial)?;
            luminosity += volume * (0.5 * q_inner + 0.5 * q_outer);
            if !is_finite(luminosity) {
                return Err(Error::NonFinite);
            }
        }
    }
    let mut mass = 0.0;
    let mut total_luminosity = 0.0;
    let mut previous_total_power = 0.0;
    for channel in 0..reaction_profile.channels {
        previous_total_power += channel_volumetric_power(powers, points, channel, 0, radial)?;
    }
    if !is_finite(previous_total_power) {
        return Err(Error::NonFinite);
    }
    for shell in 1..points {
        let volume = shell_volume(radial[shell - 1].radius_m, radial[shell].radius_m)?;
        mass +=
            volume * (0.5 * radial[shell - 1].density_kg_m3 + 0.5 * radial[shell].density_kg_m3);
        let mut outer_total_power = 0.0;
        for channel in 0..reaction_profile.channels {
            outer_total_power += channel_volumetric_power(powers, points, channel, shell, radial)?;
        }
        total_luminosity += volume * (0.5 * previous_total_power + 0.5 * outer_total_power);
        if !is_finite(mass) || !is_finite(total_luminosity) {
            return Err(Error::NonFinite);
        }
        previous_total_power = outer_total_power;
    }
    if mass <= 0.0 {
        return Err(Error::BadReactionPowerProfile);
    }
    let specific_power = total_luminosity / mass;
    if !is_finite(specific_power) {
        return Err(Error::NonFinite);
    }

    // Capacity and all numerical failure conditions have now been checked; the deterministic fill cannot refuse.
    for (channel, channel_luminosity) in channel_luminosities[..reaction_profile.channels]
        .iter_mut()
        .enumerate()
    {
        let mut luminosity = 0.0;
        for shell in 1..points {
            let volume = shell_volume(radial[shell - 1].radius_m, radial[shell].radius_m)?;
            let q_inner = channel_volumetric_power(powers, points, channel, shell - 1, radial)?;
            let q_outer = channel_volumetric_power(powers, points, channel, shell, radial)?;
            luminosity += volume * (0.5 * q_inner + 0.5 * q_outer);
        }
        let source = powers[channel * points]
            .power
            .ok_or(Error::BadReactionPowerProfile)?;
        *channel_luminosity = ChannelLuminosity {
            channel_index: channel,
            mat: source.mat,
            mt: source.mt,
            reactants: source.reactants,
            cross_section_energy_range_ev: source.cross_section_energy_range_ev,
            low_energy_tail: source.low_energy_tail,
            high_energy_tail: source.high_energy_tail,
            gross_luminosity_w: luminosity,
            mass_provenance: source.q_value.prov,
            mass_redistributable: source.mass_redistributable,
            rate_provenance: source.rate_provenance,
            rate_redistributable: source.rate_redistributable,
            composition_dataset: source.composition_dataset,
            composition_revision: source.composition_revision,
            composition_redistributable: source.composition_redistributable,
        };
    }
    let mut enclosed_mass = 0.0;
    let mut enclosed_luminosity = 0.0;
    out[0] = LuminosityPoint {
        radius_m: radial[0].radius_m,
        enclosed_mass_kg: 0.0,
        gross_luminosity_w: 0.0,
    };
    let mut previous_total_power = 0.0;
    for channel in 0..reaction_profile.channels {
        previous_total_power += channel_volumetric_power(powers, points, channel, 0, radial)?;
    }
    for shell in 1..points {
        let volume = shell_volume(radial[shell - 1].radius_m, radial[shell].radius_m)?;
        enclosed_mass +=
            volume * (0.5 * radial[shell - 1].density_kg_m3 + 0.5 * radial[shell].density_kg_m3);
        let mut outer_total_power = 0.0;
        for channel in 0..reaction_profile.channels {
            outer_total_power += channel_volumetric_power(powers, points, channel, shell, radial)?;
        }
        enclosed_luminosity += volume * (0.5 * previous_total_power + 0.5 * outer_total_power);
        out[shell] = LuminosityPoint {
            radius_m: radial[shell].radius_m,
            enclosed_mass_kg: enclosed_mass,
            gross_luminosity_w: enclosed_luminosity,
        };
        previous_total_power = outer_total_power;
    }
    Ok(GrossLuminosity {
        gross_luminosity_w: total_luminosity,
        mass_kg: mass,
        gross_specific_power_w_kg: specific_power,
        channels: reaction_profile.channels,
        radial_points: points,
    })
}

fn shell_volume(inner_radius: f64, outer_radius: f64) -> Result<f64, Error> {
    let radius_difference = outer_radius - inner_radius;
    let cube_difference = radius_difference
        * (outer_radius * outer_radius + outer_radius * inner_radius + inner_radius * inner_radius);
    let volume = (4.0 * PI / 3.0) * cube_difference;
    if !is_finite(volume) || volume <= 0.0 {
        return Err(Error::NonFinite);
    }
    Ok(volume)
}

fn channel_volumetric_power(
    powers: &[ReactionPowerProfilePoint],
    points: usize,
    channel: usize,
    radius_index: usize,
    radial: &[ThermalPoint],
) -> Result<f64, Error> {
    let power = powers[channel * points + radius_index]
        .power
        .map(|value| value.gross_specific_power_w_kg)
        .unwrap_or(0.0);
    let volumetric = radial[radius_index].density_kg_m3 * power;
    if !is_finite(volumetric) {
        return Err(Error::NonFinite);
    }
    Ok(volumetric)
}

/// Check the sampled radius, central state, EOS shape, and exact zero-density surface before source evaluation.
fn validate_thermal_profile(
    stellar: IdealGasProfile,
    thermal: &[ThermalPoint],
) -> Result<(), Error> {
    let eos = stellar.eos;
    let dimensional = stellar.dimensional;
    if stellar.points != dimensional.points
        || eos.index() != dimensional.index
        || !is_finite(eos.index())
        || eos.index() <= 0.0
        || eos.index() >= 5.0
        || !is_finite(eos.central_temperature_k())
        || eos.central_temperature_k() <= 0.0
        || !is_finite(eos.central_density_kg_m3())
        || eos.central_density_kg_m3() <= 0.0
        || !is_finite(dimensional.surface_radius_m)
        || dimensional.surface_radius_m <= 0.0
        || thermal[0].radius_m != 0.0
        || thermal[0].temperature_k != eos.central_temperature_k()
        || thermal[0].density_kg_m3 != eos.central_density_kg_m3()
        || thermal[thermal.len() - 1].radius_m != dimensional.surface_radius_m
        || thermal[thermal.len() - 1].temperature_k != 0.0
        || thermal[thermal.len() - 1].density_kg_m3 != 0.0
    {
        return Err(Error::BadProfile);
    }

    for (index, point) in thermal.iter().enumerate() {
        if !is_finite(point.radius_m)
            || !is_finite(point.temperature_k)
            || !is_finite(point.density_kg_m3)
            || point.radius_m < 0.0
            || point.temperature_k < 0.0
            || point.density_kg_m3 < 0.0
            || (index > 0 && point.radius_m <= thermal[index - 1].radius_m)
            || (index > 0 && point.temperature_k > thermal[index - 1].temperature_k)
            || (index > 0 && point.density_kg_m3 > thermal[index - 1].density_kg_m3)
        {
            return Err(Error::BadProfile);
        }
        if index + 1 < thermal.len() {
            if point.temperature_k <= 0.0 || point.density_kg_m3 <= 0.0 {
                return Err(Error::BadProfile);
            }
            let theta = point.temperature_k / eos.central_temperature_k();
            let expected_density = eos.central_density_kg_m3() * pow(theta, eos.index());
            let relative_difference = fabs(point.density_kg_m3 / expected_density - 1.0);
            if !is_finite(expected_density)
                || expected_density <= 0.0
                || !is_finite(relative_difference)
                || relative_difference > 1e-10
            {
                return Err(Error::BadProfile);
            }
        }
    }
    Ok(())
}

/// Compare reaction sides as multisets so the source's ordering of participants does not matter.
fn same_reaction(left: Reaction<'_>, right: Reaction<'_>) -> bool {
    same_nuclide_multiset(left.reactants(), right.reactants())
        && same_nuclide_multiset(left.products(), right.products())
}

/// Compare small participant lists without allocation, preserving multiplicity.
fn same_nuclide_multiset(left: &[Nuclide], right: &[Nuclide]) -> bool {
    left.len() == right.len()
        && left.iter().all(|nuclide| {
            left.iter().filter(|item| *item == nuclide).count()
                == right.iter().filter(|item| *item == nuclide).count()
        })
}

/// Find a reactant's mass fraction; duplicates in the mixture sum as one isotope.
fn reactant_fraction(composition: &Composition<'_>, nuclide: Nuclide) -> Result<f64, Error> {
    if nuclide.a == 0 || nuclide.a > u8::MAX as u16 || nuclide.z < 0 || nuclide.z as u16 > nuclide.a
    {
        return Err(Error::BadReaction);
    }
    let mut fraction = 0.0;
    for species in composition.species {
        if species.mass_number == nuclide.a as u8 && species.proton_number == nuclide.z as u8 {
            fraction += species.mass_fraction;
        }
    }
    if !is_finite(fraction) {
        return Err(Error::NonFinite);
    }
    if fraction <= 0.0 {
        return Err(Error::MissingReactant(nuclide));
    }
    Ok(fraction)
}

/// Validate and dimension the Lane–Emden solution without writing to a caller's buffer.
fn dimensional_scales(
    solution: Solution,
    dimensionless: &[Point],
    polytropic_constant_si: f64,
    central_density_kg_m3: f64,
) -> Result<DimensionalSolution, Error> {
    if !is_finite(solution.index) || !(0.0..5.0).contains(&solution.index) {
        return Err(Error::BadIndex);
    }
    if solution.index == 0.0 {
        return Err(Error::BadIndex);
    }
    if !is_finite(polytropic_constant_si)
        || polytropic_constant_si <= 0.0
        || !is_finite(central_density_kg_m3)
        || central_density_kg_m3 <= 0.0
    {
        return Err(Error::BadScale);
    }
    if solution.points < 3
        || !is_finite(solution.step)
        || solution.step <= 0.0
        || !is_finite(solution.surface_xi)
        || solution.surface_xi <= 0.0
        || !is_finite(solution.mass_parameter)
        || solution.mass_parameter <= 0.0
    {
        return Err(Error::BadProfile);
    }
    if dimensionless.len() < solution.points {
        return Err(Error::ProfileTooShort {
            needed: solution.points,
        });
    }

    let profile = &dimensionless[..solution.points];
    if profile[0]
        != (Point {
            xi: 0.0,
            theta: 1.0,
            derivative: 0.0,
        })
        || profile[solution.points - 1].theta != 0.0
        || profile[solution.points - 1].xi != solution.surface_xi
        || profile[solution.points - 1].derivative >= 0.0
    {
        return Err(Error::BadProfile);
    }
    for (i, point) in profile.iter().enumerate() {
        if !is_finite(point.xi)
            || !is_finite(point.theta)
            || !is_finite(point.derivative)
            || point.theta < 0.0
            || point.theta > 1.0
            || (i > 0 && point.xi <= profile[i - 1].xi)
            || (i > 0 && point.derivative > 0.0)
            || (i + 1 < profile.len() && point.theta <= 0.0)
        {
            return Err(Error::BadProfile);
        }
    }
    let surface = profile[solution.points - 1];
    let profile_mass = -surface.xi * surface.xi * surface.derivative;
    if !is_finite(profile_mass)
        || profile_mass <= 0.0
        || fabs(profile_mass / solution.mass_parameter - 1.0) > 1e-12
    {
        return Err(Error::BadProfile);
    }

    let gravity = G;
    let exponent = (1.0 - solution.index) / solution.index;
    let density_factor = pow(central_density_kg_m3, exponent);
    let length_squared = (solution.index + 1.0) * polytropic_constant_si * density_factor
        / (4.0 * PI * gravity.value());
    if !is_finite(density_factor) || !is_finite(length_squared) || length_squared <= 0.0 {
        return Err(Error::NonFinite);
    }
    let length_scale_m = sqrt(length_squared);
    let surface_radius_m = length_scale_m * solution.surface_xi;
    let mass_kg = 4.0
        * PI
        * length_scale_m
        * length_scale_m
        * length_scale_m
        * central_density_kg_m3
        * solution.mass_parameter;
    if !is_finite(length_scale_m)
        || !is_finite(surface_radius_m)
        || !is_finite(mass_kg)
        || length_scale_m <= 0.0
        || surface_radius_m <= 0.0
        || mass_kg <= 0.0
    {
        return Err(Error::NonFinite);
    }

    // Preflight every dimensional sample before writing, including overflow at large caller-supplied scales.
    for point in profile {
        let radius = length_scale_m * point.xi;
        let density = if point.theta == 0.0 {
            0.0
        } else {
            central_density_kg_m3 * pow(point.theta, solution.index)
        };
        if !is_finite(radius) || !is_finite(density) {
            return Err(Error::NonFinite);
        }
    }

    Ok(DimensionalSolution {
        index: solution.index,
        polytropic_constant_si,
        central_density_kg_m3,
        gravity,
        length_scale_m,
        surface_radius_m,
        mass_kg,
        points: solution.points,
    })
}

/// The exact uniform-density (`n = 0`) solution, sampled on the caller's grid.
fn uniform_sphere(step: f64, out: &mut [Point]) -> Result<Solution, Error> {
    let xi1 = sqrt(6.0);
    for (i, point) in out.iter_mut().enumerate().skip(1) {
        let xi = step * i as f64;
        if xi >= xi1 {
            *point = Point {
                xi: xi1,
                theta: 0.0,
                derivative: -xi1 / 3.0,
            };
            return Ok(Solution {
                index: 0.0,
                step,
                surface_xi: xi1,
                mass_parameter: 2.0 * xi1,
                points: i + 1,
            });
        }
        *point = Point {
            xi,
            theta: 1.0 - xi * xi / 6.0,
            derivative: -xi / 3.0,
        };
    }
    Err(Error::OutputFull { written: out.len() })
}

/// The Lane–Emden right-hand side as `(θ', θ'')`.
fn rhs(index: f64, xi: f64, theta: f64, derivative: f64) -> (f64, f64) {
    // RK stages may straddle the surface. Outside the polytrope the density term is zero; extending it as vacuum
    // lets the final stage be evaluated without assigning a fractional power to a negative density.
    let density = if theta > 0.0 { pow(theta, index) } else { 0.0 };
    (derivative, -2.0 * derivative / xi - density)
}

/// One deterministic classical fourth-order Runge–Kutta step.
fn rk4(index: f64, point: Point, step: f64) -> Point {
    let (k1_theta, k1_derivative) = rhs(index, point.xi, point.theta, point.derivative);
    let (k2_theta, k2_derivative) = rhs(
        index,
        point.xi + 0.5 * step,
        point.theta + 0.5 * step * k1_theta,
        point.derivative + 0.5 * step * k1_derivative,
    );
    let (k3_theta, k3_derivative) = rhs(
        index,
        point.xi + 0.5 * step,
        point.theta + 0.5 * step * k2_theta,
        point.derivative + 0.5 * step * k2_derivative,
    );
    let (k4_theta, k4_derivative) = rhs(
        index,
        point.xi + step,
        point.theta + step * k3_theta,
        point.derivative + step * k3_derivative,
    );
    Point {
        xi: point.xi + step,
        theta: point.theta + step / 6.0 * (k1_theta + 2.0 * k2_theta + 2.0 * k3_theta + k4_theta),
        derivative: point.derivative
            + step / 6.0
                * (k1_derivative + 2.0 * k2_derivative + 2.0 * k3_derivative + k4_derivative),
    }
}

/// Locate the first zero by bisection on the cubic Hermite interpolant of one accepted step.
fn surface(left: Point, right: Point) -> (f64, f64) {
    let width = right.xi - left.xi;
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..48 {
        let middle = 0.5 * (low + high);
        let (theta, _) = hermite(left, right, middle);
        if theta > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let t = 0.5 * (low + high);
    let (theta, derivative) = hermite(left, right, t);
    let _ = theta; // The root is represented as exact zero in the public profile.
    (left.xi + t * width, derivative)
}

/// Cubic Hermite value and derivative at a fractional position in one step.
fn hermite(left: Point, right: Point, t: f64) -> (f64, f64) {
    let t2 = t * t;
    let t3 = t2 * t;
    let width = right.xi - left.xi;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    let theta = h00 * left.theta
        + h10 * width * left.derivative
        + h01 * right.theta
        + h11 * width * right.derivative;
    let derivative = ((6.0 * t2 - 6.0 * t) * left.theta
        + (3.0 * t2 - 4.0 * t + 1.0) * width * left.derivative
        + (-6.0 * t2 + 6.0 * t) * right.theta
        + (3.0 * t2 - 2.0 * t) * width * right.derivative)
        / width;
    (theta, derivative)
}

#[cfg(test)]
mod tests {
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
    const NEGATIVE_XS_POINTS: [EndfPoint; 2] =
        [EndfPoint::new(1e-12, 1.0), EndfPoint::new(1e8, -1.0)];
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

        fn metadata(
            &self,
            _mat: i32,
            _mt: i32,
        ) -> Option<crate::nuclear::rate::SectionMetadata<'_>> {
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
        let result =
            ideal_gas_profile(BuildProfile::Release, lane, &lane_points, eos, &mut thermal)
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
        let integrated = integrate_gross_luminosity(
            &thermal,
            profile,
            &powers,
            &mut cumulative,
            &mut by_channel,
        )
        .expect("consistent two-channel radial profile");
        let pi = core::f64::consts::PI;
        assert!((integrated.gross_luminosity_w / (80.0 * pi / 3.0) - 1.0).abs() < 1e-14);
        assert!((integrated.mass_kg / (40.0 * pi / 3.0) - 1.0).abs() < 1e-14);
        assert!((integrated.gross_specific_power_w_kg - 2.0).abs() < 1e-14);
        assert!((by_channel[0].gross_luminosity_w / (40.0 * pi) - 1.0).abs() < 1e-14);
        assert!((by_channel[1].gross_luminosity_w / (-40.0 * pi / 3.0) - 1.0).abs() < 1e-14);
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
        assert!((cumulative[1].gross_luminosity_w / (8.0 * pi) - 1.0).abs() < 1e-14);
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
}
