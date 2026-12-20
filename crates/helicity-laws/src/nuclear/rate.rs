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
//! **⟨σv⟩ is a volume rate, and a link is a per-second one.** A network link carries λ in s⁻¹, so the last
//! multiplication this module owes is by the number density of the species the reaction runs against: the
//! [`RateConstant`] below is `λ = n·⟨σv⟩`, and its documentation states the assumption that buys — the bath is a
//! reservoir, not a species in the inventory, so the constant is exact only while the reaction does not deplete
//! it.
//!
//! **Two closed forms anchor the arithmetic, and both are tests.** A constant cross-section must average to
//! `σ·√(8kT/πμ)`, and a `1/v` cross-section must average to a **constant, independent of temperature** — the
//! reason `(n,γ)` rates look flat over decades of kT. Neither needs a table from outside the repository, which is
//! what makes them usable as checks rather than as citations.

use core::f64::consts::PI;

use helicity_dmath::{exp, fabs, is_finite, sqrt};
use helicity_state::{Nuclide, Reaction};
use helicity_units::{ATOMIC_MASS_UNIT, ELEMENTARY_CHARGE};

use super::endf::{cross_section, identity, EndfError, Interp, Point, Region, Table};
use super::{admits, BuildProfile, Licenced, Link, Provenance};

/// One barn in square metres.
const BARN_M2: f64 = 1.0e-28;

/// Where the integral stops, in units of `x = E/kT`.
///
/// Upper integration limit in units of `E/kT`; sourced sections must cover this for stellar power use. The
/// omitted high-energy contribution is not silently ignored: `thermal_average` reports an explicit relative bound
/// under a declared constant-above-last extension, and source-backed paths refuse unmodeled tails.
pub const MAX_REDUCED_ENERGY: f64 = 40.0;
const X_MAX: f64 = MAX_REDUCED_ENERGY;

/// The relative change between refinements below which the answer is taken as converged.
const TOLERANCE: f64 = 1.0e-12;

/// How many doublings of the sampling the refinement is allowed before it reports what it has.
const MAX_LEVEL: u32 = 8;

/// The relative quadrature error above which a rate node is refused rather than tabulated.
///
/// Loose by four orders against anything the quadrature has been measured to deliver, because it is a policy
/// rather than an accuracy claim: a rate table is only as good as its worst node, and a node the refinement
/// did not converge is a number whose error nobody can quote. Stellar source terms use the same gate.
pub const NODE_TOLERANCE: f64 = 1.0e-9;

/// Why a thermal average was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RateError {
    /// A temperature that is not a positive finite number of electronvolts.
    BadTemperature,
    /// A reduced mass that is not a positive finite number of atomic mass units.
    BadMass,
    /// A caller's buffer too small for the temperatures asked for: the number is how much it needed.
    ShortBuffer(usize),
    /// A temperature outside the range a rate table covers. Refused rather than clamped: a clamped rate would
    /// change a star's luminosity without telling anyone.
    OutsideRange,
    /// A node whose refinement estimate plus omitted-tail bound exceeds the accepted tolerance.
    NotConverged,
    /// A table refused by the file's own rules — decreasing temperatures, a log axis over a non-positive node,
    /// a region that does not land on the last point. Carried as [`EndfError`] rather than re-described, so a
    /// rate table and a cross-section table cannot disagree about what they refuse.
    BadTable(EndfError),
    /// A source that does not hold the section that was asked for.
    NoSuchSection,
    /// A cross-section table contains a negative energy or value.
    BadCrossSection,
    /// A non-redistributable source was requested by a release build.
    NotRedistributable(&'static str),
    /// A section source did not provide a semantic mapping and explicit low-energy behavior.
    MissingSectionMetadata,
    /// The section source did not assert zero cross-section below the first tabulated point.
    UnsupportedLowEnergyTail,
    /// The section source did not assert a constant extension above the last tabulated point.
    UnsupportedHighEnergyTail,
    /// The section ends before the requested quadrature window.
    InsufficientCoverage {
        /// Temperature node in eV.
        temperature_ev: f64,
        /// Required upper integration energy in eV.
        required_ev: f64,
        /// Last tabulated energy in eV.
        available_ev: f64,
    },
    /// All positive cross-section support lies above the finite `40 kT` integration cutoff.
    SupportBeyondCutoff {
        /// The finite integration cutoff in eV.
        cutoff_ev: f64,
        /// First tabulated energy with positive cross-section above that cutoff.
        first_positive_ev: f64,
    },
    /// A number density that is not positive and finite. Refused rather than carried as a zero rate, which is
    /// the same refusal [`ChainError::BadRate`](super::ChainError::BadRate) makes one multiplication later —
    /// here it can name the density, which is the input that was wrong.
    BadDensity,
}

