//! Chemical equilibrium for the seven species that burn: H₂, O₂, N₂, H₂O, CO, CO₂, CH₄.
//!
//! This is the `flames` reading of `docs/PHYSICS.md`: given an atom inventory and a pressure, the
//! composition that minimises the Gibbs free energy *within this species set*, and the adiabatic
//! flame temperature that balances the enthalpy. It exists so that a fire's temperature is a
//! consequence of its fuel and air — computed from formation enthalpies downward — instead of a
//! number someone typed next to the word "flame".
//!
//! The thermochemistry is the standard tabulated kind (NIST/JANAF): formation enthalpies and
//! absolute entropies at 298.15 K, heat capacities on a coarse temperature grid, integrated
//! exactly (piecewise-linear `c_p`) for sensible enthalpy and entropy. Outside the grid the heat
//! capacity is held constant — a declared extrapolation, honest to about 3000 K and clamped
//! beyond, which is further than any hydrocarbon–air flame goes.
//!
//! Scope, stated plainly because the omissions move numbers: no NO (the Zeldovich NO in a real
//! 2200 K flame carries off a little enthalpy), no OH/H/O radical dissociation (which is why the
//! methane–air adiabatic temperature here lands ~15–20 K above the full-species reference), no
//! soot or CH₄ in the products (fuel-rich mixtures that would make either are refused or solved
//! in the oxidised-only subset, named as such). What is modelled is modelled exactly: atom
//! inventories are conserved to machine precision by construction, whatever the solver's
//! convergence, because the composition is parameterised by two extents over fixed atoms.

use helicity_dmath::{fabs, fmax, fmin, ln};

/// Gas constant, J mol⁻¹ K⁻¹. Exact in the SI: `k_B · N_A` with both factors exact.
pub const R_GAS_J_MOL_K: f64 = 8.314_462_618_153_24;

/// Standard pressure for equilibrium constants, Pa: 1 bar, the thermochemical convention.
pub const STANDARD_PRESSURE_PA: f64 = 100_000.0;

/// Reference temperature of the thermochemical tables, K.
pub const T_REFERENCE_K: f64 = 298.15;

/// Why a combustion question was refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CombustionError {
    /// A negative atom count, a non-positive temperature or pressure, or a non-finite input.
    InvalidInput,
    /// Too little oxygen for even CO + H₂: the products would need solid carbon or surviving
    /// methane, neither of which is in the species set. The mixture is refused, not approximated.
    InsufficientOxygen,
}

/// The seven species, in table order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    H2,
    O2,
    N2,
    H2O,
    Co,
    Co2,
    Ch4,
}

impl Species {
    /// All species, in index order.
    pub const ALL: [Species; 7] = [
        Species::H2,
        Species::O2,
        Species::N2,
        Species::H2O,
        Species::Co,
        Species::Co2,
        Species::Ch4,
    ];

    /// Row in the property tables.
    pub const fn index(self) -> usize {
        match self {
            Species::H2 => 0,
            Species::O2 => 1,
            Species::N2 => 2,
            Species::H2O => 3,
            Species::Co => 4,
            Species::Co2 => 5,
            Species::Ch4 => 6,
        }
    }

    /// Chemical formula, for diagnostics.
    pub const fn formula(self) -> &'static str {
        match self {
            Species::H2 => "H2",
            Species::O2 => "O2",
            Species::N2 => "N2",
            Species::H2O => "H2O",
            Species::Co => "CO",
            Species::Co2 => "CO2",
            Species::Ch4 => "CH4",
        }
    }

    /// Atoms per molecule: (C, H, O, N).
    const fn atoms(self) -> (f64, f64, f64, f64) {
        match self {
            Species::H2 => (0.0, 2.0, 0.0, 0.0),
            Species::O2 => (0.0, 0.0, 2.0, 0.0),
            Species::N2 => (0.0, 0.0, 0.0, 2.0),
            Species::H2O => (0.0, 2.0, 1.0, 0.0),
            Species::Co => (1.0, 0.0, 1.0, 0.0),
            Species::Co2 => (1.0, 0.0, 2.0, 0.0),
            Species::Ch4 => (1.0, 4.0, 0.0, 0.0),
        }
    }
}

