//! Readings off a dielectric function: refractive index, reflectance, its inversion, and colour.
//!
//! `periodic::dielectric_e2` + `kk_eps1` produce the interband `(ε₁, ε₂)`; this module is everything
//! downstream of ε that a *reading* needs — the Drude intraband term a metal adds to its interband
//! ε, `(n, k)` from `ε = (n + ik)²`, the Fresnel reflectance at normal incidence, the inversion of
//! that reflectance back to `n` (two-valued, honestly: the branch is the caller's, chosen by
//! continuity with the computed index), and the rendered colour of a reflectance spectrum under
//! D65 through the CIE 1931 2° standard observer.
//!
//! The colour table below is the standard observer's colour-matching functions and the D65
//! relative powers at 380–780 nm in 10 nm steps, as redistributed by the colour-science
//! project's dataset (BSD-3-Clause; the tables themselves are CIE's). They are *measuring
//! instruments*, not material properties — the same status as the constants in `helicity-units` —
//! and they enter no Hamiltonian: the spectrum being rendered is computed, the rendering is not
//! fitted.

use helicity_dmath::{fmax, fmin, pow, sqrt, PI};

/// `(x̄, ȳ, z̄, D65)` at 380, 390, …, 780 nm.
const CIE_1931_D65: [(f64, f64, f64, f64); 41] = [
    (0.001368, 0.000039, 0.00645, 49.9755),
    (0.004243, 0.00012, 0.02005, 54.6482),
    (0.01431, 0.000396, 0.06785, 82.7549),
    (0.04351, 0.00121, 0.2074, 91.486),
    (0.13438, 0.004, 0.6456, 93.4318),
    (0.2839, 0.0116, 1.3856, 86.6823),
    (0.34828, 0.023, 1.74706, 104.865),
    (0.3362, 0.038, 1.77211, 117.008),
    (0.2908, 0.06, 1.6692, 117.812),
    (0.19536, 0.09098, 1.28764, 114.861),
    (0.09564, 0.13902, 0.81295, 115.923),
    (0.03201, 0.20802, 0.46518, 108.811),
    (0.0049, 0.323, 0.272, 109.354),
    (0.0093, 0.503, 0.1582, 107.802),
    (0.06327, 0.71, 0.07825, 104.79),
    (0.1655, 0.862, 0.04216, 107.689),
    (0.2904, 0.954, 0.0203, 104.405),
    (0.43345, 0.99495, 0.00875, 104.046),
    (0.5945, 0.995, 0.0039, 100.0),
    (0.7621, 0.952, 0.0021, 96.3342),
    (0.9163, 0.87, 0.00165, 95.788),
    (1.0263, 0.757, 0.0011, 88.6856),
    (1.0622, 0.631, 0.0008, 90.0062),
    (1.0026, 0.503, 0.00034, 89.5991),
    (0.85445, 0.381, 0.00019, 87.6987),
    (0.6424, 0.265, 0.00005, 83.2886),
    (0.4479, 0.175, 0.00002, 83.6992),
    (0.2835, 0.107, 0.0, 80.0268),
    (0.1649, 0.061, 0.0, 80.2146),
    (0.0874, 0.032, 0.0, 82.2778),
    (0.04677, 0.017, 0.0, 78.2842),
    (0.0227, 0.00821, 0.0, 69.7213),
    (0.011359, 0.004102, 0.0, 71.6091),
    (0.00579, 0.002091, 0.0, 74.349),
    (0.002899, 0.001047, 0.0, 61.604),
    (0.00144, 0.00052, 0.0, 69.8856),
    (0.00069, 0.000249, 0.0, 75.087),
    (0.000332, 0.00012, 0.0, 63.5927),
    (0.000166, 0.00006, 0.0, 46.4182),
    (0.000083, 0.00003, 0.0, 66.8054),
    (0.000042, 0.000015, 0.0, 63.3828),
];

/// `(n, k)` from `ε = ε₁ + iε₂ = (n + ik)²`: `n = √((|ε| + ε₁)/2)`, `k = √((|ε| − ε₁)/2)`.
pub fn index_from_eps(eps1: f64, eps2: f64) -> (f64, f64) {
    let magnitude = sqrt(eps1 * eps1 + eps2 * eps2);
    let n = sqrt(fmax(0.0, 0.5 * (magnitude + eps1)));
    let k = sqrt(fmax(0.0, 0.5 * (magnitude - eps1)));
    (n, k)
}