/// ⟨σv⟩ at one temperature, with the error it carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Average {
    /// ⟨σv⟩ in m³ s⁻¹.
    pub sigma_v: f64,
    /// Relative change between the final two quadrature refinements; this is an empirical quadrature estimate.
    pub error: f64,
    /// Conservative relative bound for the omitted `E/kT > 40` tail, assuming constant extension above the last
    /// tabulated point and using the maximum tabulated tail cross-section as its envelope.
    pub relative_tail_bound: f64,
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
        let clipped = edge > u_max;
        let high = if clipped { u_max } else { edge };
        let width = high - low;
        let sigma_high = if clipped {
            table.xs(X_MAX * kt_ev)
        } else {
            point.sigma
        };
        total += simpson(
            table,
            kt_ev,
            low,
            high,
            previous.sigma,
            sigma_high,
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

/// Validate cross-section domain and the actual support of the finite integration window.
fn validate_rate_window(table: &Table, kt_ev: f64) -> Result<(), RateError> {
    if !is_finite(kt_ev) || kt_ev <= 0.0 {
        return Err(RateError::BadTemperature);
    }
    let points = table.points();
    if points
        .iter()
        .any(|point| point.e < 0.0 || point.sigma < 0.0)
    {
        return Err(RateError::BadCrossSection);
    }
    let required_ev = MAX_REDUCED_ENERGY * kt_ev;
    if !is_finite(required_ev) {
        return Err(RateError::BadTemperature);
    }
    let available_ev = points[points.len() - 1].e;
    if available_ev < required_ev {
        return Err(RateError::InsufficientCoverage {
            temperature_ev: kt_ev,
            required_ev,
            available_ev,
        });
    }
    // A linearly interpolated threshold can begin between two knots: its positive endpoint may be above the
    // cutoff even though the interpolant is already positive below it. Check the interpolated cutoff value as well
    // as the knots so that such partial in-window support is not misclassified as entirely beyond the cutoff.
    let has_support_inside = points
        .iter()
        .any(|point| point.e <= required_ev && point.sigma > 0.0)
        || table.xs(required_ev) > 0.0;
    if !has_support_inside {
        if let Some(point) = points
            .iter()
            .find(|point| point.e > required_ev && point.sigma > 0.0)
        {
            return Err(RateError::SupportBeyondCutoff {
                cutoff_ev: required_ev,
                first_positive_ev: point.e,
            });
        }
    }
    Ok(())
}

/// Bound the omitted tail integral by the maximum cross-section at/above the cutoff and through the constant tail.
fn relative_tail_bound(table: &Table, kt_ev: f64, integral_value: f64) -> f64 {
    let cutoff_ev = MAX_REDUCED_ENERGY * kt_ev;
    let mut max_sigma = table.xs(cutoff_ev);
    if !is_finite(max_sigma) || max_sigma < 0.0 || !is_finite(integral_value) {
        return f64::INFINITY;
    }
    for point in table.points() {
        if point.e > cutoff_ev && point.sigma > max_sigma {
            max_sigma = point.sigma;
        }
    }
    let absolute_bound = max_sigma * (MAX_REDUCED_ENERGY + 1.0) * exp(-MAX_REDUCED_ENERGY);
    if integral_value > 0.0 {
        absolute_bound / integral_value
    } else if absolute_bound == 0.0 {
        0.0
    } else {
        f64::INFINITY
    }
}

/// ⟨σv⟩ for a Maxwellian at `kt_ev`, from a table whose energies are in electronvolts.
///
/// The finite quadrature covers `[0, 40 kT]`; outside that interval this routine assumes zero below the first
/// tabulated point and a constant extension above the last, matching [`Table::xs`]. It reports a relative upper
/// bound on the omitted `E/kT > 40` contribution using the largest cross-section at/above the cutoff and the
/// analytic Maxwellian tail integral. Source-backed paths additionally require explicit metadata for both
/// extensions. If every positive tabulated point lies beyond the cutoff, it refuses rather than report a converged
/// zero for a nonzero above-threshold channel.
///
/// # Errors
///
/// [`RateError::BadTemperature`] for a temperature that is not positive and finite,
/// [`RateError::BadMass`] for a reduced mass that is not, [`RateError::BadCrossSection`] for negative table
/// energies or values, [`RateError::InsufficientCoverage`] when the table ends before `40 kT`, or
/// [`RateError::SupportBeyondCutoff`] when all positive support begins beyond that cutoff.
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
    validate_rate_window(table, kt_ev)?;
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
    let relative_tail_bound = relative_tail_bound(table, kt_ev, last);
    Ok(Average {
        sigma_v: BARN_M2 * prefactor * last,
        error,
        relative_tail_bound,
    })
}

