//! A source-tagged hydrogen recombination history in an explicit homogeneous cosmology.
//!
//! The module provides hydrogen and coupled hydrogen/helium Saha equilibria, a one-level hydrogen Peebles escape
//! calculation, then derives Thomson optical depth and visibility per redshift. It is a background thermal-history
//! model, not a CMB anisotropy solver: helium equilibrium is not evolved through the history, reionization is absent,
//! and the case-B coefficient is the stated fit below. In particular, the visibility peak is not an acoustic-peak
//! calculation.
//!
//! Cosmological parameters and all output/work buffers are supplied by the caller. The model makes no fitted
//! choices, ships no cosmological table, and stages the final history in the caller's workspace so a refusal
//! leaves the published output untouched. CODATA constants enter at their central values; uncertainty propagation
//! is not implemented.

use helicity_dmath::{exp, fabs, is_finite, ln, pow, sqrt};
use helicity_units::constants::{H_BAR, M_P};
use helicity_units::{C, K_B, M_E};

use crate::nuclear::{BuildProfile, Provenance};

/// Maximum number of samples in a caller-requested Peebles history.
pub const MAX_HISTORY_POINTS: usize = 8192;

use core::f64::consts::PI;

const ZETA_3: f64 = 1.202_056_903_159_594_2;
const LYA_WAVELENGTH_M: f64 = 1.215_670_0e-7;
const TWO_S_DECAY_S: f64 = 8.224_58;
const MAX_SAHA_REDSHIFT: f64 = 1.0e6;
const MIN_PEEBLES_START: f64 = 1_450.0;
const MAX_PEEBLES_START: f64 = 1_600.0;
const MAX_REDSHIFT_STEP: f64 = 0.5;
const CONSTANTS_PROVENANCE: Provenance = Provenance::new("codata-2022", "2022");

/// Explicit homogeneous expansion and baryon inputs for the hydrogen recombination model.
///
/// `baryon_to_photon` is the present baryon-to-CMB-photon number ratio; `hydrogen_mass_fraction` converts it to
/// the number density of hydrogen nuclei. Helium contributes to the mass density and expansion through the caller's
/// cosmology, but is treated as neutral for the recombination calculation. The density parameters must describe a
/// flat background (`Ω_m + Ω_r + Ω_Λ = 1` within 1e-6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cosmology {
    provenance: Provenance,
    redistributable: bool,
    hubble_0_s: f64,
    omega_matter: f64,
    omega_radiation: f64,
    omega_lambda: f64,
    baryon_to_photon: f64,
    hydrogen_mass_fraction: f64,
    cmb_temperature_0_k: f64,
}

impl Cosmology {
    /// Construct a model from named cosmological inputs and their source/licence declaration.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        dataset: &'static str,
        revision: &'static str,
        redistributable: bool,
        hubble_0_s: f64,
        omega_matter: f64,
        omega_radiation: f64,
        omega_lambda: f64,
        baryon_to_photon: f64,
        hydrogen_mass_fraction: f64,
        cmb_temperature_0_k: f64,
    ) -> Self {
        Self {
            provenance: Provenance::new(dataset, revision),
            redistributable,
            hubble_0_s,
            omega_matter,
            omega_radiation,
            omega_lambda,
            baryon_to_photon,
            hydrogen_mass_fraction,
            cmb_temperature_0_k,
        }
    }

    /// The named source and revision for this parameter set.
    pub const fn provenance(self) -> Provenance {
        self.provenance
    }

    /// Whether the supplied cosmological parameters permit redistribution.
    pub const fn redistributable(self) -> bool {
        self.redistributable
    }
}

/// Hydrogen-only Saha-equilibrium state at one redshift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SahaState {
    /// Redshift at which the equilibrium was evaluated.
    pub redshift: f64,
    /// CMB temperature in kelvins.
    pub temperature_k: f64,
    /// Hydrogen-nucleus number density in m⁻³.
    pub hydrogen_density_m3: f64,
    /// Dimensionless Saha ratio `q = (m_e kT / 2πħ²)^(3/2) exp(−χ_H/kT) / n_H`.
    pub saha_ratio: f64,
    /// Equilibrium hydrogen ionized fraction, in `[0, 1]`.
    pub hydrogen_ionized_fraction: f64,
    /// Source and revision of the cosmological inputs.
    pub provenance: Provenance,
    /// Whether those inputs may be redistributed.
    pub redistributable: bool,
    /// Provenance of the measured atomic constants used to derive the hydrogen binding energy.
    pub constants_provenance: Provenance,
}

/// Caller-supplied helium ionization energies and their source/licence declaration.
///
/// The energies are intentionally not embedded as untraceable fit constants. They must be positive, ordered
/// (He I → He II below He II → He III), and supplied with a named atomic-data revision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeliumAtomicData {
    provenance: Provenance,
    redistributable: bool,
    helium_first_ionization_j: f64,
    helium_second_ionization_j: f64,
}

impl HeliumAtomicData {
    /// Construct helium ionization data in joules with its source/licence declaration.
    pub const fn new(
        dataset: &'static str,
        revision: &'static str,
        redistributable: bool,
        helium_first_ionization_j: f64,
        helium_second_ionization_j: f64,
    ) -> Self {
        Self {
            provenance: Provenance::new(dataset, revision),
            redistributable,
            helium_first_ionization_j,
            helium_second_ionization_j,
        }
    }

