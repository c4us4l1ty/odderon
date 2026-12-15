//! The room: one lumped capacity, one conductance to outdoors, one solar aperture.
//!
//! A zone is the smallest thing a thermal model can be and still answer a question the player asks ("if I
//! close the curtain, how cold does it get overnight?"). Everything the room does is one ODE, and the
//! provenance of each coefficient is stated at the coefficient rather than in a table elsewhere.

use crate::is_positive_finite;
use crate::provenance::{Prov, Quantity};
use helicity_dmath::{exp, is_finite};

/// A lumped thermal zone: one capacity, one conductance to outdoors, one solar aperture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    /// Heat capacity of everything that responds on the fast timescale, J/K.
    ///
    /// The air alone is ~75 kJ/K for a 25 m² room at 2.5 m (75 kg × 1005 J/kg·K), which would swing very much
    /// faster than "minutes". The effective figure for a furnished room is 1.59× that, and the difference is
    /// exactly what `Assumed` is for: the air number is measurable, the effective number is a modelling choice.
    /// Measured against the three plausible capacities, the ten-minute drop is 17.7 K at 30 kJ/K, 8.9 K at the
    /// air alone, and 5.9 K at 120 kJ/K — so "several kelvin over minutes" holds across the range and the 120 kJ/K
    /// is choosing where in it to sit, not making the claim true.
    ///
    /// The number here was once given as "~30 kJ/K", with `25 × 2.5 × 1.2 × 1005` written out beside it in
    /// justification — a product that is 75 375, not 30 000. The stated ratio "~4x the air" was wrong for the
    /// same reason; the real ratio is 1.59x. The *choice* of 120 kJ/K survives (it is still what puts the
    /// ten-minute drop at 5.9 K), but the argument attached to it did not, which is the failure mode this
    /// project keeps having: a number asserted next to its own disproof.
    pub heat_capacity: Quantity,
    /// Conductance from the zone to outdoor air, W/K. Includes envelope conduction and the inner surface
    /// convection coefficient, lumped. **This is the least well-founded number in the module**: it depends on
    /// construction, on wind, and on which wall the sun is on, and no single value is right for a room.
    pub loss_conductance: Quantity,
    /// Glazing area, m².
    pub glazing_area: Quantity,
    /// Solar heat gain coefficient, dimensionless 0–1.
    pub shgc: Quantity,
}

/// The state of a zone: one temperature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneState {
    /// Zone temperature, K.
    pub temperature_k: f64,
}

/// What the outdoors is doing. Held separately from the state because it is an input, not something the model
/// evolves — the room does not change the weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outdoors {
    /// Outdoor air temperature, K.
    pub temperature_k: f64,
    /// Total irradiance on the glazing, W/m², **in the plane of the glazing**.
    ///
    /// Not the horizontal global irradiance: a vertical window at 4 pm in summer receives several times what a
    /// horizontal surface does. Passing the wrong one is a factor-of-three error that looks entirely plausible,
    /// which is why the units and the plane are both named.
    pub irradiance_w_per_m2: f64,
}

/// A load on the zone: something inside it producing heat, W.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InternalGain {
    /// Steady sensible heat, W.
    pub watts: f64,
}