/// Fresnel reflectance at normal incidence from vacuum: `R = ((n−1)² + k²) / ((n+1)² + k²)`.
pub fn reflectance(n: f64, k: f64) -> f64 {
    ((n - 1.0) * (n - 1.0) + k * k) / ((n + 1.0) * (n + 1.0) + k * k)
}

/// The Drude (intraband) contribution to ε at angular frequency `omega` (hartree, `ω > 0`), from a
/// free-carrier density summarised by the plasma frequency `omega_p` and a momentum-relaxation rate
/// `gamma`, same units: `Δε₁ = −ω_p²/(ω²+γ²)`, `ε₂ = ω_p²γ/(ω(ω²+γ²))`. This is the metal's part of
/// ε — the part no interband sum over a filled sea can produce — and it is *added after* the
/// Kramers–Kronig transform of the interband ε₂, never fed through it: the conducting KK relation
/// carries the free-carrier pole separately, as exactly this term, so KK-transforming the Drude ε₂
/// as if it were interband would count its reactive part twice over a finite grid whose tail the
/// transform assumes away.
pub fn drude_eps_delta(omega: f64, omega_p: f64, gamma: f64) -> (f64, f64) {
    assert!(
        omega > 0.0,
        "the Drude terms are singular at zero frequency"
    );
    assert!(omega_p >= 0.0, "a plasma frequency is a magnitude");
    assert!(gamma >= 0.0, "a relaxation rate is nonnegative");
    let denom = omega * omega + gamma * gamma;
    (
        -(omega_p * omega_p) / denom,
        omega_p * omega_p * gamma / (omega * denom),
    )
}

/// The free-electron plasma frequency `ω_p = √(4πn)` (hartree) of a carrier density `n` per cubic
/// bohr — the value the Drude term takes when every counted carrier is free. Which carriers those
/// are is the caller's band-structure question (in gold, one 6s electron per atom, the 5d sea being
/// interband); this is only the reading of a density as a frequency.
pub fn omega_p_from_density(density: f64) -> f64 {
    assert!(density >= 0.0, "a density is nonnegative");
    sqrt(4.0 * PI * density)
}

/// An interband `(ε₁, ε₂)` with the Drude intraband term of [`drude_eps_delta`] added at `omega`:
/// the total dielectric function a metal reading starts from. `omega_p = 0` is the identity.
pub fn with_drude(eps1: f64, eps2: f64, omega: f64, omega_p: f64, gamma: f64) -> (f64, f64) {
    let (delta1, eps2_drude) = drude_eps_delta(omega, omega_p, gamma);
    (eps1 + delta1, eps2 + eps2_drude)
}

/// Both indices consistent with a reflectance `R` at given extinction `k`, ascending.
///
/// Fresnel inversion is two-valued: `R(n)` at fixed `k` falls to its minimum at `n = 1` and rises
/// on both sides, so `(R, k)` alone cannot choose between a metal's `n < 1` and a dielectric's
/// `n > 1`. The roots are `(1+R) ∓ √Δ)/(1−R)` with `Δ = (1+R)² − (1−R)²(1+k²)`; a pair `(R, k)`
/// with `Δ < 0` is produced by no index at all and returns NaNs rather than a plausible number.
/// The caller picks the branch by continuity with its computed index — that choice is part of the
/// reading, and the gate that exercises it says so.
pub fn indices_from_reflectance(r: f64, k: f64) -> [f64; 2] {
    let discriminant = (1.0 + r) * (1.0 + r) - (1.0 - r) * (1.0 - r) * (1.0 + k * k);
    // Positive form so a NaN discriminant or reflectance (every comparison false) takes the
    // refusal branch with the impossible pairs, as the doc promises.
    if discriminant >= 0.0 && r < 1.0 {
        let root = sqrt(discriminant);
        let lo = ((1.0 + r) - root) / (1.0 - r);
        let hi = ((1.0 + r) + root) / (1.0 - r);
        [lo, hi]
    } else {
        [f64::NAN, f64::NAN]
    }
}