/// ⟨σv⟩ tabulated against temperature: the shape a network reads.
///
/// A [`Table`] is unitless by construction — its axes are "energy" and "cross-section" only because that is what
/// ENDF's `MF=3` is — so a rate table is the same type with the units stamped on the outside, and with two
/// deliberate differences in behaviour.
///
/// **Asking outside the tabulated range is refused.** A cross-section table clamps (`Table::xs` returns the last
/// value above the last point), which is right for σ and wrong for a rate, where the clamped value would change a
/// star's luminosity and say nothing about it.
///
/// **There is no constructor without a [`Provenance`].** A rate is a number a star is built from, and this
/// repository does not publish numbers whose table cannot be named — the argument [`Mass`](super::Mass) already
/// makes for a mass, applied to the path a network actually runs down. The refusals about the nodes are the
/// file's own, carried as [`EndfError`] inside [`RateError::BadTable`], so a rate table and a cross-section table
/// cannot disagree about what a log axis may contain.
pub struct RateTable<'a> {
    nodes: &'a [Point],
    law: Interp,
    provenance: Provenance,
}

impl<'a> RateTable<'a> {
    /// A rate table over `nodes` — `(kT in electronvolts, ⟨σv⟩ in m³ s⁻¹)` — interpolating by `law`, with the
    /// cross-section table it came from.
    ///
    /// # Errors
    ///
    /// [`RateError::BadTable`] with whatever [`Table::new`] refused about the nodes.
    pub fn new(nodes: &'a [Point], law: Interp, provenance: Provenance) -> Result<Self, RateError> {
        let region = [Region::new(nodes.len(), law)];
        Table::new(nodes, &region).map_err(RateError::BadTable)?;
        Ok(RateTable {
            nodes,
            law,
            provenance,
        })
    }

    /// ⟨σv⟩ at `kt_ev` in m³ s⁻¹.
    ///
    /// The table is rebuilt from the nodes on each call rather than stored, because a [`Table`] borrows its
    /// regions and a `RateTable` cannot borrow its own field; what it costs is one validation pass over the
    /// nodes, which is a few dozen comparisons beside the search that follows.
    ///
    /// # Errors
    ///
    /// [`RateError::OutsideRange`] for a temperature below the first node, above the last, or not a number —
    /// the table cannot answer a question it does not cover, and saying so is the answer.
    pub fn at(&self, kt_ev: f64) -> Result<f64, RateError> {
        let region = [Region::new(self.nodes.len(), self.law)];
        let table = Table::new(self.nodes, &region).map_err(RateError::BadTable)?;
        table.at(kt_ev).ok_or(RateError::OutsideRange)
    }

    /// The dataset and revision the cross-section table came from.
    pub fn provenance(&self) -> Provenance {
        self.provenance
    }

    /// The nodes, as `(kT in electronvolts, ⟨σv⟩ in m³ s⁻¹)`.
    pub fn nodes(&self) -> &'a [Point] {
        self.nodes
    }

    /// `λ = n·⟨σv⟩` at `kt_ev`, in s⁻¹, carrying this table's provenance.
    ///
    /// The same multiplication [`rate_constant`] makes, with one difference that is the reason it exists
    /// separately: an ⟨σv⟩ read *between* two nodes has no measured error, so `relative_error` is `None`. A
    /// table that quoted its nodes' quadrature error here would be quoting an error for an interval it never
    /// integrated.
    ///
    /// # Errors
    ///
    /// [`RateError::OutsideRange`] as [`RateTable::at`] — the table is asked first — and then
    /// [`RateError::BadDensity`] from the division's other half.
    pub fn rate_constant(&self, kt_ev: f64, density_m3: f64) -> Result<RateConstant, RateError> {
        let sigma_v = self.at(kt_ev)?;
        bathed(sigma_v, density_m3, self.provenance)
    }
}