    /// Source and revision of the supplied helium ionization energies.
    pub const fn provenance(self) -> Provenance {
        self.provenance
    }

    /// Whether the supplied atomic data may be redistributed.
    pub const fn redistributable(self) -> bool {
        self.redistributable
    }
}

/// Coupled Saha-equilibrium abundances for hydrogen and both helium ionization stages.
///
/// Helium fractions are normalized per helium nucleus. `electron_fraction_per_hydrogen` includes electrons from
/// He II and He III, so it may exceed one. This is an equilibrium composition, not a non-equilibrium helium
/// recombination history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SahaCompositionState {
    /// Redshift at which the coupled equilibrium was evaluated.
    pub redshift: f64,
    /// CMB temperature in kelvins.
    pub temperature_k: f64,
    /// Hydrogen-nucleus number density in m⁻³.
    pub hydrogen_density_m3: f64,
    /// Helium-nucleus number density in m⁻³.
    pub helium_density_m3: f64,
    /// Charge-neutral free-electron number density in m⁻³.
    pub electron_density_m3: f64,
    /// Hydrogen ionized fraction per hydrogen nucleus.
    pub hydrogen_ionized_fraction: f64,
    /// Neutral helium fraction per helium nucleus.
    pub helium_neutral_fraction: f64,
    /// Singly ionized helium fraction per helium nucleus.
    pub helium_singly_ionized_fraction: f64,
    /// Doubly ionized helium fraction per helium nucleus.
    pub helium_doubly_ionized_fraction: f64,
    /// Free electrons per hydrogen nucleus, including helium electrons.
    pub electron_fraction_per_hydrogen: f64,
    /// Cosmological input provenance.
    pub cosmology_provenance: Provenance,
    /// Helium ionization-energy provenance.
    pub atomic_provenance: Provenance,
    /// Whether both cosmology and helium data may be redistributed.
    pub redistributable: bool,
    /// Provenance of the measured SI atomic constants used in the equilibrium.
    pub constants_provenance: Provenance,
}

/// One sampled point of the hydrogen Peebles history.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RecombinationPoint {
    /// Redshift, sampled from high to low.
    pub redshift: f64,
    /// Hydrogen ionized fraction `x_H`.
    pub hydrogen_ionized_fraction: f64,
    /// Free-electron fraction per hydrogen nucleus; equal to `x_H` in this neutral-helium model.
    pub electron_fraction: f64,
    /// Thomson optical depth between this redshift and the present.
    pub optical_depth: f64,
    /// Visibility probability density per unit redshift, `e^(−τ) dτ/dz`.
    pub visibility_per_redshift: f64,
}

/// Summary of a complete caller-buffered recombination history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct History {
    /// Number of valid samples in the caller's output and workspace buffers.
    pub points: usize,
    /// Redshift of the sampled maximum of the Thomson visibility function.
    pub visibility_peak_redshift: f64,
    /// Free-electron fraction at that sampled visibility maximum.
    pub visibility_peak_electron_fraction: f64,
    /// Optical depth at the initial redshift.
    pub initial_optical_depth: f64,
    /// Source and revision of the cosmological parameters.
    pub provenance: Provenance,
    /// Whether those inputs may be redistributed.
    pub redistributable: bool,
    /// Provenance of the measured atomic constants used by the hydrogen/Thomson laws.
    pub constants_provenance: Provenance,
}

/// Why a Saha or Peebles recombination calculation was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    /// Cosmological parameters are non-finite, non-positive, or fail flat-density closure.
    BadCosmology,
    /// Cosmology or atomic-data provenance is missing a dataset or revision.
    BadProvenance,
    /// Helium ionization energies are non-finite, non-positive, or incorrectly ordered.
    BadAtomicData,
    /// A Release calculation requested parameters that are not licensed for redistribution.
    NotRedistributable(&'static str),
    /// The requested redshift is negative, non-finite, or outside the bounded Saha domain.
    BadRedshift,
    /// Peebles history must start between 1450 and 1600 and end in `[0, z_start)`.
    BadRedshiftRange,
    /// The redshift step must be positive and at most 0.5.
    BadStep,
    /// The requested sample count exceeds the bounded history workspace.
    TooManyPoints,
    /// Output does not have enough entries for the complete history.
    OutputTooSmall { needed: usize, available: usize },
    /// Workspace does not have enough entries for the staged history.
    WorkspaceTooSmall { needed: usize, available: usize },
    /// Derived physical or numerical quantities are non-finite or outside their physical domain.
    NumericalFailure,
}

