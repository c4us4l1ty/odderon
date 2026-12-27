//! Phase change with latent heat, and heat sources that can run out.
//!
//! The defect this module exists to remove: a cell whose temperature is the state, with phase
//! change as an instantaneous threshold crossing, conserves nothing. Heat a kilogram of ice at
//! 0 °C and it must absorb 333.5 kJ before any of it is liquid; a model that flips the block id
//! at 273.15 K and moves on has either created or destroyed that energy, and the bookkeeping
//! cannot tell you which.
//!
//! The fix is the enthalpy method. The state of a cell is its specific enthalpy `h` (J/kg); the
//! temperature and the phase fractions are *readings* of `h` through the material's own
//! enthalpy curve, which is monotone, so the reading is unique and heat added anywhere — sensible
//! or latent — lands in exactly one place. Adding heat to a mushy cell grows its liquid fraction
//! at constant temperature, because that is what the curve says, not because a rule special-cases
//! it. Removing the same heat retraces the curve backwards: the method is reversible by
//! construction, which is what makes a whole-grid energy audit meaningful.
//!
//! [`FiniteSource`] is the other half: a flame, a heating element, a lump of burning coal is a
//! *store* of chemical energy with a maximum release rate, not a boundary condition that holds a
//! temperature forever. A source that has released its store releases nothing, however loudly it
//! is asked; the temperature of the cell it heats becomes a consequence of the energy balance
//! instead of an input to it.
//!
//! Scope, stated plainly: constant per-phase heat capacities, pure-substance transition
//! temperatures (alloys and solutions smear their transitions over a range this module does not
//! model), and no pressure dependence of the melting point. Each is a declared simplification
//! with a named upgrade path, not a silent one.

use helicity_dmath::{fabs, fmax, fmin};
use helicity_units::STEFAN_BOLTZMANN;

/// Why a material description or a source was refused. A refusal with a name, like everywhere in
/// the kernel: the caller decides what an unphysical input means, the module does not guess.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ThermoError {
    /// A density, heat capacity or mass was not positive and finite.
    NonPositive,
    /// A latent heat was given without its transition temperature (or the reverse).
    LatentWithoutThreshold,
    /// Boiling at or below the melting point: the liquid range does not exist.
    EmptyLiquidRange,
    /// Emissivity outside [0, 1].
    EmissivityOutOfRange,
    /// A non-finite input where a finite one is required.
    NonFinite,
}

/// A pure substance's thermal properties, in SI. Heat capacities are per phase because ice and
/// water differ by a factor of two and that difference is not a detail; a caller with one number
/// sets all three equal and says so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialProps {
    /// Density, kg/m³.
    pub density_kg_m3: f64,
    /// Thermal conductivity, W m⁻¹ K⁻¹ (carried for the caller's exchange law; the enthalpy
    /// bookkeeping here does not need it).
    pub conductivity_w_m_k: f64,
    /// Hemispherical emissivity, dimensionless in [0, 1]. 0 is a perfect mirror, 1 a blackbody.
    pub emissivity: f64,
    /// Specific heat of the solid at constant pressure, J kg⁻¹ K⁻¹.
    pub cp_solid_j_kg_k: f64,
    /// Specific heat of the liquid, J kg⁻¹ K⁻¹.
    pub cp_liquid_j_kg_k: f64,
    /// Specific heat of the gas, J kg⁻¹ K⁻¹.
    pub cp_gas_j_kg_k: f64,
    /// Melting temperature, K. `None` for a material that never melts in range (it may still
    /// sublime: see `boil_k`).
    pub melt_k: Option<f64>,
    /// Latent heat of fusion, J/kg. Must be positive exactly when `melt_k` is.
    pub latent_fusion_j_kg: f64,
    /// Boiling (or sublimation, if `melt_k` is absent) temperature at the reference pressure, K.
    pub boil_k: Option<f64>,
    /// Latent heat of vaporisation, J/kg. Must be positive exactly when `boil_k` is.
    pub latent_vaporisation_j_kg: f64,
}