/// Standard formation enthalpy at 298.15 K, J/mol (NIST/JANAF; elements zero by convention).
const FORMATION_ENTHALPY_J_MOL: [f64; 7] = [
    0.0,        // H2
    0.0,        // O2
    0.0,        // N2
    -241_826.0, // H2O(g)
    -110_530.0, // CO
    -393_510.0, // CO2
    -74_870.0,  // CH4
];

/// Absolute entropy at 298.15 K and 1 bar, J mol⁻¹ K⁻¹ (NIST/JANAF).
const ENTROPY_298_J_MOL_K: [f64; 7] = [
    130.68, // H2
    205.15, // O2
    191.61, // N2
    188.83, // H2O
    197.66, // CO
    213.79, // CO2
    186.27, // CH4
];

/// Heat-capacity knots, K.
const CP_GRID_K: [f64; 7] = [298.15, 500.0, 1000.0, 1500.0, 2000.0, 2500.0, 3000.0];

/// c_p at the knots, J mol⁻¹ K⁻¹, rows in [`Species::ALL`] order (JANAF-class values).
const CP_TABLE: [[f64; 7]; 7] = [
    [28.8, 29.0, 30.2, 32.3, 34.3, 36.0, 37.5],  // H2
    [29.4, 31.1, 32.4, 36.6, 37.8, 39.0, 40.0],  // O2
    [29.1, 29.6, 32.7, 34.6, 36.4, 37.8, 39.0],  // N2
    [33.6, 35.2, 41.9, 47.4, 50.8, 54.0, 57.0],  // H2O
    [29.1, 29.8, 33.2, 35.8, 37.5, 39.0, 40.0],  // CO
    [37.1, 41.3, 54.3, 58.4, 60.3, 61.8, 63.0],  // CO2
    [35.7, 55.0, 71.8, 86.4, 93.2, 98.0, 101.0], // CH4
];

/// An atom inventory, in moles of atoms. This, not a species list, is what equilibrium takes:
/// the species can rearrange, the atoms cannot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atoms {
    pub carbon: f64,
    pub hydrogen: f64,
    pub oxygen: f64,
    pub nitrogen: f64,
}

/// A species inventory, in moles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Composition {
    pub moles: [f64; 7],
}

impl Composition {
    /// The empty inventory.
    pub const fn zero() -> Self {
        Self { moles: [0.0; 7] }
    }

    /// Moles of one species.
    pub fn get(&self, species: Species) -> f64 {
        self.moles[species.index()]
    }

    /// Set (not add) the moles of one species.
    pub fn set(&mut self, species: Species, moles: f64) {
        self.moles[species.index()] = moles;
    }

    /// Total moles of all species.
    pub fn total_moles(&self) -> f64 {
        self.moles.iter().sum()
    }

    /// The atom inventory this composition represents.
    pub fn atoms(&self) -> Atoms {
        let mut a = Atoms {
            carbon: 0.0,
            hydrogen: 0.0,
            oxygen: 0.0,
            nitrogen: 0.0,
        };
        for sp in Species::ALL {
            let n = self.get(sp);
            let (c, h, o, nn) = sp.atoms();
            a.carbon += n * c;
            a.hydrogen += n * h;
            a.oxygen += n * o;
            a.nitrogen += n * nn;
        }
        a
    }
}

/// Heat capacity at `temperature_k`, J mol⁻¹ K⁻¹. Piecewise linear on the knot grid; held
/// constant outside it (below 298.15 K the first knot value, above 3000 K the last).
pub fn heat_capacity_j_mol_k(species: Species, temperature_k: f64) -> f64 {
    let row = &CP_TABLE[species.index()];
    if temperature_k <= CP_GRID_K[0] {
        return row[0];
    }
    if temperature_k >= CP_GRID_K[6] {
        return row[6];
    }
    for i in 0..6 {
        let lo = CP_GRID_K[i];
        let hi = CP_GRID_K[i + 1];
        if temperature_k >= lo && temperature_k <= hi {
            let f = (temperature_k - lo) / (hi - lo);
            return row[i] * (1.0 - f) + row[i + 1] * f;
        }
    }
    row[6]
}

