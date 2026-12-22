//! Stellar nucleosynthesis: what a mass is worth, and a network that cannot invent a nucleon.
//!
//! `docs/BLOCKS.md` B4 is the first block of M1, and `docs/DATA-LICENSING.md` §6.2 decided what may ship:
//! ENDF/B-VIII.0 is `OPEN` on a US-government-work basis, while AME2020, NUBASE2020 and REACLIB arrive through
//! the seam as player-supplied datasets. So this module is written to contain **no table at all**. A mass is a
//! value with its provenance attached ([`Mass`]); a Q-value is arithmetic on those masses and refuses to be
//! computed from a mixture of tables ([`q_value`]); a reduced transfer helper ([`Chain`]) serves fixed-bath
//! rates, while [`network::Network`] applies a provenance-bearing, full-product first-order reaction network.
//! Every channel is justified by a balanced [`Reaction`], so a reaction that moves an integer book cannot be
//! constructed in the first place.
//!
//! Two decisions are worth stating before the code makes them look obvious.
//!
//! **A Q-value is `Derived`, never `Measured`.** It is a difference of somebody's table values, so the table
//! travels with it, and mixing AME2020 with a computed model inside one Q-value is refused rather than
//! averaged: the average would be a number with no provenance, which is the one thing this repository does not
//! publish.
//!
//! **The integrator is implicit, and that is a choice about stiffness, not accuracy.** A network's rate matrix
//! spans half-lives from milliseconds to gigayears, so an explicit step at a nanosecond-scale rate is a
//! negative abundance waiting to happen. Backward Euler cannot produce one, whatever the step size — and the
//! test asserts the negative number the explicit step *would* have produced, so the claim is demonstrated
//! rather than asserted. What implicit Euler is not is accurate: it is first order, and the order test
//! measures that instead of hoping, because a scheme whose accuracy is unknown is a scheme whose results are
//! unquotable.

use helicity_dmath::{fabs, is_finite, LN_2};

pub mod endf;
pub mod network;
pub mod rate;
use helicity_state::{Nuclide, Reaction};
use helicity_units::{ATOMIC_MASS_UNIT, C, ELEMENTARY_CHARGE};

/// The atomic mass constant's energy equivalent: MeV per atomic mass unit.
///
/// **Derived, not typed in.** It is `(1 u)·c²/(10⁶ e)`, computed from the CODATA 2022 constants that
/// `helicity-units` already carries, so a revision of that crate moves this number. Pasting `931.494…` would
/// be a second copy of a fact that already has a home, and two copies drift apart — which is precisely the
/// failure `tools/check-row-count.mjs` exists to catch for the battery, in a place where nothing would catch
/// it.
pub const MEV_PER_U: f64 = ATOMIC_MASS_UNIT.value() * C * C / (1.0e6 * ELEMENTARY_CHARGE);

/// Which table a value came from, and which revision of it.
///
/// The pair is not optional: a table with no revision is a memory, and a memory cannot be re-derived when the
/// evaluation is replaced. `AME2020 → AME2024` will move Q-values in the fifth decimal, and the only way that
/// shows up as a revision rather than as a silent improvement is if every derived value carries this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    /// The dataset, named as the class gate names it (`src/classes.json`).
    pub dataset: &'static str,
    /// The revision, as the distributor states it.
    pub revision: &'static str,
}

impl Provenance {
    /// A provenance from its two names.
    pub const fn new(dataset: &'static str, revision: &'static str) -> Self {
        Provenance { dataset, revision }
    }
}

/// An atomic mass in atomic mass units, and the table it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    /// The nuclide this is the mass of.
    pub nuclide: Nuclide,
    /// The mass, in atomic mass units.
    pub u: f64,
    /// The table, so that a Q-value computed from it inherits the table rather than the number alone.
    pub prov: Provenance,
}

impl Mass {
    /// A mass with its provenance.
    pub const fn new(nuclide: Nuclide, u: f64, prov: Provenance) -> Self {
        Mass { nuclide, u, prov }
    }
}

