//! The cryogen: liquid oxygen
//!
//! Physical constants are `Defined` because they are facts about the world, not choices — the same
//! discipline [`thermal`] applies to `STEFAN_BOLTZMANN`. The modelling choices that follow (the chill time
//! constant, the bleed fraction, the cavitation threshold) are `Assumed` and say what they rest on.

use crate::is_positive_finite;
use crate::provenance::{Prov, Quantity};
use helicity_dmath::{exp, is_finite};

/// Normal boiling point of LOX, K. The anchor for [`vapour_pressure_kpa`]: at this temperature the vapour
/// pressure is one atmosphere by definition.
pub const LOX_NBP_K: f64 = 90.188;

/// Standard atmosphere, kPa. The pressure at the normal boiling point.
pub const ATMOSPHERE_KPA: f64 = 101.325;

/// Specific gas constant of O₂, J/(kg·K): the universal constant divided by the molar mass of molecular
/// oxygen (0.0319988 kg/mol). Used by the Clausius–Clapeyron saturation curve.
pub const LOX_GAS_CONSTANT: f64 = 8.314_462_618 / 0.031_998_8;

/// Latent heat of vaporisation of LOX at the normal boiling point, J/kg.
///
/// Marked `Assumed` rather than `Defined`: it is a measured property, but it varies with pressure and
/// temperature, and the value used here is a representative one for the band this model operates in. The
/// saturation curve below treats it as constant, which is the approximation being flagged.
pub const LOX_LATENT_HEAT: Quantity = Quantity {
    value: 213_000.0,
    prov: Prov::Assumed {
        basis:
            "LOX latent heat at the NBP, ~213 kJ/kg; treated as constant by the saturation curve",
    },
    sigma: 5_000.0,
};

/// Specific heat of liquid LOX, J/(kg·K). A representative value; used only to convert a subcooling margin
/// in kelvin into the enthalpy margin in J/kg that the flash balance needs.
pub const LOX_CP: Quantity = Quantity {
    value: 1_700.0,
    prov: Prov::Assumed {
        basis: "liquid LOX specific heat, ~1.7 kJ/kg·K near the NBP",
    },
    sigma: 200.0,
};

/// The temperature the line starts at before chilldown, K — warm gas left in the pipe from the previous
/// operation (or from sitting at ambient). This is the heat the chilldown has to remove.
pub const LINE_INITIAL_TEMP_K: Quantity = Quantity {
    value: 300.0,
    prov: Prov::Assumed {
        basis: "a pad line at ambient before chilldown, ~300 K",
    },
    sigma: 10.0,
};

/// The temperature the line is chilled toward, K. Cold gas running through the line drives it toward the
/// cryogen's own temperature; this is the floor the chilldown asymptotes to.
pub const LINE_CHILL_FLOOR_K: Quantity = Quantity {
    value: 95.0,
    prov: Prov::Assumed {
        basis: "a few kelvin above the LOX NBP, the practical floor of a gas chilldown",
    },
    sigma: 5.0,
};

/// The time constant of the line's chilldown, s. One `e-folding` of residual heat per `tau_chill` seconds
/// of chill time. A modelling choice: a real line's chill rate depends on flow, insulation and geometry.
pub const CHILL_TAU_S: Quantity = Quantity {
    value: 60.0,
    prov: Prov::Assumed {
        basis: "lumped line chilldown time constant, one e-folding per minute of chill",
    },
    sigma: 20.0,
};

/// The fraction of the line's residual heat one purge/bleed cycle removes, dimensionless 0–1. Each bleed
/// runs warm gas out and cold gas in; this is how much of the remaining heat each cycle takes with it.
pub const BLEED_FRACTION: Quantity = Quantity {
    value: 0.40,
    prov: Prov::Assumed {
        basis: "one purge cycle removes ~40% of the residual line heat",
    },
    sigma: 0.10,
};

/// The pump inlet vapour fraction above which the pump loses prime and cavitates, dimensionless 0–1.
///
/// This is the threshold the whole failure rides on. A small vapour fraction at a pump inlet is survivable;
/// past roughly a few percent the pump cannot develop head and it cavitates. The value is a modelling choice
/// calibrated to the bible's failure (an under-specified chill *does* cross it, a correct chill *does not*),
/// and it is stated as a choice rather than derived, because no instrument in this workspace measures a
/// pump's two-phase limit.
pub const CAVITATION_THRESHOLD: Quantity = Quantity {
    value: 0.02,
    prov: Prov::Assumed {
        basis:
            "pump inlet vapour fraction at which a centrifugal pump loses prime; calibrated, not measured",
    },
    sigma: 0.01,
};

/// The fill rate at which the bible's "first cryo load" is run, kg/s. A small, deliberately modest fill so
/// the failure is cheap and the test article dies on the stand rather than in flight.
pub const REFERENCE_FILL_RATE: Quantity = Quantity {
    value: 0.50,
    prov: Prov::Assumed {
        basis: "a slow pad fill, ~0.5 kg/s, so the under-specified load fails cheaply",
    },
    sigma: 0.10,
};

// =============================================================================================
// The saturation curve
// =============================================================================================

/// Vapour (saturation) pressure of LOX at temperature `t_k`, kPa.
///
/// Clausius–Clapeyron with a **constant** latent heat, anchored so that `vapour_pressure_kpa(LOX_NBP_K)`
/// is exactly one atmosphere:
///
/// ```text
/// ln(P / P0) = -(L / R) * (1/T - 1/T0)
/// ```
///
/// The constant-`L` approximation is the honest limit of this curve: it is good over the ~90–120 K band a
/// pad load lives in and degrades away from it. It is *not* a look-up table and *not* an equation of state;
/// a real saturation curve bends, and this one does not. The approximation is the price of a closed form
/// that is bit-identical on every platform, which is the determinism contract this crate exists to keep.
///
/// Refuses rather than answers: a non-finite or non-positive temperature returns `None`, because a
/// saturation pressure is a physical quantity and there is no honest value for a temperature that is not
/// one. (`is_positive_finite` is `false` for both `NaN` and `Infinity`, and for zero and negatives — which
/// is exactly the set of inputs with no saturation pressure.)
pub fn vapour_pressure_kpa(t_k: f64) -> Option<f64> {
    if !is_positive_finite(t_k) {
        return None;
    }
    // The exponent is -(L/R)(1/T - 1/T0). It is finite for every finite positive T, but the exponential
    // can overflow for T far below the NBP (1/T → ∞). Clamp the *result* rather than the input: a
    // saturation pressure that has overflowed is not a pressure, and returning `None` for an unrepresentable
    // value is the same refusal as for a non-finite input.
    let exponent = -(LOX_LATENT_HEAT.value / LOX_GAS_CONSTANT) * (1.0 / t_k - 1.0 / LOX_NBP_K);
    let p = ATMOSPHERE_KPA * exp(exponent);
    if is_finite(p) {
        Some(p)
    } else {
        None
    }
}
