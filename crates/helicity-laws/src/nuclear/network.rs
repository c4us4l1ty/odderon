//! A provenance-bearing, first-order nuclear reaction network.
//!
//! Unlike [`super::Chain`], which is a reduced two-species transfer model used by the thermal-rate seam, this
//! solver applies each channel's complete product multiset to the inventory. It evolves number abundances per
//! baryon, requires each channel to have exactly one parent reactant, and carries every branch's rate provenance.
//! Thus spontaneous decays can produce daughters, electrons, positrons, and neutrinos without silently dropping
//! products. Multi-reactant kinetics, whose rate depends on the evolving abundance of more than one species, are
//! deliberately refused rather than approximated as first order.
//!
//! The backward-Euler system is linear for these channels. Each stoichiometric column is assembled from the
//! balanced [`Reaction`] and solved with the shared bounded matrix solver. Baryon number and charge are checked
//! before a successful step is committed.

use helicity_dmath::{fabs, is_finite};
use helicity_state::{Nuclide, Reaction};

use super::{
    read_decay_branches, solve_dense, Branch, BuildProfile, DecayError, DecaySource, Provenance,
    MAX_NETWORK_SPECIES,
};

/// Maximum fixed-size reaction channel inventory stored by one network.
pub const MAX_NETWORK_CHANNELS: usize = 64;

/// Why a reaction network could not be constructed or advanced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The species inventory is empty.
    EmptyInventory,
    /// The species inventory exceeds [`MAX_NETWORK_SPECIES`].
    TooManySpecies(usize),
    /// The reaction channel inventory exceeds [`MAX_NETWORK_CHANNELS`].
    TooManyChannels(usize),
    /// The same nuclide appears at more than one inventory index.
    DuplicateSpecies(usize),
    /// A channel's parent index is outside the inventory.
    ParentOutOfRange(usize),
    /// The inventory nuclide at the parent index differs from the reaction's sole reactant.
    ParentReactionMismatch(usize),
    /// A channel product is not represented in the inventory.
    MissingProduct { channel: usize, nuclide: Nuclide },
    /// A channel has a non-positive or non-finite rate constant.
    BadRate(usize),
    /// A positive finite step and rate overflow when multiplied.
    BadCoefficient(usize),
    /// A channel lacks either dataset or revision provenance.
    BadProvenance(usize),
    /// The time step is not positive and finite.
    BadStep,
    /// An initial number abundance is negative or non-finite.
    BadAbundance(usize),
    /// Initial baryon abundance does not sum to one baryon per baryon.
    BadBaryonNormalization,
    /// Initial charge abundance overflows to a non-finite number.
    BadCharge,
    /// Solving or validating a step failed; the previous state remains unchanged.
    NumericalFailure,
}

/// Maximum product multiplicity stored in one fixed-size channel record.
pub const MAX_CHANNEL_PRODUCTS: usize = 16;

/// Why a single reaction channel could not be recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelError {
    /// A first-order channel must have one reactant: its evolving parent species.
    NotSingleParent,
    /// The reaction has more products than the bounded channel record can hold.
    TooManyProducts(usize),
    /// The channel rate is not positive and finite.
    BadRate,
    /// A dataset or revision name is empty.
    BadProvenance,
}

/// One owned first-order channel, with complete products, parent, rate, and provenance.
#[derive(Clone, Copy, Debug)]
pub struct Channel {
    parent: usize,
    reactant: Nuclide,
    products: [Nuclide; MAX_CHANNEL_PRODUCTS],
    product_count: usize,
    lambda: f64,
    provenance: Provenance,
}

impl Channel {
    /// Empty caller-buffer value. It is not a valid network channel; use it to initialize output buffers.
    pub const EMPTY: Self = Self {
        parent: usize::MAX,
        reactant: Nuclide::NEUTRINO,
        products: [Nuclide::NEUTRINO; MAX_CHANNEL_PRODUCTS],
        product_count: 0,
        lambda: 0.0,
        provenance: Provenance::new("", ""),
    };