/// Why a Q-value was not computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MassError {
    /// No mass for this nuclide in the slice given. Named, because the caller's next step is to add one.
    Missing(Nuclide),
    /// The reaction has no participants at all, so there is nothing to difference.
    Empty,
    /// Participants come from two tables: their difference would be a mixture, and a mixture is not a
    /// measurement of anything.
    Mixed {
        /// The dataset of the first participant.
        first: &'static str,
        /// The dataset of the one that disagreed.
        second: &'static str,
    },
    /// A source supplied a negative or non-finite mass for this nuclide.
    BadMass(Nuclide),
    /// A non-redistributable source was requested by a release build.
    NotRedistributable(&'static str),
}

/// The energy a reaction releases, in MeV, with the table it was derived from.
///
/// A positive value is exothermic: the products are lighter than the reactants and the difference left as
/// energy. It is `Derived` from `Mass::u` values and inherits their provenance; it is never a measurement of
/// nature, and the name says so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QValue {
    /// Reactants minus products, in MeV.
    pub mev: f64,
    /// The table the masses came from.
    pub prov: Provenance,
}

/// Compute `Q = (Σm(reactants) − Σm(products))·c²` for a balanced reaction, in MeV.
///
/// Multiplicity is counted, because a fission channel that emits three neutrons is not a channel that emits
/// one; the test asserts that a `n + ²³⁵U → ¹⁴¹Ba + ⁹²Kr + 3n` with unit masses gives exactly zero, which is
/// the only way a scheduler of three neutrons can be got wrong quietly.
///
/// # Errors
///
/// [`MassError::Missing`] if a participant has no mass; [`MassError::BadMass`] for a negative or non-finite mass;
/// [`MassError::Mixed`] if the masses given come from more than one table; [`MassError::Empty`] if the reaction
/// has no participants.
pub fn q_value(reaction: &Reaction<'_>, masses: &[Mass]) -> Result<QValue, MassError> {
    let mut sum = 0.0f64;
    let mut prov: Option<Provenance> = None;
    for (sign, side) in [
        (1.0f64, reaction.reactants()),
        (-1.0f64, reaction.products()),
    ] {
        for nuclide in side {
            let mass = match masses.iter().find(|m| m.nuclide == *nuclide) {
                Some(mass) => mass,
                None => return Err(MassError::Missing(*nuclide)),
            };
            if !is_finite(mass.u) || mass.u < 0.0 {
                return Err(MassError::BadMass(*nuclide));
            }
            match prov {
                None => prov = Some(mass.prov),
                Some(seen) => {
                    if seen != mass.prov {
                        return Err(MassError::Mixed {
                            first: seen.dataset,
                            second: mass.prov.dataset,
                        });
                    }
                }
            }
            sum += sign * mass.u;
        }
    }
    match prov {
        Some(prov) => Ok(QValue {
            mev: sum * MEV_PER_U,
            prov,
        }),
        None => Err(MassError::Empty),
    }
}

/// One transfer in a network: a rate constant, and the balanced reaction that justifies it.
///
/// The [`Reaction`] is not decoration. Only [`Reaction::new`] can build one and it refuses a reaction that
/// moves the nucleon or charge book, so a link cannot move mass without the books closing. [`Chain::new`] then
/// checks the two indices against the reaction's participants, so a link cannot move mass *between species the
/// reaction does not name* either.
#[derive(Clone, Copy, Debug)]
pub struct Link<'a> {
    /// The reaction this link runs. It must name the inventory's species `from` and `to`.
    pub reaction: Reaction<'a>,
    /// Index of the species the mass leaves.
    pub from: usize,
    /// Index of the species the mass arrives at.
    pub to: usize,
    /// Rate constant, per second, at the zone's conditions.
    pub lambda: f64,
}

impl<'a> Link<'a> {
    /// A link from the reaction, its two species, and its rate constant.
    pub const fn new(reaction: Reaction<'a>, from: usize, to: usize, lambda: f64) -> Self {
        Link {
            reaction,
            from,
            to,
            lambda,
        }
    }
}

/// Why a network was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainError {
    /// A link's index is not a species in the inventory.
    OutOfRange(usize),
    /// A link maps a species to itself, so it cannot represent a state-changing transfer.
    SelfLink(usize),
    /// The inventory names the same nuclide at two indices, making reaction-to-state mapping ambiguous.
    DuplicateSpecies(usize),
    /// The dense implicit solve is bounded to keep its fixed-size workspace safe on constrained targets.
    TooManySpecies(usize),
    /// A finite step and rate overflow when multiplied into the implicit system.
    BadCoefficient(usize),
    /// The implicit system could not be solved with finite, non-negative abundances.
    NumericalFailure,
    /// A link's `from` or `to` species is not named by its own reaction. The reaction is the justification, so
    /// a link that disagrees with it is not a link.
    Mismatch(usize),
    /// A rate constant that is not a positive, finite number.
    BadRate(usize),
    /// A step size that is not a positive, finite number.
    BadStep,
    /// A mass fraction that is negative or not finite.
    BadFraction(usize),
    /// Mass fractions that do not sum to one, so the zone is not an inventory at all.
    NotNormalised,
}