/// Linear interpolation of a sampled spectrum at `wavelength` (clamped at the ends).
fn sample_at(wavelengths: &[f64], values: &[f64], wavelength: f64) -> f64 {
    if wavelength <= wavelengths[0] {
        return values[0];
    }
    let last = wavelengths.len() - 1;
    if wavelength >= wavelengths[last] {
        return values[last];
    }
    let mut index = 0;
    while index < last && wavelengths[index + 1] < wavelength {
        index += 1;
    }
    let span = wavelengths[index + 1] - wavelengths[index];
    let frac = (wavelength - wavelengths[index]) / span;
    values[index] * (1.0 - frac) + values[index + 1] * frac
}

/// The sRGB colour of a reflectance spectrum under D65 and the CIE 1931 2° observer, as
/// `[R, G, B]` in `[0, 1]` after the sRGB electro-optical transfer function.
///
/// The spectrum is interpolated linearly onto the table's 10 nm grid (380–780 nm); outside the
/// measured range the end values hold. Tristimulus values normalise so a perfect diffuser
/// (`R ≡ 1`) lands on the D65 white point, then the IEC 61966-2-1 XYZ→linear-sRGB matrix and the
/// sRGB piecewise transfer curve take it to display values. This is the *rendering* the M3 gate
/// names: a spectrum in, a pixel out, with the whole chain arithmetic.
pub fn cie_srgb(wavelengths_nm: &[f64], reflectance_spectrum: &[f64]) -> [f64; 3] {
    assert_eq!(
        wavelengths_nm.len(),
        reflectance_spectrum.len(),
        "the spectrum and its wavelengths disagree"
    );
    assert!(
        wavelengths_nm.len() >= 2,
        "a spectrum needs at least two samples"
    );
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;
    let mut sum_z = 0.0;
    let mut norm = 0.0;
    for (slot, &(xbar, ybar, zbar, power)) in CIE_1931_D65.iter().enumerate() {
        let wavelength = 380.0 + 10.0 * slot as f64;
        let r = sample_at(wavelengths_nm, reflectance_spectrum, wavelength);
        sum_x += r * power * xbar;
        sum_y += r * power * ybar;
        sum_z += r * power * zbar;
        norm += power * ybar;
    }
    let (x, y, z) = (sum_x / norm, sum_y / norm, sum_z / norm);
    // XYZ (Y = 1 for white) → linear sRGB, IEC 61966-2-1 matrix at D65.
    let linear = [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266_0 * x + 1.876_010_8 * y + 0.041_556_0 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ];
    let mut srgb = [0.0; 3];
    for (slot, value) in linear.iter().enumerate() {
        let c = fmin(fmax(*value, 0.0), 1.0);
        srgb[slot] = if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * pow(c, 1.0 / 2.4) - 0.055
        };
    }
    srgb
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;
    use helicity_dmath::{fabs, PI};

    /// `(n, k)` round-trips through ε, and known Fresnel values land: `n = 1.5, k = 0` gives
    /// the textbook `R = 0.04`; gold at the sodium line (`n ≈ 0.27`, `k ≈ 2.94` interpolated in
    /// Johnson & Christy's table, fixture `au-johnson-christy.txt`) reflects about nine tenths.
    #[test]
    fn index_and_reflectance_round_trips() {
        for &(n, k) in &[(1.5, 0.0), (2.417, 0.0), (0.27, 2.94), (3.0, 0.5)] {
            let (got_n, got_k) = index_from_eps(n * n - k * k, 2.0 * n * k);
            assert!(fabs(got_n - n) < 1e-12, "n: {got_n} against {n}");
            assert!(fabs(got_k - k) < 1e-12, "k: {got_k} against {k}");
        }
        assert!(fabs(reflectance(1.5, 0.0) - 0.04) < 1e-15);
        let gold = reflectance(0.274, 2.944);
        assert!(gold > 0.88 && gold < 0.91, "gold R(589) = {gold}");
    }

    /// The measured gold table itself, read back: the fixture's interpolation at 589 nm lands on
    /// `n ≈ 0.27`, `k ≈ 2.94`, `R ≈ 0.89`, and its visible reflectance spectrum renders through
    /// this module's colour chain as warm yellow — red clipped, blue held down — the shape the M3
    /// gate will grade our computed spectrum against. (An earlier note in this tree quoted
    /// `n ≈ 0.47`, `k ≈ 2.4` at the sodium line; that pair is this table's ~550 nm neighbourhood.)
    #[test]
    fn johnson_and_christy_gold_reads_589_and_renders_warm() {
        let text = include_str!("../tests/fixtures/au-johnson-christy.txt");
        let mut rows: Vec<(f64, f64, f64)> = Vec::new();
        for line in text.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let mut fields = line.split_whitespace();
            let um: f64 = fields.next().expect("wavelength").parse().expect("numeric");
            let n: f64 = fields.next().expect("n").parse().expect("numeric");
            let k: f64 = fields.next().expect("k").parse().expect("numeric");
            rows.push((um, n, k));
        }
        assert!(
            rows.len() >= 40,
            "the table shortens to {} rows",
            rows.len()
        );
        let at = |um: f64| {
            for pair in rows.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if um >= a.0 && um <= b.0 {
                    let frac = (um - a.0) / (b.0 - a.0);
                    return (
                        a.1 * (1.0 - frac) + b.1 * frac,
                        a.2 * (1.0 - frac) + b.2 * frac,
                    );
                }
            }
            (rows[0].1, rows[0].2)
        };
        let (n589, k589) = at(0.589);
        let r589 = reflectance(n589, k589);
        assert!(
            n589 > 0.26
                && n589 < 0.29
                && k589 > 2.90
                && k589 < 2.99
                && r589 > 0.885
                && r589 < 0.905,
            "J&C at 589 nm reads n = {n589}, k = {k589}, R = {r589}"
        );
        let wavelengths: Vec<f64> = (0..=40).map(|i| 380.0 + 10.0 * i as f64).collect();
        let spectrum: Vec<f64> = wavelengths
            .iter()
            .map(|&nm| {
                let (n, k) = at(nm / 1000.0);
                reflectance(n, k)
            })
            .collect();
        let rgb = cie_srgb(&wavelengths, &spectrum);
        assert!(
            rgb[0] > 0.99 && rgb[1] > 0.84 && rgb[1] < 0.90 && rgb[2] > 0.61 && rgb[2] < 0.67,
            "J&C gold renders {rgb:?}, expected warm (1.00, 0.87, 0.64)"
        );
    }

    /// Fresnel inversion returns both branches; each of the two regimes picks its own root, and
    /// an impossible `(R, k)` pair is refused with NaNs, not dressed up.
    #[test]
    fn reflectance_inversion_has_two_honest_branches() {
        let dielectric = indices_from_reflectance(reflectance(2.4, 0.0), 0.0);
        assert!(
            fabs(dielectric[1] - 2.4) < 1e-12,
            "dielectric branch: {dielectric:?}"
        );
        let metal = indices_from_reflectance(reflectance(0.47, 2.4), 2.4);
        assert!(fabs(metal[0] - 0.47) < 1e-12, "metal branch: {metal:?}");
        assert!(
            metal[1] > 10.0,
            "the spurious twin is also reported: {metal:?}"
        );
        let impossible = indices_from_reflectance(0.01, 3.0);
        assert!(
            impossible.iter().all(|v| v.is_nan()),
            "refused: {impossible:?}"
        );
    }

    /// The Drude instrument against its own identities, computed by routes that do not share the
    /// implementation's arithmetic: the conductivity route (`ε − 1 = iσ/ω` with
    /// `σ = ω_p²/(γ − iω)` in atomic units) must reproduce both deltas; the f-sum rule
    /// `(2/π)∫₀^∞ ω ε₂ dω = ω_p²` must hold on a trapezoid sum with its analytic tail; and the
    /// high-frequency asymptote `ω²(1 − ε₁) → ω_p²` must close. A pure-Drude reading with published
    /// gold-fit parameters (ω_p = 9.03 eV, ℏγ = 0.053 eV, Rakic et al. against Johnson & Christy)
    /// then overshoots J&C's sodium-line k ≈ 2.4 exactly as an unscreened Drude term should — the
    /// interband background is a separate, additive input, not this term's business.
    #[test]
    fn drude_term_obeys_its_sum_rule_and_asymptotes() {
        let (omega_p, gamma) = (0.331_8, 0.001_95); // 9.03 eV, 0.053 eV in hartree
        for &omega in &[0.077_35, 0.2, 1.0, 7.5] {
            // Conductivity route, independent algebra: eps - 1 = i * wp^2 / (omega (gamma - i omega)).
            let denom = gamma * gamma + omega * omega;
            let from_sigma = (
                -omega_p * omega_p / denom,
                omega_p * omega_p * gamma / (omega * denom),
            );
            let got = drude_eps_delta(omega, omega_p, gamma);
            assert!(
                fabs(got.0 - from_sigma.0) < 1e-15 && fabs(got.1 - from_sigma.1) < 1e-15,
                "omega {omega}: deltas {got:?} against sigma route {from_sigma:?}"
            );
            assert!(got.1 > 0.0, "a passive Drude term absorbs: {got:?}");
        }
        // f-sum by trapezoid on [0, W] plus the analytic tail ∫_W^∞ ωp²γ/(ω²+γ²) dω ≈ ωp²γ/W
        // (the exact tail is ωp²(π/2 − atan(W/γ)); the difference at W = 400γ is ~γ²/W²).
        let top = 400.0 * gamma;
        let steps = 200_000usize;
        let h = top / steps as f64;
        let mut sum = 0.0;
        for i in 0..=steps {
            let w = i as f64 * h;
            let integrand = if w == 0.0 {
                omega_p * omega_p / gamma
            } else {
                w * drude_eps_delta(w, omega_p, gamma).1
            };
            let weight = if i == 0 || i == steps { 0.5 } else { 1.0 };
            sum += weight * integrand;
        }
        let total = sum * h + omega_p * omega_p * gamma / top;
        let f_sum = 2.0 * total / PI;
        assert!(
            fabs(f_sum - omega_p * omega_p) < 1e-3 * omega_p * omega_p,
            "f-sum {f_sum} against omega_p^2 {}",
            omega_p * omega_p
        );
        // High-frequency asymptote.
        let far = drude_eps_delta(300.0 * omega_p, omega_p, gamma).0;
        let asymptote = -(300.0 * omega_p) * (300.0 * omega_p) * far;
        assert!(
            fabs(asymptote - omega_p * omega_p) < 1e-4 * omega_p * omega_p,
            "omega^2(1-eps1) = {asymptote} against {}",
            omega_p * omega_p
        );
        // Identity at zero plasma frequency; unscreened gold-shaped reading at 589 nm.
        assert_eq!(with_drude(2.5, 0.25, 0.1, 0.0, gamma), (2.5, 0.25));
        let omega_589 = 0.077_35;
        let (e1, e2) = with_drude(1.0, 0.0, omega_589, omega_p, gamma);
        let (n, k) = index_from_eps(e1, e2);
        assert!(
            n < 0.2 && k > 4.0 && k < 4.3,
            "pure Drude at 589 nm reads n = {n}, k = {k}: unscreened (J&C measure 0.27, 2.94)"
        );
    }

    /// The rendering chain: a perfect diffuser is white, a perfect absorber black, and a
    /// spectrum that swallows the blue and passes the rest renders warm — the shape of every
    /// yellow the gate will ever grade, before any material is attached to it.
    #[test]
    fn the_swatch_renders_white_black_and_warm() {
        let wavelengths: Vec<f64> = (0..=40).map(|i| 380.0 + 10.0 * i as f64).collect();
        let white = cie_srgb(&wavelengths, &vec![1.0; 41]);
        for channel in white {
            assert!(
                fabs(channel - 1.0) < 2e-3,
                "white diffuser renders {white:?}"
            );
        }
        let black = cie_srgb(&wavelengths, &vec![0.0; 41]);
        assert!(
            black.iter().all(|c| fabs(*c) < 1e-12),
            "absorber renders {black:?}"
        );
        let warm_spectrum: Vec<f64> = wavelengths
            .iter()
            .map(|w| if *w < 500.0 { 0.45 } else { 0.95 })
            .collect();
        let warm = cie_srgb(&wavelengths, &warm_spectrum);
        assert!(
            warm[2] < warm[0] && warm[2] < warm[1] && warm[0] > 0.9,
            "blue-swallowed spectrum renders {warm:?}, not warm"
        );
        let _ = PI;
    }
}
