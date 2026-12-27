//! Exchange–correlation functionals of the spin densities and their gradients.
//!
//! Each functional is written once, as an energy per volume over the [`Real`] trait. Potentials and response
//! kernels come from forward-mode [`Dual`] numbers, so there are no hand-derived derivative formulas to drift
//! away from the energy they belong to.
//!
//! The functionals and their constants are the published ones: Slater exchange with the VWN5 correlation
//! parametrisation (S. H. Vosko, L. Wilk, M. Nusair, *Can. J. Phys.* 58, 1200, 1980), the MacDonald–Vosko
//! relativistic exchange factor (*J. Phys. C* 12, 2977, 1979), the Perdew–Wang 1992 correlation and the
//! Perdew–Burke–Ernzerhof GGA (*Phys. Rev. Lett.* 77, 3865, 1996).

use core::ops::{Add, Div, Mul, Neg, Sub};
use helicity_dmath::{atan, exp, fabs, ln, sqrt, PI};

/// Densities below this are treated as empty space.
const DENSITY_FLOOR: f64 = 1e-14;

/// The arithmetic a functional needs; implemented by `f64` and by [`Dual`] numbers.
pub trait Real:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// A value that does not depend on any variable.
    fn constant(x: f64) -> Self;
    /// The plain value, for thresholds and branches.
    fn value(self) -> f64;
    /// Natural logarithm.
    fn natural_log(self) -> Self;
    /// Exponential.
    fn exponential(self) -> Self;
    /// Square root.
    fn square_root(self) -> Self;
    /// Arctangent.
    fn arctangent(self) -> Self;

    /// `self · c`.
    fn scale(self, c: f64) -> Self {
        self * Self::constant(c)
    }
    /// `self + c`.
    fn offset(self, c: f64) -> Self {
        self + Self::constant(c)
    }
    /// `self^p` for a positive value.
    fn power(self, p: f64) -> Self {
        self.natural_log().scale(p).exponential()
    }
}

impl Real for f64 {
    fn constant(x: f64) -> Self {
        x
    }
    fn value(self) -> f64 {
        self
    }
    fn natural_log(self) -> Self {
        ln(self)
    }
    fn exponential(self) -> Self {
        exp(self)
    }
    fn square_root(self) -> Self {
        sqrt(self)
    }
    fn arctangent(self) -> Self {
        atan(self)
    }
}

/// A value with its first derivatives in `N` variables; nesting `Dual` inside `Dual` gives second derivatives.
#[derive(Clone, Copy, Debug)]
pub struct Dual<T, const N: usize> {
    /// Value.
    pub v: T,
    /// Partial derivatives.
    pub d: [T; N],
}

impl<T: Real, const N: usize> Dual<T, N> {
    /// The independent variable `k` with value `v`.
    pub fn variable(v: T, k: usize) -> Self {
        let mut d = [T::constant(0.0); N];
        d[k] = T::constant(1.0);
        Self { v, d }
    }

    fn map(self, v: T, slope: T) -> Self {
        Self {
            v,
            d: core::array::from_fn(|k| slope * self.d[k]),
        }
    }
}

impl<T: Real, const N: usize> Add for Dual<T, N> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self {
            v: self.v + o.v,
            d: core::array::from_fn(|k| self.d[k] + o.d[k]),
        }
    }
}

impl<T: Real, const N: usize> Sub for Dual<T, N> {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self {
            v: self.v - o.v,
            d: core::array::from_fn(|k| self.d[k] - o.d[k]),
        }
    }
}

// The product rule `(uv)' = u'v + uv'` is the definition of differentiation, not a misplaced operator.
#[allow(clippy::suspicious_arithmetic_impl)]
impl<T: Real, const N: usize> Mul for Dual<T, N> {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self {
            v: self.v * o.v,
            d: core::array::from_fn(|k| self.d[k] * o.v + self.v * o.d[k]),
        }
    }
}

impl<T: Real, const N: usize> Div for Dual<T, N> {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        let inverse = T::constant(1.0) / o.v;
        let q = self.v * inverse;
        Self {
            v: q,
            d: core::array::from_fn(|k| (self.d[k] - q * o.d[k]) * inverse),
        }
    }
}

impl<T: Real, const N: usize> Neg for Dual<T, N> {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            v: -self.v,
            d: core::array::from_fn(|k| -self.d[k]),
        }
    }
}