/// Maximum species in fixed-workspace implicit nuclear network solves.
///
/// The dense matrix uses 64×64 `f64` coefficients (32 KiB), bounded for stack-constrained `no_std` targets.
pub const MAX_NETWORK_SPECIES: usize = 64;
/// Compatibility name for the transfer-only [`Chain`] solver's species bound.
pub const MAX_CHAIN_SPECIES: usize = MAX_NETWORK_SPECIES;

/// Partial-pivot Gaussian elimination on the fixed matrix workspace. On success, `rhs[..N]` contains the solution.
#[allow(clippy::needless_range_loop)] // Indexed loops are the matrix elimination algorithm.
pub(super) fn solve_dense<const N: usize>(
    matrix: &mut [[f64; MAX_NETWORK_SPECIES]; MAX_NETWORK_SPECIES],
    rhs: &mut [f64; MAX_NETWORK_SPECIES],
) -> bool {
    for pivot in 0..N {
        let mut best = pivot;
        let mut magnitude = fabs(matrix[pivot][pivot]);
        for row in (pivot + 1)..N {
            let candidate = fabs(matrix[row][pivot]);
            if candidate > magnitude {
                best = row;
                magnitude = candidate;
            }
        }
        if !is_finite(magnitude) || magnitude == 0.0 {
            return false;
        }
        if best != pivot {
            matrix.swap(best, pivot);
            rhs.swap(best, pivot);
        }
        for row in (pivot + 1)..N {
            let factor = matrix[row][pivot] / matrix[pivot][pivot];
            if !is_finite(factor) {
                return false;
            }
            matrix[row][pivot] = 0.0;
            for column in (pivot + 1)..N {
                matrix[row][column] -= factor * matrix[pivot][column];
                if !is_finite(matrix[row][column]) {
                    return false;
                }
            }
            rhs[row] -= factor * rhs[pivot];
            if !is_finite(rhs[row]) {
                return false;
            }
        }
    }

    for reverse in 0..N {
        let row = N - 1 - reverse;
        let mut value = rhs[row];
        for column in (row + 1)..N {
            value -= matrix[row][column] * rhs[column];
        }
        let diagonal = matrix[row][row];
        if !is_finite(value) || !is_finite(diagonal) || diagonal == 0.0 {
            return false;
        }
        rhs[row] = value / diagonal;
        if !is_finite(rhs[row]) {
            return false;
        }
    }
    true
}

/// A one-zone, first-order transfer system: mass fractions, links, and a fixed step.
///
/// "One zone" is the honest description. There is no spatial transport or temperature evolution; the caller
/// supplies constant per-second link rates. Unlike the original ordered-chain solver, this network supports
/// branching and cycles. Its backward-Euler system is solved as a dense M-matrix, with no abundance clipping.
pub struct Chain<'a, const N: usize, const L: usize> {
    nuclides: [Nuclide; N],
    fractions: [f64; N],
    links: [Link<'a>; L],
    dt: f64,
}

