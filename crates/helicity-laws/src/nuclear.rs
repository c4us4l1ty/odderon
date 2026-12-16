//! Stellar nucleosynthesis: what a mass is worth, and a network that cannot invent a nucleon.
//!
//! `docs/BLOCKS.md` B4 is the first block of M1, and `docs/DATA-LICENSING.md` §6.2 decided what may ship:
//! ENDF/B-VIII.0 is `OPEN` on a US-government-work basis, while AME2020, NUBASE2020 and REACLIB arrive through
//! the seam as player-supplied datasets. So this module is written to contain **no table at all**. A mass is a
//! value with its provenance attached ([`Mass`]); a Q-value is arithmetic on those masses and refuses to be
//! computed from a mixture of tables ([`q_value`]); and the network ([`Chain`]) is a set of links, each
//! justified by a [`Reaction`], so a link that does not balance cannot be constructed in the first place.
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

use helicity_dmath::is_finite;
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
/// [`MassError::Missing`] if a participant has no mass; [`MassError::Mixed`] if the masses given come from more
/// than one table; [`MassError::Empty`] if the reaction has no participants.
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
    /// A link runs backwards or in place. The solve is a forward substitution over inventory order, so the
    /// inventory is ordered from the first species to the last and a link may only move forward.
    Unordered {
        /// The index mass leaves.
        from: usize,
        /// The index mass arrives at.
        to: usize,
    },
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

/// A one-zone network: mass fractions, the links between them, and a fixed step.
///
/// "One zone" is the honest description. There is no spatial transport here and no temperature evolution; the
/// rate constants are the caller's, which is what makes this a **network** — the bookkeeping and the solve —
/// rather than a stellar model.
pub struct Chain<'a, const N: usize, const L: usize> {
    nuclides: [Nuclide; N],
    fractions: [f64; N],
    links: [Link<'a>; L],
    dt: f64,
}