/// A rate constant in s⁻¹: `λ = n·⟨σv⟩`, which is what a [`Link`] carries and a `Chain` steps.
///
/// This is where B4's two halves meet. A decay already has a per-second constant — [`link_rate`](super::link_rate)
/// divides a half-life — but a reaction on a bath does not, because ⟨σv⟩ is a **volume** rate in m³ s⁻¹ and a link
/// is a per-second one. The conversion is one multiplication by the density of the species the reaction runs
/// against, and this type is that multiplication with the table's name attached.
///
/// **The bath is not in the inventory.** For `n + ⁵⁶Fe → ⁵⁷Fe + γ` the neutron is a reservoir: its density is an
/// input, so the constant is exact only while the reaction does not deplete it. That is a modelling assumption,
/// and it is written here rather than buried in a factor that would have to change with time — a [`Link`] carries
/// a constant, so anything that is not constant does not belong in one. A chain that consumes its bath needs a
/// multi-reactant mass-action network; the current [`super::network::Network`] intentionally supports one-parent
/// first-order channels only.
///
/// **The error is the average's, or absent.** A positive density scales a value and its relative error together,
/// so the measured refinement change plus the omitted-tail bound pass through unchanged; it is `None` when the
/// ⟨σv⟩ came from a [`RateTable`], where interpolation error has not been measured here. A rate constant that
/// guessed one would be the first number in this module with nothing behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RateConstant {
    /// The rate constant, per second.
    pub per_second: f64,
    /// The relative error of the ⟨σv⟩ behind it, when one was measured.
    pub relative_error: Option<f64>,
    /// The dataset and revision the ⟨σv⟩ came from.
    pub provenance: Provenance,
}

impl<'a> RateConstant {
    /// The link a network runs: this constant, between the two species its own reaction names.
    ///
    /// The reaction is an argument rather than a field because it borrows the caller's nuclides, and the indices
    /// are the caller's too — [`Chain::new`](super::Chain) is what checks them against the inventory and against
    /// the reaction, so the two ways a link can be wrong are refused by the code that can see both ends.
    pub fn link(&self, reaction: Reaction<'a>, from: usize, to: usize) -> Link<'a> {
        Link::new(reaction, from, to, self.per_second)
    }
}

/// `λ = n·⟨σv⟩`: a rate constant in s⁻¹ from an average in m³ s⁻¹ and a density in m⁻³.
///
/// # Errors
///
/// [`RateError::BadDensity`] for a density that is not positive and finite. A zero would be a link that never
/// runs — which [`Chain::new`](super::Chain) refuses anyway — and a negative or infinite one is not a reading at
/// all; refusing here names the density, where the chain could only name the rate it produced.
pub fn rate_constant(
    average: Average,
    density_m3: f64,
    provenance: Provenance,
) -> Result<RateConstant, RateError> {
    let mut constant = bathed(average.sigma_v, density_m3, provenance)?;
    constant.relative_error = Some(average.error + average.relative_tail_bound);
    Ok(constant)
}

/// The multiplication both constructors share, with no error claim — the caller adds one if it has one.
fn bathed(
    sigma_v: f64,
    density_m3: f64,
    provenance: Provenance,
) -> Result<RateConstant, RateError> {
    if !is_finite(density_m3) || density_m3 <= 0.0 {
        return Err(RateError::BadDensity);
    }
    Ok(RateConstant {
        per_second: sigma_v * density_m3,
        relative_error: None,
        provenance,
    })
}

/// How a sourced section defines energies below its first tabulated point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowEnergyTail {
    /// The source explicitly asserts that the cross-section is zero below the first tabulated energy.
    ZeroBelowFirst,
    /// The source does not provide a low-energy extension; use requires a separate model.
    RequiresModel,
}

/// How a sourced section behaves above its last tabulated energy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighEnergyTail {
    /// The source explicitly accepts a constant extension above the final tabulated point.
    ConstantAboveLast,
    /// The source provides no high-energy extension model.
    RequiresModel,
}

/// A cross-section section's declared reaction identity and low- and high-energy extension assumptions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionMetadata<'a> {
    /// The balanced reaction represented by this section, as declared by its source adapter.
    pub reaction: Reaction<'a>,
    /// Source statement about energies below the first tabulated point.
    pub low_energy_tail: LowEnergyTail,
    /// Source statement about energies above the last tabulated point.
    pub high_energy_tail: HighEnergyTail,
}

impl<'a> SectionMetadata<'a> {
    /// Metadata accompanying one identified reaction section.
    pub const fn new(
        reaction: Reaction<'a>,
        low_energy_tail: LowEnergyTail,
        high_energy_tail: HighEnergyTail,
    ) -> Self {
        Self {
            reaction,
            low_energy_tail,
            high_energy_tail,
        }
    }
}

