//! # `helicity-laws` — the laws, and the observables that follow from them
//!
//! `docs/IMPLEMENTATION.md` §3 gives a crate one reason to exist: a new claim on the dependency graph. This one's
//! claim is that a *spectrum* is something the code computes, not something it looks up.
//!
//! [`hydrogen`] integrates the radial Coulomb equation and takes the bound states from the sign changes of the
//! solution — the closed form appears in the tests as an oracle and nowhere else. [`hyperfine`] assembles the
//! 21 cm line out of measured magnetic moments and the wavefunction at the origin, and states its known gap to
//! the measurement instead of absorbing it.
//!
//! [`nuclear`] is the first code of M1 (B4): masses that carry their table, Q-values that refuse a mixture of
//! tables, and a one-zone network whose every link is a balanced reaction, so the inventory cannot be created
//! or destroyed by a typo. It computes nothing it does not have a provenance for.
//!
//! [`recombination`] is an early B6 thermal-history rung: source-tagged hydrogen Saha equilibrium, a coupled
//! hydrogen/helium three-stage Saha composition, a one-level hydrogen Peebles recombination evolution, and a
//! Thomson visibility curve from explicit cosmological inputs. The helium extension is equilibrium-only; helium
//! kinetics, reionization, spectral distortions, and acoustic perturbations remain outside this model.
//!
//! [`stellar`] is an early B7 structure rung: a dimensionless Lane–Emden profile, conditionally scaled with explicit
//! polytropic inputs and measured `G`, plus source-gated fully ionized ideal-gas and per-channel gross nuclear-power
//! helpers. Radial power evaluation requires source-declared reaction mapping, low-energy behavior, and adequate
//! upper-energy coverage, and an explicit spherical volume integral of gross power and mass with cumulative radial
//! outputs. These remain conditional source/profile results: no stellar network, deposition/transport, calibration,
//! or solar observable is supplied.
//!
//! [`star`] burns a supplied standard solar model with [`fusion`] (SF-III S-factors, screening) and reads off the
//! luminosity, neutrino fluxes and irradiance; [`neutrino`] takes the neutrinos to a detector through matter
//! oscillation; [`surface`] turns irradiance into ground temperature and Planck radiation; [`instrument`] is what
//! a player reads any of them with.
//!
//! M2 lands as three files. [`atom`] is a Kohn–Sham atom in the spherical approximation — a logarithmic mesh, a
//! shooting solver for the Schrödinger and Dirac radial equations, and a self-consistent loop with Pulay
//! extrapolation that falls back to plain damped mixing whenever an extrapolated potential loses a bound state;
//! every Z = 1…92 converges in LDA and in the relativistic LDA, held to dftatom's converged totals by
//! `tests/atom_reference.rs`. [`xc`] evaluates the functionals (LSDA, relativistic LDA, PBE) on dual numbers so
//! the potential is the derivative of the energy by construction, and [`linalg`] is the run-time-sized symmetric
//! eigensolver the Dirac second-variation branch needs. The occupation search promotes electrons out of
//! the Madelung filling until no move lowers the total energy, which is how the Cr/Cu and palladium
//! exceptions come out of solved energies instead of table corrections. The ionisation ladder and
//! molecules are not here yet.
//!
//! The ensemble half of B2 lands here too, in its own files: [`rng`] is a seeded SplitMix64 so every statistical
//! claim in this repository is reproducible from its seed, [`planck`] is the blackbody distribution with its mode
//! solved and its integral held to `π⁴/15`, and [`ensemble`] is the histogram and KL machinery that turns draws
//! into a gate that can fail. A new phenomenon is a new file in this crate, never a new crate.

#![no_std]

extern crate alloc;