impl Zone {
    /// The §6.7 room: 25 m² of floor, 3 m² of glazing, reasonably insulated.
    ///
    /// Every number here is `Assumed` and says so. The heat capacity is the one worth arguing about: the air
    /// alone is ~75 kJ/K for this room at 2.5 m (75 kg × 1005 J/kg·K), and 120 kJ/K is 1.59× that, which is what
    /// makes the bible's "several kelvin over minutes" come out as measured: **5.9 K in the first ten minutes**
    /// after the curtain closes, against a 44.4 min time constant.
    ///
    /// This paragraph carried "~30 kJ/K (25 × 2.5 × 1.2 × 1005)" and "several times that" for two rounds. The
    /// product is 75 375; the ratio is 1.59. It was fixed once in the struct field's doc and missed here, which is
    /// the failure mode a second copy of a claim always produces: the correction looks done because one copy of it
    /// changed. `docs/BUILD-PLAN.md` §4b records the same lesson for the ladder.
    pub fn small_apartment_room() -> Zone {
        Zone {
            heat_capacity: Quantity {
                value: 120_000.0,
                prov: Prov::Assumed {
                    basis: "furnished 25 m2 room, 1.59x its 75 kJ/K air mass",
                },
                sigma: 40_000.0,
            },
            loss_conductance: Quantity {
                value: 45.0,
                prov: Prov::Assumed {
                    basis: "envelope + inner convection, single glazing class",
                },
                sigma: 15.0,
            },
            glazing_area: Quantity {
                // `Assumed`, not `Defined`: 3 m² is the bible's number for a room the bible invented. It is exact
                // *in the bible*, which is a different kind of fact from exact in the SI, and the first version of
                // this struct marked it `Defined` — the exactness of a fiction.
                value: 3.0,
                prov: Prov::Assumed {
                    basis: "GAME-DESIGN-BIBLE 6.7, the room this module exists to model",
                },
                sigma: 0.5,
            },
            shgc: Quantity {
                value: 0.60,
                prov: Prov::Assumed {
                    basis: "clear double glazing, NFRC whole-window SHGC 0.55-0.65",
                },
                sigma: 0.05,
            },
        }
    }

    /// The same room with the curtain closed.
    ///
    /// SHGC 0.05 is a heavy opaque curtain. It is not zero, because a curtain is not a shutter: it blocks the
    /// direct beam and leaks around the edges, and claiming zero would make the closed state a different kind of
    /// object from the open one.
    pub fn curtain_closed(&self) -> Zone {
        Zone {
            shgc: Quantity {
                value: 0.05,
                prov: Prov::Assumed {
                    basis: "heavy opaque curtain, bible 6.7 figure",
                },
                sigma: 0.02,
            },
            ..*self
        }
    }

    /// The same room with the curtain in an ARBITRARY position, `0.0` open to `1.0` closed.
    ///
    /// A cloth drawn a third of the way down passes a third of what the open window passes. That is a
    /// model, and naming it as one matters: SHGC is not *exactly* linear in coverage (light leaking round
    /// a half-drawn hem is more than half a closed curtain), but it is the first-order behaviour of a
    /// covered aperture and it is what a person feels when they pull a curtain halfway. The alternative --
    /// two states and nothing between -- means a cloth cannot be held anywhere but the ends of its travel,
    /// which is not what a hand does to a curtain.
    ///
    /// The two ends are **the module's own**, `small_apartment_room()` and `curtain_closed()`, so this
    /// introduces no third SHGC and no new constant at all. `0.0` and `1.0` reproduce those two exactly,
    /// which is the property `tests/thermal.rs` pins: a fraction that disagreed with the toggle at its ends
    /// would give the page two different curtains depending on which one it asked.
    pub fn curtain_at(&self, fraction: f64) -> Zone {
        let f = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        // THE ENDS ARE THE TOGGLE STATES THEMSELVES, not a lerp that ought to agree with them. Writing
        // `open + (closed - open) * 1.0` gets 0.050000000000000044 where `curtain_closed()` says 0.05 --
        // 4e-17 apart, which is nothing thermally and is exactly the kind of nothing that makes an
        // equality assertion between the two curtains false forever. Returning the two zones by name
        // means "fully drawn" and "closed" are the same object by construction, which is the property the
        // page needs: it asks the kernel both ways.
        if f <= 0.0 {
            return *self;
        }
        if f >= 1.0 {
            return self.curtain_closed();
        }
        let open_shgc = self.shgc.value;
        let closed_shgc = self.curtain_closed().shgc.value;
        Zone {
            shgc: Quantity {
                value: open_shgc + (closed_shgc - open_shgc) * f,
                prov: Prov::Derived {
                    method: "shgc-in-coverage",
                },
                sigma: self.shgc.sigma,
            },
            ..*self
        }
    }

    /// Solar gain through the glazing, W.
    ///
    /// `irradiance × area × SHGC`. Three multiplied numbers, and the whole of the bible's curtain experiment:
    /// closing the curtain drops `shgc` from ~0.6 to ~0.05 while the other two are unchanged.
    pub fn solar_gain(&self, outdoors: &Outdoors) -> f64 {
        self.glazing_area.value * outdoors.irradiance_w_per_m2 * self.shgc.value
    }