impl MaterialProps {
    /// Validate the description. Returns the first refusal found.
    pub fn validate(&self) -> Result<(), ThermoError> {
        for v in [
            self.density_kg_m3,
            self.cp_solid_j_kg_k,
            self.cp_liquid_j_kg_k,
            self.cp_gas_j_kg_k,
            self.conductivity_w_m_k,
        ] {
            if !v.is_finite() {
                return Err(ThermoError::NonFinite);
            }
            if v <= 0.0 {
                return Err(ThermoError::NonPositive);
            }
        }
        if !self.emissivity.is_finite() {
            return Err(ThermoError::NonFinite);
        }
        if !(0.0..=1.0).contains(&self.emissivity) {
            return Err(ThermoError::EmissivityOutOfRange);
        }
        match (self.melt_k, self.latent_fusion_j_kg) {
            (Some(t), l) if t.is_finite() && l.is_finite() && l > 0.0 => {}
            (None, 0.0) => {}
            _ => return Err(ThermoError::LatentWithoutThreshold),
        }
        match (self.boil_k, self.latent_vaporisation_j_kg) {
            (Some(t), l) if t.is_finite() && l.is_finite() && l > 0.0 => {}
            (None, 0.0) => {}
            _ => return Err(ThermoError::LatentWithoutThreshold),
        }
        if let (Some(m), Some(b)) = (self.melt_k, self.boil_k) {
            if b <= m {
                return Err(ThermoError::EmptyLiquidRange);
            }
        }
        Ok(())
    }

    /// Enthalpy breakpoints, J/kg, relative to the solid at 273.15 K (an arbitrary internal zero;
    /// only differences are ever read). Order: solid sensible → melt plateau → liquid sensible →
    /// vaporisation plateau → gas sensible. With no melt, the "liquid" segment vanishes and the
    /// vaporisation plateau sits directly on the solid.
    fn enthalpy_breaks(&self) -> (f64, f64, f64, f64) {
        const T_REF: f64 = 273.15;
        let t_solid_top = self.melt_k.or(self.boil_k).unwrap_or(T_REF);
        let h_solid_top = self.cp_solid_j_kg_k * (t_solid_top - T_REF);
        let h_liquid_bottom = h_solid_top + self.latent_fusion_j_kg;
        let h_liquid_top = match (self.melt_k, self.boil_k) {
            (Some(m), Some(b)) => h_liquid_bottom + self.cp_liquid_j_kg_k * (b - m),
            _ => h_liquid_bottom,
        };
        let h_gas_bottom = h_liquid_top + self.latent_vaporisation_j_kg;
        (h_solid_top, h_liquid_bottom, h_liquid_top, h_gas_bottom)
    }
}

/// One lump of material: a mass, its properties, and its specific enthalpy. Everything else —
/// temperature, melt fraction, vapour fraction — is read off the enthalpy curve on demand, so
/// the readings can never disagree with each other or with the energy that was added.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaseCell {
    props: MaterialProps,
    mass_kg: f64,
    specific_enthalpy_j_kg: f64,
}

/// The temperature and phase fractions read off an enthalpy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaseReading {
    /// Sensible temperature, K. Pinned exactly at a transition temperature while that transition
    /// is in progress.
    pub temperature_k: f64,
    /// Liquid fraction of the condensed mass, in [0, 1]. 1 once melting is complete (including
    /// in the gas, where the condensed part is all liquid-that-was).
    pub melt_fraction: f64,
    /// Gas fraction, in [0, 1].
    pub vapour_fraction: f64,
}

impl PhaseCell {
    /// A cell of `mass_kg` of `props` at sensible temperature `temperature_k` (no latent heat
    /// invested: above the melting point it reads as fully liquid, above boiling fully gas).
    pub fn new(
        props: MaterialProps,
        mass_kg: f64,
        temperature_k: f64,
    ) -> Result<Self, ThermoError> {
        props.validate()?;
        if !mass_kg.is_finite() || !temperature_k.is_finite() {
            return Err(ThermoError::NonFinite);
        }
        if mass_kg <= 0.0 {
            return Err(ThermoError::NonPositive);
        }
        let mut cell = Self {
            props,
            mass_kg,
            specific_enthalpy_j_kg: 0.0,
        };
        cell.specific_enthalpy_j_kg = cell.enthalpy_at_temperature(temperature_k);
        Ok(cell)
    }

    /// A cell from a specific enthalpy directly (deserialisation, a saved game, a test fixture).
    pub fn from_specific_enthalpy(
        props: MaterialProps,
        mass_kg: f64,
        specific_enthalpy_j_kg: f64,
    ) -> Result<Self, ThermoError> {
        props.validate()?;
        if !mass_kg.is_finite() || !specific_enthalpy_j_kg.is_finite() {
            return Err(ThermoError::NonFinite);
        }
        if mass_kg <= 0.0 {
            return Err(ThermoError::NonPositive);
        }
        Ok(Self {
            props,
            mass_kg,
            specific_enthalpy_j_kg,
        })
    }