impl<T: Real, const N: usize> Real for Dual<T, N> {
    fn constant(x: f64) -> Self {
        Self {
            v: T::constant(x),
            d: [T::constant(0.0); N],
        }
    }
    fn value(self) -> f64 {
        self.v.value()
    }
    fn natural_log(self) -> Self {
        self.map(self.v.natural_log(), T::constant(1.0) / self.v)
    }
    fn exponential(self) -> Self {
        let e = self.v.exponential();
        self.map(e, e)
    }
    fn square_root(self) -> Self {
        let s = self.v.square_root();
        self.map(s, T::constant(0.5) / s)
    }
    fn arctangent(self) -> Self {
        let slope = T::constant(1.0) / (T::constant(1.0) + self.v * self.v);
        self.map(self.v.arctangent(), slope)
    }
}

/// A density functional.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Functional {
    /// Slater exchange with VWN5 correlation, the functional of the NIST atomic reference totals.
    Lsda,
    /// [`Functional::Lsda`] with the MacDonald–Vosko relativistic exchange factor, for unpolarised densities.
    RelativisticLda,
    /// Perdew–Burke–Ernzerhof generalised-gradient approximation.
    Pbe,
    /// [`Functional::Lsda`] energies with the van Leeuwen–Baerends (1994) gradient correction added
    /// to the potential: the correction carries the −1/r asymptotic tail the LDA potential lacks, so
    /// a bound anion's HOMO exists as an eigenstate (under [`Functional::Lsda`] it does not — on F,
    /// the Janak ramp crosses ε_HOMO = 0 at q ≈ 5.85 while E(q) is still falling; audit doc). The
    /// correction is a model potential, not the derivative of the energy it sits on: total energies
    /// stay the LSDA ones evaluated at the corrected density, which is how LB94 is used in practice
    /// (its virial-relation energy is a different mixed definition a ΔSCF ladder cannot share).
    Lb94,
}

impl Functional {
    /// Whether the energy depends on density gradients.
    pub fn uses_gradient(self) -> bool {
        matches!(self, Functional::Pbe)
    }
}

/// The variables of a spin-polarised functional: the two spin densities and the three gradient invariants
/// `|∇ρ↑|²`, `∇ρ↑·∇ρ↓` and `|∇ρ↓|²`.
#[derive(Clone, Copy, Debug)]
pub struct Point<T> {
    /// Spin-up density.
    pub up: T,
    /// Spin-down density.
    pub down: T,
    /// `|∇ρ↑|²`.
    pub uu: T,
    /// `∇ρ↑·∇ρ↓`.
    pub ud: T,
    /// `|∇ρ↓|²`.
    pub dd: T,
}

/// Exchange plus correlation energy per volume, with the exchange part multiplied by `exchange`.
///
/// `light_speed` in atomic units enters only [`Functional::RelativisticLda`] and must be the same value the Dirac
/// equation is solved with: the correction expands exchange in `1/c²`, so two different `c`s would be two different
/// theories. `helicity_units::constants::ALPHA_INV.value()` is nature's.
pub fn energy<T: Real>(functional: Functional, exchange: f64, light_speed: f64, p: Point<T>) -> T {
    let total = p.up + p.down;
    if total.value() < DENSITY_FLOOR {
        return T::constant(0.0);
    }
    let x = match functional {
        Functional::Lsda | Functional::Lb94 => slater(p.up) + slater(p.down),
        Functional::RelativisticLda => {
            (slater(p.up) + slater(p.down)) * macdonald_vosko(total, light_speed)
        }
        Functional::Pbe => pbe_exchange(p.up, p.uu) + pbe_exchange(p.down, p.dd),
    };
    let c = match functional {
        Functional::Lsda | Functional::RelativisticLda | Functional::Lb94 => vwn5(p.up, p.down),
        Functional::Pbe => pbe_correlation(p),
    };
    x.scale(exchange) + c
}

/// The energy and its derivatives `[∂/∂ρ↑, ∂/∂ρ↓, ∂/∂σ↑↑, ∂/∂σ↑↓, ∂/∂σ↓↓]`.
pub fn potential(
    functional: Functional,
    exchange: f64,
    light_speed: f64,
    p: Point<f64>,
) -> (f64, [f64; 5]) {
    let e: Dual<f64, 5> = energy(
        functional,
        exchange,
        light_speed,
        Point {
            up: Dual::variable(p.up, 0),
            down: Dual::variable(p.down, 1),
            uu: Dual::variable(p.uu, 2),
            ud: Dual::variable(p.ud, 3),
            dd: Dual::variable(p.dd, 4),
        },
    );
    (e.v, e.d)
}