/// A cross-section source: the files a rate can come from, behind the same gate as a mass.
///
/// The shape is [`NuclideSource`](super::NuclideSource)'s, for the same reason: `DATA-LICENSING.md` §6.2 decided
/// that ENDF/B-VIII.0 is `OPEN` and that AME2020, NUBASE2020 and REACLIB arrive as the player's own files, so a
/// `const` table would ship in the binary and the decision would be false. A trait the caller implements keeps
/// it true — there is no install function, no registry, and the crate is `no_std`, so a backend has nowhere to
/// live but the caller's hands.
pub trait CrossSectionSource: Licenced {
    /// The dataset's name, as the class gate names it (`src/classes.json`).
    fn dataset(&self) -> &'static str;
    /// The revision, as the distributor states it.
    fn revision(&self) -> &'static str;
    /// The section for `(mat, mt)` — the file's own identity numbers, `2631` and `102` for ⁵⁶Fe capture.
    fn section(&self, mat: i32, mt: i32) -> Option<Table<'_>>;
    /// Semantic reaction mapping and low-energy assumption for a sourced section.
    ///
    /// `rate_table_from` requires this metadata to check low-energy behavior and temperature-window coverage; the
    /// stellar power kernel additionally compares the mapped reaction against the caller's balanced channel.
    /// Implementations should return the reaction identified by their own section index, not simply echo a caller's
    /// requested reaction. The lower-level `rate_nodes` arithmetic has no source and leaves these assumptions to
    /// its caller.
    fn metadata(&self, _mat: i32, _mt: i32) -> Option<SectionMetadata<'_>> {
        None
    }
}

/// Why an ENDF section could not be promoted to a licensed cross-section source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EndfSourceError {
    /// Dataset or revision provenance was empty.
    BadProvenance,
    /// A Release build attempted to parse a gated section.
    NotRedistributable(&'static str),
    /// The section's first record did not match the requested `(MAT, MF=3, MT)` identity.
    BadIdentity,
    /// This adapter currently accepts neutron-induced data only.
    UnsupportedProjectile(Nuclide),
    /// The ZA field could not identify one physical target nuclide.
    BadTarget,
    /// A parsed cross-section point had negative energy or cross-section.
    BadCrossSection,
    /// Only neutron-induced MT=16 `(n,2n)`, MT=102 `(n,γ)`, and MT=103–107 light-ejectile mappings are derived
    /// by this adapter.
    UnsupportedReaction(i32),
    /// The section's TAB1 data or interpolation structure was invalid.
    BadTable(EndfError),
}

/// A parsed ENDF MF=3 section with source-bound identity, reaction mapping, and provenance.
///
/// This adapter does not embed evaluated data. The caller supplies the exact section bytes and caller-owned parse
/// buffers; the first record's MAT/MF/MT and the TAB1 ZA are checked and used to construct its target mapping. The
/// caller must also pass the incident particle from the enclosing evaluation context: this adapter accepts neutrons
/// only, because MF=3/MT alone does not identify the projectile sublibrary. It derives only the audited MT=16
/// `(n,2n)`, MT=102 radiative-capture, and MT=103–107 light-ejectile mappings; unsupported MTs are refused rather
/// than guessed. Both below-first and above-last energy behavior are mandatory, explicit modeling claims from the
/// caller.
pub struct EndfCrossSectionSource<'a> {
    mat: i32,
    mt: i32,
    dataset: &'static str,
    revision: &'static str,
    redistributable: bool,
    table: Table<'a>,
    reactants: [helicity_state::Nuclide; 2],
    products: [helicity_state::Nuclide; 3],
    product_count: usize,
    low_energy_tail: LowEnergyTail,
    high_energy_tail: HighEnergyTail,
}