/// Sensible enthalpy relative to 298.15 K, J/mol: the exact integral of the piecewise-linear
/// heat capacity. Below the reference it integrates the first knot's c_p backwards.
pub fn sensible_enthalpy_j_mol(species: Species, temperature_k: f64) -> f64 {
    if temperature_k <= T_REFERENCE_K {
        return heat_capacity_j_mol_k(species, T_REFERENCE_K) * (temperature_k - T_REFERENCE_K);
    }
    let mut h = 0.0;
    let mut prev = T_REFERENCE_K;
    for &knot in CP_GRID_K.iter().skip(1) {
        if knot >= temperature_k {
            break;
        }
        h += 0.5
            * (heat_capacity_j_mol_k(species, prev) + heat_capacity_j_mol_k(species, knot))
            * (knot - prev);
        prev = knot;
    }
    h += 0.5
        * (heat_capacity_j_mol_k(species, prev) + heat_capacity_j_mol_k(species, temperature_k))
        * (temperature_k - prev);
    h
}

/// Absolute entropy at `temperature_k` (and the 1 bar standard state), J mol⁻¹ K⁻¹: the table
/// value at 298.15 K plus ∫c_p/T dT, integrated exactly for piecewise-linear c_p.
pub fn entropy_j_mol_k(species: Species, temperature_k: f64) -> f64 {
    let s298 = ENTROPY_298_J_MOL_K[species.index()];
    if temperature_k <= T_REFERENCE_K {
        return s298
            + heat_capacity_j_mol_k(species, T_REFERENCE_K) * ln(temperature_k / T_REFERENCE_K);
    }
    let mut s = s298;
    let mut prev = T_REFERENCE_K;
    let add_segment = |from: f64, to: f64, acc: &mut f64| {
        if to <= from {
            return;
        }
        let c0 = heat_capacity_j_mol_k(species, from);
        let c1 = heat_capacity_j_mol_k(species, to);
        let b = (c1 - c0) / (to - from);
        let a = c0 - b * from;
        *acc += a * ln(to / from) + b * (to - from);
    };
    for &knot in CP_GRID_K.iter().skip(1) {
        if knot >= temperature_k {
            break;
        }
        add_segment(prev, knot, &mut s);
        prev = knot;
    }
    add_segment(prev, temperature_k, &mut s);
    s
}

/// Absolute enthalpy (formation + sensible), J/mol.
pub fn absolute_enthalpy_j_mol(species: Species, temperature_k: f64) -> f64 {
    FORMATION_ENTHALPY_J_MOL[species.index()] + sensible_enthalpy_j_mol(species, temperature_k)
}

/// Gibbs free energy of formation-side absolute state, J/mol: `H − T·S` at the 1 bar standard
/// state. Differences across a reaction are what equilibrium minimises.
pub fn gibbs_j_mol(species: Species, temperature_k: f64) -> f64 {
    absolute_enthalpy_j_mol(species, temperature_k)
        - temperature_k * entropy_j_mol_k(species, temperature_k)
}

/// Total absolute enthalpy of a composition at `temperature_k`, J.
pub fn enthalpy_j(composition: &Composition, temperature_k: f64) -> f64 {
    let mut h = 0.0;
    for sp in Species::ALL {
        h += composition.get(sp) * absolute_enthalpy_j_mol(sp, temperature_k);
    }
    h
}

fn check_inputs(t_k: f64, pressure_pa: f64) -> Result<(), CombustionError> {
    if !t_k.is_finite() || !pressure_pa.is_finite() || t_k <= 0.0 || pressure_pa <= 0.0 {
        return Err(CombustionError::InvalidInput);
    }
    Ok(())
}