/// Evaluate hydrogen-only Saha equilibrium at a caller-selected redshift.
///
/// The binding energy is derived from the CODATA 2022 electron/proton masses and fine-structure constant in the
/// non-relativistic reduced-mass Bohr model. The equilibrium equation is `x_H²/(1−x_H) = q`. This function is
/// useful for the high-redshift equilibrium branch and as the initial condition for [`peebles_history`].
///
/// # Errors
///
/// Returns [`Error::BadCosmology`], [`Error::BadProvenance`], [`Error::NotRedistributable`], [`Error::BadRedshift`],
/// or [`Error::NumericalFailure`] for the corresponding invalid input or calculation.
pub fn saha_hydrogen(
    profile: BuildProfile,
    cosmology: Cosmology,
    redshift: f64,
) -> Result<SahaState, Error> {
    validate_license(profile, cosmology)?;
    validate_cosmology(cosmology)?;
    if !is_finite(redshift) || !(0.0..=MAX_SAHA_REDSHIFT).contains(&redshift) {
        return Err(Error::BadRedshift);
    }
    let temperature = cosmology.cmb_temperature_0_k * (1.0 + redshift);
    let hydrogen_density = hydrogen_density(cosmology, redshift)?;
    let saha_ratio = saha_ratio(temperature, hydrogen_density)?;
    let ionized = saha_fraction(saha_ratio)?;
    Ok(SahaState {
        redshift,
        temperature_k: temperature,
        hydrogen_density_m3: hydrogen_density,
        saha_ratio,
        hydrogen_ionized_fraction: ionized,
        provenance: cosmology.provenance,
        redistributable: cosmology.redistributable,
        constants_provenance: CONSTANTS_PROVENANCE,
    })
}

/// Evaluate charge-neutral hydrogen/helium Saha equilibrium at a caller-selected redshift.
///
/// This solves one shared electron-density closure for H I/II and He I/II/III. Helium abundance follows the
/// supplied hydrogen mass fraction using a four-nucleon mass approximation. Helium ground-state statistical
/// weights (He I: 1, He II: 2, He III: 1) enter the two Saha ratios. Atomic ionization energies are caller-supplied
/// and retain their source/licence metadata. This extends the composition model only: [`peebles_history`] remains
/// the hydrogen-only non-equilibrium evolution.
///
/// # Errors
///
/// Returns [`Error::BadCosmology`], [`Error::BadProvenance`], [`Error::BadAtomicData`],
/// [`Error::NotRedistributable`], [`Error::BadRedshift`], or [`Error::NumericalFailure`] for invalid inputs or
/// derived quantities.
pub fn saha_hydrogen_helium(
    profile: BuildProfile,
    cosmology: Cosmology,
    helium: HeliumAtomicData,
    redshift: f64,
) -> Result<SahaCompositionState, Error> {
    validate_license(profile, cosmology)?;
    if profile == BuildProfile::Release && !helium.redistributable {
        return Err(Error::NotRedistributable(helium.provenance.dataset));
    }
    validate_cosmology(cosmology)?;
    if helium.provenance.dataset.is_empty() || helium.provenance.revision.is_empty() {
        return Err(Error::BadProvenance);
    }
    if !is_finite(helium.helium_first_ionization_j)
        || !is_finite(helium.helium_second_ionization_j)
        || helium.helium_first_ionization_j <= 0.0
        || helium.helium_second_ionization_j <= helium.helium_first_ionization_j
    {
        return Err(Error::BadAtomicData);
    }
    if !is_finite(redshift) || !(0.0..=MAX_SAHA_REDSHIFT).contains(&redshift) {
        return Err(Error::BadRedshift);
    }

    let temperature = cosmology.cmb_temperature_0_k * (1.0 + redshift);
    let hydrogen_density_m3 = hydrogen_density(cosmology, redshift)?;
    let helium_density_m3 = hydrogen_density_m3 * (1.0 - cosmology.hydrogen_mass_fraction)
        / (4.0 * cosmology.hydrogen_mass_fraction);
    let hydrogen_saha_m3 = saha_ratio(temperature, hydrogen_density_m3)? * hydrogen_density_m3;
    let helium_first_saha_m3 = saha_strength(temperature, helium.helium_first_ionization_j, 4.0)?;
    let helium_second_saha_m3 = saha_strength(temperature, helium.helium_second_ionization_j, 1.0)?;
    if !is_finite(helium_density_m3)
        || helium_density_m3 < 0.0
        || !is_finite(hydrogen_saha_m3)
        || !is_finite(helium_first_saha_m3)
        || !is_finite(helium_second_saha_m3)
    {
        return Err(Error::NumericalFailure);
    }

    let maximum_electrons = hydrogen_density_m3 + 2.0 * helium_density_m3;
    let mut lower = 0.0;
    let mut upper = maximum_electrons;
    for _ in 0..96 {
        let midpoint = 0.5 * (lower + upper);
        if midpoint == lower || midpoint == upper {
            break;
        }
        let fractions = composition_fractions(
            midpoint,
            hydrogen_saha_m3,
            helium_first_saha_m3,
            helium_second_saha_m3,
        )?;
        let charge_density = hydrogen_density_m3 * fractions.0
            + helium_density_m3 * (fractions.2 + 2.0 * fractions.3);
        if !is_finite(charge_density) {
            return Err(Error::NumericalFailure);
        }
        if midpoint < charge_density {
            lower = midpoint;
        } else {
            upper = midpoint;
        }
    }
    let electron_density_trial = 0.5 * (lower + upper);
    let (
        hydrogen_ionized_fraction,
        helium_neutral_fraction,
        helium_singly_ionized_fraction,
        helium_doubly_ionized_fraction,
    ) = composition_fractions(
        electron_density_trial,
        hydrogen_saha_m3,
        helium_first_saha_m3,
        helium_second_saha_m3,
    )?;
    let electron_density_m3 = hydrogen_density_m3 * hydrogen_ionized_fraction
        + helium_density_m3
            * (helium_singly_ionized_fraction + 2.0 * helium_doubly_ionized_fraction);
    let electron_fraction_per_hydrogen = electron_density_m3 / hydrogen_density_m3;
    if !is_finite(electron_density_m3)
        || !is_finite(electron_fraction_per_hydrogen)
        || !(0.0..=1.0).contains(&hydrogen_ionized_fraction)
        || !(0.0..=1.0).contains(&helium_neutral_fraction)
        || !(0.0..=1.0).contains(&helium_singly_ionized_fraction)
        || !(0.0..=1.0).contains(&helium_doubly_ionized_fraction)
        || fabs(
            helium_neutral_fraction
                + helium_singly_ionized_fraction
                + helium_doubly_ionized_fraction
                - 1.0,
        ) > 1e-12
    {
        return Err(Error::NumericalFailure);
    }
    Ok(SahaCompositionState {
        redshift,
        temperature_k: temperature,
        hydrogen_density_m3,
        helium_density_m3,
        electron_density_m3,
        hydrogen_ionized_fraction,
        helium_neutral_fraction,
        helium_singly_ionized_fraction,
        helium_doubly_ionized_fraction,
        electron_fraction_per_hydrogen,
        cosmology_provenance: cosmology.provenance,
        atomic_provenance: helium.provenance,
        redistributable: cosmology.redistributable && helium.redistributable,
        constants_provenance: CONSTANTS_PROVENANCE,
    })
}