impl<'a> EndfCrossSectionSource<'a> {
    /// Validate and parse one exact ENDF MF=3 section into caller-owned buffers.
    ///
    /// Both tail policies are explicit because ENDF tabulation does not by itself justify extrapolation outside
    /// the tabulated range. A Release build is refused before the section bytes are inspected if
    /// `redistributable` is false; the stored claim is checked again by each later source-consuming API.
    ///
    /// # Errors
    ///
    /// [`EndfSourceError::BadProvenance`] for empty source names, [`EndfSourceError::NotRedistributable`] for a
    /// gated Release input, [`EndfSourceError::UnsupportedProjectile`] for a non-neutron evaluation,
    /// [`EndfSourceError::BadIdentity`] when the record identity differs from the requested section,
    /// [`EndfSourceError::BadTarget`] for an invalid ZA, [`EndfSourceError::BadCrossSection`] for negative
    /// energies or values, [`EndfSourceError::UnsupportedReaction`] for MT codes not mapped by this adapter, and
    /// [`EndfSourceError::BadTable`] for an invalid ENDF section or caller buffer.
    #[allow(clippy::too_many_arguments)] // section identity, provenance, tail claim, and caller-owned parse buffers
    pub fn parse(
        profile: BuildProfile,
        section_text: &str,
        incident_projectile: Nuclide,
        mat: i32,
        mt: i32,
        dataset: &'static str,
        revision: &'static str,
        redistributable: bool,
        low_energy_tail: LowEnergyTail,
        high_energy_tail: HighEnergyTail,
        points: &'a mut [Point],
        regions: &'a mut [Region],
    ) -> Result<Self, EndfSourceError> {
        if dataset.is_empty() || revision.is_empty() {
            return Err(EndfSourceError::BadProvenance);
        }
        if profile == BuildProfile::Release && !redistributable {
            return Err(EndfSourceError::NotRedistributable(dataset));
        }
        if incident_projectile != Nuclide::NEUTRON {
            return Err(EndfSourceError::UnsupportedProjectile(incident_projectile));
        }
        if mat <= 0 || mt <= 0 {
            return Err(EndfSourceError::BadIdentity);
        }
        let mut has_record = false;
        for line in section_text.lines().filter(|line| !line.trim().is_empty()) {
            let id = identity(line).ok_or(EndfSourceError::BadIdentity)?;
            if (id.mat, id.mf, id.mt) != (mat, 3, mt) {
                return Err(EndfSourceError::BadIdentity);
            }
            has_record = true;
        }
        if !has_record {
            return Err(EndfSourceError::BadIdentity);
        }
        let parsed =
            cross_section(section_text, points, regions).map_err(EndfSourceError::BadTable)?;
        if points[..parsed.points]
            .iter()
            .any(|point| point.e < 0.0 || point.sigma < 0.0)
        {
            return Err(EndfSourceError::BadCrossSection);
        }
        let za = parsed.za;
        if !is_finite(za) || za <= 0.0 || za > 99_999.0 {
            return Err(EndfSourceError::BadTarget);
        }
        let za_integer = za as u32;
        if za_integer as f64 != za {
            return Err(EndfSourceError::BadTarget);
        }
        let za = za_integer;
        let proton_number = (za / 1_000) as u16;
        let mass_number = (za % 1_000) as u16;
        if mass_number == 0
            || proton_number == 0
            || proton_number > mass_number
            || proton_number > i8::MAX as u16
        {
            return Err(EndfSourceError::BadTarget);
        }
        if !matches!(mt, 16 | 102 | 103 | 104 | 105 | 106 | 107) {
            return Err(EndfSourceError::UnsupportedReaction(mt));
        }
        let target = helicity_state::Nuclide::new(mass_number, proton_number as i8);
        let (products, product_count) = match mt {
            // ENDF-102 Appendix B: MT=16 is (n,2n), two emitted neutrons and a residual (A−1,Z).
            // The product multiset stores both neutrons explicitly; Reaction::new then checks both books.
            16 => {
                let residual_a = mass_number
                    .checked_sub(1)
                    .filter(|a| *a > 0 && proton_number <= *a)
                    .ok_or(EndfSourceError::BadTarget)?;
                (
                    [
                        helicity_state::Nuclide::NEUTRON,
                        helicity_state::Nuclide::NEUTRON,
                        helicity_state::Nuclide::new(residual_a, proton_number as i8),
                    ],
                    3,
                )
            }
            // ENDF-102 Appendix B: MT=102 is radiative capture, (n,γ), with a compound (A+1,Z) nuclide.
            102 => (
                [
                    helicity_state::Nuclide::new(
                        mass_number
                            .checked_add(1)
                            .ok_or(EndfSourceError::BadTarget)?,
                        proton_number as i8,
                    ),
                    helicity_state::Nuclide::NEUTRINO,
                    helicity_state::Nuclide::NEUTRINO,
                ],
                1,
            ),
            // ENDF-102 Appendix B and the NNDC ejectile table define MT=103–107 by emitted particle.
            // Residual A/Z follow from the two integer conservation books; if there is no residual, the
            // ejectile alone is the product multiset. Excited-state MT subranges are not distinguished here.
            _ => {
                let ejectile = match mt {
                    103 => helicity_state::Nuclide::PROTON,
                    104 => helicity_state::Nuclide::new(2, 1),
                    105 => helicity_state::Nuclide::new(3, 1),
                    106 => helicity_state::Nuclide::new(3, 2),
                    107 => helicity_state::Nuclide::new(4, 2),
                    _ => return Err(EndfSourceError::UnsupportedReaction(mt)),
                };
                let residual_a = mass_number
                    .checked_add(1)
                    .and_then(|initial_a| initial_a.checked_sub(ejectile.a))
                    .ok_or(EndfSourceError::BadTarget)?;
                let residual_z = proton_number
                    .checked_sub(ejectile.z as u16)
                    .ok_or(EndfSourceError::BadTarget)?;
                if residual_a == 0 {
                    if residual_z != 0 {
                        return Err(EndfSourceError::BadTarget);
                    }
                    (
                        [
                            ejectile,
                            helicity_state::Nuclide::NEUTRINO,
                            helicity_state::Nuclide::NEUTRINO,
                        ],
                        1,
                    )
                } else if residual_z <= residual_a {
                    (
                        [
                            ejectile,
                            helicity_state::Nuclide::new(residual_a, residual_z as i8),
                            helicity_state::Nuclide::NEUTRINO,
                        ],
                        2,
                    )
                } else {
                    return Err(EndfSourceError::BadTarget);
                }
            }
        };
        let (table_points, _) = points.split_at_mut(parsed.points);
        let (table_regions, _) = regions.split_at_mut(parsed.regions);
        let table = Table::new(table_points, table_regions).map_err(EndfSourceError::BadTable)?;
        Ok(Self {
            mat,
            mt,
            dataset,
            revision,
            redistributable,
            table,
            reactants: [helicity_state::Nuclide::NEUTRON, target],
            products,
            product_count,
            low_energy_tail,
            high_energy_tail,
        })
    }
}