impl<'a, const N: usize, const L: usize> Chain<'a, N, L> {
    /// Build a network from its inventory, starting fractions, links, and time step.
    ///
    /// # Errors
    ///
    /// Refuses an invalid step or fraction, non-normalized inventory, more than
    /// [`MAX_CHAIN_SPECIES`] species, duplicate species, invalid rate/coefficient, invalid link index, self-link,
    /// or a link whose reaction does not name its source and destination.
    pub fn new(
        nuclides: [Nuclide; N],
        fractions: [f64; N],
        links: [Link<'a>; L],
        dt: f64,
    ) -> Result<Self, ChainError> {
        if !is_finite(dt) || dt <= 0.0 {
            return Err(ChainError::BadStep);
        }
        if N > MAX_CHAIN_SPECIES {
            return Err(ChainError::TooManySpecies(N));
        }
        let mut sum = 0.0f64;
        for (i, fraction) in fractions.iter().enumerate() {
            if !is_finite(*fraction) || *fraction < 0.0 {
                return Err(ChainError::BadFraction(i));
            }
            sum += *fraction;
        }
        let drift = sum - 1.0;
        if !is_finite(drift) || !(-1e-12..=1e-12).contains(&drift) {
            return Err(ChainError::NotNormalised);
        }
        for i in 0..N {
            if nuclides[..i].contains(&nuclides[i]) {
                return Err(ChainError::DuplicateSpecies(i));
            }
        }
        for (k, link) in links.iter().enumerate() {
            if !is_finite(link.lambda) || link.lambda <= 0.0 {
                return Err(ChainError::BadRate(k));
            }
            if link.from >= N || link.to >= N {
                return Err(ChainError::OutOfRange(if link.from >= N {
                    link.from
                } else {
                    link.to
                }));
            }
            if link.from == link.to {
                return Err(ChainError::SelfLink(k));
            }
            if !is_finite(dt * link.lambda) {
                return Err(ChainError::BadCoefficient(k));
            }
            let named_from = link.reaction.reactants().contains(&nuclides[link.from]);
            let named_to = link.reaction.products().contains(&nuclides[link.to]);
            if !named_from || !named_to {
                return Err(ChainError::Mismatch(k));
            }
        }
        Ok(Chain {
            nuclides,
            fractions,
            links,
            dt,
        })
    }

    /// The inventory in caller-supplied order.
    pub fn nuclides(&self) -> &[Nuclide; N] {
        &self.nuclides
    }

    /// The current mass fractions.
    pub fn fractions(&self) -> &[f64; N] {
        &self.fractions
    }

    /// The sum of the fractions, conserved by a closed transfer network to roundoff.
    pub fn total(&self) -> f64 {
        let mut sum = 0.0f64;
        for fraction in &self.fractions {
            sum += *fraction;
        }
        sum
    }

    /// The fixed time step this network was built with.
    pub fn dt(&self) -> f64 {
        self.dt
    }

    /// Take one atomic backward-Euler step, solving `(I − dt·A) X' = X`.
    ///
    /// Each link contributes a loss on its source diagonal and an equal gain in its destination row. The resulting
    /// matrix is a column-conservative M-matrix for nonnegative rates: branching, cycles, and stiff rates need no
    /// topological ordering. Partial-pivot Gaussian elimination solves the bounded dense system. The state is only
    /// replaced after the solution is finite, nonnegative, and conserved to roundoff; on refusal it is untouched.
    ///
    /// # Errors
    ///
    /// [`ChainError::NumericalFailure`] if arithmetic overflows, the matrix is singular, or roundoff would produce
    /// negative fractions or violate conservation beyond the stated numerical tolerance.
    #[allow(clippy::needless_range_loop)] // Indexed loops are the matrix assembly and elimination algorithms.
    pub fn step(&mut self) -> Result<(), ChainError> {
        let mut matrix = [[0.0f64; MAX_CHAIN_SPECIES]; MAX_CHAIN_SPECIES];
        let mut rhs = [0.0f64; MAX_CHAIN_SPECIES];
        for i in 0..N {
            matrix[i][i] = 1.0;
            rhs[i] = self.fractions[i];
        }
        for link in &self.links {
            let coefficient = self.dt * link.lambda;
            let source = link.from;
            let destination = link.to;
            matrix[source][source] += coefficient;
            matrix[destination][source] -= coefficient;
            if !is_finite(matrix[source][source]) || !is_finite(matrix[destination][source]) {
                return Err(ChainError::NumericalFailure);
            }
        }

        if !solve_dense::<N>(&mut matrix, &mut rhs) {
            return Err(ChainError::NumericalFailure);
        }
        for fraction in &rhs[..N] {
            if *fraction < 0.0 {
                return Err(ChainError::NumericalFailure);
            }
        }

        let previous_total = self.total();
        let mut next_total = 0.0f64;
        for fraction in &rhs[..N] {
            next_total += *fraction;
        }
        if !is_finite(next_total) || fabs(next_total - previous_total) > 1e-10 {
            return Err(ChainError::NumericalFailure);
        }
        self.fractions.copy_from_slice(&rhs[..N]);
        Ok(())
    }

    /// Step `steps` times, stopping at the first numerical refusal.
    pub fn advance(&mut self, steps: usize) -> Result<(), ChainError> {
        for _ in 0..steps {
            self.step()?;
        }
        Ok(())
    }
}

/// Something whose redistribution terms are a verdict the kernel can read.
///
/// Source-consuming operations require a [`BuildProfile`] and call [`admits`] before reading data. The license gate
/// is therefore part of the API contract, not a caller convention. The rule is kept separate so both seams share one
/// check rather than one per data shape — and generic rather than `&dyn`, because trait upcasting is newer than this
/// workspace's MSRV.
pub trait Licenced {
    /// Whether the dataset may be redistributed in a commercial build — the `OPEN` / `GATED` verdict, as data.
    fn redistributable(&self) -> bool;
}

/// Where a mass comes from: the seam that lets a dataset be a backend rather than a table.
///
/// This is `helicity-astro`'s `survey` module's argument applied to nuclear data, and it exists because
/// `DATA-LICENSING.md` §6.2 decided that AME2020, NUBASE2020 and REACLIB may **not** ship: they arrive as
/// player-supplied files. A `const` array would ship in the binary, so the only shape that keeps the decision
/// true is a trait the caller implements — there is no install function and no global registry here, and the
/// crate is `no_std`, so a backend has nowhere to live except the caller's hands.
///
/// The trait is deliberately narrow: it hands back **a number of atomic mass units**, not a [`Mass`]. The
/// provenance is attached by [`mass_from`], from the source's own [`NuclideSource::dataset`] and
/// [`NuclideSource::revision`], so a source cannot mislabel its values — and, because
/// [`Provenance`] comes from one source per call, a Q-value computed through this seam **cannot be a mixture**.
/// That is the structural version of the refusal [`q_value`] makes by inspection.
///
/// **A source of atomic masses weighs the electron at zero.** AME and every table like it tabulates the neutral
/// *atom*, so the Z electrons of a participant are already inside the number it returns; the extra electron that
/// a charge-balanced [`Reaction`] names explicitly on the product side of a β⁻ channel is therefore the same
/// electron the daughter's mass already carries. Counting it again at `m_e` costs 0.511 MeV of a total of 0.782,
/// and `the_electron_weighs_nothing_in_an_atomic_mass_sum` measures exactly that — the error a reader would not catch,
/// because it leaves the answer in the right units and the wrong half of the electron's rest energy.
pub trait NuclideSource: Licenced {
    /// The dataset's name, as the class gate names it (`src/classes.json`).
    fn dataset(&self) -> &'static str;
    /// The revision, as the distributor states it.
    fn revision(&self) -> &'static str;
    /// The mass in atomic mass units, or `None` if this source does not carry it.
    fn mass_u(&self, nuclide: Nuclide) -> Option<f64>;
}

/// Which build is asking. The same two variants as `helicity-astro`'s `BuildProfile`, kept local rather than
/// shared: a crate edge for a two-variant enum costs more than the duplicate, and this note is the thing that
/// says so. If a third copy appears, it moves to `helicity-state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildProfile {
    /// Development builds may use anything; a `GATED` dataset is a player's own copy.
    Development,
    /// Release builds may use only redistributable data.
    Release,
}