fn check_atoms(atoms: Atoms) -> Result<(), CombustionError> {
    for v in [atoms.carbon, atoms.hydrogen, atoms.oxygen, atoms.nitrogen] {
        if !v.is_finite() || v < 0.0 {
            return Err(CombustionError::InvalidInput);
        }
    }
    Ok(())
}

/// Equilibrium composition within the seven-species set at `temperature_k` and `pressure_pa`.
///
/// The composition is parameterised by reaction extents over the fixed atom inventory, so atom
/// conservation holds exactly for the returned composition whatever the solver's path: possible
/// error lives only in how close the extent sits to the true minimum, and the solver drives the
/// log-residuals below 1e-9 in practice.
pub fn equilibrium(
    atoms: Atoms,
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<Composition, CombustionError> {
    check_atoms(atoms)?;
    check_inputs(temperature_k, pressure_pa)?;
    equilibrium_inner(atoms, temperature_k, pressure_pa, None)
}

fn equilibrium_inner(
    atoms: Atoms,
    t_k: f64,
    pressure_pa: f64,
    guess: Option<(f64, f64)>,
) -> Result<Composition, CombustionError> {
    let (nc, nh, no, nn) = (atoms.carbon, atoms.hydrogen, atoms.oxygen, atoms.nitrogen);
    let mut comp = Composition::zero();
    comp.set(Species::N2, nn / 2.0);
    if nc <= 0.0 && nh <= 0.0 {
        comp.set(Species::O2, no / 2.0);
        return Ok(comp);
    }
    let p_ratio = pressure_pa / STANDARD_PRESSURE_PA;
    // ΔG of H2 + ½O2 → H2O, and of CO + H2O → CO2 + H2 (water–gas shift).
    let dg_h2o = gibbs_j_mol(Species::H2O, t_k)
        - gibbs_j_mol(Species::H2, t_k)
        - 0.5 * gibbs_j_mol(Species::O2, t_k);
    let ln_k_h2o = -dg_h2o / (R_GAS_J_MOL_K * t_k);
    let dg_wgs = (gibbs_j_mol(Species::Co2, t_k) + gibbs_j_mol(Species::H2, t_k))
        - (gibbs_j_mol(Species::Co, t_k) + gibbs_j_mol(Species::H2O, t_k));
    let ln_k_wgs = -dg_wgs / (R_GAS_J_MOL_K * t_k);

    if nc <= 0.0 {
        // Hydrogen only: one extent y = moles of H2O formed, by bisection (residual monotone).
        if no <= 0.0 {
            comp.set(Species::H2, nh / 2.0);
            return Ok(comp);
        }
        let resid = |y: f64| -> f64 {
            let h2 = nh / 2.0 - y;
            let o2 = (no - y) / 2.0;
            let ntot = y + h2 + o2 + nn / 2.0;
            ln((y / ntot) / ((h2 / ntot) * sqrt_pos((o2 / ntot) * p_ratio))) - ln_k_h2o
        };
        let mut hi = fmin(nh / 2.0, no);
        let mut lo = tiny(hi);
        hi -= fmax(tiny(hi), hi * 1e-13);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if resid(mid) > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let y = 0.5 * (lo + hi);
        comp.set(Species::H2O, y);
        comp.set(Species::H2, nh / 2.0 - y);
        comp.set(Species::O2, (no - y) / 2.0);
        return Ok(comp);
    }

    if nh <= 0.0 {
        // Carbon but no hydrogen: CO + ½O2 ⇌ CO2, one extent by bisection.
        if no <= nc {
            return Err(CombustionError::InsufficientOxygen);
        }
        let dg_co2 = gibbs_j_mol(Species::Co2, t_k)
            - gibbs_j_mol(Species::Co, t_k)
            - 0.5 * gibbs_j_mol(Species::O2, t_k);
        let ln_k_co2 = -dg_co2 / (R_GAS_J_MOL_K * t_k);
        let resid = |x: f64| -> f64 {
            let co = nc - x;
            let o2 = (no - nc - x) / 2.0;
            let ntot = x + co + o2 + nn / 2.0;
            ln((x / ntot) / ((co / ntot) * sqrt_pos((o2 / ntot) * p_ratio))) - ln_k_co2
        };
        let mut lo = tiny(nc);
        let mut hi = fmin(nc, no - nc);
        hi -= fmax(tiny(hi), hi * 1e-13);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if resid(mid) > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let x = 0.5 * (lo + hi);
        comp.set(Species::Co2, x);
        comp.set(Species::Co, nc - x);
        comp.set(Species::O2, (no - nc - x) / 2.0);
        return Ok(comp);
    }

    // Carbon and hydrogen both present.
    if no <= nc {
        return Err(CombustionError::InsufficientOxygen);
    }
    let o2_atoms_extra = no - nc; // oxygen atoms beyond one per carbon
    if o2_atoms_extra < nh / 2.0 {
        // Fuel-rich: free O2 is extinguished; the water–gas shift alone splits the oxygen
        // between CO2 and H2O. One extent by bisection. (Called out in the module docs: real
        // rich products also carry CH4/soot; this is the oxidised subset.)
        let s = o2_atoms_extra;
        let resid = |x: f64| -> f64 {
            let y = s - x;
            let co = nc - x;
            let h2 = nh / 2.0 - y;
            ln(x * h2 / (co * y)) - ln_k_wgs
        };
        let mut lo = tiny(fmin(nc, s));
        let mut hi = fmin(nc, s);
        hi -= fmax(tiny(hi), hi * 1e-13);
        let lo2 = fmax(s - nh / 2.0, lo);
        if lo2 > lo {
            lo = lo2 + fmax(tiny(lo2), lo2 * 1e-13);
        }
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if resid(mid) > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let x = 0.5 * (lo + hi);
        let y = s - x;
        comp.set(Species::Co2, x);
        comp.set(Species::Co, nc - x);
        comp.set(Species::H2O, y);
        comp.set(Species::H2, nh / 2.0 - y);
        comp.set(Species::O2, 0.0);
        return Ok(comp);
    }

    // Lean to stoichiometric: two extents (x = CO2, y = H2O), damped Newton on the
    // log-residuals of the water–gas shift and of H2 oxidation.
    let resid = |x: f64, y: f64| -> Option<(f64, f64)> {
        let co = nc - x;
        let h2 = nh / 2.0 - y;
        let o2 = (no - nc - x - y) / 2.0;
        if co <= 0.0 || h2 <= 0.0 || o2 <= 0.0 || x <= 0.0 || y <= 0.0 {
            return None;
        }
        let ntot = x + co + y + h2 + o2 + nn / 2.0;
        let r1 = ln(x * h2 / (co * y)) - ln_k_wgs;
        let r2 = ln((y / ntot) / ((h2 / ntot) * sqrt_pos((o2 / ntot) * p_ratio))) - ln_k_h2o;
        Some((r1, r2))
    };
    let feasible = |x: f64, y: f64| -> bool {
        x > 0.0 && x < nc && y > 0.0 && y < nh / 2.0 && (no - nc - x - y) > 0.0
    };
    // Damped Newton from a given start; returns (x, y, residual). The caller checks the
    // residual and restarts cold if a warm start stalls — a stalled Newton that quietly
    // returned its iterate would poison any bracketing search built on top of it.
    let newton = |mut x: f64, mut y: f64| -> (f64, f64, f64) {
        let mut norm = f64::INFINITY;
        for _ in 0..100 {
            let Some(r) = resid(x, y) else {
                x *= 0.9;
                y *= 0.9;
                continue;
            };
            norm = fmax(fabs(r.0), fabs(r.1));
            if norm < 1e-11 {
                break;
            }
            let eps = 1e-7 * fmax(1.0, fabs(x));
            let (Some(rx), Some(ry)) = (resid(x + eps, y), resid(x, y + eps)) else {
                break;
            };
            let j00 = (rx.0 - r.0) / eps;
            let j01 = (ry.0 - r.0) / eps;
            let j10 = (rx.1 - r.1) / eps;
            let j11 = (ry.1 - r.1) / eps;
            let det = j00 * j11 - j01 * j10;
            if fabs(det) < 1e-300 {
                break;
            }
            let dx = (-r.0 * j11 + r.1 * j01) / det;
            let dy = (-j00 * r.1 + j10 * r.0) / det;
            let mut lam = 1.0f64;
            while lam > 1e-8 && !feasible(x + lam * dx, y + lam * dy) {
                lam *= 0.5;
            }
            x += lam * dx;
            y += lam * dy;
        }
        if let Some(r) = resid(x, y) {
            norm = fmax(fabs(r.0), fabs(r.1));
        }
        (x, y, norm)
    };
    let cold = |frac_x: f64, frac_y: f64| -> (f64, f64) {
        let gx = frac_x * nc;
        let room = (no - nc - gx) * 0.5;
        let gy = fmin(frac_y * nh / 2.0, room);
        (gx, fmax(gy, 1e-9))
    };
    let mut best = match guess {
        Some((gx, gy)) if feasible(gx, gy) => newton(gx, gy),
        _ => {
            let (gx, gy) = cold(0.5, 0.5);
            newton(gx, gy)
        }
    };
    if best.2 > 1e-9 {
        for &(fx, fy) in &[(0.5f64, 0.5f64), (0.8, 0.8), (0.3, 0.7), (0.9, 0.4)] {
            let (gx, gy) = cold(fx, fy);
            if !feasible(gx, gy) {
                continue;
            }
            let attempt = newton(gx, gy);
            if attempt.2 < best.2 {
                best = attempt;
            }
            if best.2 <= 1e-9 {
                break;
            }
        }
    }
    let (x, y) = (best.0, best.1);
    comp.set(Species::Co2, x);
    comp.set(Species::Co, nc - x);
    comp.set(Species::H2O, y);
    comp.set(Species::H2, nh / 2.0 - y);
    comp.set(Species::O2, (no - nc - x - y) / 2.0);
    Ok(comp)
}

/// The adiabatic flame temperature of a feed composition burned at constant pressure: the
/// temperature at which the equilibrium products carry exactly the feed's enthalpy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlameResult {
    /// Adiabatic flame temperature, K.
    pub temperature_k: f64,
    /// Equilibrium products at that temperature.
    pub products: Composition,
    /// Enthalpy of the feed at its initial temperature, J (the budget the products must carry).
    pub feed_enthalpy_j: f64,
}

