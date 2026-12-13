//! The hydrogen spectrum, solved rather than recited.
//!
//! The claim this file has to earn is `docs/BLOCKS.md` B2's: *spectra are solved, not looked up*. So there is no
//! `13.6 eV` anywhere in the physics here. The radial Coulomb equation
//!
//! ```text
//! u'' = [l(l+1)/x² − 2/x − 2E] u
//! ```
//!
//! is integrated in Hartree atomic units from the origin to 80 Bohr radii, and the bound states are the energies
//! at which the solution decays instead of diverging. The closed form `−1/(2n²)` appears only in the tests, as
//! an oracle.
//!
//! Three things this potential does **not** have, and the file says so rather than implying them:
//!
//! * no spin–orbit term, so 2s and 2p are degenerate and there is no fine structure;
//! * no Lamb shift, so that degeneracy is not lifted;
//! * no finite proton size.
//!
//! What it does have is the reduced mass, which is worth 0.05 per cent in the wavelengths — the difference
//! between the infinite-nucleus Rydberg constant and the hydrogen one, and the reason the lines below land where
//! they do rather than a few hundredths of a nanometre off.

use helicity_dmath::fabs;
use helicity_units::constants::{ALPHA_INV, C, H, M_E, M_P};

/// Where the integration starts, in Bohr radii: small enough to be well inside the atom, large enough that the
/// step resolves the `1/x` potential instead of leaping over it.
const X_START: f64 = 1e-3;

/// Where it stops, in Bohr radii. 80 a₀ is 4 nm: far outside the 3s charge cloud's outer turning point.
const X_END: f64 = 80.0;

/// Steps from `X_START` to `X_END`. The integrator is fourth order, so this is a very generous budget for the
/// energies asked of it.
const STEPS: usize = 6000;

/// Bisection steps. Sixty halvings of a 1 Hartree bracket is far below f64 resolution.
const BISECTIONS: usize = 60;

/// Width of the energy scan that brackets the bound states.
const GRID: usize = 200;

/// The refractive index of standard air at 656.3 nm: 15 °C, 101 325 Pa, 0.045 % CO₂ (Ciddor 1996).
///
/// One number, with its conditions, rather than a Cauchy fit pretending to four digits across the visible.
pub const AIR_INDEX_H_ALPHA: f64 = 1.000_276_5;

/// The curvature of the radial equation at `x`, for angular momentum `l` and energy `e` in Hartree.
fn curvature(x: f64, l: u32, e: f64) -> f64 {
    let ll = (l * (l + 1)) as f64;
    ll / (x * x) - 2.0 / x - 2.0 * e
}

/// `u` and `u′` at [`X_START`], from the power series.
///
/// The regular solution behaves as `x^(l+1)` at the origin, so starting there with a step of the integration size
/// would be integrating across the singularity. Four terms of the series put the start below the noise floor.
fn start(l: u32, e: f64) -> (f64, f64) {
    let x = X_START;
    if l == 0 {
        let a2 = -1.0;
        let a3 = (1.0 - e) / 3.0;
        let a4 = (e - a3) / 6.0;
        let u = x + a2 * x * x + a3 * x * x * x + a4 * x * x * x * x;
        let du = 1.0 + 2.0 * a2 * x + 3.0 * a3 * x * x + 4.0 * a4 * x * x * x;
        (u, du)
    } else {
        let a3 = -0.5;
        let a4 = (1.0 - 2.0 * e) / 10.0;
        let u = x * x + a3 * x * x * x + a4 * x * x * x * x;
        let du = 2.0 * x + 3.0 * a3 * x * x + 4.0 * a4 * x * x * x;
        (u, du)
    }
}

/// Integrate the radial equation outward from the origin and report `u` at [`X_END`].
///
/// The sign of the result is the only thing the root-finder reads: a decaying tail keeps one sign, a diverging
/// solution flips it, and the flip happens at the eigenvalue. The ODE is linear, so the rescaling below cannot
/// change that sign — it only stops the diverging branch from overflowing.
fn shoot(e: f64, l: u32) -> f64 {
    let h = (X_END - X_START) / STEPS as f64;
    let (mut u, mut du) = start(l, e);
    let mut x = X_START;
    for _ in 0..STEPS {
        let k1u = du;
        let k1d = curvature(x, l, e) * u;
        let k2u = du + 0.5 * h * k1d;
        let k2d = curvature(x + 0.5 * h, l, e) * (u + 0.5 * h * k1u);
        let k3u = du + 0.5 * h * k2d;
        let k3d = curvature(x + 0.5 * h, l, e) * (u + 0.5 * h * k2u);
        let k4u = du + h * k3d;
        let k4d = curvature(x + h, l, e) * (u + h * k3u);
        u += h * (k1u + 2.0 * k2u + 2.0 * k3u + k4u) / 6.0;
        du += h * (k1d + 2.0 * k2d + 2.0 * k3d + k4d) / 6.0;
        x += h;
        if fabs(u) > 1e60 {
            u *= 1e-60;
            du *= 1e-60;
        }
    }
    u
}