    /// Copy a balanced reaction into an owned channel record.
    ///
    /// The reaction must have one reactant, and its full product multiset is copied so callers may use temporary
    /// product arrays and source-generated channels do not borrow scratch storage.
    pub fn new(
        reaction: Reaction<'_>,
        parent: usize,
        lambda: f64,
        provenance: Provenance,
    ) -> Result<Self, ChannelError> {
        if reaction.reactants().len() != 1 {
            return Err(ChannelError::NotSingleParent);
        }
        if reaction.products().len() > MAX_CHANNEL_PRODUCTS {
            return Err(ChannelError::TooManyProducts(reaction.products().len()));
        }
        if !is_finite(lambda) || lambda <= 0.0 {
            return Err(ChannelError::BadRate);
        }
        if provenance.dataset.is_empty() || provenance.revision.is_empty() {
            return Err(ChannelError::BadProvenance);
        }
        let mut products = [Nuclide::NEUTRINO; MAX_CHANNEL_PRODUCTS];
        for (index, product) in reaction.products().iter().enumerate() {
            products[index] = *product;
        }
        Ok(Channel {
            parent,
            reactant: reaction.reactants()[0],
            products,
            product_count: reaction.products().len(),
            lambda,
            provenance,
        })
    }

    /// Inventory index whose number abundance drives this channel.
    pub fn parent(&self) -> usize {
        self.parent
    }

    /// Full product multiset, preserving repeated species.
    pub fn products(&self) -> &[Nuclide] {
        &self.products[..self.product_count]
    }

    /// Effective first-order rate in s⁻¹; fixed bath densities are already included.
    pub fn lambda(&self) -> f64 {
        self.lambda
    }

    /// Dataset and revision behind this channel's rate and branch data.
    pub fn provenance(&self) -> Provenance {
        self.provenance
    }
}

/// Why a source-backed beta-minus channel could not be assembled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BetaChannelError {
    /// The decay source was refused or could not provide its half-life/branches.
    Decay(DecayError),
    /// Caller-owned channel output has fewer slots than the source's branch count.
    ShortChannelBuffer { needed: usize, available: usize },
    /// Branch count exceeds the bounded temporary assembly workspace.
    TooManyBranches(usize),
    /// A branch's integer balance could not be constructed from the inferred beta-minus products.
    InvalidDerivedReaction,
    /// This branch is not an unambiguous β⁻ transition (`A` fixed and `Z` increases by one).
    UnsupportedBranch { parent: Nuclide, daughter: Nuclide },
    /// Multiplying total decay constant by the branch ratio did not yield a positive finite rate.
    BadDerivedRate(usize),
    /// The derived channel's integer balance or owned representation was refused.
    InvalidDerivedChannel(ChannelError),
}

/// Read a beta-minus decay's source and build its provenance-bearing, stoichiometric channels.
///
/// The source supplies only daughters and branching fractions, so this adapter deliberately accepts only the
/// unambiguous beta-minus signature `A_daughter = A_parent`, `Z_daughter = Z_parent + 1`. It derives the emitted
/// electron and neutrino from charge/baryon conservation. β⁺ and electron-capture branches are not inferred from
/// daughter identity because that metadata cannot distinguish them. The caller supplies both buffers; output is
/// written only after every source branch validates. A Release build refuses a gated source before reading data.
pub fn beta_minus_channels_from(
    profile: BuildProfile,
    source: &dyn DecaySource,
    parent: Nuclide,
    parent_index: usize,
    branch_buffer: &mut [Branch],
    channel_buffer: &mut [Channel],
) -> Result<usize, BetaChannelError> {
    let (total_rate, count) = read_decay_branches(profile, source, parent, branch_buffer)
        .map_err(BetaChannelError::Decay)?;
    if count > MAX_NETWORK_SPECIES {
        return Err(BetaChannelError::TooManyBranches(count));
    }
    if count > channel_buffer.len() {
        return Err(BetaChannelError::ShortChannelBuffer {
            needed: count,
            available: channel_buffer.len(),
        });
    }

    let provenance = Provenance::new(source.dataset(), source.revision());
    let mut staged = [Channel::EMPTY; MAX_NETWORK_SPECIES];
    for (index, branch) in branch_buffer[..count].iter().enumerate() {
        if branch.daughter.a != parent.a || i16::from(branch.daughter.z) != i16::from(parent.z) + 1
        {
            return Err(BetaChannelError::UnsupportedBranch {
                parent,
                daughter: branch.daughter,
            });
        }
        let lambda = total_rate * branch.ratio;
        if !is_finite(lambda) || lambda <= 0.0 {
            return Err(BetaChannelError::BadDerivedRate(index));
        }
        let reactants = [parent];
        let products = [branch.daughter, Nuclide::ELECTRON, Nuclide::NEUTRINO];
        let reaction = Reaction::new(&reactants, &products)
            .map_err(|_| BetaChannelError::InvalidDerivedReaction)?;
        staged[index] = Channel::new(reaction, parent_index, lambda, provenance)
            .map_err(BetaChannelError::InvalidDerivedChannel)?;
    }
    channel_buffer[..count].copy_from_slice(&staged[..count]);
    Ok(count)
}