/// Adiabatic flame temperature for `feed` (moles as given) starting at `initial_temperature_k`,
/// at `pressure_pa`. Bisection on temperature with warm-started equilibrium solves; the feed
/// enthalpy is conserved to solver precision. If the feed is already equilibrium products, the
/// flame temperature is the initial temperature.
pub fn adiabatic_flame_temperature(
    feed: &Composition,
    initial_temperature_k: f64,
    pressure_pa: f64,
) -> Result<FlameResult, CombustionError> {
    check_inputs(initial_temperature_k, pressure_pa)?;
    for &n in &feed.moles {
        if !n.is_finite() || n < 0.0 {
            return Err(CombustionError::InvalidInput);
        }
    }
    let atoms = feed.atoms();
    let h_feed = enthalpy_j(feed, initial_temperature_k);
    let eq0 = equilibrium_inner(atoms, initial_temperature_k, pressure_pa, None)?;
    let f0 = h_feed - enthalpy_j(&eq0, initial_temperature_k);
    if f0 <= 0.0 {
        return Ok(FlameResult {
            temperature_k: initial_temperature_k,
            products: eq0,
            feed_enthalpy_j: h_feed,
        });
    }
    let mut lo = initial_temperature_k;
    let mut hi = 4000.0f64;
    // Cold starts throughout: a warm-started equilibrium that stalls mid-bisection would
    // corrupt the bracket, and sixty-odd Newton solves cost nothing at flame temperatures.
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        let eq = equilibrium_inner(atoms, mid, pressure_pa, None)?;
        let f = h_feed - enthalpy_j(&eq, mid);
        if f > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let t = 0.5 * (lo + hi);
    let eq = equilibrium_inner(atoms, t, pressure_pa, None)?;
    Ok(FlameResult {
        temperature_k: t,
        products: eq,
        feed_enthalpy_j: h_feed,
    })
}

