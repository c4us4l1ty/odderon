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
/// and the test below measures exactly that — the error a reader would not catch, because it leaves the answer in
/// the right units and the wrong half of the electron's rest energy.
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
mod tests {
    extern crate std;

    use super::*;
    use helicity_dmath::{exp, fabs};

    const AME: Provenance = Provenance::new("ame2020", "2020");
    const MODEL: Provenance = Provenance::new("liquid-drop", "model-1");

    const C14: Nuclide = Nuclide::new(14, 6);
    const N14: Nuclide = Nuclide::new(14, 7);
    const N15: Nuclide = Nuclide::new(15, 7);

    /// A reaction from bindings the caller owns.
    ///
    /// `Reaction` borrows its two sides, so writing `reaction(&[a], &[b])` would leave the arrays dead at the
    /// end of the statement — the compiler refused that version of these tests, which is the borrow checker
    /// making the same point the crate makes about provenance: a value without its table is not a value.
    fn reaction<'a>(reactants: &'a [Nuclide], products: &'a [Nuclide]) -> Reaction<'a> {
        Reaction::new(reactants, products).expect("the test's reaction balances")
    }

    #[test]
    fn a_mass_difference_becomes_mev_through_the_units_crate() {
        let neutron = Nuclide::NEUTRON;
        let proton = Nuclide::PROTON;
        let deuteron = Nuclide::new(2, 1);
        let (reactants, products) = ([neutron, proton], [deuteron]);
        let r = reaction(&reactants, &products);

        // Masses chosen so the difference is exactly -0.5 u; the arithmetic, not the nuclides, is under test.
        let masses = [
            Mass::new(neutron, 1.0, AME),
            Mass::new(proton, 1.0, AME),
            Mass::new(deuteron, 2.5, AME),
        ];
        let q = q_value(&r, &masses).expect("every participant has a mass");

        let want = -0.5 * MEV_PER_U;
        assert!(fabs(q.mev - want) < 1e-12 * MEV_PER_U, "Q = {}", q.mev);
        assert_eq!(q.prov, AME);

        // The constant itself is CODATA 2022 arithmetic: (1 u)c^2 / (10^6 e) = 931.494 103 7... MeV per u.
        let codata = 931.494_103_718_568_8;
        assert!(fabs(MEV_PER_U - codata) < 1e-9, "{}", MEV_PER_U);
    }

    #[test]
    fn multiplicity_is_counted() {
        let uranium = Nuclide::new(235, 92);
        let barium = Nuclide::new(141, 56);
        let krypton = Nuclide::new(92, 36);
        let neutron = Nuclide::NEUTRON;
        let (reactants, products) = (
            [uranium, neutron],
            [barium, krypton, neutron, neutron, neutron],
        );
        let r = reaction(&reactants, &products);

        // 235 + 1 = 141 + 92 + 1 + 1 + 1. The three neutrons are the whole of the arithmetic, and dropping them
        // would turn a zero into +2 794 MeV.
        let masses = [
            Mass::new(uranium, 235.0, AME),
            Mass::new(neutron, 1.0, AME),
            Mass::new(barium, 141.0, AME),
            Mass::new(krypton, 92.0, AME),
        ];
        let q = q_value(&r, &masses).expect("every participant has a mass");
        assert!(fabs(q.mev) < 1e-12, "Q = {}", q.mev);
    }

    #[test]
    fn a_missing_mass_is_named() {
        let uranium = Nuclide::new(235, 92);
        let barium = Nuclide::new(141, 56);
        let krypton = Nuclide::new(92, 36);
        let neutron = Nuclide::NEUTRON;
        let (reactants, products) = (
            [uranium, neutron],
            [barium, krypton, neutron, neutron, neutron],
        );
        let r = reaction(&reactants, &products);

        // The reaction balances; the *table* is short. Krypton is absent, so the refusal names it rather than
        // returning a zero -- the fission channel is the same one as above, which is what keeps this test about
        // the missing mass and not about an unbalanced reaction.
        let masses = [
            Mass::new(uranium, 235.0, AME),
            Mass::new(neutron, 1.0, AME),
            Mass::new(barium, 141.0, AME),
        ];
        assert_eq!(q_value(&r, &masses), Err(MassError::Missing(krypton)));
    }