/// A closed, one-zone, first-order nuclear reaction network.
///
/// `abundances[i]` is the number of nuclides `i` per baryon, so `Σ AᵢYᵢ = 1` initially. Electrons and
/// neutrinos are ordinary zero-baryon species; charge closure includes electrons and positrons via each reaction.
/// Rates and their provenance are supplied by the caller; the network contains no evaluated-data tables.
pub struct Network<const N: usize> {
    species: [Nuclide; N],
    abundances: [f64; N],
    channels: [Channel; MAX_NETWORK_CHANNELS],
    channel_count: usize,
    dt: f64,
}

impl<const N: usize> Network<N> {
    /// Build a network from its species, initial abundances, channels, and fixed step.
    ///
    /// Every channel must have one parent reactant, list every product in the inventory, and carry non-empty
    /// dataset and revision names. The initial abundance is normalized by baryon number, not by species count.
    pub fn new(
        species: [Nuclide; N],
        abundances: [f64; N],
        channels: &[Channel],
        dt: f64,
    ) -> Result<Self, Error> {
        if !is_finite(dt) || dt <= 0.0 {
            return Err(Error::BadStep);
        }
        if N == 0 {
            return Err(Error::EmptyInventory);
        }
        if N > MAX_NETWORK_SPECIES {
            return Err(Error::TooManySpecies(N));
        }
        if channels.len() > MAX_NETWORK_CHANNELS {
            return Err(Error::TooManyChannels(channels.len()));
        }
        for i in 0..N {
            if species[..i].contains(&species[i]) {
                return Err(Error::DuplicateSpecies(i));
            }
        }
        for (i, abundance) in abundances.iter().enumerate() {
            if !is_finite(*abundance) || *abundance < 0.0 {
                return Err(Error::BadAbundance(i));
            }
        }
        let baryons = Self::baryons_of(&species, &abundances);
        if !is_finite(baryons) || fabs(baryons - 1.0) > 1e-12 {
            return Err(Error::BadBaryonNormalization);
        }
        if !is_finite(Self::charge_of(&species, &abundances)) {
            return Err(Error::BadCharge);
        }
        for (index, channel) in channels.iter().enumerate() {
            if channel.parent >= N {
                return Err(Error::ParentOutOfRange(index));
            }
            if channel.reactant != species[channel.parent] {
                return Err(Error::ParentReactionMismatch(index));
            }
            if !is_finite(channel.lambda) || channel.lambda <= 0.0 {
                return Err(Error::BadRate(index));
            }
            if !is_finite(dt * channel.lambda) {
                return Err(Error::BadCoefficient(index));
            }
            if channel.provenance.dataset.is_empty() || channel.provenance.revision.is_empty() {
                return Err(Error::BadProvenance(index));
            }
            for product in channel.products() {
                if !species.contains(product) {
                    return Err(Error::MissingProduct {
                        channel: index,
                        nuclide: *product,
                    });
                }
            }
        }
        let mut stored_channels = [Channel::EMPTY; MAX_NETWORK_CHANNELS];
        stored_channels[..channels.len()].copy_from_slice(channels);
        Ok(Network {
            species,
            abundances,
            channels: stored_channels,
            channel_count: channels.len(),
            dt,
        })
    }

    /// Species in caller-supplied order.
    pub fn species(&self) -> &[Nuclide; N] {
        &self.species
    }

    /// Current number abundances per baryon.
    pub fn abundances(&self) -> &[f64; N] {
        &self.abundances
    }