    /// Conductive loss to outdoors, W. Positive means the zone is losing heat.
    pub fn loss(&self, state: &ZoneState, outdoors: &Outdoors) -> f64 {
        self.loss_conductance.value * (state.temperature_k - outdoors.temperature_k)
    }

    /// Net heat into the zone with no cooling, W. Positive means it is warming.
    pub fn net_gain(&self, state: &ZoneState, outdoors: &Outdoors, internal: &InternalGain) -> f64 {
        self.solar_gain(outdoors) + internal.watts - self.loss(state, outdoors)
    }

    /// The temperature the zone would settle at with no cooling, K.
    ///
    /// `T_out + Q/(UA)`. Returned as `None` when the conductance is not positive, because then there is no
    /// equilibrium — an insulated room with a gain source heats without bound, and returning a very large number
    /// would look like an answer.
    pub fn free_float_temperature(
        &self,
        outdoors: &Outdoors,
        internal: &InternalGain,
    ) -> Option<f64> {
        if !is_positive_finite(self.loss_conductance.value) {
            return None;
        }
        Some(
            outdoors.temperature_k
                + self.net_gain_at(outdoors, internal) / self.loss_conductance.value,
        )
    }

    /// Net gain evaluated at the free-float temperature — i.e. with the loss term dropped.
    fn net_gain_at(&self, outdoors: &Outdoors, internal: &InternalGain) -> f64 {
        self.solar_gain(outdoors) + internal.watts
    }

    /// One explicit step of the lumped energy balance, K.
    ///
    /// `C dT/dt = Q_solar + Q_internal − UA(T − T_out) − Q_cooling`.
    ///
    /// **Explicit, not implicit**, and the time step is the caller's responsibility — but the caller is given the
    /// bound rather than being expected to know it: see [`Zone::max_stable_step`]. An explicit integrator run
    /// past its stability limit does not fail, it oscillates with growing amplitude, which in a game looks like a
    /// rendering bug.
    pub fn step(
        &self,
        state: &ZoneState,
        outdoors: &Outdoors,
        internal: &InternalGain,
        cooling_w: f64,
        dt_s: f64,
    ) -> ZoneState {
        let net = self.net_gain(state, outdoors, internal) - cooling_w;
        ZoneState {
            temperature_k: state.temperature_k + net * dt_s / self.heat_capacity.value,
        }
    }

    /// The largest explicit step this zone can take without going unstable, s.
    ///
    /// `2C/UA` is the stability limit of forward Euler on `C dT/dt = −UA·T + …`, and this returns **half** of it,
    /// because the limit is where the scheme stops being *stable*, not where it stops being *accurate*: a step at
    /// the limit conserves energy but rings.
    ///
    /// The halving is spelled out because the earlier version of this doc called `C/UA` the limit and then
    /// justified the halving by a distinction between stability and accuracy — comment, constant and test each
    /// said something different, and all three passed. The test now pins all of it: `C/UA` converges, `3·C/UA`
    /// diverges, and the returned bound sits between them.
    pub fn max_stable_step(&self) -> Option<f64> {
        if !is_positive_finite(self.loss_conductance.value) {
            return None;
        }
        Some(self.heat_capacity.value / self.loss_conductance.value)
    }
}

/// Exponential approach of a first-order system toward an equilibrium, for reporting settling time.
///
/// `ΔT(t) = ΔT₀ · exp(−t/τ)` with `τ = C/UA`. Present because the *time* the room takes to cool is half of the
/// §6.7 claim ("cool by several kelvin over minutes") and it is the half a step-by-step integration makes hard to
/// state. `None` for a non-positive time constant.
pub fn first_order_fraction_remaining(tau_s: f64, elapsed_s: f64) -> Option<f64> {
    if !is_positive_finite(tau_s) || !is_finite(elapsed_s) || elapsed_s < 0.0 {
        return None;
    }
    Some(exp(-elapsed_s / tau_s))
}