/// Whether `profile` may use `source`.
///
/// An argument rather than a `cfg!`, so both branches are exercised by one test suite instead of one branch
/// being dead at build time — the reasoning `helicity-astro`'s `admits` writes down at length.
pub fn admits<T: Licenced + ?Sized>(profile: BuildProfile, source: &T) -> bool {
    match profile {
        BuildProfile::Development => true,
        BuildProfile::Release => source.redistributable(),
    }
}

/// A [`Mass`] from a source, with the source's own provenance attached and its redistribution checked.
///
/// The caller cannot pass a provenance in, which is the point: a value and its table arrive together or not at
/// all. The build profile is mandatory, so release code cannot accidentally consume a player-only table.
pub fn mass_from(
    profile: BuildProfile,
    source: &dyn NuclideSource,
    nuclide: Nuclide,
) -> Result<Mass, MassError> {
    if !admits(profile, source) {
        return Err(MassError::NotRedistributable(source.dataset()));
    }
    let u = source.mass_u(nuclide).ok_or(MassError::Missing(nuclide))?;
    if !is_finite(u) || u < 0.0 {
        return Err(MassError::BadMass(nuclide));
    }
    Ok(Mass::new(
        nuclide,
        u,
        Provenance::new(source.dataset(), source.revision()),
    ))
}

