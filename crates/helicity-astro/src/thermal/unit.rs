//! The unit: a vapour-compression cycle, its calibration, and the two ways it rejects heat.
//!
//! The map's job is to reproduce a nameplate at one lift and to be *predictive* away from it, and this file
//! keeps those two claims separate: `second_law_efficiency` is a calibration and is labelled one, so its
//! agreement with the anchor is arithmetic rather than evidence.

use super::room::{InternalGain, Outdoors, Zone, ZoneState};
use super::{STEFAN_BOLTZMANN, ZERO_CELSIUS};
use crate::is_positive_finite;
use crate::provenance::{Prov, Quantity};
use helicity_dmath::{exp, is_finite, pow};

/// A closed-loop vapour-compression heat pump, by its Copeland correlation.
///
/// ```text
/// COP = η₂ · T_evap / (T_cond − T_evap)
/// ```
///
/// with temperatures absolute. This is Carnot's coefficient of performance multiplied by a second-law
/// efficiency `η₂` that stands in for everything a real cycle loses — throttling, superheat, pressure drop,
/// motor heat.
///
/// **`η₂` is a calibration here, not a lookup.** A quoted range of 0.4–0.5 for small units was the first version
/// of this comment, and it was wrong in a way that mattered: at a 31 K lift, `η₂ = 0.45` implies EER 16.4, which
/// is an inverter machine, not the constant-speed unit this class describes. The range that spans real window
/// units at 0.30–0.35 was derived backwards from EER 9–12, and [`VapourCompression::window_unit`] carries 0.35
/// because that is what reproduces a *measured* nameplate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VapourCompression {
    /// Second-law efficiency, dimensionless.
    pub second_law_efficiency: Quantity,
    /// Evaporating temperature, K. Below the zone setpoint by the approach.
    pub evaporating_k: Quantity,
    /// Condensing temperature, K. Above outdoor air by the approach.
    pub condensing_k: Quantity,
    /// The temperature the loop holds the zone at, K.
    pub setpoint_k: f64,
    /// Compressor electrical draw when running, W.
    ///
    /// A window unit cycles: it runs at one speed or it does not run. Modelling a modulating compressor would
    /// make the meter reading smooth and would be a different, larger machine.
    pub rated_draw_w: Quantity,
    /// Cooling the nameplate claims, W.
    ///
    /// Carried so that the correlation can be **checked against a real unit** rather than only against itself.
    /// `cop()` is a prediction; `nameplate_cop()` is a measurement; the test that compares them is the only thing
    /// in this file that says the correlation is anchored in anything.
    pub nameplate_cooling_w: Quantity,
    /// Cyclic degradation coefficient `C_d`, dimensionless.
    ///
    /// A cycling unit is *worse* at part load than the linear duty-cycle model says: each start loses capacity
    /// and efficiency to the pressure equalisation that happens while it is off. ASHRAE's seasonal procedure
    /// carries this as `EER_part = (1 − C_d(1 − PLF))·EER`, with `C_d` between 0.04 and 0.25 for residential
    /// equipment and 0.10 the usual default. Omitting it (as this module did at first) makes the predicted draw
    /// *too low* at part load — and the room's part load is where the curtain claim lives.
    pub cycling_degradation: Quantity,
}

impl VapourCompression {
    /// An ordinary 12 000 BTU/h window unit, at its measured nameplate.
    ///
    /// The anchor is a real appliance: **12 000 BTU/h of cooling for about 1 091 W of electricity**, which is
    /// EER 11 — the middle of the measured band for window units (9–12, so COP 2.6–3.5). Everything else is
    /// derived from, or checked against, that pair of numbers.
    ///
    /// `second_law_efficiency` is the one value chosen rather than looked up, and it is chosen the honest way:
    /// 0.35 is what makes the Copeland map reproduce this unit's measured COP at this unit's lift. That makes it
    /// a calibration, not a prediction, and [`VapourCompression::nameplate_cop`] exists so the difference between
    /// the two stays visible.
    pub fn window_unit() -> VapourCompression {
        VapourCompression {
            second_law_efficiency: Quantity {
                value: 0.35,
                prov: Prov::Assumed {
                    basis: "the eta_2 that reproduces a measured EER 11 at a 31 K lift; 0.30-0.35 spans the class",
                },
                sigma: 0.05,
            },
            evaporating_k: Quantity {
                value: ZERO_CELSIUS + 15.0,
                prov: Prov::Assumed {
                    basis: "24 C setpoint less a 9 K air-side approach and 3 K superheat",
                },
                sigma: 2.0,
            },
            condensing_k: Quantity {
                value: ZERO_CELSIUS + 46.0,
                prov: Prov::Assumed {
                    basis: "35 C summer day plus a 6 K approach and 5 K subcool",
                },
                sigma: 2.0,
            },
            setpoint_k: ZERO_CELSIUS + 24.0,
            rated_draw_w: Quantity {
                value: 1_091.0,
                prov: Prov::Measured { sigma: 170.0 },
                sigma: 170.0,
            },
            nameplate_cooling_w: Quantity {
                value: 3_517.0,
                prov: Prov::Measured { sigma: 60.0 },
                sigma: 60.0,
            },
            cycling_degradation: Quantity {
                value: 0.10,
                prov: Prov::Assumed {
                    basis: "ASHRAE cyclic degradation coefficient, 0.04-0.25 for residential, 0.10 default",
                },
                sigma: 0.05,
            },
        }
    }