/// Integrate Saha initial equilibrium through the one-level Peebles hydrogen recombination equation.
///
/// The history descends from `start_redshift` to `end_redshift` with classical RK4. The starting interval is
/// restricted to 1450–1600, where the Saha initial state remains a good high-ionization boundary while the
/// explicit solver stays stable; it is intended for the post-helium, hydrogen-recombination
/// transition, not the much stiffer fully ionized early universe. Every sampled optical depth is integrated back
/// from the present with trapezoids; the reported peak is the maximum of the sampled `e^(−τ)dτ/dz`.
///
/// `out` receives final values only on success. `workspace` is caller-owned staging and may be partially changed on
/// refusal; its first `History::points` values contain the complete profile on success. Both buffers must be long
/// enough before any integration begins. No reionization or CMB anisotropy/peak physics is included.
///
/// # Errors
///
/// Returns the parameter/licence errors documented for [`saha_hydrogen`], plus [`Error::BadRedshiftRange`],
/// [`Error::BadStep`], the bounded-size and output-buffer errors, or [`Error::NumericalFailure`].
pub fn peebles_history(
    profile: BuildProfile,
    cosmology: Cosmology,
    start_redshift: f64,
    end_redshift: f64,
    redshift_step: f64,
    out: &mut [RecombinationPoint],
    workspace: &mut [RecombinationPoint],
) -> Result<History, Error> {
    validate_license(profile, cosmology)?;
    validate_cosmology(cosmology)?;
    if !is_finite(start_redshift)
        || !is_finite(end_redshift)
        || !(MIN_PEEBLES_START..=MAX_PEEBLES_START).contains(&start_redshift)
        || end_redshift < 0.0
        || end_redshift >= start_redshift
    {
        return Err(Error::BadRedshiftRange);
    }
    if !is_finite(redshift_step) || redshift_step <= 0.0 || redshift_step > MAX_REDSHIFT_STEP {
        return Err(Error::BadStep);
    }
    let intervals = (start_redshift - end_redshift) / redshift_step;
    if !is_finite(intervals) || intervals > (MAX_HISTORY_POINTS - 1) as f64 {
        return Err(Error::TooManyPoints);
    }
    let whole_intervals = intervals as usize;
    let round_up = if (whole_intervals as f64) < intervals {
        1
    } else {
        0
    };
    let steps = whole_intervals + round_up;
    let needed = steps + 1;
    if out.len() < needed {
        return Err(Error::OutputTooSmall {
            needed,
            available: out.len(),
        });
    }
    if workspace.len() < needed {
        return Err(Error::WorkspaceTooSmall {
            needed,
            available: workspace.len(),
        });
    }

    let initial = saha_hydrogen(profile, cosmology, start_redshift)?;
    let mut redshift = start_redshift;
    let mut ionized = initial.hydrogen_ionized_fraction;
    workspace[0] = RecombinationPoint {
        redshift,
        hydrogen_ionized_fraction: ionized,
        electron_fraction: ionized,
        optical_depth: 0.0,
        visibility_per_redshift: 0.0,
    };
    for index in 0..steps {
        let next_redshift = if index + 1 == steps {
            end_redshift
        } else {
            start_redshift - redshift_step * (index + 1) as f64
        };
        let dz = next_redshift - redshift;
        ionized = rk4_step(cosmology, redshift, ionized, dz)?;
        if !is_finite(ionized) || !(0.0..=1.0).contains(&ionized) {
            return Err(Error::NumericalFailure);
        }
        redshift = next_redshift;
        workspace[index + 1] = RecombinationPoint {
            redshift,
            hydrogen_ionized_fraction: ionized,
            electron_fraction: ionized,
            optical_depth: 0.0,
            visibility_per_redshift: 0.0,
        };
    }

    let last = steps;
    let mut peak_index = last;
    let mut peak_visibility = -1.0;
    for index in (0..=last).rev() {
        let point = workspace[index];
        let differential_tau =
            optical_depth_derivative(cosmology, point.redshift, point.electron_fraction)?;
        if index < last {
            let next = workspace[index + 1];
            let next_differential_tau =
                optical_depth_derivative(cosmology, next.redshift, next.electron_fraction)?;
            let dz = point.redshift - next.redshift;
            workspace[index].optical_depth =
                next.optical_depth + dz * (0.5 * differential_tau + 0.5 * next_differential_tau);
        }
        let visibility = exp(-workspace[index].optical_depth) * differential_tau;
        if !is_finite(workspace[index].optical_depth)
            || workspace[index].optical_depth < 0.0
            || !is_finite(visibility)
            || visibility < 0.0
        {
            return Err(Error::NumericalFailure);
        }
        workspace[index].visibility_per_redshift = visibility;
        if visibility > peak_visibility {
            peak_visibility = visibility;
            peak_index = index;
        }
    }

    out[..needed].copy_from_slice(&workspace[..needed]);
    let peak = workspace[peak_index];
    Ok(History {
        points: needed,
        visibility_peak_redshift: peak.redshift,
        visibility_peak_electron_fraction: peak.electron_fraction,
        initial_optical_depth: workspace[0].optical_depth,
        provenance: cosmology.provenance,
        redistributable: cosmology.redistributable,
        constants_provenance: CONSTANTS_PROVENANCE,
    })
}

