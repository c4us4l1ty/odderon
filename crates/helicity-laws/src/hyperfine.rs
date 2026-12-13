//! The 21 cm line, from the Fermi contact interaction.
//!
//! A hydrogen atom's ground state splits because the electron and the proton are both magnetic moments and they
//! sit on top of each other. The interaction is the contact term
//!
//! ```text
//! ΔE = (8/3) μ₀ |μ_e| |μ_p| |ψ(0)|²
//! ```
//!
//! and every ingredient is a measured constant: `μ₀` from the fine-structure constant, `μ_e` including the
//! electron's anomalous moment, `μ_p` from the proton's g-factor, and `|ψ(0)|² = 1/(πa_μ³)` with the
//! **reduced-mass** Bohr radius.
//!
//! It lands 56 parts per million *above* the measured 1420.405 751 768 MHz — 80 kHz. That residual is not a
//! fitting parameter: it is the electron's recoil in the atom, the radiative corrections to the contact
//! interaction, and the proton's finite size, which is exactly the scale at which those three live. The row gates
//! at 2 × 10⁻⁴, tight enough that losing the anomalous moment (1.65 MHz) or the reduced mass (2.3 MHz) fails it.

use core::f64::consts::PI;

use helicity_units::constants::{ALPHA_INV, C, H, H_BAR, MU_0, MU_B, MU_E, MU_P, M_E, M_P};

/// The reduced mass of the electron–proton system, kg.
pub fn reduced_mass() -> f64 {
    let me = M_E.value();
    let mp = M_P.value();
    me * mp / (me + mp)
}

/// The squared magnitude of the ground-state wavefunction at the origin, m⁻³.
///
/// `1/(πa_μ³)`, with the reduced-mass Bohr radius — the nucleus moves, so the electron's orbit is slightly
/// larger, and `|ψ(0)|²` slightly smaller.
pub fn psi_squared_at_origin() -> f64 {
    let alpha = 1.0 / ALPHA_INV.value();
    let mu = reduced_mass();
    let a = H_BAR / (mu * C * alpha);
    1.0 / (PI * a * a * a)
}

/// The same quantity for an infinitely heavy nucleus, m⁻³. Kept because the difference is the size of the
/// physics this line is sensitive to, and a test compares them.
pub fn psi_squared_infinite_nucleus() -> f64 {
    let alpha = 1.0 / ALPHA_INV.value();
    let a = H_BAR / (M_E.value() * C * alpha);
    1.0 / (PI * a * a * a)
}

/// The 21 cm hyperfine frequency, Hz.
pub fn hydrogen_21cm_hz() -> f64 {
    let contact = 8.0 / 3.0;
    let coupling = MU_0.value() * MU_E.value() * MU_P.value();
    let de = contact * coupling * psi_squared_at_origin();
    de / H
}

/// The measured frequency, Hz: the hydrogen maser line, CODATA-adjacent and quoted to twelve digits.
pub const PUBLISHED_HZ: f64 = 1_420_405_751.768;

/// The Bohr magneton, re-exported so a caller can see the size of the moment without importing the kit.
pub fn bohr_magneton() -> f64 {
    MU_B.value()
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use helicity_dmath::fabs;

    #[test]
    fn the_21cm_line_lands_within_a_hundredth_of_a_per_cent() {
        let hz = hydrogen_21cm_hz();
        let rel = fabs(hz - PUBLISHED_HZ) / PUBLISHED_HZ;
        // 5.6e-5. The gap is recoil, radiative corrections and the proton's finite size, all named above.
        assert!(rel < 1.2e-4, "got {} Hz, rel {:e}", hz, rel);
    }

    #[test]
    fn losing_the_anomalous_moment_would_fail_the_row() {
        // μ_B instead of μ_e costs 0.116 per cent: 1.65 MHz, twenty times the gate. The gate is not decoration.
        let without_anomaly = MU_B.value() / MU_E.value();
        let rel = (1.0 - without_anomaly) * hydrogen_21cm_hz() / PUBLISHED_HZ;
        assert!(rel > 2e-4);
    }

    #[test]
    fn the_reduced_mass_matters_at_the_level_of_the_gap() {
        // Moving the nucleus costs 0.16 per cent in |ψ(0)|² — thirty times the 56 ppm residual, so getting it
        // right is not optional and getting it wrong would hide the corrections behind a bad input.
        let with_mu = psi_squared_at_origin();
        let infinite = psi_squared_infinite_nucleus();
        let rel = (with_mu - infinite) / infinite;
        assert!(rel < -1.5e-3);
        assert!(rel > -1.7e-3);
    }

    #[test]
    fn the_moment_is_the_bohr_magneton_to_a_tenth_of_a_per_cent() {
        // |μ_e| = 1.00116 μ_B: the anomalous moment, which is 1.6 MHz of the 1420 and therefore not a detail.
        let ratio = MU_E.value() / bohr_magneton();
        assert!(ratio > 1.001_1);
        assert!(ratio < 1.001_2);
    }
}