    /// The material this cell is made of.
    pub fn props(&self) -> MaterialProps {
        self.props
    }

    /// Mass, kg.
    pub fn mass_kg(&self) -> f64 {
        self.mass_kg
    }

    /// Specific enthalpy, J/kg (internal zero: solid at 273.15 K). Differences are physical;
    /// the zero is not.
    pub fn specific_enthalpy_j_kg(&self) -> f64 {
        self.specific_enthalpy_j_kg
    }

    /// Total enthalpy relative to the same zero, J. This is the number a whole-grid audit sums.
    pub fn enthalpy_j(&self) -> f64 {
        self.mass_kg * self.specific_enthalpy_j_kg
    }

    /// Temperature and phase fractions now.
    pub fn reading(&self) -> PhaseReading {
        let p = &self.props;
        let h = self.specific_enthalpy_j_kg;
        let (h_solid_top, h_liquid_bottom, h_liquid_top, h_gas_bottom) = p.enthalpy_breaks();
        const T_REF: f64 = 273.15;
        match (p.melt_k, p.boil_k) {
            (Some(tm), Some(tb)) => {
                if h < h_solid_top {
                    PhaseReading {
                        temperature_k: T_REF + h / p.cp_solid_j_kg_k,
                        melt_fraction: 0.0,
                        vapour_fraction: 0.0,
                    }
                } else if h < h_liquid_bottom {
                    PhaseReading {
                        temperature_k: tm,
                        melt_fraction: (h - h_solid_top) / p.latent_fusion_j_kg,
                        vapour_fraction: 0.0,
                    }
                } else if h < h_liquid_top {
                    PhaseReading {
                        temperature_k: tm + (h - h_liquid_bottom) / p.cp_liquid_j_kg_k,
                        melt_fraction: 1.0,
                        vapour_fraction: 0.0,
                    }
                } else if h < h_gas_bottom {
                    PhaseReading {
                        temperature_k: tb,
                        melt_fraction: 1.0,
                        vapour_fraction: (h - h_liquid_top) / p.latent_vaporisation_j_kg,
                    }
                } else {
                    PhaseReading {
                        temperature_k: tb + (h - h_gas_bottom) / p.cp_gas_j_kg_k,
                        melt_fraction: 1.0,
                        vapour_fraction: 1.0,
                    }
                }
            }
            (Some(tm), None) => {
                if h < h_solid_top {
                    PhaseReading {
                        temperature_k: T_REF + h / p.cp_solid_j_kg_k,
                        melt_fraction: 0.0,
                        vapour_fraction: 0.0,
                    }
                } else if h < h_liquid_bottom {
                    PhaseReading {
                        temperature_k: tm,
                        melt_fraction: (h - h_solid_top) / p.latent_fusion_j_kg,
                        vapour_fraction: 0.0,
                    }
                } else {
                    PhaseReading {
                        temperature_k: tm + (h - h_liquid_bottom) / p.cp_liquid_j_kg_k,
                        melt_fraction: 1.0,
                        vapour_fraction: 0.0,
                    }
                }
            }
            (None, Some(tb)) => {
                if h < h_solid_top {
                    PhaseReading {
                        temperature_k: T_REF + h / p.cp_solid_j_kg_k,
                        melt_fraction: 1.0,
                        vapour_fraction: 0.0,
                    }
                } else if h < h_gas_bottom {
                    PhaseReading {
                        temperature_k: tb,
                        melt_fraction: 1.0,
                        vapour_fraction: (h - h_solid_top) / p.latent_vaporisation_j_kg,
                    }
                } else {
                    PhaseReading {
                        temperature_k: tb + (h - h_gas_bottom) / p.cp_gas_j_kg_k,
                        melt_fraction: 1.0,
                        vapour_fraction: 1.0,
                    }
                }
            }
            (None, None) => PhaseReading {
                temperature_k: T_REF + h / p.cp_solid_j_kg_k,
                melt_fraction: 0.0,
                vapour_fraction: 0.0,
            },
        }
    }

    /// Sensible temperature now, K.
    pub fn temperature_k(&self) -> f64 {
        self.reading().temperature_k
    }