fn validate_license(profile: BuildProfile, cosmology: Cosmology) -> Result<(), Error> {
    if profile == BuildProfile::Release && !cosmology.redistributable {
        return Err(Error::NotRedistributable(cosmology.provenance.dataset));
    }
    Ok(())
}

fn validate_cosmology(cosmology: Cosmology) -> Result<(), Error> {
    if cosmology.provenance.dataset.is_empty() || cosmology.provenance.revision.is_empty() {
        return Err(Error::BadProvenance);
    }
    let values = [
        cosmology.hubble_0_s,
        cosmology.omega_matter,
        cosmology.omega_radiation,
        cosmology.omega_lambda,
        cosmology.baryon_to_photon,
        cosmology.hydrogen_mass_fraction,
        cosmology.cmb_temperature_0_k,
    ];
    if values.iter().any(|value| !is_finite(*value))
        || cosmology.hubble_0_s <= 0.0
        || cosmology.omega_matter < 0.0
        || cosmology.omega_radiation < 0.0
        || cosmology.omega_lambda < 0.0
        || cosmology.baryon_to_photon <= 0.0
        || !(0.0..=1.0).contains(&cosmology.hydrogen_mass_fraction)
        || cosmology.hydrogen_mass_fraction == 0.0
        || cosmology.cmb_temperature_0_k <= 0.0
        || fabs(cosmology.omega_matter + cosmology.omega_radiation + cosmology.omega_lambda - 1.0)
            > 1e-6
    {
        return Err(Error::BadCosmology);
    }
    Ok(())
}

fn hydrogen_density(cosmology: Cosmology, redshift: f64) -> Result<f64, Error> {
    let temperature = cosmology.cmb_temperature_0_k * (1.0 + redshift);
    let photon_density = (2.0 * ZETA_3 / (PI * PI)) * pow(K_B * temperature / (H_BAR * C), 3.0);
    let hydrogen_density =
        cosmology.baryon_to_photon * cosmology.hydrogen_mass_fraction * photon_density;
    if !is_finite(photon_density)
        || photon_density <= 0.0
        || !is_finite(hydrogen_density)
        || hydrogen_density <= 0.0
    {
        return Err(Error::NumericalFailure);
    }
    Ok(hydrogen_density)
}

fn hydrogen_binding_j() -> f64 {
    let alpha = 1.0 / helicity_units::ALPHA_INV.value();
    let electron_mass = M_E.value();
    let proton_mass = M_P.value();
    let reduced_mass = electron_mass * proton_mass / (electron_mass + proton_mass);
    0.5 * reduced_mass * C * C * alpha * alpha
}

fn saha_ratio(temperature: f64, hydrogen_density: f64) -> Result<f64, Error> {
    let phase_space = M_E.value() * K_B * temperature / (2.0 * PI * H_BAR * H_BAR);
    let ratio =
        pow(phase_space, 1.5) * exp(-hydrogen_binding_j() / (K_B * temperature)) / hydrogen_density;
    if !is_finite(ratio) || ratio < 0.0 {
        return Err(Error::NumericalFailure);
    }
    Ok(ratio)
}

fn saha_strength(temperature: f64, binding_j: f64, statistical_weight: f64) -> Result<f64, Error> {
    let phase_space = M_E.value() * K_B * temperature / (2.0 * PI * H_BAR * H_BAR);
    let strength =
        statistical_weight * pow(phase_space, 1.5) * exp(-binding_j / (K_B * temperature));
    if !is_finite(strength) || strength < 0.0 {
        return Err(Error::NumericalFailure);
    }
    Ok(strength)
}

fn equilibrium_fraction(ionization_strength: f64, electron_density: f64) -> f64 {
    if ionization_strength <= 0.0 {
        0.0
    } else if ionization_strength >= electron_density {
        1.0 / (1.0 + electron_density / ionization_strength)
    } else {
        let ratio = ionization_strength / electron_density;
        ratio / (1.0 + ratio)
    }
}