/// `q_value` through the seam: the same arithmetic, with the provenance taken from the source.
///
/// # Errors
///
/// [`MassError::NotRedistributable`] if a release build asks for player-only data, [`MassError::Missing`] if the
/// source does not carry a participant, [`MassError::BadMass`] for a negative or non-finite source value, or
/// [`MassError::Empty`] if the reaction has no participants.
/// [`MassError::Mixed`] is unreachable here, which is the point of the seam.
pub fn q_value_from(
    profile: BuildProfile,
    source: &dyn NuclideSource,
    reaction: &Reaction<'_>,
) -> Result<QValue, MassError> {
    if !admits(profile, source) {
        return Err(MassError::NotRedistributable(source.dataset()));
    }
    let mut sum = 0.0f64;
    let mut participants = 0usize;
    for (sign, side) in [
        (1.0f64, reaction.reactants()),
        (-1.0f64, reaction.products()),
    ] {
        for nuclide in side {
            let u = match source.mass_u(*nuclide) {
                Some(u) => u,
                None => return Err(MassError::Missing(*nuclide)),
            };
            if !is_finite(u) || u < 0.0 {
                return Err(MassError::BadMass(*nuclide));
            }
            sum += sign * u;
            participants += 1;
        }
    }
    if participants == 0 {
        return Err(MassError::Empty);
    }
    Ok(QValue {
        mev: sum * MEV_PER_U,
        prov: Provenance::new(source.dataset(), source.revision()),
    })
}

/// A half-life, as a state rather than a number.
///
/// `Stable` is not a missing value and not `Option::None` inside `Some`: a nuclide that does not decay has **no
/// rate**, and a caller asking for one has asked a question with no answer. That is why [`decay_constant`]
/// refuses it by
/// name instead of returning zero — a zero rate would quietly turn a stable species into one that simply never
/// moves, and a model that wanted a slow decay would never find out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HalfLife {
    /// The nuclide does not decay.
    Stable,
    /// A half-life, in seconds.
    Seconds(f64),
}

/// One decay mode: the daughter, and the fraction of decays that take it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Branch {
    /// What the decay produces, as the network tracks it. Leptons are not branches; the reaction carries them.
    pub daughter: Nuclide,
    /// The branching ratio, as the evaluation states it (a fraction, not a percentage).
    pub ratio: f64,
}

/// Why a decay rate was not computed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DecayError {
    /// The source does not carry this nuclide.
    Missing(Nuclide),
    /// The nuclide is stable, so it has no decay constant.
    Stable(Nuclide),
    /// A half-life that is zero, negative or not finite: the first is an infinite rate and the others are not
    /// rates at all.
    BadHalfLife(Nuclide),
    /// The source records no branches for a nuclide that has a half-life, which cannot be right: something takes
    /// it somewhere.
    NoBranches(Nuclide),
    /// A non-redistributable source was requested by a release build.
    NotRedistributable(&'static str),
    /// The caller's buffer holds fewer branches than the source has.
    TooManyBranches(usize),
    /// A source returned a branching fraction that is negative or non-finite.
    BadBranchRatio(usize),
    /// The ratios do not sum to one, so the source is missing a mode. Reported with the sum, because the sum is
    /// what says which mode was dropped.
    RatiosDoNotSum(f64),
    /// The daughter asked about is not one of the source's branches.
    NoSuchBranch {
        /// The decaying nuclide.
        parent: Nuclide,
        /// The daughter that is not a branch.
        daughter: Nuclide,
    },
}