impl Licenced for EndfCrossSectionSource<'_> {
    fn redistributable(&self) -> bool {
        self.redistributable
    }
}

impl CrossSectionSource for EndfCrossSectionSource<'_> {
    fn dataset(&self) -> &'static str {
        self.dataset
    }

    fn revision(&self) -> &'static str {
        self.revision
    }

    fn section(&self, mat: i32, mt: i32) -> Option<Table<'_>> {
        if (mat, mt) == (self.mat, self.mt) {
            Some(self.table)
        } else {
            None
        }
    }

    fn metadata(&self, mat: i32, mt: i32) -> Option<SectionMetadata<'_>> {
        if (mat, mt) != (self.mat, self.mt) {
            return None;
        }
        let reaction = Reaction::new(&self.reactants, &self.products[..self.product_count]).ok()?;
        Some(SectionMetadata::new(
            reaction,
            self.low_energy_tail,
            self.high_energy_tail,
        ))
    }
}

/// A rate table from a source, with the source's own provenance attached.
///
/// There is no parameter for the provenance, which is the point: the caller cannot attach the table to the wrong
/// paper, exactly as [`mass_from`](super::mass_from) does not let one. The temperatures are the caller's, because
/// the grid is a modelling decision and not a property of the data — [`rate_nodes`] says what a coarse grid costs.
///
/// # Errors
///
/// [`RateError::NotRedistributable`] if a release build asks for player-only data, [`RateError::NoSuchSection`] if
/// the source does not hold `(mat, mt)`, [`RateError::MissingSectionMetadata`] if semantic mapping/tail metadata
/// is absent, [`RateError::UnsupportedLowEnergyTail`] or [`RateError::InsufficientCoverage`] if its assumptions
/// do not cover every requested `40 kT` window, plus everything [`rate_nodes`] and [`RateTable::new`] refuse.
#[allow(clippy::too_many_arguments)] // profile, source, section, quadrature inputs, and the caller-owned output buffer
pub fn rate_table_from<'a, S: CrossSectionSource + ?Sized>(
    profile: BuildProfile,
    source: &S,
    mat: i32,
    mt: i32,
    reduced_mass_u: f64,
    temperatures_ev: &[f64],
    law: Interp,
    nodes: &'a mut [Point],
) -> Result<RateTable<'a>, RateError> {
    if !admits(profile, source) {
        return Err(RateError::NotRedistributable(source.dataset()));
    }
    let section = source.section(mat, mt).ok_or(RateError::NoSuchSection)?;
    let metadata = source
        .metadata(mat, mt)
        .ok_or(RateError::MissingSectionMetadata)?;
    if metadata.low_energy_tail != LowEnergyTail::ZeroBelowFirst {
        return Err(RateError::UnsupportedLowEnergyTail);
    }
    if metadata.high_energy_tail != HighEnergyTail::ConstantAboveLast {
        return Err(RateError::UnsupportedHighEnergyTail);
    }
    let available_ev = section.points()[section.points().len() - 1].e;
    for temperature_ev in temperatures_ev {
        if !is_finite(*temperature_ev) || *temperature_ev <= 0.0 {
            return Err(RateError::BadTemperature);
        }
        let required_ev = MAX_REDUCED_ENERGY * *temperature_ev;
        if !is_finite(required_ev) {
            return Err(RateError::BadTemperature);
        }
        if available_ev < required_ev {
            return Err(RateError::InsufficientCoverage {
                temperature_ev: *temperature_ev,
                required_ev,
                available_ev,
            });
        }
    }
    let count = rate_nodes(&section, reduced_mass_u, temperatures_ev, nodes)?;
    let (written, _) = nodes.split_at_mut(count);
    RateTable::new(
        written,
        law,
        Provenance::new(source.dataset(), source.revision()),
    )
}