    /// Reaction channels, including their data provenance.
    pub fn channels(&self) -> &[Channel] {
        &self.channels[..self.channel_count]
    }

    /// Total baryon abundance, which a closed network conserves to roundoff.
    pub fn baryons(&self) -> f64 {
        Self::baryons_of(&self.species, &self.abundances)
    }

    /// Total charge abundance, including explicitly tracked charged leptons.
    pub fn charge(&self) -> f64 {
        Self::charge_of(&self.species, &self.abundances)
    }

    /// The fixed step in seconds.
    pub fn dt(&self) -> f64 {
        self.dt
    }

    /// One atomic backward-Euler step over the complete reaction stoichiometry.
    ///
    /// The generator column for each channel is `λ·(products − parent)`. Its implicit system is solved in fixed
    /// storage; the state changes only if all abundances are finite and nonnegative and both conserved books close.
    pub fn step(&mut self) -> Result<(), Error> {
        let mut matrix = [[0.0f64; MAX_NETWORK_SPECIES]; MAX_NETWORK_SPECIES];
        let mut rhs = [0.0f64; MAX_NETWORK_SPECIES];
        for i in 0..N {
            matrix[i][i] = 1.0;
            rhs[i] = self.abundances[i];
        }
        for channel in &self.channels[..self.channel_count] {
            let coefficient = self.dt * channel.lambda;
            matrix[channel.parent][channel.parent] += coefficient;
            for product in channel.products() {
                let product_index = self
                    .species
                    .iter()
                    .position(|species| species == product)
                    .ok_or(Error::NumericalFailure)?;
                matrix[product_index][channel.parent] -= coefficient;
            }
            if !is_finite(matrix[channel.parent][channel.parent]) {
                return Err(Error::NumericalFailure);
            }
            for row in &matrix[..N] {
                if !is_finite(row[channel.parent]) {
                    return Err(Error::NumericalFailure);
                }
            }
        }
        if !solve_dense::<N>(&mut matrix, &mut rhs) {
            return Err(Error::NumericalFailure);
        }
        for abundance in &rhs[..N] {
            if *abundance < 0.0 {
                return Err(Error::NumericalFailure);
            }
        }

        let previous_baryons = self.baryons();
        let previous_charge = self.charge();
        let next_baryons = Self::baryons_of(&self.species, &rhs[..N]);
        let next_charge = Self::charge_of(&self.species, &rhs[..N]);
        if !is_finite(next_baryons)
            || !is_finite(next_charge)
            || fabs(next_baryons - previous_baryons) > 1e-10
            || fabs(next_charge - previous_charge) > 1e-10
        {
            return Err(Error::NumericalFailure);
        }
        self.abundances.copy_from_slice(&rhs[..N]);
        Ok(())
    }

    /// Advance a fixed number of steps, stopping at the first refused step.
    pub fn advance(&mut self, steps: usize) -> Result<(), Error> {
        for _ in 0..steps {
            self.step()?;
        }
        Ok(())
    }

    fn baryons_of(species: &[Nuclide; N], abundances: &[f64]) -> f64 {
        let mut total = 0.0;
        for index in 0..N {
            total += f64::from(species[index].a) * abundances[index];
        }
        total
    }