    /// Add `joules` of heat (negative removes). This is the only way energy enters or leaves the
    /// cell's thermal state; conduction, radiation and combustion in a caller all end here, which
    /// is what makes their sum auditable.
    pub fn add_heat_j(&mut self, joules: f64) {
        if joules.is_finite() {
            self.specific_enthalpy_j_kg += joules / self.mass_kg;
        }
    }

    /// Sensible heat capacity of the current dominant phase, J/K: `m·c_p` with the `c_p` of the
    /// phase the temperature is actually moving in. Inside a transition plateau the *apparent*
    /// capacity is unbounded (heat goes to latent storage at fixed temperature); an exchange law
    /// stepping between cells should use this sensible value for its stability limit and let
    /// [`Self::add_heat_j`] absorb the latent part — the temperature then correctly refuses to
    /// move while the fraction changes.
    pub fn sensible_heat_capacity_j_k(&self) -> f64 {
        let r = self.reading();
        let cp = if r.vapour_fraction >= 1.0 {
            self.props.cp_gas_j_kg_k
        } else if r.melt_fraction >= 1.0 {
            self.props.cp_liquid_j_kg_k
        } else {
            self.props.cp_solid_j_kg_k
        };
        self.mass_kg * cp
    }

    /// Net radiative loss to surroundings at `environment_k`, watts, over `area_m2`:
    /// `εσA(T⁴ − T_env⁴)`. Negative when the environment is hotter. The cell's own temperature is
    /// the sensible one; a mushy cell radiates at its (pinned) transition temperature, as it
    /// should.
    pub fn net_radiative_loss_w(&self, area_m2: f64, environment_k: f64) -> f64 {
        let t = self.temperature_k();
        self.props.emissivity
            * STEFAN_BOLTZMANN
            * area_m2
            * (t * t * t * t - environment_k * environment_k * environment_k * environment_k)
    }

    /// Thermal diffusivity of the current phase, m²/s: `k/(ρc_p)`.
    pub fn diffusivity_m2_s(&self) -> f64 {
        let r = self.reading();
        let cp = if r.vapour_fraction >= 1.0 {
            self.props.cp_gas_j_kg_k
        } else if r.melt_fraction >= 1.0 {
            self.props.cp_liquid_j_kg_k
        } else {
            self.props.cp_solid_j_kg_k
        };
        self.props.conductivity_w_m_k / (self.props.density_kg_m3 * cp)
    }

    fn enthalpy_at_temperature(&self, temperature_k: f64) -> f64 {
        let p = &self.props;
        let (_h_solid_top, h_liquid_bottom, _h_liquid_top, h_gas_bottom) = p.enthalpy_breaks();
        const T_REF: f64 = 273.15;
        match (p.melt_k, p.boil_k) {
            (Some(tm), Some(tb)) => {
                if temperature_k <= tm {
                    p.cp_solid_j_kg_k * (temperature_k - T_REF)
                } else if temperature_k <= tb {
                    h_liquid_bottom + p.cp_liquid_j_kg_k * (temperature_k - tm)
                } else {
                    h_gas_bottom + p.cp_gas_j_kg_k * (temperature_k - tb)
                }
            }
            (Some(tm), None) => {
                if temperature_k <= tm {
                    p.cp_solid_j_kg_k * (temperature_k - T_REF)
                } else {
                    h_liquid_bottom + p.cp_liquid_j_kg_k * (temperature_k - tm)
                }
            }
            (None, Some(tb)) => {
                if temperature_k <= tb {
                    p.cp_solid_j_kg_k * (temperature_k - T_REF)
                } else {
                    h_gas_bottom + p.cp_gas_j_kg_k * (temperature_k - tb)
                }
            }
            (None, None) => p.cp_solid_j_kg_k * (temperature_k - T_REF),
        }
    }
}