/// The van Leeuwen–Baerends (1994) gradient correction to the xc potential, from the total density:
/// Δv = −β ρ^{1/3} x²/(1 + 3β x asinh x) with β = 0.05 and x = |∇ρ|/ρ^{4/3} (the spin-scaled form
/// (ρ/2)^{1/3} with x → 2^{1/3}x reduces to this identically).
///
/// Evaluated in the algebraically identical, overflow-free form −βg/(3β asinh x + 1/x) with
/// g = |∇ρ|/ρ (since ρ^{1/3}x = g): in the exponential tail g → 2κ and asinh x ~ 2κr/3, so
/// Δv → −1/r — the tail LDA lacks. Where the density has underflowed to zero the correction is
/// continued as −1/r itself when a gradient survives, and is zero when neither does (continuing
/// −1/r into an empty region at the nucleus would be a spurious well); where the gradient vanishes
/// it vanishes (the 1/x term dominates).
///
/// The correction is spin-independent — one Δv from the total density, added to both channels. The
/// exact tail is spin-independent (−1/r in each channel), so nothing physical is lost; and a
/// per-channel correction feeds back through the exchange splitting, which for an open s shell
/// (Be+, Mg+: residual stuck at 0.02–0.07, probed 2026-12-26) the iteration cannot settle — the
/// unpolarised solve of the same cation converges at once, which isolates the splitting channel.
pub fn lb94_correction(rho: f64, grad: f64, r: f64) -> f64 {
    const BETA: f64 = 0.05;
    if rho <= 0.0 {
        return if grad == 0.0 { 0.0 } else { -1.0 / r };
    }
    let g = fabs(grad) / rho;
    if g == 0.0 {
        return 0.0;
    }
    let x = g / rho.power(1.0 / 3.0);
    -BETA * g / (3.0 * BETA * asinh(x) + 1.0 / x)
}

/// `asinh` for `x ≥ 0` (the only argument the correction ever sees), through `ln` and `sqrt`.
fn asinh(x: f64) -> f64 {
    if x > 1.0e150 {
        ln(2.0 * x)
    } else {
        ln(x + sqrt(x * x + 1.0))
    }
}

/// Spin-resolved Slater (uniform-gas) exchange of one channel: `−(3/4)(6/π)^⅓ ρ^{4/3}`.
fn slater<T: Real>(rho: T) -> T {
    if rho.value() < DENSITY_FLOOR {
        return T::constant(0.0);
    }
    rho.power(4.0 / 3.0).scale(-0.75 * cube_root(6.0 / PI))
}

fn cube_root(x: f64) -> f64 {
    exp(ln(x) / 3.0)
}

/// The relativistic correction factor to exchange for an unpolarised density `n` at speed of light `light_speed`.
fn macdonald_vosko<T: Real>(n: T, light_speed: f64) -> T {
    let beta = n
        .scale(3.0 * PI * PI)
        .power(1.0 / 3.0)
        .scale(1.0 / light_speed);
    let b2 = beta * beta;
    // (β·μ − asinh β)/β², by series where the difference cancels.
    let ratio = if beta.value() < 0.05 {
        let series = T::constant(3.0 / 28.0) - b2.scale(5.0 / 72.0);
        let series = T::constant(-0.2) + b2 * series;
        beta * (T::constant(2.0 / 3.0) + b2 * series)
    } else {
        let mu = (b2.offset(1.0)).square_root();
        (beta * mu - (beta + mu).natural_log()) / b2
    };
    T::constant(1.0) - (ratio * ratio).scale(1.5)
}

/// One VWN Padé form in `x = √r_s`.
fn vwn_form<T: Real>(x: T, a: f64, x0: f64, b: f64, c: f64) -> T {
    let big = x * x + x.scale(b).offset(c);
    let q = sqrt(4.0 * c - b * b);
    let big0 = x0 * x0 + b * x0 + c;
    let angle = (T::constant(q) / x.scale(2.0).offset(b)).arctangent();
    let shifted = x.offset(-x0);
    let first = (x * x / big).natural_log() + angle.scale(2.0 * b / q);
    let second = (shifted * shifted / big).natural_log() + angle.scale(2.0 * (b + 2.0 * x0) / q);
    (first - second.scale(b * x0 / big0)).scale(a)
}

/// `f(ζ)`, the spin interpolation function, and `ζ⁴`.
fn spin_factors<T: Real>(zeta: T) -> (T, T) {
    let up = zeta.offset(1.0).power(4.0 / 3.0);
    let down = (-zeta).offset(1.0).power(4.0 / 3.0);
    let f = (up + down)
        .offset(-2.0)
        .scale(1.0 / (2.0 * cube_root(2.0) - 2.0));
    let z2 = zeta * zeta;
    (f, z2 * z2)
}

/// `f''(0) = 4 / (9(2^⅓ − 1))`.
fn f_second() -> f64 {
    4.0 / (9.0 * (cube_root(2.0) - 1.0))
}

/// Wigner–Seitz radius and relative polarisation, the latter pulled just inside `[−1, 1]`.
fn rs_zeta<T: Real>(up: T, down: T) -> (T, T) {
    let n = up + down;
    let rs = (T::constant(3.0 / (4.0 * PI)) / n).power(1.0 / 3.0);
    let zeta = ((up - down) / n).scale(1.0 - 1e-12);
    (rs, zeta)
}