    fn charge_of(species: &[Nuclide; N], abundances: &[f64]) -> f64 {
        let mut total = 0.0;
        for index in 0..N {
            total += f64::from(species[index].z) * abundances[index];
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nuclear::{HalfLife, Licenced};
    use core::cell::Cell;

    const C14: Nuclide = Nuclide::new(14, 6);
    const N14: Nuclide = Nuclide::new(14, 7);
    const B14: Nuclide = Nuclide::new(14, 5);
    const POSITRON: Nuclide = Nuclide::new(0, 1);
    const SOURCE: Provenance = Provenance::new("synthetic-network-test", "v1");

    fn reaction<'a>(reactants: &'a [Nuclide], products: &'a [Nuclide]) -> Reaction<'a> {
        Reaction::new(reactants, products).expect("the test channel balances both integer books")
    }

    fn channel(reaction: Reaction<'_>, parent: usize, lambda: f64) -> Channel {
        Channel::new(reaction, parent, lambda, SOURCE)
            .expect("one parent, explicit products and provenance")
    }

    struct TestDecaySource {
        redistributable: bool,
        branches: [Branch; 2],
        count: usize,
        half_life_reads: Cell<usize>,
        branch_reads: Cell<usize>,
    }

    impl Licenced for TestDecaySource {
        fn redistributable(&self) -> bool {
            self.redistributable
        }
    }

    impl DecaySource for TestDecaySource {
        fn dataset(&self) -> &'static str {
            "synthetic-nubase-beta-test"
        }

        fn revision(&self) -> &'static str {
            "test-v1"
        }

        fn half_life(&self, nuclide: Nuclide) -> Option<HalfLife> {
            self.half_life_reads.set(self.half_life_reads.get() + 1);
            (nuclide == C14).then_some(HalfLife::Seconds(2.0))
        }

        fn branches(&self, nuclide: Nuclide, out: &mut [Branch]) -> Result<usize, DecayError> {
            self.branch_reads.set(self.branch_reads.get() + 1);
            if nuclide != C14 {
                return Err(DecayError::Missing(nuclide));
            }
            if out.len() < self.count {
                return Err(DecayError::TooManyBranches(self.count));
            }
            out[..self.count].copy_from_slice(&self.branches[..self.count]);
            Ok(self.count)
        }
    }

    fn beta_source(redistributable: bool) -> TestDecaySource {
        TestDecaySource {
            redistributable,
            branches: [
                Branch {
                    daughter: N14,
                    ratio: 1.0,
                },
                Branch {
                    daughter: B14,
                    ratio: 0.0,
                },
            ],
            count: 1,
            half_life_reads: Cell::new(0),
            branch_reads: Cell::new(0),
        }
    }

    #[test]
    fn sourced_beta_minus_branches_build_owned_channels_and_keep_provenance() {
        let source = beta_source(true);
        let mut branches = [Branch {
            daughter: N14,
            ratio: 0.0,
        }; 2];
        let mut channels = [Channel::EMPTY; 2];
        let count = beta_minus_channels_from(
            BuildProfile::Development,
            &source,
            C14,
            0,
            &mut branches,
            &mut channels,
        )
        .expect("the source's sole beta-minus branch is converted into a balanced channel");
        assert_eq!(count, 1);
        assert_eq!(
            channels[0].provenance(),
            Provenance::new("synthetic-nubase-beta-test", "test-v1")
        );
        assert_eq!(
            channels[0].products(),
            &[N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]
        );

        let mut network = Network::new(
            [C14, N14, Nuclide::ELECTRON, Nuclide::NEUTRINO],
            [1.0 / 14.0, 0.0, 0.0, 0.0],
            &channels[..count],
            1.0,
        )
        .expect("source-built channels flow into the network without detached metadata");
        network.step().expect("source-backed beta decay step");
        let total_rate = helicity_dmath::LN_2 / 2.0;
        let parent = (1.0 / 14.0) / (1.0 + total_rate);
        let emitted = total_rate * parent;
        assert!(fabs(network.abundances()[0] - parent) < 1e-16);
        assert!(fabs(network.abundances()[1] - emitted) < 1e-16);
        assert!(fabs(network.abundances()[2] - emitted) < 1e-16);
        assert!(fabs(network.abundances()[3] - emitted) < 1e-16);
        assert!(fabs(network.baryons() - 1.0) < 1e-15);
        assert!(fabs(network.charge() - 3.0 / 7.0) < 1e-15);
    }

    #[test]
    fn a_release_network_refuses_gated_decay_data_before_reading_it() {
        let source = beta_source(false);
        let mut branches = [Branch {
            daughter: N14,
            ratio: 0.0,
        }; 2];
        let mut channels = [Channel::EMPTY; 2];
        assert_eq!(
            beta_minus_channels_from(
                BuildProfile::Release,
                &source,
                C14,
                0,
                &mut branches,
                &mut channels,
            ),
            Err(BetaChannelError::Decay(DecayError::NotRedistributable(
                "synthetic-nubase-beta-test"
            )))
        );
        assert_eq!(source.half_life_reads.get(), 0);
        assert_eq!(source.branch_reads.get(), 0);
        assert_eq!(channels[0].parent(), usize::MAX);
        assert_eq!(channels[0].lambda(), 0.0);
    }