impl<'a, const N: usize, const L: usize> Chain<'a, N, L> {
    /// Build a chain from its inventory, its starting fractions, its links and its step.
    ///
    /// # Errors
    ///
    /// Refuses a step that is not positive and finite ([`ChainError::BadStep`]), a fraction that is negative or
    /// not finite ([`ChainError::BadFraction`]), fractions that do not sum to one ([`ChainError::NotNormalised`]),
    /// a rate that is not positive and finite ([`ChainError::BadRate`]), an index outside the inventory
    /// ([`ChainError::OutOfRange`]), a link that runs backwards ([`ChainError::Unordered`]), and a link whose
    /// own reaction does not name its two species ([`ChainError::Mismatch`]).
    pub fn new(
        nuclides: [Nuclide; N],
        fractions: [f64; N],
        links: [Link<'a>; L],
        dt: f64,
    ) -> Result<Self, ChainError> {
        if !is_finite(dt) || dt <= 0.0 {
            return Err(ChainError::BadStep);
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
            if link.from >= link.to {
                return Err(ChainError::Unordered {
                    from: link.from,
                    to: link.to,
                });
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

    /// The inventory, in solve order.
    pub fn nuclides(&self) -> &[Nuclide; N] {
        &self.nuclides
    }

    /// The current mass fractions, in the same order.
    pub fn fractions(&self) -> &[f64; N] {
        &self.fractions
    }

    /// The sum of the fractions, which a conserved network keeps at one.
    pub fn total(&self) -> f64 {
        let mut sum = 0.0f64;
        for fraction in &self.fractions {
            sum += *fraction;
        }
        sum
    }

    /// The step this chain was built with.
    pub fn dt(&self) -> f64 {
        self.dt
    }

    /// One backward-Euler step, in the conservative flux form.
    ///
    /// For each species `i`, `X_i' (1 + dt·Σλ_i→) = X_i + Σ_j flow_{j→i}`, solved in inventory order — which
    /// is why the links may only run forward. The flow `dt·λ·X_j'` is computed **once** and added to the
    /// arrival, because the same number leaving and arriving is what makes the inventory conserved to
    /// rounding rather than to a tolerance; the test measures the residue after a thousand steps.
    ///
    /// Positivity is unconditional: the right-hand side is a sum of non-negative terms over a denominator of at
    /// least one, for any `dt`, at any stiffness.
    // The index *is* the solve -- a forward substitution in order -- so the range loop is the algorithm.
    #[allow(clippy::needless_range_loop)]
    pub fn step(&mut self) {
        let dt = self.dt;
        let mut capacity = [0.0f64; N];
        for k in 0..L {
            capacity[self.links[k].from] += dt * self.links[k].lambda;
        }
        let mut inflow = [0.0f64; N];
        for i in 0..N {
            let x = (self.fractions[i] + inflow[i]) / (1.0 + capacity[i]);
            self.fractions[i] = x;
            for k in 0..L {
                if self.links[k].from == i {
                    inflow[self.links[k].to] += dt * self.links[k].lambda * x;
                }
            }
        }
    }

    /// Step `steps` times.
    pub fn advance(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step();
        }
    }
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
pub trait NuclideSource {
    /// The dataset's name, as the class gate names it (`src/classes.json`).
    fn dataset(&self) -> &'static str;
    /// The revision, as the distributor states it.
    fn revision(&self) -> &'static str;
    /// Whether the dataset may be redistributed in a commercial build — the `OPEN` / `GATED` verdict, as data.
    fn redistributable(&self) -> bool;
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
pub fn admits(profile: BuildProfile, source: &dyn NuclideSource) -> bool {
    match profile {
        BuildProfile::Development => true,
        BuildProfile::Release => source.redistributable(),
    }
}

/// A [`Mass`] from a source, with the source's own provenance attached.
///
/// The caller cannot pass a provenance in, which is the point: a value and its table arrive together or not at
/// all.
pub fn mass_from(source: &dyn NuclideSource, nuclide: Nuclide) -> Option<Mass> {
    let u = source.mass_u(nuclide)?;
    Some(Mass::new(
        nuclide,
        u,
        Provenance::new(source.dataset(), source.revision()),
    ))
}

/// `q_value` through the seam: the same arithmetic, with the provenance taken from the source.
///
/// # Errors
///
/// [`MassError::Missing`] if the source does not carry a participant, [`MassError::Empty`] if the reaction has
/// no participants. [`MassError::Mixed`] is unreachable here, which is the point of the seam.
pub fn q_value_from(
    source: &dyn NuclideSource,
    reaction: &Reaction<'_>,
) -> Result<QValue, MassError> {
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

        chain.advance(1000);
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

        chain.step();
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
            chain.advance((2.0 / dt) as usize);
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
    fn a_backward_link_is_refused() {
        let (reactants, products) = ([N14, Nuclide::NEUTRON], [N15]);
        let capture = reaction(&reactants, &products);
        let links = [Link::new(capture, 2, 1, 0.2)];
        let refused = Chain::new([C14, N14, N15], [1.0, 0.0, 0.0], links, 1e-3).err();
        assert_eq!(refused, Some(ChainError::Unordered { from: 2, to: 1 }));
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

    impl NuclideSource for Table {
        fn dataset(&self) -> &'static str {
            self.dataset
        }

        fn revision(&self) -> &'static str {
            self.revision
        }

        fn redistributable(&self) -> bool {
            self.redistributable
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
    fn the_seam_and_the_table_agree() {
        let (reactants, products) = ([C14], [N14, Nuclide::ELECTRON, Nuclide::NEUTRINO]);
        let r = reaction(&reactants, &products);
        let source = beta_table();
        let masses = BETA_MASSES;
        let direct = q_value(&r, &masses).expect("every participant has a mass");
        let through = q_value_from(&source, &r).expect("the source carries every participant");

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
            q_value_from(&table(true), &r),
            Err(MassError::Missing(Nuclide::ELECTRON))
        );
    }

    #[test]
    fn a_release_build_refuses_data_a_development_build_may_borrow() {
        let shipped = table(true);
        let borrowed = table(false);
        assert!(admits(BuildProfile::Release, &shipped));
        assert!(admits(BuildProfile::Development, &shipped));
        // The player's own copy: fine to read, never fine to ship.
        assert!(admits(BuildProfile::Development, &borrowed));
        assert!(!admits(BuildProfile::Release, &borrowed));
    }

    #[test]
    fn a_mass_carries_the_provenance_of_its_source() {
        let source = table(true);
        let mass = mass_from(&source, C14).expect("the source carries 14C");
        assert_eq!(mass.u, 14.003);
        assert_eq!(mass.prov, Provenance::new("synthetic-ame", "test"));
        assert_eq!(mass_from(&source, N15), None);
    }
}