/// Heat exchanged between two cells through a face of conductance `conductance_w_per_k`
/// (W/K: for a planar face, `k_face · A / Δx` with the caller choosing the face conductivity),
/// over `dt_s` seconds. Returns the signed joules moved from `a` to `b` (negative when `b` is
/// hotter).
///
/// The transfer is the explicit step `G·(T_a − T_b)·dt`, limited to the energy that would
/// equalise the two *sensible* temperatures, `|T_a − T_b| / (1/C_a + 1/C_b)` with `C` the
/// sensible heat capacities. The limit is what keeps a stiff face (a metal against a gas, a
/// long step) from overshooting: without it the explicit step oscillates and manufactures
/// energy, which is worse than being slow. A cell sitting on a phase plateau has its sensible
/// temperature pinned, so its neighbour keeps delivering heat step after step while the
/// enthalpy quietly converts to latent storage — melting by conduction, with no rule that
/// mentions melting.
pub fn exchange_between(
    a: &mut PhaseCell,
    b: &mut PhaseCell,
    conductance_w_per_k: f64,
    dt_s: f64,
) -> f64 {
    if !conductance_w_per_k.is_finite() || !dt_s.is_finite() {
        return 0.0;
    }
    if conductance_w_per_k <= 0.0 || dt_s <= 0.0 {
        return 0.0;
    }
    let ta = a.temperature_k();
    let tb = b.temperature_k();
    let dt_face = ta - tb;
    if dt_face == 0.0 {
        return 0.0;
    }
    let ca = a.sensible_heat_capacity_j_k();
    let cb = b.sensible_heat_capacity_j_k();
    let raw = conductance_w_per_k * dt_face * dt_s;
    let equalising = fabs(dt_face) / (1.0 / ca + 1.0 / cb);
    let magnitude = fmin(fabs(raw), equalising);
    let dq = if dt_face > 0.0 { magnitude } else { -magnitude };
    a.add_heat_j(-dq);
    b.add_heat_j(dq);
    dq
}

/// Radiate from a cell to an environment at `environment_k` for `dt_s` seconds over `area_m2`.
/// Returns the joules *lost* by the cell (negative when the environment is hotter). The energy
/// leaves through [`PhaseCell::add_heat_j`], so a radiating mushy cell pays its radiation out of
/// latent storage at fixed temperature — a melting surface radiates at the melting point, not at
/// some sensible temperature it does not have.
pub fn apply_radiation(cell: &mut PhaseCell, area_m2: f64, environment_k: f64, dt_s: f64) -> f64 {
    if !area_m2.is_finite() || !environment_k.is_finite() || !dt_s.is_finite() {
        return 0.0;
    }
    let lost = cell.net_radiative_loss_w(area_m2, environment_k) * dt_s;
    cell.add_heat_j(-lost);
    lost
}

/// A finite store of releasable energy with a maximum release rate: fuel. The pairing with
/// [`PhaseCell`] is the whole point — energy leaves the source only by arriving somewhere, so a
/// fire fed by a finite source cools as its fuel fails, and the grid's enthalpy audit closes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FiniteSource {
    remaining_j: f64,
    max_power_w: f64,
}

impl FiniteSource {
    /// A store of `total_energy_j` joules releasable at up to `max_power_w` watts.
    pub fn new(total_energy_j: f64, max_power_w: f64) -> Result<Self, ThermoError> {
        if !total_energy_j.is_finite() || !max_power_w.is_finite() {
            return Err(ThermoError::NonFinite);
        }
        if total_energy_j < 0.0 || max_power_w <= 0.0 {
            return Err(ThermoError::NonPositive);
        }
        Ok(Self {
            remaining_j: total_energy_j,
            max_power_w,
        })
    }

    /// Energy still stored, J.
    pub fn remaining_j(&self) -> f64 {
        self.remaining_j
    }

    /// Maximum release rate, W.
    pub fn max_power_w(&self) -> f64 {
        self.max_power_w
    }

    /// True once the store is empty. An empty source releases exactly nothing, forever.
    pub fn exhausted(&self) -> bool {
        self.remaining_j <= 0.0
    }

    /// Release energy for `dt_s` seconds against a demand of `demand_w` watts (the heat the
    /// surroundings are actually taking). Returns the joules released:
    /// `min(remaining, max_power·dt, demand_w·dt)`, floored at zero for a nonsensical demand.
    /// The source never releases more than it holds and never more than asked.
    pub fn release_j(&mut self, dt_s: f64, demand_w: f64) -> f64 {
        if !dt_s.is_finite() || !demand_w.is_finite() {
            return 0.0;
        }
        let want = fmax(demand_w, 0.0) * fmax(dt_s, 0.0);
        let cap = self.max_power_w * fmax(dt_s, 0.0);
        let released = fmax(fmin(fmin(want, cap), self.remaining_j), 0.0);
        self.remaining_j -= released;
        released
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) -> bool {
        helicity_dmath::fabs(a - b) <= tol
    }