/// Return H II, He I, He II, and He III fractions at a shared electron density.
fn composition_fractions(
    electron_density: f64,
    hydrogen_saha_m3: f64,
    helium_first_saha_m3: f64,
    helium_second_saha_m3: f64,
) -> Result<(f64, f64, f64, f64), Error> {
    if !is_finite(electron_density) || electron_density <= 0.0 {
        return Err(Error::NumericalFailure);
    }
    let hydrogen_ionized = equilibrium_fraction(hydrogen_saha_m3, electron_density);
    let helium_first_log = if helium_first_saha_m3 > 0.0 {
        ln(helium_first_saha_m3) - ln(electron_density)
    } else {
        -1.0e300
    };
    let helium_second_log = if helium_second_saha_m3 > 0.0 {
        ln(helium_second_saha_m3) - ln(electron_density)
    } else {
        -1.0e300
    };
    let helium_double_log = helium_first_log + helium_second_log;
    let scale = if helium_first_log > helium_double_log {
        if helium_first_log > 0.0 {
            helium_first_log
        } else {
            0.0
        }
    } else if helium_double_log > 0.0 {
        helium_double_log
    } else {
        0.0
    };
    let neutral_weight = exp(-scale);
    let singly_weight = exp(helium_first_log - scale);
    let doubly_weight = exp(helium_double_log - scale);
    let partition = neutral_weight + singly_weight + doubly_weight;
    let fractions = (
        hydrogen_ionized,
        neutral_weight / partition,
        singly_weight / partition,
        doubly_weight / partition,
    );
    if !is_finite(partition)
        || partition <= 0.0
        || !is_finite(fractions.0)
        || !is_finite(fractions.1)
        || !is_finite(fractions.2)
        || !is_finite(fractions.3)
    {
        return Err(Error::NumericalFailure);
    }
    Ok(fractions)
}

fn saha_fraction(ratio: f64) -> Result<f64, Error> {
    if ratio == 0.0 {
        return Ok(0.0);
    }
    let root = sqrt(ratio * ratio + 4.0 * ratio);
    let fraction = 2.0 * ratio / (root + ratio);
    if !is_finite(fraction) || !(0.0..=1.0).contains(&fraction) {
        return Err(Error::NumericalFailure);
    }
    Ok(fraction)
}

fn hubble(cosmology: Cosmology, redshift: f64) -> Result<f64, Error> {
    let scale = 1.0 + redshift;
    let expansion_squared = cosmology.omega_radiation * pow(scale, 4.0)
        + cosmology.omega_matter * pow(scale, 3.0)
        + cosmology.omega_lambda;
    let value = cosmology.hubble_0_s * sqrt(expansion_squared);
    if !is_finite(expansion_squared)
        || expansion_squared <= 0.0
        || !is_finite(value)
        || value <= 0.0
    {
        return Err(Error::NumericalFailure);
    }
    Ok(value)
}

/// Case-B hydrogen recombination coefficient, m³/s, using the Pequignot fit in `T / 10⁴ K`.
fn case_b_alpha(temperature: f64) -> Result<f64, Error> {
    let scaled_temperature = temperature / 1.0e4;
    let alpha = 1.0e-19 * 4.309 * pow(scaled_temperature, -0.6166)
        / (1.0 + 0.6703 * pow(scaled_temperature, 0.53));
    if !is_finite(alpha) || alpha <= 0.0 {
        return Err(Error::NumericalFailure);
    }
    Ok(alpha)
}

/// Peebles' `dx_H/dz`; the sign follows redshift increasing backwards in time.
fn derivative(cosmology: Cosmology, redshift: f64, ionized: f64) -> Result<f64, Error> {
    if !is_finite(ionized) || !(0.0..=1.0).contains(&ionized) {
        return Err(Error::NumericalFailure);
    }
    let temperature = cosmology.cmb_temperature_0_k * (1.0 + redshift);
    let density = hydrogen_density(cosmology, redshift)?;
    let expansion = hubble(cosmology, redshift)?;
    let alpha_b = case_b_alpha(temperature)?;
    let phase_space = M_E.value() * K_B * temperature / (2.0 * PI * H_BAR * H_BAR);
    let beta_b =
        alpha_b * pow(phase_space, 1.5) * exp(-hydrogen_binding_j() / (4.0 * K_B * temperature));
    let neutral_density = density * (1.0 - ionized);
    let escape_volume_time = pow(LYA_WAVELENGTH_M, 3.0) / (8.0 * PI * expansion);
    let c_factor_numerator = 1.0 + escape_volume_time * TWO_S_DECAY_S * neutral_density;
    let c_factor_denominator =
        1.0 + escape_volume_time * (TWO_S_DECAY_S + beta_b) * neutral_density;
    let c_factor = c_factor_numerator / c_factor_denominator;
    let lyman_alpha_suppression = exp(-0.75 * hydrogen_binding_j() / (K_B * temperature));
    let net_recombination =
        alpha_b * density * ionized * ionized - beta_b * (1.0 - ionized) * lyman_alpha_suppression;
    let value = c_factor * net_recombination / (expansion * (1.0 + redshift));
    if !is_finite(beta_b)
        || beta_b < 0.0
        || !is_finite(c_factor)
        || !(0.0..=1.0).contains(&c_factor)
        || !is_finite(value)
    {
        return Err(Error::NumericalFailure);
    }
    Ok(value)
}

