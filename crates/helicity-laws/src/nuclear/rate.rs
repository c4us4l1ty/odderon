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
//! the integrand is `2·σ(u²kT)·u³·e^{-u²}`, smooth wherever the table is, and the tests' two closed forms are met
//! to the tolerances they name.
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
mod tests;