/// Whether a computed average is finite and clears both its refinement and omitted-tail gates.
fn acceptable_average(average: Average) -> bool {
    let combined_error = average.error + average.relative_tail_bound;
    is_finite(average.sigma_v)
        && average.sigma_v >= 0.0
        && is_finite(average.error)
        && average.error >= 0.0
        && is_finite(average.relative_tail_bound)
        && average.relative_tail_bound >= 0.0
        && is_finite(combined_error)
        && combined_error <= NODE_TOLERANCE
}

/// Fill `nodes` with ⟨σv⟩ at `temperatures_ev`, in the order given, and return how many were written.
///
/// One buffer and no allocation: each node's x is the temperature in electronvolts and its y is ⟨σv⟩ in
/// m³ s⁻¹, so `nodes[..count]` is directly the `Table` a [`RateTable`] is built over, with whatever law the
/// caller believes the rate follows between samples. **The spacing is the caller's decision, and it is a real
/// one**: ⁵⁶Fe capture peaks between 10 and 30 keV, and a two-node table cannot see a peak between its nodes —
/// a test measures that cost rather than leaving it to be discovered.
///
/// Nothing is written when the call is refused for a temperature, a mass, or a short buffer. A node whose
/// quadrature did not converge stops the fill, and every node already written had converged, so the buffer
/// never contains a number with its error unaccounted for.
///
/// # Errors
///
/// [`RateError::ShortBuffer`] if `nodes` cannot hold every temperature, [`RateError::BadTemperature`],
/// [`RateError::BadMass`], cross-section-domain/coverage refusals from [`thermal_average`], and
/// [`RateError::NotConverged`] for a node above [`NODE_TOLERANCE`]. Domain and coverage inputs are checked for all
/// nodes before the first output write.
pub fn rate_nodes(
    section: &Table,
    reduced_mass_u: f64,
    temperatures_ev: &[f64],
    nodes: &mut [Point],
) -> Result<usize, RateError> {
    if temperatures_ev.len() > nodes.len() {
        return Err(RateError::ShortBuffer(temperatures_ev.len()));
    }
    if !is_finite(reduced_mass_u) || reduced_mass_u <= 0.0 {
        return Err(RateError::BadMass);
    }
    // Every temperature is checked before anything is written, so a refused call leaves the buffer untouched.
    for &kt in temperatures_ev {
        validate_rate_window(section, kt)?;
    }
    // Validate every thermal average before writing, not just its inputs. A later node whose refinement or tail
    // bound fails must not leave earlier nodes in the caller's buffer half updated.
    for &kt in temperatures_ev {
        let average = thermal_average(section, reduced_mass_u, kt)?;
        if !acceptable_average(average) {
            return Err(RateError::NotConverged);
        }
    }
    for (slot, &kt) in nodes.iter_mut().zip(temperatures_ev) {
        let average = thermal_average(section, reduced_mass_u, kt)?;
        *slot = Point::new(kt, average.sigma_v);
    }
    Ok(temperatures_ev.len())
}

#[cfg(test)]
mod tests {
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
    const FE56: &str = include_str!("../../tests/fixtures/fe56-mt102.endf");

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
        let table = Table::new(&negative_energy, &regions)
            .expect("linear interpolation permits signed axes");
        assert_eq!(
            thermal_average(&table, 1.0, 1.0),
            Err(RateError::BadCrossSection)
        );

        let negative_sigma = [Point::new(1.0, 1.0), Point::new(2.0, -1.0)];
        let table = Table::new(&negative_sigma, &regions)
            .expect("linear interpolation permits signed values");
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
        let mut chain =
            Chain::new([iron, captured], [0.9, 0.1], [link], dt).expect("a valid chain");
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
}