/// Bisect for the sign change of `shoot` between `lo` and `hi`.
fn bisect(lo: f64, hi: f64, l: u32) -> f64 {
    let mut a = lo;
    let mut b = hi;
    let mut fa = shoot(a, l);
    for _ in 0..BISECTIONS {
        let m = 0.5 * (a + b);
        let fm = shoot(m, l);
        if fa * fm <= 0.0 {
            b = m;
        } else {
            a = m;
            fa = fm;
        }
    }
    0.5 * (a + b)
}

/// The first three bound states, in Hartree, most bound first.
///
/// The scan runs from just below zero to −0.99 Hartree and bisects every sign change it meets; nothing tells it
/// where the levels are.
fn scan() -> [f64; 3] {
    let lo = -0.99;
    let hi = -1.0e-4;
    let mut out = [0.0; 3];
    let mut found = 0;
    let mut previous = shoot(lo, 0);
    let mut left = lo;
    for i in 1..=GRID {
        let e = lo + (hi - lo) * (i as f64) / (GRID as f64);
        let current = shoot(e, 0);
        if previous * current < 0.0 && found < 3 {
            out[found] = bisect(left, e, 0);
            found += 1;
        }
        previous = current;
        left = e;
    }
    out
}

/// The energy of level `n`, in Hartree, for the solved spectrum.
///
/// # Panics
///
/// If `n` is outside `1..=3`: the scan solves three levels, and a fourth would be a different scan, not a
/// different index.
pub fn energy(n: usize) -> f64 {
    assert!((1..=3).contains(&n), "the scan solves n = 1..=3");
    scan()[n - 1]
}

/// The Hartree energy from the measured constants, J: `α² m_e c²`.
pub fn hartree_joule() -> f64 {
    let alpha = 1.0 / ALPHA_INV.value();
    alpha * alpha * M_E.value() * C * C
}

/// The reduced mass of the electron–proton system, kg.
pub fn reduced_mass() -> f64 {
    let me = M_E.value();
    let mp = M_P.value();
    me * mp / (me + mp)
}

/// The vacuum wavelength of the transition `n_lower → n_upper`, m.
///
/// The solved energies are for an infinitely heavy nucleus; the reduced mass enters here, as the factor
/// `μ/m_e` that turns the infinite-nucleus Rydberg constant into hydrogen's.
pub fn wavelength(n_lower: usize, n_upper: usize) -> f64 {
    let levels = scan();
    let de = (levels[n_upper - 1] - levels[n_lower - 1]) * hartree_joule();
    let de = de * reduced_mass() / M_E.value();
    H * C / de
}

/// The wavelength in standard air, m. Only meaningful in the visible, and named for it.
pub fn air_wavelength(n_lower: usize, n_upper: usize) -> f64 {
    wavelength(n_lower, n_upper) / AIR_INDEX_H_ALPHA
}

/// Lyman-α, vacuum: `n = 2 → 1`, m.
pub fn lyman_alpha() -> f64 {
    wavelength(1, 2)
}

/// Hα in air: `n = 3 → 2`, m. The line observers see, hence the air.
pub fn h_alpha_air() -> f64 {
    air_wavelength(2, 3)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// The closed form is the oracle here, not the source: nothing in the module above reads it.
    fn closed(n: usize) -> f64 {
        let nf = n as f64;
        -0.5 / (nf * nf)
    }

    #[test]
    fn the_solver_finds_the_hydrogen_spectrum() {
        for n in 1..=3 {
            let got = energy(n);
            let exact = closed(n);
            let rel = fabs(got - exact) / fabs(exact);
            assert!(rel < 1e-6, "n={} got {:e}", n, got);
        }
    }

    #[test]
    fn the_ground_state_costs_half_a_hartree() {
        // 13.6 eV, arrived at by integrating an ODE rather than by typing it.
        let e1 = energy(1);
        assert!(fabs(e1 + 0.5) < 1e-7);
    }

    #[test]
    fn lyman_alpha_is_121_567_nanometres() {
        let nm = lyman_alpha() * 1e9;
        assert!(fabs(nm - 121.567) < 5e-3, "got {} nm", nm);
    }

    #[test]
    fn h_alpha_in_air_is_656_27_nanometres() {
        let nm = h_alpha_air() * 1e9;
        assert!(fabs(nm - 656.2725) < 0.05, "got {} nm", nm);
    }

    #[test]
    fn air_and_vacuum_differ_by_the_index() {
        let ratio = wavelength(2, 3) / air_wavelength(2, 3);
        assert!(fabs(ratio - AIR_INDEX_H_ALPHA) < 1e-12);
    }

    #[test]
    fn two_s_and_two_p_are_degenerate_here() {
        // No spin–orbit term and no Lamb shift: this potential cannot tell 2s from 2p, and the test states that
        // rather than letting a reader infer fine structure the file does not contain.
        let s = energy(2);
        let p = bisect(-0.15, -0.10, 1);
        assert!(fabs(p - s) < 1e-6);
    }

    #[test]
    fn the_reduced_mass_is_the_whole_per_cent_level_correction() {
        // μ/m_e is 0.9995: 0.05 per cent, which is 0.06 nm on Lyman-α and the reason the line lands at 121.568
        // and not at the infinite-nucleus 121.63.
        let ratio = reduced_mass() / M_E.value();
        assert!(ratio > 0.9994);
        assert!(ratio < 0.9995);
    }
}