fn rk4_step(cosmology: Cosmology, redshift: f64, ionized: f64, dz: f64) -> Result<f64, Error> {
    let k1 = derivative(cosmology, redshift, ionized)?;
    let k2 = derivative(cosmology, redshift + 0.5 * dz, ionized + 0.5 * dz * k1)?;
    let k3 = derivative(cosmology, redshift + 0.5 * dz, ionized + 0.5 * dz * k2)?;
    let k4 = derivative(cosmology, redshift + dz, ionized + dz * k3)?;
    let next = ionized + (dz / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
    if !is_finite(next) {
        return Err(Error::NumericalFailure);
    }
    Ok(next)
}

fn optical_depth_derivative(
    cosmology: Cosmology,
    redshift: f64,
    electron_fraction: f64,
) -> Result<f64, Error> {
    let density = hydrogen_density(cosmology, redshift)?;
    let expansion = hubble(cosmology, redshift)?;
    let alpha = 1.0 / helicity_units::ALPHA_INV.value();
    let classical_electron_radius = alpha * H_BAR / (M_E.value() * C);
    let thomson_cross_section =
        (8.0 * PI / 3.0) * classical_electron_radius * classical_electron_radius;
    let value =
        C * thomson_cross_section * density * electron_fraction / (expansion * (1.0 + redshift));
    if !is_finite(value) || value < 0.0 {
        return Err(Error::NumericalFailure);
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_HELIUM: HeliumAtomicData = HeliumAtomicData::new(
        "synthetic-helium-ionization-energies",
        "test-1",
        true,
        24.587_4 * 1.602_176_634e-19,
        54.417_8 * 1.602_176_634e-19,
    );

    const TEST_COSMOLOGY: Cosmology = Cosmology::new(
        "synthetic-flat-cosmology",
        "test-1",
        true,
        2.184_285e-18,
        0.315,
        9.2e-5,
        0.684_908,
        6.10e-10,
        0.755,
        2.725_48,
    );

    #[test]
    fn saha_hydrogen_matches_its_equilibrium_identity_and_limits() {
        let at_recombination = saha_hydrogen(BuildProfile::Development, TEST_COSMOLOGY, 1400.0)
            .expect("finite sourced parameters");
        let x = at_recombination.hydrogen_ionized_fraction;
        assert!((0.65..0.66).contains(&x));
        let recovered_ratio = x * x / (1.0 - x);
        assert!(fabs(recovered_ratio / at_recombination.saha_ratio - 1.0) < 2e-14);
        assert_eq!(
            at_recombination.provenance.dataset,
            "synthetic-flat-cosmology"
        );
        assert_eq!(at_recombination.constants_provenance, CONSTANTS_PROVENANCE);

        let early = saha_hydrogen(BuildProfile::Development, TEST_COSMOLOGY, 2000.0)
            .expect("the early gas is ionized");
        assert!(early.hydrogen_ionized_fraction > 0.9999);
        let today = saha_hydrogen(BuildProfile::Development, TEST_COSMOLOGY, 0.0)
            .expect("cold equilibrium is neutral");
        assert_eq!(today.hydrogen_ionized_fraction, 0.0);
    }

    #[test]
    fn coupled_saha_closes_charge_and_resolves_both_helium_ionization_stages() {
        let neutral =
            saha_hydrogen_helium(BuildProfile::Development, TEST_COSMOLOGY, TEST_HELIUM, 0.0)
                .expect("cold H/He equilibrium");
        assert_eq!(neutral.hydrogen_ionized_fraction, 0.0);
        assert_eq!(neutral.helium_neutral_fraction, 1.0);
        assert_eq!(neutral.helium_singly_ionized_fraction, 0.0);
        assert_eq!(neutral.helium_doubly_ionized_fraction, 0.0);
        assert_eq!(neutral.electron_density_m3, 0.0);

        let singly_ionized = saha_hydrogen_helium(
            BuildProfile::Development,
            TEST_COSMOLOGY,
            TEST_HELIUM,
            5_000.0,
        )
        .expect("helium first-ionization epoch");
        assert!(singly_ionized.helium_singly_ionized_fraction > 0.9);
        assert!(singly_ionized.electron_fraction_per_hydrogen > 1.0);

        let doubly_ionized =
            saha_hydrogen_helium(BuildProfile::Release, TEST_COSMOLOGY, TEST_HELIUM, 10_000.0)
                .expect("helium second-ionization epoch");
        assert!(doubly_ionized.helium_doubly_ionized_fraction > 0.99);
        let charge_closure = doubly_ionized.hydrogen_density_m3
            * doubly_ionized.hydrogen_ionized_fraction
            + doubly_ionized.helium_density_m3
                * (doubly_ionized.helium_singly_ionized_fraction
                    + 2.0 * doubly_ionized.helium_doubly_ionized_fraction);
        assert_eq!(doubly_ionized.electron_density_m3, charge_closure);
        assert_eq!(doubly_ionized.atomic_provenance, TEST_HELIUM.provenance());
        assert_eq!(
            doubly_ionized.cosmology_provenance,
            TEST_COSMOLOGY.provenance()
        );
        assert!(doubly_ionized.redistributable);

        let restricted = HeliumAtomicData::new(
            "restricted-helium-data",
            "rev-1",
            false,
            TEST_HELIUM.helium_first_ionization_j,
            TEST_HELIUM.helium_second_ionization_j,
        );
        assert_eq!(
            saha_hydrogen_helium(BuildProfile::Release, TEST_COSMOLOGY, restricted, 10_000.0,),
            Err(Error::NotRedistributable("restricted-helium-data"))
        );
        let bad_order = HeliumAtomicData::new(
            "test-helium-data",
            "rev-1",
            true,
            55.0 * 1.602_176_634e-19,
            24.0 * 1.602_176_634e-19,
        );
        assert_eq!(
            saha_hydrogen_helium(
                BuildProfile::Development,
                TEST_COSMOLOGY,
                bad_order,
                10_000.0,
            ),
            Err(Error::BadAtomicData)
        );
    }

    #[test]
    fn peebles_history_builds_a_source_gated_visibility_profile() {
        let mut output = [RecombinationPoint::default(); 3000];
        let mut workspace = [RecombinationPoint::default(); 3000];
        let result = peebles_history(
            BuildProfile::Release,
            TEST_COSMOLOGY,
            1450.0,
            0.0,
            0.5,
            &mut output,
            &mut workspace,
        )
        .expect("the hydrogen transition should integrate");
        assert_eq!(result.points, 2901);
        assert!((1000.0..=1150.0).contains(&result.visibility_peak_redshift));
        assert!(result.visibility_peak_electron_fraction > 0.05);
        assert!(result.visibility_peak_electron_fraction < 0.3);
        assert!(result.initial_optical_depth > 5.0);
        assert_eq!(output[0].redshift, 1450.0);
        assert_eq!(output[result.points - 1].redshift, 0.0);
        assert_eq!(output[result.points - 1].optical_depth, 0.0);
        assert!(
            output[0].hydrogen_ionized_fraction
                > output[result.points - 1].hydrogen_ionized_fraction
        );
        for pair in output[..result.points].windows(2) {
            assert!(pair[0].redshift > pair[1].redshift);
            assert!(pair[0].optical_depth >= pair[1].optical_depth);
        }
        assert_eq!(result.provenance, TEST_COSMOLOGY.provenance());
        assert_eq!(result.constants_provenance, CONSTANTS_PROVENANCE);
    }

    #[test]
    fn refining_the_redshift_step_stabilizes_the_visibility_peak() {
        let mut output = [RecombinationPoint::default(); 6000];
        let mut workspace = [RecombinationPoint::default(); 6000];
        let coarse = peebles_history(
            BuildProfile::Development,
            TEST_COSMOLOGY,
            1450.0,
            0.0,
            0.5,
            &mut output,
            &mut workspace,
        )
        .expect("coarse transition profile");
        let fine = peebles_history(
            BuildProfile::Development,
            TEST_COSMOLOGY,
            1450.0,
            0.0,
            0.25,
            &mut output,
            &mut workspace,
        )
        .expect("refined transition profile");
        let redshift_shift = fabs(coarse.visibility_peak_redshift - fine.visibility_peak_redshift);
        assert!(redshift_shift <= 0.5);
        assert!(
            fabs(coarse.visibility_peak_electron_fraction - fine.visibility_peak_electron_fraction)
                < 0.01
        );
    }

    #[test]
    fn peebles_history_refuses_bad_sources_ranges_and_short_buffers_atomically() {
        let gated = Cosmology::new(
            "gated-cosmology",
            "draft",
            false,
            f64::NAN,
            0.315,
            9.2e-5,
            0.684_908,
            6.10e-10,
            0.755,
            2.725_48,
        );
        assert_eq!(
            saha_hydrogen(BuildProfile::Release, gated, 1400.0),
            Err(Error::NotRedistributable("gated-cosmology"))
        );

        let sentinel = [RecombinationPoint {
            redshift: 17.0,
            hydrogen_ionized_fraction: 0.25,
            electron_fraction: 0.25,
            optical_depth: 4.0,
            visibility_per_redshift: 5.0,
        }; 8];
        let mut output = sentinel;
        let mut workspace = [RecombinationPoint::default(); 8];
        assert_eq!(
            peebles_history(
                BuildProfile::Release,
                TEST_COSMOLOGY,
                1450.0,
                0.0,
                0.5,
                &mut output,
                &mut workspace,
            ),
            Err(Error::OutputTooSmall {
                needed: 2901,
                available: 8
            })
        );
        assert_eq!(output, sentinel);

        let mut full_output = [sentinel[0]; 3000];
        let before_full_output = full_output;
        let mut short_workspace = [RecombinationPoint::default(); 8];
        assert_eq!(
            peebles_history(
                BuildProfile::Release,
                TEST_COSMOLOGY,
                1450.0,
                0.0,
                0.5,
                &mut full_output,
                &mut short_workspace,
            ),
            Err(Error::WorkspaceTooSmall {
                needed: 2901,
                available: 8
            })
        );
        assert_eq!(full_output, before_full_output);

        assert_eq!(
            peebles_history(
                BuildProfile::Release,
                TEST_COSMOLOGY,
                1700.0,
                0.0,
                0.5,
                &mut output,
                &mut workspace,
            ),
            Err(Error::BadRedshiftRange)
        );
        assert_eq!(output, sentinel);
    }
}