    /// Water, IAPWS-class numbers: the material every reader can check.
    fn water() -> MaterialProps {
        MaterialProps {
            density_kg_m3: 1000.0,
            conductivity_w_m_k: 0.6,
            emissivity: 0.95,
            cp_solid_j_kg_k: 2100.0,
            cp_liquid_j_kg_k: 4186.0,
            cp_gas_j_kg_k: 1996.0,
            melt_k: Some(273.15),
            latent_fusion_j_kg: 333_500.0,
            boil_k: Some(373.15),
            latent_vaporisation_j_kg: 2_257_000.0,
        }
    }

    #[test]
    fn sensible_heating_is_exact() {
        let mut cell = PhaseCell::new(water(), 2.0, 283.15).expect("water");
        let t0 = cell.temperature_k();
        cell.add_heat_j(2.0 * 4186.0 * 10.0); // 10 K worth for 2 kg of liquid
        assert!(near(cell.temperature_k() - t0, 10.0, 1e-9));
    }

    #[test]
    fn melting_absorbs_latent_heat_at_fixed_temperature() {
        let mut cell = PhaseCell::new(water(), 1.0, 263.15).expect("ice");
        // Warm to the melting point: 10 K * 2100 J/kg/K.
        cell.add_heat_j(21_000.0);
        assert!(near(cell.temperature_k(), 273.15, 1e-9));
        assert!(near(cell.reading().melt_fraction, 0.0, 1e-12));
        // Half the latent heat: still 273.15 K, half melted. This is the assertion a
        // threshold-flip model cannot pass.
        cell.add_heat_j(333_500.0 / 2.0);
        assert!(near(cell.temperature_k(), 273.15, 1e-9));
        assert!(near(cell.reading().melt_fraction, 0.5, 1e-12));
        // The rest: fully liquid, still at the melting point.
        cell.add_heat_j(333_500.0 / 2.0);
        assert!(near(cell.temperature_k(), 273.15, 1e-9));
        assert!(near(cell.reading().melt_fraction, 1.0, 1e-12));
        // And only now does the temperature move.
        cell.add_heat_j(4186.0);
        assert!(near(cell.temperature_k(), 274.15, 1e-9));
    }

    #[test]
    fn boiling_absorbs_latent_heat_at_fixed_temperature() {
        let mut cell = PhaseCell::new(water(), 1.0, 373.15).expect("water at boil");
        cell.add_heat_j(2_257_000.0 / 4.0);
        assert!(near(cell.temperature_k(), 373.15, 1e-9));
        assert!(near(cell.reading().vapour_fraction, 0.25, 1e-12));
        cell.add_heat_j(3.0 * 2_257_000.0 / 4.0);
        assert!(near(cell.reading().vapour_fraction, 1.0, 1e-12));
        cell.add_heat_j(1996.0);
        assert!(near(cell.temperature_k(), 374.15, 1e-9));
    }

    #[test]
    fn heat_removed_retraces_the_curve() {
        let mut cell = PhaseCell::new(water(), 1.0, 263.15).expect("ice");
        let h0 = cell.enthalpy_j();
        cell.add_heat_j(21_000.0 + 333_500.0 * 0.7 + 4186.0 * 5.0);
        assert!(near(cell.reading().melt_fraction, 0.7 + 0.0, 1.0)); // fully melted by now
        cell.add_heat_j(-(21_000.0 + 333_500.0 * 0.7 + 4186.0 * 5.0));
        assert!(near(cell.enthalpy_j(), h0, 1e-6));
        assert!(near(cell.temperature_k(), 263.15, 1e-9));
        assert!(near(cell.reading().melt_fraction, 0.0, 1e-12));
    }

    #[test]
    fn radiation_matches_stefan_boltzmann() {
        // Blackbody at 300 K into a 0 K environment: σ·300⁴ = 459.30 W/m².
        let mut props = water();
        props.emissivity = 1.0;
        let cell = PhaseCell::new(props, 1.0, 300.0).expect("cell");
        let q = cell.net_radiative_loss_w(1.0, 0.0);
        assert!(near(q, 459.30, 0.05), "q = {q}");
        // Into an equally hot environment: nothing flows.
        assert!(near(cell.net_radiative_loss_w(1.0, 300.0), 0.0, 1e-9));
        // Grey body halves it.
        let mut grey = water();
        grey.emissivity = 0.5;
        let g = PhaseCell::new(grey, 1.0, 300.0).expect("cell");
        assert!(near(g.net_radiative_loss_w(1.0, 0.0), q / 2.0, 1e-9));
    }