    #[test]
    fn unsupported_decay_modes_leave_the_channel_buffer_untouched() {
        let mut source = beta_source(true);
        source.branches = [
            Branch {
                daughter: N14,
                ratio: 0.5,
            },
            Branch {
                daughter: B14,
                ratio: 0.5,
            },
        ];
        source.count = 2;
        let mut branches = [Branch {
            daughter: N14,
            ratio: 0.0,
        }; 2];
        let mut channels = [Channel::EMPTY; 2];
        assert_eq!(
            beta_minus_channels_from(
                BuildProfile::Development,
                &source,
                C14,
                0,
                &mut branches,
                &mut channels,
            ),
            Err(BetaChannelError::UnsupportedBranch {
                parent: C14,
                daughter: B14,
            })
        );
        assert_eq!(channels[0].parent(), usize::MAX);
        assert_eq!(channels[0].lambda(), 0.0);
    }

    #[test]
    fn beta_channel_buffer_refusal_does_not_write_partial_channels() {
        let source = beta_source(true);
        let mut branches = [Branch {
            daughter: N14,
            ratio: 0.0,
        }; 2];
        let mut channels = [Channel::EMPTY; 0];
        assert_eq!(
            beta_minus_channels_from(
                BuildProfile::Development,
                &source,
                C14,
                0,
                &mut branches,
                &mut channels,
            ),
            Err(BetaChannelError::ShortChannelBuffer {
                needed: 1,
                available: 0,
            })
        );
    }