pub mod atom;
pub mod basis;
pub mod bell;
pub mod burning;
/// [`thermo`]: phase change by the enthalpy method (latent heat at fixed temperature) and
/// finite heat sources that run out — the conserving replacement for threshold-flip phase
/// change and forced-temperature flames. [`combustion`]: Gibbs equilibrium over the seven
/// burning species and adiabatic flame temperatures from tabulated formation enthalpies.
pub mod combustion;
pub mod contraction;
pub mod diffusion;
pub mod ecp;
pub mod ensemble;
pub mod eos;
pub mod evolve;
pub mod fusion;
pub mod gaussian;
pub mod gaussian_rhf;
pub mod generated_table;
pub mod h2;
pub mod hydrogen;
pub mod hyperfine;
pub mod instrument;
pub mod lattice_four;
pub mod linalg;
pub mod mp2;
pub mod neutrino;
pub mod nuclear;
pub mod opacity;
pub mod optics;
pub mod periodic;
pub mod planck;
pub mod recombination;
pub mod rhf;
pub mod rng;
pub mod scf;
pub mod spheroid;
pub mod star;
pub mod state;
pub mod stellar;
pub mod structure;
pub mod surface;
pub mod tda;
pub mod thermo;
pub mod two_slit;
pub mod xc;

pub use basis::{
    basis, basis_cartesian, read as read_basis, read_cartesian as read_basis_cartesian, Basis,
    BasisError, BasisSource, Element, Harmonic, Shell,
};
pub use bell::{chsh, optimal_chsh, sampled_chsh, visibility_threshold};
pub use h2::{solve as solve_h2, H2};
pub use hydrogen::{air_wavelength, energy, h_alpha_air, lyman_alpha, wavelength};
pub use hyperfine::{hydrogen_21cm_hz, psi_squared_at_origin};
pub use mp2::{correlation as solve_mp2, Mp2};
pub use nuclear::endf::{cross_section, identity, section, Identity, Tab1};
pub use nuclear::endf::{number, EndfError, Interp, Point, Region, Table};
pub use nuclear::network::{
    beta_minus_channels_from, BetaChannelError, Channel as NetworkChannel, ChannelError,
    Error as NetworkError, Network as ReactionNetwork, MAX_CHANNEL_PRODUCTS, MAX_NETWORK_CHANNELS,
};
pub use nuclear::rate::{
    rate_constant, rate_nodes, rate_table_from, reduced_mass, thermal_average,
};
pub use nuclear::rate::{
    Average, CrossSectionSource, EndfCrossSectionSource, EndfSourceError, HighEnergyTail,
    LowEnergyTail, RateConstant, RateError, RateTable, SectionMetadata, MAX_REDUCED_ENERGY,
};
pub use nuclear::{
    admits, decay_constant, link_rate, q_value, q_value_from, Branch, BuildProfile, Chain,
    DecayError, DecaySource, HalfLife, Licenced, Link, Mass, MassError, NuclideSource, Provenance,
    QValue, MAX_CHAIN_SPECIES, MAX_NETWORK_SPECIES,
};
pub use planck::{peak_frequency_hz, peak_x, Cdf};
pub use recombination::{peebles_history, saha_hydrogen, saha_hydrogen_helium};
pub use recombination::{
    Cosmology as RecombinationCosmology, Error as RecombinationError,
    HeliumAtomicData as RecombinationHeliumAtomicData,
};
pub use recombination::{
    History as RecombinationHistory, RecombinationPoint, SahaCompositionState, SahaState,
};
pub use rhf::solve as solve_rhf;
pub use rng::Rng;
pub use scf::{solve as solve_scf, Solution};
pub use state::Density;
pub use stellar::{
    dimensionalize as dimensionalize_lane_emden, gross_reaction_power,
    gross_reaction_power_profile, ideal_gas_polytrope, ideal_gas_profile,
    integrate as integrate_lane_emden, integrate_gross_luminosity,
};
pub use stellar::{
    ChannelLuminosity as StellarChannelLuminosity, Composition as StellarComposition,
    DimensionalPoint as StellarDimensionalPoint, DimensionalSolution as StellarDimensionalSolution,
    GrossLuminosity as StellarGrossLuminosity, IdealGasPolytrope, IdealGasProfile,
    LuminosityPoint as StellarLuminosityPoint, ReactionChannel as StellarReactionChannel,
    ReactionPower as StellarReactionPower, ReactionPowerProfile as StellarReactionPowerProfile,
    ReactionPowerProfilePoint as StellarReactionPowerProfilePoint,
    SourcedReactionChannel as SourcedStellarReactionChannel,
    SpeciesFraction as StellarSpeciesFraction, ThermalPoint as StellarThermalPoint,
};
pub use stellar::{Error as StellarError, Point as StellarPoint, Solution as StellarSolution};