    /// The measured COP: nameplate cooling divided by nameplate draw.
    ///
    /// **3.224** for [`VapourCompression::window_unit`], against the correlation's **3.253** — agreement to 0.9 %.
    /// This is the reference the correlation is checked against, and it is a measurement rather than a
    /// rearrangement of the correlation.
    pub fn nameplate_cop(&self) -> Option<f64> {
        let cooling = self.nameplate_cooling_w.value;
        let draw = self.rated_draw_w.value;
        if !is_positive_finite(cooling) || !is_positive_finite(draw) {
            return None;
        }
        Some(cooling / draw)
    }

    /// Coefficient of performance at the stored temperatures. `None` when there is no lift to work across.
    pub fn cop(&self) -> Option<f64> {
        let t_evap = self.evaporating_k.value;
        let t_cond = self.condensing_k.value;
        if !is_finite(t_evap) || !is_finite(t_cond) || !is_positive_finite(t_cond - t_evap) {
            return None;
        }
        let eta = self.second_law_efficiency.value;
        if !is_positive_finite(eta) {
            return None;
        }
        Some(eta * t_evap / (t_cond - t_evap))
    }

    /// Cooling delivered at full speed, W.
    pub fn capacity_w(&self) -> Option<f64> {
        Some(self.rated_draw_w.value * self.cop()?)
    }

    /// Electrical draw while removing `cooling_w`, W — including the cycling and its penalty.
    ///
    /// Below capacity the unit runs a fraction `PLF = cooling/capacity` of the time, so the *average* draw is
    /// `rated · PLF / COP_part`. The COP at part load is degraded from the full-load one by
    /// `1 − C_d(1 − PLF)`, which is ASHRAE's cyclic degradation term: a cycling unit loses efficiency at every
    /// start, and at a 26 % runtime fraction it loses about 7 % of its COP.
    ///
    /// **The direction of that correction matters, and the first version of this function had it backwards.** It
    /// claimed a real unit's COP *improves* at part load, and that omitting the term therefore made the predicted
    /// draw conservative. Both halves were wrong: for constant-speed equipment the measurements say part-load
    /// efficiency is *lower* (that is what `C_d` exists to describe), so the omission understated the draw. The
    /// curtain claim survived because closing the curtain drops the load in the numerator by more than the
    /// degradation eats, but the *sizes* were wrong: 281 W instead of 304 W, an 8 % error in the number the
    /// player reads off the meter.
    pub fn draw_for(&self, cooling_w: f64) -> Option<f64> {
        if !is_finite(cooling_w) || cooling_w < 0.0 {
            return None;
        }
        let cop = self.cop()?;
        let capacity = self.capacity_w()?;
        if capacity <= 0.0 {
            return None;
        }
        if cooling_w > capacity {
            // Not a small error: the unit cannot do this, and pretending otherwise would let the zone hold a
            // setpoint it physically could not reach.
            return None;
        }
        if cooling_w == 0.0 {
            return Some(0.0);
        }
        let part_load_fraction = cooling_w / capacity;
        let cd = self.cycling_degradation.value;
        if !is_finite(cd) || !(0.0..=1.0).contains(&cd) {
            return None;
        }
        let degraded_cop = cop * (1.0 - cd * (1.0 - part_load_fraction));
        if !is_positive_finite(degraded_cop) {
            return None;
        }
        Some(self.rated_draw_w.value * part_load_fraction * (cop / degraded_cop))
    }

    /// The same unit COMMANDED to a different setpoint, K.
    ///
    /// A thermostat is not a number the controller reads: it moves the evaporator. A window unit holds its
    /// leaving air about 9 K below the return-air temperature it is trying to reach, so lowering the setpoint
    /// lowers the evaporating temperature with it -- and the lift across the compressor grows, which is the
    /// whole reason a colder setting costs more rather than the same. Deriving `evaporating_k` from
    /// `setpoint_k` with the SAME 9 K approach `window_unit()` documents keeps that coupling in one place;
    /// holding the evaporator fixed while the setpoint moves would model a unit that gets cheaper as you ask
    /// it for more, and the draw would be a straight line in the setpoint, which is the specific shape this
    /// function exists to avoid.
    ///
    /// `condensing_k` does not move: the condenser rejects to the same outdoor air whatever the room is set to.
    ///
    /// A setpoint outside the range a window unit's thermostat can even be dialled to is clamped, not
    /// extrapolated -- outside it this is no longer this machine, and a plausible-looking draw for an
    /// impossible setting is the failure mode this project keeps deleting.
    pub fn commanded_to(&self, setpoint_k: f64) -> VapourCompression {
        // The thermostat's own travel: 16 C to 30 C is what the dial on a window unit covers.
        let lo = ZERO_CELSIUS + 16.0;
        let hi = ZERO_CELSIUS + 30.0;
        let target = if is_finite(setpoint_k) {
            setpoint_k.clamp(lo, hi)
        } else {
            self.setpoint_k
        };
        let approach = self.setpoint_k - self.evaporating_k.value;
        VapourCompression {
            evaporating_k: Quantity {
                value: target - approach,
                // Derived, and it says so: the evaporator follows the setpoint by the approach the factory
                // unit is specified at, so this is the same machine at a different dial position.
                prov: Prov::Derived {
                    method: "evaporator-follows-setpoint",
                },
                sigma: self.evaporating_k.sigma,
            },
            setpoint_k: target,
            ..*self
        }
    }