    #[test]
    fn beta_decay_transfers_the_parent_and_tracks_both_emitted_products() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&reactants, &products);
        let channel = channel(beta, 0, 1.0);
        let mut network = Network::new(
            [C14, N14, Nuclide::ELECTRON, Nuclide::NEUTRINO],
            [1.0 / 14.0, 0.0, 0.0, 0.0],
            &[channel],
            1.0,
        )
        .expect("all reaction products are represented and provenance is explicit");

        network.step().expect("the complete stoichiometric solve");
        let y = network.abundances();
        assert!(fabs(y[0] - 1.0 / 28.0) < 1e-16);
        assert!(fabs(y[1] - 1.0 / 28.0) < 1e-16);
        assert!(fabs(y[2] - 1.0 / 28.0) < 1e-16);
        assert!(fabs(y[3] - 1.0 / 28.0) < 1e-16);
        assert!(fabs(network.baryons() - 1.0) < 1e-15);
        assert!(fabs(network.charge() - 3.0 / 7.0) < 1e-15);
        assert_eq!(network.channels()[0].provenance(), SOURCE);
    }

    #[test]
    fn branching_and_a_cycle_conserve_baryon_and_charge_with_full_products() {
        let (minus_r, minus_p) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let (plus_r, plus_p) = ([C14], [B14, POSITRON, Nuclide::NEUTRINO]);
        let minus = reaction(&minus_r, &minus_p);
        let plus = reaction(&plus_r, &plus_p);
        let channels = [channel(minus, 0, 0.5), channel(plus, 0, 0.25)];
        let species = [
            C14,
            N14,
            B14,
            Nuclide::ELECTRON,
            POSITRON,
            Nuclide::NEUTRINO,
        ];
        let mut branched = Network::new(
            species,
            [1.0 / 14.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            &channels,
            1.0,
        )
        .expect("each first-order branch has explicit products");
        branched.step().expect("branching backward-Euler solve");
        let y = branched.abundances();
        assert!(fabs(y[0] - 2.0 / 49.0) < 1e-16);
        assert!(fabs(y[1] - 1.0 / 49.0) < 1e-16);
        assert!(fabs(y[2] - 1.0 / 98.0) < 1e-16);
        assert!(fabs(y[3] - 1.0 / 49.0) < 1e-16);
        assert!(fabs(y[4] - 1.0 / 98.0) < 1e-16);
        assert!(fabs(y[5] - 3.0 / 98.0) < 1e-16);
        assert!(fabs(branched.baryons() - 1.0) < 1e-15);
        assert!(fabs(branched.charge() - 3.0 / 7.0) < 1e-15);

        let (reverse_r, reverse_p) = ([N14], [C14, POSITRON, Nuclide::NEUTRINO]);
        let reverse = reaction(&reverse_r, &reverse_p);
        let cycle_channels = [channel(minus, 0, 0.5), channel(reverse, 1, 0.25)];
        let mut cycle = Network::new(
            species,
            [1.0 / 14.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            &cycle_channels,
            1.0,
        )
        .expect("both directions are one-parent balanced channels");
        cycle.step().expect("cyclic stoichiometric solve");
        let y = cycle.abundances();
        assert!(fabs(y[0] - 5.0 / 98.0) < 1e-16);
        assert!(fabs(y[1] - 2.0 / 98.0) < 1e-16);
        assert!(fabs(y[3] - 5.0 / 196.0) < 1e-16);
        assert!(fabs(y[4] - 1.0 / 196.0) < 1e-16);
        assert!(fabs(y[5] - 3.0 / 98.0) < 1e-16);
        assert!(fabs(cycle.baryons() - 1.0) < 1e-15);
        assert!(fabs(cycle.charge() - 3.0 / 7.0) < 1e-15);
    }

    #[test]
    fn repeated_products_are_counted_as_multiplicity_not_deduplicated() {
        let parent = Nuclide::new(3, 1);
        let neutron = Nuclide::NEUTRON;
        let proton = Nuclide::PROTON;
        let (reactants, products) = ([parent], [neutron, neutron, proton]);
        let breakup = reaction(&reactants, &products);
        let mut network = Network::new(
            [parent, neutron, proton],
            [1.0 / 3.0, 0.0, 0.0],
            &[channel(breakup, 0, 1.0)],
            1.0,
        )
        .expect("synthetic one-parent channel with repeated neutron products");

        network
            .step()
            .expect("full product multiplicity is applied");
        assert!(fabs(network.abundances()[0] - 1.0 / 6.0) < 1e-16);
        assert!(fabs(network.abundances()[1] - 1.0 / 3.0) < 1e-16);
        assert!(fabs(network.abundances()[2] - 1.0 / 6.0) < 1e-16);
        assert!(fabs(network.baryons() - 1.0) < 1e-15);
        assert!(fabs(network.charge() - 1.0 / 3.0) < 1e-15);
    }

    #[test]
    fn the_species_workspace_limit_is_enforced_before_network_use() {
        assert_eq!(
            Network::<65>::new([C14; 65], [1.0 / 14.0; 65], &[], 1.0).err(),
            Some(Error::TooManySpecies(65))
        );
        assert_eq!(
            Network::<0>::new([], [], &[], 1.0).err(),
            Some(Error::EmptyInventory)
        );
    }

    #[test]
    fn multi_reactant_channels_and_untracked_products_are_refused() {
        let (capture_r, capture_p) = ([N14, Nuclide::NEUTRON], [Nuclide::new(15, 7)]);
        let capture = reaction(&capture_r, &capture_p);
        assert_eq!(
            Channel::new(capture, 0, 1.0, SOURCE).err(),
            Some(ChannelError::NotSingleParent)
        );

        let (beta_r, beta_p) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&beta_r, &beta_p);
        assert_eq!(
            Network::new(
                [C14, N14, Nuclide::NEUTRINO],
                [1.0 / 14.0, 0.0, 0.0],
                &[channel(beta, 0, 1.0)],
                1.0,
            )
            .err(),
            Some(Error::MissingProduct {
                channel: 0,
                nuclide: Nuclide::ELECTRON,
            })
        );
    }

    #[test]
    fn stiff_channels_remain_positive_and_conserve_books() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let beta = reaction(&reactants, &products);
        let channel = channel(beta, 0, 1e6);
        let mut network = Network::new(
            [C14, N14, Nuclide::ELECTRON, Nuclide::NEUTRINO],
            [1.0 / 14.0, 0.0, 0.0, 0.0],
            &[channel],
            1e3,
        )
        .expect("finite stiff coefficient");
        network.step().expect("implicit solve at dt·lambda = 1e9");
        assert!(network.abundances().iter().all(|y| *y >= 0.0));
        assert!(fabs(network.baryons() - 1.0) < 1e-12);
        assert!(fabs(network.charge() - 3.0 / 7.0) < 1e-12);
    }
}