    #[test]
    fn finite_source_runs_out_and_never_overdraws() {
        let mut src = FiniteSource::new(1_000.0, 100.0).expect("source");
        assert!(!src.exhausted());
        // Demand above the cap: releases at the cap.
        assert!(near(src.release_j(1.0, 1_000.0), 100.0, 1e-12));
        // Demand below the cap: releases only what was asked.
        assert!(near(src.release_j(1.0, 50.0), 50.0, 1e-12));
        assert!(near(src.remaining_j(), 850.0, 1e-12));
        // Long step: cannot overdraw the store.
        assert!(near(src.release_j(100.0, 1_000.0), 850.0, 1e-12));
        assert!(src.exhausted());
        assert!(near(src.release_j(1.0, 1_000.0), 0.0, 1e-12));
        // A nonsensical demand releases nothing rather than negative energy.
        let mut src2 = FiniteSource::new(10.0, 10.0).expect("source");
        assert!(near(src2.release_j(1.0, -5.0), 0.0, 1e-12));
        assert!(FiniteSource::new(-1.0, 10.0).is_err());
        assert!(FiniteSource::new(10.0, 0.0).is_err());
    }

    #[test]
    fn a_fire_fed_by_a_finite_source_cools_as_fuel_fails() {
        // A gas cell (flame) heated by its own fuel store and losing heat to a cold sink:
        // with an infinite source the temperature would hold; with a finite one it must fall
        // once the store empties. This is the behaviour the old forced-temperature flame did
        // not have.
        let flame_props = MaterialProps {
            density_kg_m3: 0.3,
            conductivity_w_m_k: 0.1,
            emissivity: 0.3,
            cp_solid_j_kg_k: 1000.0,
            cp_liquid_j_kg_k: 1000.0,
            cp_gas_j_kg_k: 1200.0,
            melt_k: None,
            latent_fusion_j_kg: 0.0,
            boil_k: None,
            latent_vaporisation_j_kg: 0.0,
        };
        let mut flame = PhaseCell::new(flame_props, 0.05, 1_200.0).expect("flame");
        let mut fuel = FiniteSource::new(2_000.0, 5_000.0).expect("fuel");
        let dt = 0.1;
        let mut t_peak = 0.0f64;
        let mut t = flame.temperature_k();
        for step in 0..300 {
            // Crude stand-in for neighbour conduction: 4000 W at 1200 K against a 300 K sink,
            // so the store (2000 J) lasts ~5 steps and the cooling time constant is ~13 s.
            let loss_w = 4_000.0 * (t - 300.0) / 900.0;
            let released = fuel.release_j(dt, loss_w);
            flame.add_heat_j(released - loss_w * dt);
            t = flame.temperature_k();
            if step == 3 {
                t_peak = t;
            }
        }
        assert!(
            t_peak > 1_000.0,
            "flame should hold while fuel lasts, t={t_peak}"
        );
        assert!(t < 800.0, "flame must cool once fuel is spent, t={t}");
        assert!(fuel.exhausted());
    }

    #[test]
    fn invalid_materials_are_refused_by_name() {
        let mut bad = water();
        bad.cp_solid_j_kg_k = 0.0;
        assert_eq!(
            PhaseCell::new(bad, 1.0, 300.0).err(),
            Some(ThermoError::NonPositive)
        );
        let mut bad = water();
        bad.latent_fusion_j_kg = 0.0;
        assert_eq!(
            PhaseCell::new(bad, 1.0, 300.0).err(),
            Some(ThermoError::LatentWithoutThreshold)
        );
        let mut bad = water();
        bad.emissivity = 1.5;
        assert_eq!(
            PhaseCell::new(bad, 1.0, 300.0).err(),
            Some(ThermoError::EmissivityOutOfRange)
        );
        let mut bad = water();
        bad.boil_k = Some(200.0);
        assert_eq!(
            PhaseCell::new(bad, 1.0, 300.0).err(),
            Some(ThermoError::EmptyLiquidRange)
        );
        assert_eq!(
            PhaseCell::new(water(), 0.0, 300.0).err(),
            Some(ThermoError::NonPositive)
        );
    }