fn tiny(scale: f64) -> f64 {
    fmax(fabs(scale) * 1e-13, 1e-300)
}

fn sqrt_pos(x: f64) -> f64 {
    helicity_dmath::sqrt(x)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) -> bool {
        fabs(a - b) <= tol
    }

    fn methane_air(phi: f64) -> Composition {
        // phi = fuel/oxidiser relative to stoichiometric; air = O2 + 3.762 N2 per O2.
        let mut c = Composition::zero();
        c.set(Species::Ch4, phi);
        c.set(Species::O2, 2.0);
        c.set(Species::N2, 2.0 * 3.7619);
        c
    }

    #[test]
    fn heat_capacities_match_the_tables() {
        assert!(near(heat_capacity_j_mol_k(Species::H2O, 298.15), 33.6, 0.3));
        assert!(near(heat_capacity_j_mol_k(Species::Co2, 1000.0), 54.3, 0.4));
        assert!(near(heat_capacity_j_mol_k(Species::Ch4, 1000.0), 71.8, 0.6));
        assert!(near(heat_capacity_j_mol_k(Species::N2, 298.15), 29.1, 0.2));
        assert!(near(heat_capacity_j_mol_k(Species::H2, 298.15), 28.8, 0.2));
        // Sensible enthalpy of water vapour to 1000 K: ∫cp dT ≈ 26.2 kJ/mol.
        assert!(near(
            sensible_enthalpy_j_mol(Species::H2O, 1000.0),
            26_200.0,
            250.0
        ));
        // Entropy anchors are exact by construction at the reference temperature.
        assert!(near(entropy_j_mol_k(Species::H2O, 298.15), 188.83, 1e-12));
        assert!(entropy_j_mol_k(Species::H2O, 1000.0) > 220.0);
    }

    #[test]
    fn methane_combustion_enthalpy_is_the_measured_one() {
        // CH4 + 2 O2 → CO2 + 2 H2O(g): ΔH = −802.3 kJ/mol (the lower heating value, gas-phase
        // water; the higher value with liquid water is −890.3).
        let dh = absolute_enthalpy_j_mol(Species::Co2, 298.15)
            + 2.0 * absolute_enthalpy_j_mol(Species::H2O, 298.15)
            - absolute_enthalpy_j_mol(Species::Ch4, 298.15);
        assert!(near(dh, -802_292.0, 300.0), "dh = {dh}");
        // Hydrogen: H2 + ½O2 → H2O(g), −241.8 kJ/mol.
        let dh2 = absolute_enthalpy_j_mol(Species::H2O, 298.15);
        assert!(near(dh2, -241_826.0, 1.0));
    }

    #[test]
    fn equilibrium_at_room_temperature_burns_completely() {
        let feed = methane_air(1.0);
        let atoms = feed.atoms();
        let eq = equilibrium(atoms, 298.15, 101_325.0).expect("eq");
        assert!(
            eq.get(Species::Co2) > 0.999,
            "co2 = {}",
            eq.get(Species::Co2)
        );
        assert!(eq.get(Species::H2O) > 1.999);
        assert!(eq.get(Species::Co) < 1e-3, "co = {}", eq.get(Species::Co));
        // Atoms conserved exactly, by construction.
        let back = eq.atoms();
        assert!(near(back.carbon, atoms.carbon, 1e-9));
        assert!(near(back.hydrogen, atoms.hydrogen, 1e-9));
        assert!(near(back.oxygen, atoms.oxygen, 1e-9));
        assert!(near(back.nitrogen, atoms.nitrogen, 1e-9));
    }

    #[test]
    fn adiabatic_flame_temperature_of_methane_air() {
        let feed = methane_air(1.0);
        let flame = adiabatic_flame_temperature(&feed, 298.15, 101_325.0).expect("flame");
        // Full-species references (CEA, with NO/OH/dissociation) put stoichiometric
        // methane–air at 2223 K; this seven-species set reads ~15–20 K higher because the
        // omitted dissociation channels cannot absorb their share. The bracket is the claim.
        assert!(
            flame.temperature_k > 2190.0 && flame.temperature_k < 2280.0,
            "tad = {}",
            flame.temperature_k
        );
        // Enthalpy is conserved by the solve.
        let hp = enthalpy_j(&flame.products, flame.temperature_k);
        assert!(
            near(hp, flame.feed_enthalpy_j, 10.0),
            "hp={hp} feed={}",
            flame.feed_enthalpy_j
        );
        // Dissociation is visible in the products: of order a tenth of the carbon sits in CO.
        let co = flame.products.get(Species::Co);
        assert!(co > 0.05 && co < 0.2, "co = {co}");
        assert!(flame.products.atoms().carbon > 0.999);
    }

    #[test]
    fn adiabatic_flame_temperature_of_hydrogen_air() {
        let mut feed = Composition::zero();
        feed.set(Species::H2, 1.0);
        feed.set(Species::O2, 0.5);
        feed.set(Species::N2, 0.5 * 3.7619);
        let flame = adiabatic_flame_temperature(&feed, 298.15, 101_325.0).expect("flame");
        // References with full dissociation put this near 2380 K, complete combustion at
        // ~2517 K; seven species with H2O dissociation only lands between.
        assert!(
            flame.temperature_k > 2380.0 && flame.temperature_k < 2490.0,
            "tad = {}",
            flame.temperature_k
        );
        assert!(flame.products.get(Species::H2O) > 0.9);
        assert!(flame.products.get(Species::H2) > 0.01); // dissociation visible
    }

    #[test]
    fn rich_mixture_extinguishes_oxygen_and_conserves_atoms() {
        let feed = methane_air(1.4); // 40% rich
        let atoms = feed.atoms();
        let eq = equilibrium(atoms, 2000.0, 101_325.0).expect("eq");
        assert!(near(eq.get(Species::O2), 0.0, 1e-12));
        let back = eq.atoms();
        assert!(near(back.carbon, atoms.carbon, 1e-9));
        assert!(near(back.hydrogen, atoms.hydrogen, 1e-9));
        assert!(near(back.oxygen, atoms.oxygen, 1e-9));
        assert!(eq.get(Species::Co) > 0.0);
        assert!(eq.get(Species::H2) > 0.0);
    }

    #[test]
    fn refusals_are_named() {
        let bad = Atoms {
            carbon: -1.0,
            hydrogen: 0.0,
            oxygen: 0.0,
            nitrogen: 0.0,
        };
        assert_eq!(
            equilibrium(bad, 298.15, 101_325.0),
            Err(CombustionError::InvalidInput)
        );
        let good = Atoms {
            carbon: 1.0,
            hydrogen: 4.0,
            oxygen: 4.0,
            nitrogen: 7.0,
        };
        assert_eq!(
            equilibrium(good, 0.0, 101_325.0),
            Err(CombustionError::InvalidInput)
        );
        assert_eq!(
            equilibrium(good, 298.15, 0.0),
            Err(CombustionError::InvalidInput)
        );
        // No oxygen at all for a carbon inventory: refused, not approximated.
        let no_o2 = Atoms {
            carbon: 1.0,
            hydrogen: 4.0,
            oxygen: 0.0,
            nitrogen: 0.0,
        };
        assert_eq!(
            equilibrium(no_o2, 298.15, 101_325.0),
            Err(CombustionError::InsufficientOxygen)
        );
    }
}