/// A source of half-lives and decay branches: the second seam, and the reason `NUBASE2020` is in
/// `src/classes.json` as a `GATED` record rather than in a `const` array.
///
/// The buffer is the caller's, as in the star-catalogue seam: the kernel is `no_std` so it cannot return a list
/// it built, and a fixed size inside the kernel would be a silent truncation of somebody's evaluation.
pub trait DecaySource: Licenced {
    /// The dataset's name, as the class gate names it.
    fn dataset(&self) -> &'static str;
    /// The revision, as the distributor states it.
    fn revision(&self) -> &'static str;
    /// The half-life, or `None` if this source does not carry the nuclide.
    fn half_life(&self, nuclide: Nuclide) -> Option<HalfLife>;
    /// Write the decay branches into `out` and return how many were written.
    ///
    /// # Errors
    ///
    /// [`DecayError::TooManyBranches`] if `out` is too small — truncating would silently drop a mode, which is
    /// exactly the mistake [`RatiosDoNotSum`](DecayError::RatiosDoNotSum) exists to catch downstream.
    fn branches(&self, nuclide: Nuclide, out: &mut [Branch]) -> Result<usize, DecayError>;
}

/// The total decay constant of a nuclide: `ln2 / t½`.
///
/// A definition, not a fit, and computed from `helicity-dmath`'s `LN_2` so the value does not depend on which
/// `ln` a platform happens to provide.
///
/// # Errors
///
/// [`DecayError::NotRedistributable`] if a release build asks for player-only data, [`DecayError::Missing`] if
/// the source does not carry the nuclide, [`DecayError::Stable`] if it does not decay, or
/// [`DecayError::BadHalfLife`] if the half-life is not a positive finite number.
pub fn decay_constant(
    profile: BuildProfile,
    source: &dyn DecaySource,
    nuclide: Nuclide,
) -> Result<f64, DecayError> {
    if !admits(profile, source) {
        return Err(DecayError::NotRedistributable(source.dataset()));
    }
    match source.half_life(nuclide) {
        None => Err(DecayError::Missing(nuclide)),
        Some(HalfLife::Stable) => Err(DecayError::Stable(nuclide)),
        Some(HalfLife::Seconds(seconds)) => {
            if !is_finite(seconds) || seconds <= 0.0 {
                return Err(DecayError::BadHalfLife(nuclide));
            }
            Ok(LN_2 / seconds)
        }
    }
}

/// Read and validate all decay branches once, returning the total rate and branch count.
pub(super) fn read_decay_branches(
    profile: BuildProfile,
    source: &dyn DecaySource,
    parent: Nuclide,
    out: &mut [Branch],
) -> Result<(f64, usize), DecayError> {
    let total_rate = decay_constant(profile, source, parent)?;
    let count = source.branches(parent, out)?;
    if count == 0 {
        return Err(DecayError::NoBranches(parent));
    }
    if count > out.len() {
        return Err(DecayError::TooManyBranches(count));
    }
    let mut sum = 0.0;
    for (index, branch) in out[..count].iter().enumerate() {
        if !is_finite(branch.ratio) || branch.ratio <= 0.0 {
            return Err(DecayError::BadBranchRatio(index));
        }
        sum += branch.ratio;
    }
    let drift = sum - 1.0;
    if !is_finite(drift) || !(-1e-6..=1e-6).contains(&drift) {
        return Err(DecayError::RatiosDoNotSum(sum));
    }
    Ok((total_rate, count))
}

/// The rate at which `parent` decays **into `daughter`**: `λ · branch ratio`.
///
/// This is where the two halves of the block meet — a [`Link`]'s `lambda` comes from here, and the link's
/// [`Reaction`] carries the leptons the branch table does not. The refusal that matters is the ratio sum: if a
/// source's branches add to 0.85, a mode is missing, and **normalising to one would rewrite somebody's
/// evaluation without saying so.** The bound is `1e-6`, loose enough for published percentages and tight enough
/// that a dropped mode is not a rounding.
///
/// # Errors
///
/// As [`decay_constant`], plus [`DecayError::NoBranches`], [`DecayError::TooManyBranches`],
/// [`DecayError::RatiosDoNotSum`] and [`DecayError::NoSuchBranch`].
pub fn link_rate(
    profile: BuildProfile,
    source: &dyn DecaySource,
    parent: Nuclide,
    daughter: Nuclide,
    branches: &mut [Branch],
) -> Result<f64, DecayError> {
    let (total, count) = read_decay_branches(profile, source, parent, branches)?;
    let mut found: Option<f64> = None;
    for branch in branches.iter().take(count) {
        if branch.daughter == daughter {
            found = Some(branch.ratio);
        }
    }
    match found {
        Some(ratio) => Ok(total * ratio),
        None => Err(DecayError::NoSuchBranch { parent, daughter }),
    }
}

#[cfg(test)]
mod tests;