    /// The cooling needed to hold the setpoint, W. Zero when the zone would float at or below it.
    pub fn cooling_to_hold(
        &self,
        zone: &Zone,
        outdoors: &Outdoors,
        internal: &InternalGain,
    ) -> f64 {
        let held = ZoneState {
            temperature_k: self.setpoint_k,
        };
        let net = zone.net_gain(&held, outdoors, internal);
        if net > 0.0 {
            net
        } else {
            0.0
        }
    }
}

/// Radiative heat a surface rejects, W, by Stefan–Boltzmann.
///
/// `ε σ A (T⁴ − T_surround⁴)`. Both temperatures absolute.
///
/// Passing Celsius makes the answer **smaller**, not larger, and by a factor that grows as the temperature falls:
/// a 300 K surface rejecting against 273 K gives 143.6 W, while the same surface passed as Celsius (26.85 against
/// 0) gives 0.0295 W — a factor of 4 874. The earlier version of this doc said "about a factor of 300", which was
/// an unmeasured guess in a comment whose whole subject was the danger of unmeasured numbers. `tests/thermal.rs`
/// pins the measured ratio.
pub fn radiative_rejection(
    area_m2: f64,
    emissivity: f64,
    surface_k: f64,
    surroundings_k: f64,
) -> Option<f64> {
    if !is_finite(area_m2)
        || !is_finite(emissivity)
        || !is_finite(surface_k)
        || !is_finite(surroundings_k)
    {
        return None;
    }
    if area_m2 < 0.0
        || !(0.0..=1.0).contains(&emissivity)
        || surface_k <= 0.0
        || surroundings_k < 0.0
    {
        return None;
    }
    // `pow` rather than `x*x*x*x` so the compiler cannot reassociate it, and so the same function is used for
    // both temperatures — the difference of two fourth powers is the one place in this file where a
    // reassociated expression could change a result by more than an ulp.
    Some(emissivity * STEFAN_BOLTZMANN * area_m2 * (pow(surface_k, 4.0) - pow(surroundings_k, 4.0)))
}

/// The temperature a radiator settles at, K, given a heat load and a rejection temperature.
///
/// Inverts [`radiative_rejection`]: `T = (Q/(εσA) + T_surr⁴)^(1/4)`. This is the sizing direction — you know
/// the load and you want the area — and it is the one a player actually asks about.
pub fn radiator_temperature(
    heat_load_w: f64,
    area_m2: f64,
    emissivity: f64,
    surroundings_k: f64,
) -> Option<f64> {
    if !is_finite(heat_load_w)
        || !is_finite(area_m2)
        || !is_finite(emissivity)
        || !is_finite(surroundings_k)
    {
        return None;
    }
    if heat_load_w < 0.0
        || area_m2 <= 0.0
        // `emissivity` must be *strictly* positive. The inversion divides by it, and a zero-emissivity
        // surface rejects no heat at any temperature: a positive load then has no finite solution and a
        // zero load has infinitely many, so neither is a temperature to return. The earlier version
        // admitted `0` through an inclusive range and returned `inf` for a positive load and `NaN` for a
        // zero one -- a reading where the contract promises `None`. NaN is excluded by the range test
        // itself, since `NaN > 0.0` is false.
        || !(emissivity > 0.0 && emissivity <= 1.0)
        || surroundings_k < 0.0
    {
        return None;
    }
    let base = heat_load_w / (emissivity * STEFAN_BOLTZMANN * area_m2) + pow(surroundings_k, 4.0);
    if base <= 0.0 {
        return None;
    }
    Some(pow(base, 0.25))
}

/// Performance of a vapour-compression cycle as a function of lift, dimensionless.
///
/// A convenience for plotting and for tests: the closed form for the COP ratio between two operating points.
/// Returns `lift_2/lift_1` — the **COP at `lift_1` divided by the COP at `lift_2`**. A ratio above 1 therefore
/// means the second operating point is the worse one. The earlier version of this doc stated the inverse
/// quotient while the code returned this one, and nothing caught it, because the only test asserted `ratio > 1.0`,
/// which both spellings satisfy. `None` for a non-positive lift, where the question has no meaning.
pub fn cop_ratio_between_lifts(lift_1_k: f64, lift_2_k: f64) -> Option<f64> {
    if !is_positive_finite(lift_1_k) || !is_positive_finite(lift_2_k) {
        return None;
    }
    Some(lift_2_k / lift_1_k)
}