    #[test]
    fn a_mixture_of_tables_is_refused() {
        let neutron = Nuclide::NEUTRON;
        let proton = Nuclide::PROTON;
        let deuteron = Nuclide::new(2, 1);
        let (reactants, products) = ([neutron, proton], [deuteron]);
        let r = reaction(&reactants, &products);

        let masses = [
            Mass::new(neutron, 1.0, AME),
            Mass::new(proton, 1.0, AME),
            Mass::new(deuteron, 2.0, MODEL),
        ];
        let want = MassError::Mixed {
            first: "ame2020",
            second: "liquid-drop",
        };
        assert_eq!(q_value(&r, &masses), Err(want));
    }

    #[test]
    fn the_inventory_is_conserved() {
        let (beta_r, beta_p) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&beta_r, &beta_p);
        let (capture_r, capture_p) = ([N14, Nuclide::NEUTRON], [N15]);
        let capture = reaction(&capture_r, &capture_p);
        let links = [Link::new(beta, 0, 1, 0.5), Link::new(capture, 1, 2, 0.2)];
        let mut chain = Chain::new([C14, N14, N15], [1.0, 0.0, 0.0], links, 1e-3)
            .expect("the chain is well formed");

        chain.advance(1000).expect("the implicit network solve");
        // Measured for this algorithm at this step size: 4.66e-14. The bound has two orders of headroom,
        // because the point is that the residue is rounding and not a leak.
        let residue = chain.total() - 1.0;
        assert!(fabs(residue) < 1e-12, "residue {}", residue);
        // Measured: [0.6066, 0.3536, 0.0398] -- so mass left the first species and the last is populated,
        // which is what "conserved" has to mean beyond the sum.
        let fractions = chain.fractions();
        assert!(
            fractions[0] < 1.0,
            "mass should have left the first species"
        );
        assert!(fractions[1] > 0.0, "the daughter should be populated");
        assert!(fractions[2] > 0.0, "the last species should be populated");
    }

    #[test]
    fn an_implicit_step_cannot_go_negative() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&reactants, &products);
        let links = [Link::new(beta, 0, 1, 1.0e6)];
        let mut chain = Chain::new([C14, N14], [1.0, 0.0], links, 1e-3).expect("well formed");

        // What an explicit step would have produced: 1 - dt*lambda = -999. That is not a small error, it is a
        // negative abundance -- which is why the scheme is implicit rather than "implicit for stability".
        let explicit = 1.0 - chain.dt() * 1.0e6;
        assert!(explicit < 0.0, "the explicit step is {}", explicit);

        chain.step().expect("the implicit network solve");
        let first = chain.fractions()[0];
        assert!(first > 0.0, "{}", first);
        // And it is the backward-Euler value, not merely a positive one: 1/(1 + dt*lambda) = 1/1001.
        assert!(fabs(first - 1.0 / 1001.0) < 1e-15, "{}", first);
    }

    #[test]
    fn the_scheme_is_first_order_and_the_test_measures_it() {
        let run = |dt: f64| -> f64 {
            let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
            let beta = reaction(&reactants, &products);
            let links = [Link::new(beta, 0, 1, 0.5)];
            let mut chain = Chain::new([C14, N14], [1.0, 0.0], links, dt).expect("well formed");
            chain
                .advance((2.0 / dt) as usize)
                .expect("the implicit network solve");
            chain.fractions()[0]
        };
        let exact = exp(-1.0);
        let coarse = fabs(run(0.05) - exact);
        let fine = fabs(run(0.025) - exact);
        // Measured: 1.9897. A first-order scheme halves its error when the step halves; the band is wide enough
        // to survive the arithmetic and narrow enough to fail a second-order claim.
        let ratio = coarse / fine;
        assert!(ratio > 1.8 && ratio < 2.2, "ratio {}", ratio);
    }

    #[test]
    fn a_two_species_cycle_is_solved_implicitly_and_conservatively() {
        let (forward_r, forward_p) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let (reverse_r, reverse_p) = ([N14, Nuclide::ELECTRON], [C14, Nuclide::NEUTRINO]);
        let forward = reaction(&forward_r, &forward_p);
        let reverse = reaction(&reverse_r, &reverse_p);
        let links = [
            Link::new(forward, 0, 1, 0.5),
            Link::new(reverse, 1, 0, 0.25),
        ];
        let mut network = Chain::new([C14, N14], [1.0, 0.0], links, 1.0)
            .expect("cycles are no longer constrained by inventory order");

        network.step().expect("the coupled implicit solve");
        assert!(fabs(network.fractions()[0] - 5.0 / 7.0) < 1e-15);
        assert!(fabs(network.fractions()[1] - 2.0 / 7.0) < 1e-15);
        assert!(fabs(network.total() - 1.0) < 1e-15);
    }

    #[test]
    fn a_branching_parent_loses_one_shared_implicit_flux_budget() {
        let (beta_r, beta_p) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let (positron_r, positron_p) = (
            [C14],
            [Nuclide::new(14, 5), Nuclide::new(0, 1), Nuclide::NEUTRINO],
        );
        let beta = reaction(&beta_r, &beta_p);
        let positron = reaction(&positron_r, &positron_p);
        let links = [Link::new(beta, 0, 1, 0.5), Link::new(positron, 0, 2, 0.25)];
        let mut network = Chain::new([C14, N14, Nuclide::new(14, 5)], [1.0, 0.0, 0.0], links, 1.0)
            .expect("parallel outgoing channels share the parent loss");

        network.step().expect("the branching implicit solve");
        assert!(fabs(network.fractions()[0] - 4.0 / 7.0) < 1e-15);
        assert!(fabs(network.fractions()[1] - 2.0 / 7.0) < 1e-15);
        assert!(fabs(network.fractions()[2] - 1.0 / 7.0) < 1e-15);
        assert!(fabs(network.total() - 1.0) < 1e-15);
    }

    #[test]
    fn a_rate_step_product_that_overflows_is_refused_at_construction() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&reactants, &products);
        let links = [Link::new(beta, 0, 1, 1e200)];
        assert_eq!(
            Chain::new([C14, N14], [1.0, 0.0], links, 1e200).err(),
            Some(ChainError::BadCoefficient(0))
        );
    }

    #[test]
    fn duplicate_species_and_oversized_networks_are_refused() {
        assert_eq!(
            Chain::new([C14, C14], [0.5, 0.5], [], 1.0).err(),
            Some(ChainError::DuplicateSpecies(1))
        );
        assert_eq!(
            Chain::<65, 0>::new([C14; 65], [1.0 / 65.0; 65], [], 1.0).err(),
            Some(ChainError::TooManySpecies(65))
        );
    }

    #[test]
    fn a_numerical_failure_does_not_commit_a_partial_network_step() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&reactants, &products);
        let links = [Link::new(beta, 0, 1, 1e308), Link::new(beta, 0, 1, 1e308)];
        let mut network = Chain::new([C14, N14], [1.0, 0.0], links, 1.0)
            .expect("individual link coefficients are finite");
        assert_eq!(network.step(), Err(ChainError::NumericalFailure));
        assert_eq!(network.fractions(), &[1.0, 0.0]);
    }

    #[test]
    fn a_link_that_disagrees_with_its_own_reaction_is_refused() {
        // The reaction moves 14N -> 15N, but the link claims the mass leaves 14C.
        let (reactants, products) = ([N14, Nuclide::NEUTRON], [N15]);
        let capture = reaction(&reactants, &products);
        let links = [Link::new(capture, 0, 2, 0.2)];
        let refused = Chain::new([C14, N14, N15], [1.0, 0.0, 0.0], links, 1e-3).err();
        assert_eq!(refused, Some(ChainError::Mismatch(0)));
    }

    #[test]
    fn fractions_that_are_not_an_inventory_are_refused() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&reactants, &products);
        let links = [Link::new(beta, 0, 1, 0.5)];

        let unnormalised = Chain::new([C14, N14], [0.5, 0.6], links, 1e-3).err();
        assert_eq!(unnormalised, Some(ChainError::NotNormalised));

        let negative = Chain::new([C14, N14], [1.5, -0.5], links, 1e-3).err();
        assert_eq!(negative, Some(ChainError::BadFraction(1)));
    }

    /// A source that carries a table, and says whether it may ship. Two of these, differing in the answer, are
    /// enough to exercise the seam: no real dataset is involved, which is the honest scope of a test that can
    /// only prove the *seam's* behaviour.
    struct Table {
        dataset: &'static str,
        revision: &'static str,
        redistributable: bool,
        masses: &'static [Mass],
    }

    impl Licenced for Table {
        fn redistributable(&self) -> bool {
            self.redistributable
        }
    }

    impl NuclideSource for Table {
        fn dataset(&self) -> &'static str {
            self.dataset
        }

        fn revision(&self) -> &'static str {
            self.revision
        }

        fn mass_u(&self, nuclide: Nuclide) -> Option<f64> {
            self.masses
                .iter()
                .find(|m| m.nuclide == nuclide)
                .map(|m| m.u)
        }
    }

    /// Three nuclides: enough for a capture, and short of the leptons on purpose so the refusal has something to
    /// name.
    const CAPTURE_MASSES: [Mass; 3] = [
        Mass::new(Nuclide::NEUTRON, 1.0, AME),
        Mass::new(C14, 14.003, AME),
        Mass::new(N14, 14.000, AME),
    ];

    /// The same table plus the leptons a beta decay emits, so the seam can be compared against the direct path
    /// on a reaction that has them.
    const BETA_MASSES: [Mass; 5] = [
        Mass::new(C14, 14.003, AME),
        Mass::new(N14, 14.000, AME),
        Mass::new(Nuclide::ELECTRON, 0.000_548_579_9, AME),
        Mass::new(Nuclide::NEUTRINO, 0.0, AME),
        Mass::new(Nuclide::NEUTRON, 1.0, AME),
    ];
    const NEGATIVE_MASSES: [Mass; 1] = [Mass::new(C14, -1.0, AME)];
    const NONFINITE_MASSES: [Mass; 1] = [Mass::new(C14, f64::INFINITY, AME)];

    fn table(redistributable: bool) -> Table {
        Table {
            dataset: "synthetic-ame",
            revision: "test",
            redistributable,
            masses: &CAPTURE_MASSES,
        }
    }

    fn beta_table() -> Table {
        Table {
            dataset: "synthetic-ame",
            revision: "test",
            redistributable: true,
            masses: &BETA_MASSES,
        }
    }

    #[test]
    fn negative_and_non_finite_source_masses_are_refused() {
        let (reactants, products) = ([C14], [C14]);
        let r = reaction(&reactants, &products);
        let negative_source = Table {
            dataset: "synthetic-invalid-masses",
            revision: "test",
            redistributable: true,
            masses: &NEGATIVE_MASSES,
        };
        assert_eq!(q_value(&r, &NEGATIVE_MASSES), Err(MassError::BadMass(C14)));
        assert_eq!(
            q_value_from(BuildProfile::Development, &negative_source, &r),
            Err(MassError::BadMass(C14))
        );
        assert_eq!(
            mass_from(BuildProfile::Development, &negative_source, C14),
            Err(MassError::BadMass(C14))
        );

        assert_eq!(q_value(&r, &NONFINITE_MASSES), Err(MassError::BadMass(C14)));
    }

    #[test]
    fn the_seam_and_the_table_agree() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let r = reaction(&reactants, &products);
        let source = beta_table();
        let masses = BETA_MASSES;
        let direct = q_value(&r, &masses).expect("every participant has a mass");
        let through = q_value_from(BuildProfile::Development, &source, &r)
            .expect("the source carries every participant");

        // The two paths must agree to the bit: same arithmetic, same constant, and the seam must not be a
        // second implementation that drifts.
        assert_eq!(through.mev, direct.mev);
        // The provenance comes from the source, not from the caller.
        assert_eq!(through.prov, Provenance::new("synthetic-ame", "test"));
    }

    #[test]
    fn the_seam_names_the_nuclide_it_cannot_weigh() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let r = reaction(&reactants, &products);
        // The electron is not in this source's table, and the refusal says which nuclide is missing.
        assert_eq!(
            q_value_from(BuildProfile::Development, &table(true), &r),
            Err(MassError::Missing(Nuclide::ELECTRON))
        );
    }

    #[test]
    fn a_release_build_refuses_data_a_development_build_may_borrow() {
        let shipped = table(true);
        let borrowed = table(false);
        assert!(admits(BuildProfile::Release, &shipped));
        assert!(admits(BuildProfile::Development, &shipped));
        // The player's own copy: fine to read, never fine to ship. The source-consuming API enforces the rule.
        assert!(admits(BuildProfile::Development, &borrowed));
        assert!(!admits(BuildProfile::Release, &borrowed));
        assert_eq!(
            mass_from(BuildProfile::Release, &borrowed, C14),
            Err(MassError::NotRedistributable("synthetic-ame"))
        );
        assert_eq!(
            mass_from(BuildProfile::Development, &borrowed, C14)
                .expect("player-owned mass is usable in development")
                .u,
            14.003
        );

        let (reactants, products) = ([C14], [C14]);
        let identity = reaction(&reactants, &products);
        assert_eq!(
            q_value_from(BuildProfile::Release, &borrowed, &identity),
            Err(MassError::NotRedistributable("synthetic-ame"))
        );
        assert!(q_value_from(BuildProfile::Development, &borrowed, &identity).is_ok());
    }

    #[test]
    fn a_mass_carries_the_provenance_of_its_source() {
        let source = table(true);
        let mass = mass_from(BuildProfile::Release, &source, C14).expect("the source carries 14C");
        assert_eq!(mass.u, 14.003);
        assert_eq!(mass.prov, Provenance::new("synthetic-ame", "test"));
        assert_eq!(
            mass_from(BuildProfile::Development, &source, N15),
            Err(MassError::Missing(N15))
        );
    }

    // ---- The masses this tree actually has, through the seam ------------------------------------------------
    //
    // Everything above this line exercises the machinery with numbers chosen so the arithmetic is visible.
    // Everything below it runs the machinery on the six masses the tree carries, and is the first place a
    // physical Q-value exists — which is why each test says what it is *not* checking.

    /// The seam's first real backend: `helicity-units::isotope`'s six masses.
    ///
    /// It lives in a test on purpose. `DATA-LICENSING.md` §6.2 says the evaluated table may not ship, and this is
    /// not the evaluated table — it is six rows of a public-domain transcription — but deciding that here would
    /// put a table in the kernel, and the kernel's whole argument is that it contains none. So this source sits
    /// where a player's own AME file would: outside, implementing the same trait.
    struct Isotopes;

    impl Licenced for Isotopes {
        fn redistributable(&self) -> bool {
            true
        }
    }

    impl NuclideSource for Isotopes {
        fn dataset(&self) -> &'static str {
            "ame2020"
        }

        fn revision(&self) -> &'static str {
            "2020"
        }

        fn mass_u(&self, nuclide: Nuclide) -> Option<f64> {
            if nuclide.a == 0 {
                // No nucleus, so no atomic mass: a lepton enters an atomic-mass sum at zero. See the trait's
                // documentation and `the_electron_weighs_nothing` below, which measures what the other
                // convention would cost.
                return Some(0.0);
            }
            if nuclide.z < 0 {
                return None;
            }
            helicity_units::isotope::atomic_mass(nuclide.z as u8, nuclide.a as u8)
                .map(|mass| mass.value())
        }
    }

    const DEUTERON: Nuclide = Nuclide::new(2, 1);
    const O16: Nuclide = Nuclide::new(16, 8);
    const O17: Nuclide = Nuclide::new(17, 8);
    const O18: Nuclide = Nuclide::new(18, 8);

    /// The binding energy of a nuclide in MeV, from atomic masses: `Z·M(¹H) + N·m_n − M(A,Z)`.
    ///
    /// Atomic masses throughout, which is why ¹H and the neutron come out at exactly zero rather than at 13.6 eV
    /// and at nothing: in this convention the electrons cancel because both sides carry the same Z of them.
    fn binding_mev(nuclide: Nuclide) -> f64 {
        let z = nuclide.z as u8;
        let h1 = helicity_units::isotope::H1.value();
        let n1 = helicity_units::isotope::N1.value();
        let mass = helicity_units::isotope::atomic_mass(z, nuclide.a as u8)
            .expect("the table carries this nuclide")
            .value();
        let neutrons = f64::from(nuclide.a) - f64::from(z);
        (f64::from(z) * h1 + neutrons * n1 - mass) * MEV_PER_U
    }

    #[test]
    fn a_deuteron_is_two_nucleons_and_a_binding_energy() {
        // The first nuclear number this tree can state, n + p → ²H. What is *held* is its shape rather than a
        // remembered digit: positive (the deuteron is bound), between two and three MeV (one nucleon's worth of
        // mass defect), and equal to the same defect computed from the masses directly. What is *printed* is the
        // number itself, 2.224 566 MeV, which is AME2020's and cannot be pinned here against a second source the
        // tree does not have.
        let (reactants, products) = ([Nuclide::NEUTRON, Nuclide::PROTON], [DEUTERON]);
        let r = reaction(&reactants, &products);
        let q = q_value_from(BuildProfile::Development, &Isotopes, &r)
            .expect("the table carries both sides");
        std::println!("Q(n + p → ²H) = {:.9} MeV", q.mev);
        assert!(q.mev > 2.0 && q.mev < 3.0, "Q = {} MeV", q.mev);
        assert_eq!(q.prov, Provenance::new("ame2020", "2020"));

        // Two roads to one number: the reaction's Q-value, and the deuteron's mass defect. They are the same
        // arithmetic written twice, so the gate is tight on purpose — a factor of two, a dropped electron
        // (0.511 MeV) or a nuclear-for-atomic substitution (0.03 % here) all show up as a violation.
        let defect = binding_mev(DEUTERON);
        std::println!("B(²H) = {defect:.9} MeV");
        assert!(fabs(q.mev - defect) < 1e-12, "Q = {}, B = {defect}", q.mev);

        // And the deuteron is the loosest nucleus in this table by a factor of seven: 1.11 MeV per nucleon
        // against ¹⁶O's 7.98. That ratio is why a star's first step is the hard one, and it is a statement this
        // table can make without any other data.
        let per_nucleon = [
            (DEUTERON, defect / 2.0),
            (O16, binding_mev(O16) / 16.0),
            (O17, binding_mev(O17) / 17.0),
            (O18, binding_mev(O18) / 18.0),
        ];
        for (nuclide, energy) in per_nucleon {
            std::println!("B/A({nuclide:?}) = {energy:.6} MeV");
            assert!(energy > 0.0, "{nuclide:?} is unbound");
        }
        assert!(
            per_nucleon[0].1 < 0.2 * per_nucleon[1].1,
            "the deuteron is not the loose one: {} against {}",
            per_nucleon[0].1,
            per_nucleon[1].1
        );
        // ¹⁶O is doubly magic: eight protons and eight neutrons, and the tightest of the three oxygens.
        assert!(per_nucleon[1].1 > per_nucleon[2].1 && per_nucleon[1].1 > per_nucleon[3].1);
    }

    #[test]
    fn a_capture_and_its_reversal_are_one_number_and_a_sign() {
        // A Q-value has one sign convention — reactants minus products — and the reversal has to obey it
        // exactly, because a network runs links in both directions. The tolerance is 1e−15 u rather than a bit:
        // the two sums add their three terms in different orders, so IEEE does not promise the same bits, and a
        // test that demanded them would be testing the order of a `for` loop.
        let forward = {
            let (reactants, products) = ([O16, Nuclide::NEUTRON], [O17]);
            q_value_from(
                BuildProfile::Development,
                &Isotopes,
                &reaction(&reactants, &products),
            )
            .expect("all three masses")
        };
        let reverse = {
            let (reactants, products) = ([O17], [O16, Nuclide::NEUTRON]);
            q_value_from(
                BuildProfile::Development,
                &Isotopes,
                &reaction(&reactants, &products),
            )
            .expect("all three masses")
        };
        std::println!(
            "S_n(¹⁷O) = {:.9} MeV, reversed {:.9}",
            forward.mev,
            reverse.mev
        );
        assert!(
            forward.mev > 0.0,
            "capturing a neutron into ¹⁷O is endothermic"
        );
        assert!(
            fabs(forward.mev + reverse.mev) < 1e-9,
            "{forward:?} {reverse:?}"
        );
        // The step is a neutron's worth of mass less the binding it brings: 1.0087 u − 0.0044 u. Written as an
        // identity on the isotope table so that a mistyped digit in *either* module breaks it.
        let step = helicity_units::isotope::N1.value() + helicity_units::isotope::O16.value()
            - helicity_units::isotope::O17.value();
        assert!(fabs(forward.mev - step * MEV_PER_U) < 1e-12);
    }

    #[test]
    fn a_chain_of_captures_adds_up() {
        // ¹⁶O + 2n → ¹⁸O is the sum of the two steps through ¹⁷O, and the intermediate cancels because both runs
        // read the same digits for it. This is the property a network needs: a path that arrives in two links
        // must release what one link releases, or the abundances move mass that the Q-values do not account for.
        let first = {
            let (reactants, products) = ([O16, Nuclide::NEUTRON], [O17]);
            q_value_from(
                BuildProfile::Development,
                &Isotopes,
                &reaction(&reactants, &products),
            )
            .expect("all masses")
        };
        let second = {
            let (reactants, products) = ([O17, Nuclide::NEUTRON], [O18]);
            q_value_from(
                BuildProfile::Development,
                &Isotopes,
                &reaction(&reactants, &products),
            )
            .expect("all masses")
        };
        let direct = {
            let (reactants, products) = ([O16, Nuclide::NEUTRON, Nuclide::NEUTRON], [O18]);
            q_value_from(
                BuildProfile::Development,
                &Isotopes,
                &reaction(&reactants, &products),
            )
            .expect("all masses")
        };
        std::println!(
            "S_n(¹⁷O) + S_n(¹⁸O) = {:.9} against {:.9} MeV for ¹⁶O + 2n → ¹⁸O",
            first.mev + second.mev,
            direct.mev
        );
        assert!(fabs(first.mev + second.mev - direct.mev) < 1e-12);
    }

    #[test]
    fn the_electron_weighs_nothing_in_an_atomic_mass_sum() {
        // n → ¹H + e + ν̄. The atomic masses make this a one-term difference, because ¹H's electron stands in
        // for the one the reaction emits — and the check needs no published MeV: the release has to be more than
        // the electron costs and less than two of them, which is 0.511 < Q < 1.022 MeV. It is 0.782.
        let (reactants, products) = (
            [Nuclide::NEUTRON],
            [Nuclide::PROTON, Nuclide::ELECTRON, Nuclide::NEUTRINO],
        );
        let r = reaction(&reactants, &products);
        let q = q_value_from(BuildProfile::Development, &Isotopes, &r)
            .expect("the electron and the neutrino weigh nothing");
        let electron_mev = helicity_units::M_E.value() * C * C / (1.0e6 * ELEMENTARY_CHARGE);
        std::println!(
            "Q(n → ¹H + e + ν̄) = {:.9} MeV against m_e c² = {electron_mev:.9} MeV",
            q.mev
        );
        assert!(
            q.mev > electron_mev,
            "the neutron could not decay: {}",
            q.mev
        );
        assert!(
            q.mev < 2.0 * electron_mev,
            "two electron masses went missing"
        );

        // The convention, measured. Weighing the emitted electron at m_e instead of zero gives 0.271 MeV — below
        // the electron's own rest energy, so a decay that is plainly allowed would come out looking forbidden.
        let wrong = q.mev - electron_mev;
        std::println!("   with the electron counted at m_e: {wrong:.9} MeV");
        assert!(wrong < electron_mev, "the wrong convention did not show");
    }

    #[test]
    fn the_table_names_the_nuclide_it_cannot_weigh() {
        // What this rung does not do, said by the code: the tree has hydrogen, oxygen and the neutron, so ¹⁴C —
        // the nuclide every previous test used as a plausible stranger — cannot be weighed, and the seam says so
        // by name rather than by a wrong answer.
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let r = reaction(&reactants, &products);
        assert_eq!(
            q_value_from(BuildProfile::Development, &Isotopes, &r),
            Err(MassError::Missing(C14))
        );
    }

    const K40: Nuclide = Nuclide::new(40, 19);
    const AR40: Nuclide = Nuclide::new(40, 18);
    const CA40: Nuclide = Nuclide::new(40, 20);
    /// A nuclide that stands for a half-life of zero, which is an infinite rate and is refused as a data error.
    const ZERO_HALF: Nuclide = Nuclide::new(9, 4);

    const C14_MODES: [Branch; 1] = [Branch {
        daughter: N14,
        ratio: 1.0,
    }];

    /// Two modes that **do not sum to one**: a mode has been dropped, and the seam must say so rather than
    /// normalise what is left.
    const K40_MODES: [Branch; 2] = [
        Branch {
            daughter: AR40,
            ratio: 0.25,
        },
        Branch {
            daughter: CA40,
            ratio: 0.6,
        },
    ];

    /// A tiny decay table with no dataset behind it: `14C` decays to `14N` (5700 Julian years), `40K` splits two
    /// ways with one branch missing, `14N` is stable, and one nuclide has a half-life of zero to be refused.
    struct Decays;

    impl Licenced for Decays {
        fn redistributable(&self) -> bool {
            false
        }
    }

    impl DecaySource for Decays {
        fn dataset(&self) -> &'static str {
            "synthetic-nubase"
        }

        fn revision(&self) -> &'static str {
            "test"
        }

        fn half_life(&self, nuclide: Nuclide) -> Option<HalfLife> {
            match nuclide {
                C14 => Some(HalfLife::Seconds(5700.0 * JULIAN_YEAR_S)),
                K40 => Some(HalfLife::Seconds(3.938e16)),
                N14 => Some(HalfLife::Stable),
                ZERO_HALF => Some(HalfLife::Seconds(0.0)),
                _ => None,
            }
        }

        fn branches(&self, nuclide: Nuclide, out: &mut [Branch]) -> Result<usize, DecayError> {
            let modes: &[Branch] = match nuclide {
                C14 => &C14_MODES,
                K40 => &K40_MODES,
                _ => &[],
            };
            if modes.len() > out.len() {
                return Err(DecayError::TooManyBranches(modes.len()));
            }
            out[..modes.len()].copy_from_slice(modes);
            Ok(modes.len())
        }
    }

    /// The Julian year, by definition: 365.25 days of 86 400 s. A definition, not a measurement, which is why it
    /// can appear in a constant here without a provenance.
    const JULIAN_YEAR_S: f64 = 3.155_76e7;

    #[test]
    fn the_decay_constant_of_carbon14() {
        let rate =
            decay_constant(BuildProfile::Development, &Decays, C14).expect("14C has a half-life");
        // ln2 / (5700 * 3.15576e7 s), computed in session.
        let want = 3.853_422_583_443_882e-12;
        assert!(fabs(rate / want - 1.0) < 1e-12, "{}", rate);
    }

    #[test]
    fn release_builds_refuse_gated_decay_sources_before_reading_branches() {
        assert_eq!(
            decay_constant(BuildProfile::Release, &Decays, C14),
            Err(DecayError::NotRedistributable("synthetic-nubase"))
        );
        let mut branches = [Branch {
            daughter: N14,
            ratio: 0.0,
        }; 1];
        assert_eq!(
            link_rate(BuildProfile::Release, &Decays, C14, N14, &mut branches),
            Err(DecayError::NotRedistributable("synthetic-nubase"))
        );
    }

    #[test]
    fn a_stable_nuclide_has_no_decay_constant() {
        assert_eq!(
            decay_constant(BuildProfile::Development, &Decays, N14),
            Err(DecayError::Stable(N14))
        );
    }

    #[test]
    fn a_half_life_that_is_not_a_rate_is_refused() {
        let refused = decay_constant(BuildProfile::Development, &Decays, ZERO_HALF);
        assert_eq!(refused, Err(DecayError::BadHalfLife(ZERO_HALF)));
        assert_eq!(
            decay_constant(BuildProfile::Development, &Decays, N15),
            Err(DecayError::Missing(N15))
        );
    }

    #[test]
    fn a_single_mode_carries_the_whole_rate() {
        let mut buffer = [Branch {
            daughter: N14,
            ratio: 0.0,
        }; 4];
        let total =
            decay_constant(BuildProfile::Development, &Decays, C14).expect("14C has a half-life");
        let to_n14 = link_rate(BuildProfile::Development, &Decays, C14, N14, &mut buffer)
            .expect("one branch, ratio one");
        // Ratio one means the branch rate *is* the total rate, to the bit -- not merely close to it.
        assert_eq!(to_n14, total);
    }

    #[test]
    fn ratios_that_do_not_sum_to_one_are_refused_rather_than_normalised() {
        let mut buffer = [Branch {
            daughter: AR40,
            ratio: 0.0,
        }; 4];
        let refused = link_rate(BuildProfile::Development, &Decays, K40, AR40, &mut buffer);
        assert_eq!(refused, Err(DecayError::RatiosDoNotSum(0.25 + 0.6)));
    }

    #[test]
    fn a_buffer_too_small_is_refused_rather_than_truncated() {
        let mut buffer = [Branch {
            daughter: AR40,
            ratio: 0.0,
        }; 1];
        assert_eq!(
            link_rate(BuildProfile::Development, &Decays, K40, AR40, &mut buffer),
            Err(DecayError::TooManyBranches(2))
        );
    }

    #[test]
    fn a_daughter_that_is_not_a_branch_is_refused() {
        let mut buffer = [Branch {
            daughter: N14,
            ratio: 0.0,
        }; 4];
        assert_eq!(
            link_rate(BuildProfile::Development, &Decays, C14, N15, &mut buffer),
            Err(DecayError::NoSuchBranch {
                parent: C14,
                daughter: N15,
            })
        );
    }

    #[test]
    fn the_chain_takes_its_rate_from_the_decay_source() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&reactants, &products);
        let mut buffer = [Branch {
            daughter: N14,
            ratio: 0.0,
        }; 4];
        let rate = link_rate(BuildProfile::Development, &Decays, C14, N14, &mut buffer)
            .expect("one branch, ratio one");

        // A step of 1e12 s against a rate of 3.85e-12 s^-1: dt*lambda is about 3.9, so a thousand steps is
        // geological and almost nothing should remain.
        let links = [Link::new(beta, 0, 1, rate)];
        let mut chain = Chain::new([C14, N14], [1.0, 0.0], links, 1e12).expect("well formed");
        chain.advance(1000).expect("the implicit network solve");
        let fractions = chain.fractions();
        assert!(fractions[1] > 0.999, "{}", fractions[1]);
        assert!(fabs(chain.total() - 1.0) < 1e-12);
    }

    #[test]
    fn one_licence_rule_covers_both_seams() {
        // The decay source says it may not ship, and the same `admits` that reads a mass source says so.
        let shipped = table(true);
        assert!(admits(BuildProfile::Release, &shipped));
        assert!(!admits(BuildProfile::Release, &Decays));
        assert!(admits(BuildProfile::Development, &Decays));
    }
}