    #[test]
    fn exchange_conserves_and_equalises() {
        let copper = MaterialProps {
            density_kg_m3: 8960.0,
            conductivity_w_m_k: 401.0,
            emissivity: 0.05,
            cp_solid_j_kg_k: 385.0,
            cp_liquid_j_kg_k: 385.0,
            cp_gas_j_kg_k: 385.0,
            melt_k: None,
            latent_fusion_j_kg: 0.0,
            boil_k: None,
            latent_vaporisation_j_kg: 0.0,
        };
        let mut a = PhaseCell::new(copper, 1.0, 800.0).expect("copper");
        let mut b = PhaseCell::new(water(), 1.0, 300.0).expect("water");
        let h0 = a.enthalpy_j() + b.enthalpy_j();
        // A stiff step: raw transfer would overshoot the equalisation energy several-fold.
        let dq = exchange_between(&mut a, &mut b, 10.0, 60.0);
        assert!(dq > 0.0);
        let h1 = a.enthalpy_j() + b.enthalpy_j();
        assert!(near(h1, h0, fabs(h0) * 1e-12), "h0={h0} h1={h1}");
        // Temperatures meet: the limit did its job in one step.
        assert!(near(a.temperature_k(), b.temperature_k(), 0.05));
        // No driving difference, no flow.
        assert!(near(
            exchange_between(&mut a, &mut b, 10.0, 60.0),
            0.0,
            1e-6
        ));
        // Zero conductance or timestep: nothing moves, whatever the temperatures.
        let mut c = PhaseCell::new(copper, 1.0, 900.0).expect("copper");
        assert!(near(
            exchange_between(&mut c, &mut b, 0.0, 60.0),
            0.0,
            1e-12
        ));
        assert!(near(c.temperature_k(), 900.0, 1e-12));
    }

    #[test]
    fn conduction_melts_ice_without_any_melting_rule() {
        let copper = MaterialProps {
            density_kg_m3: 8960.0,
            conductivity_w_m_k: 401.0,
            emissivity: 0.05,
            cp_solid_j_kg_k: 385.0,
            cp_liquid_j_kg_k: 385.0,
            cp_gas_j_kg_k: 385.0,
            melt_k: None,
            latent_fusion_j_kg: 0.0,
            boil_k: None,
            latent_vaporisation_j_kg: 0.0,
        };
        let mut hot = PhaseCell::new(copper, 2.0, 1000.0).expect("copper");
        let mut ice = PhaseCell::new(water(), 1.0, 263.15).expect("ice");
        let h0 = hot.enthalpy_j() + ice.enthalpy_j();
        let mut melted_at = None;
        for step in 0..20_000 {
            exchange_between(&mut hot, &mut ice, 5.0, 10.0);
            let r = ice.reading();
            if r.melt_fraction > 0.0 && r.melt_fraction < 1.0 {
                // On the plateau the temperature is pinned, whatever the heat flux.
                assert!(
                    near(r.temperature_k, 273.15, 1e-9),
                    "step {step} t={}",
                    r.temperature_k
                );
            }
            if r.melt_fraction >= 1.0 && melted_at.is_none() {
                melted_at = Some(step);
            }
        }
        let h1 = hot.enthalpy_j() + ice.enthalpy_j();
        assert!(near(h1, h0, fabs(h0) * 1e-9), "h0={h0} h1={h1}");
        assert!(
            melted_at.is_some(),
            "ice must fully melt by conduction alone"
        );
        assert!(near(hot.temperature_k(), ice.temperature_k(), 0.2));
        assert!(ice.temperature_k() > 273.15);
    }

    #[test]
    fn sublimation_without_melting() {
        // Dry ice: no liquid range at all; the vaporisation plateau sits on the solid.
        let co2_solid = MaterialProps {
            density_kg_m3: 1560.0,
            conductivity_w_m_k: 0.5,
            emissivity: 0.9,
            cp_solid_j_kg_k: 1100.0,
            cp_liquid_j_kg_k: 1100.0,
            cp_gas_j_kg_k: 850.0,
            melt_k: None,
            latent_fusion_j_kg: 0.0,
            boil_k: Some(194.65),
            latent_vaporisation_j_kg: 571_000.0,
        };
        let mut cell = PhaseCell::new(co2_solid, 1.0, 194.65).expect("dry ice");
        cell.add_heat_j(571_000.0 / 2.0);
        assert!(near(cell.temperature_k(), 194.65, 1e-9));
        assert!(near(cell.reading().vapour_fraction, 0.5, 1e-12));
    }
}