fn vwn5<T: Real>(up: T, down: T) -> T {
    let n = up + down;
    let (rs, zeta) = rs_zeta(up, down);
    let x = rs.square_root();
    let para = vwn_form(x, 0.031_090_7, -0.104_98, 3.727_44, 12.935_2);
    let ferro = vwn_form(x, 0.015_545_35, -0.325_00, 7.060_42, 18.057_8);
    let stiffness = vwn_form(x, -1.0 / (6.0 * PI * PI), -0.004_758_4, 1.131_07, 13.004_5);
    let (f, z4) = spin_factors(zeta);
    let e =
        para + stiffness * f.scale(1.0 / f_second()) * (-z4).offset(1.0) + (ferro - para) * f * z4;
    n * e
}

/// The Perdew–Wang 1992 form `G(r_s)`.
fn pw92_g<T: Real>(rs: T, a: f64, a1: f64, b: [f64; 4]) -> T {
    let s = rs.square_root();
    let den = (s.scale(b[0]) + rs.scale(b[1]) + (rs * s).scale(b[2]) + (rs * rs).scale(b[3]))
        .scale(2.0 * a);
    rs.scale(a1).offset(1.0).scale(-2.0 * a) * (T::constant(1.0) / den).offset(1.0).natural_log()
}

/// PW92 correlation energy per particle, with the parameter precision PBE is published with.
fn pw92<T: Real>(rs: T, zeta: T) -> T {
    let para = pw92_g(
        rs,
        0.031_090_7,
        0.213_70,
        [7.595_7, 3.587_6, 1.638_2, 0.492_94],
    );
    let ferro = pw92_g(
        rs,
        0.015_545_35,
        0.205_48,
        [14.118_9, 6.197_7, 3.366_2, 0.625_17],
    );
    // This fit is of the negative spin stiffness.
    let stiffness = pw92_g(
        rs,
        0.016_886_9,
        0.111_25,
        [10.357, 3.623_1, 0.880_26, 0.496_71],
    );
    let (f, z4) = spin_factors(zeta);
    para - stiffness * f.scale(1.0 / f_second()) * (-z4).offset(1.0) + (ferro - para) * f * z4
}

const PBE_KAPPA: f64 = 0.804;
const PBE_MU: f64 = 0.219_514_972_764_517_1;
const PBE_BETA: f64 = 0.066_724_550_603_149_22;

/// PBE exchange of one spin channel, by the exact spin scaling `E[ρ↑, ρ↓] = (E[2ρ↑] + E[2ρ↓])/2`.
fn pbe_exchange<T: Real>(rho: T, grad2: T) -> T {
    if rho.value() < DENSITY_FLOOR {
        return T::constant(0.0);
    }
    let n = rho.scale(2.0);
    let kf = n.scale(3.0 * PI * PI).power(1.0 / 3.0);
    let s2 = grad2.scale(4.0) / (kf * kf * n * n).scale(4.0);
    let enhancement = T::constant(1.0 + PBE_KAPPA)
        - T::constant(PBE_KAPPA) / s2.scale(PBE_MU / PBE_KAPPA).offset(1.0);
    let uniform = n.power(4.0 / 3.0).scale(-0.75 * cube_root(3.0 / PI));
    (uniform * enhancement).scale(0.5)
}

fn pbe_correlation<T: Real>(p: Point<T>) -> T {
    let n = p.up + p.down;
    let (rs, zeta) = rs_zeta(p.up, p.down);
    let gamma = (1.0 - ln(2.0)) / (PI * PI);
    let ec = pw92(rs, zeta);
    let phi = (zeta.offset(1.0).power(2.0 / 3.0) + (-zeta).offset(1.0).power(2.0 / 3.0)).scale(0.5);
    let phi3 = phi * phi * phi;
    let grad2 = p.uu + p.ud.scale(2.0) + p.dd;
    let kf = n.scale(3.0 * PI * PI).power(1.0 / 3.0);
    let ks2 = kf.scale(4.0 / PI);
    let t2 = grad2 / (phi * phi * ks2 * n * n).scale(4.0);
    let a = T::constant(PBE_BETA / gamma) / (-ec / phi3.scale(gamma)).exponential().offset(-1.0);
    let at2 = a * t2;
    let ratio = at2.offset(1.0) / (at2 * at2 + at2).offset(1.0);
    let h = (phi3.scale(gamma))
        * (t2 * ratio)
            .scale(PBE_BETA / gamma)
            .offset(1.0)
            .natural_log();
    n * (ec + h)
}

#[cfg(test)]
mod tests;
