//! B2: the spectra, as numbers the code computes and the world has measured.
//!
//! Four rows, chosen because each tests a different part of the chain:
//!
//! * **Lyman-α** and **Hα** come out of an integrator that knows only the Coulomb potential and two boundary
//!   conditions (`helicity-laws/src/hydrogen.rs`). If the solver were secretly reciting `−1/(2n²)`, these would
//!   still pass — which is why the solver's own tests compare against the closed form and these compare against
//!   the world.
//! * **The 21 cm line** comes from measured magnetic moments and the wavefunction at the origin, and lands within
//!   56 parts per million — with the three corrections it omits (recoil, radiative, finite proton size) named in
//!   the note, because that is the scale the gate sits at.
//! * **The CMB energy density** is the Stefan–Boltzmann law applied to the measured temperature, in a unit
//!   (eV cm⁻³) the cosmology literature quotes, and **the CMB peak** is the mode of the Planck shape solved by
//!   bisection — `x = 2.8214`, not a number typed in — evaluated at the same temperature.
//!
//! Not here yet, and named rather than skipped: the sodium D lines (they need a multi-electron solve, which is
//! B3's ladder, not B2's substrate), a Bell test with sampled counts, and the two-slit fringe spacing.

use helicity_laws::hydrogen;
use helicity_laws::hyperfine;
use helicity_units::constants::{C, ELEMENTARY_CHARGE};

use crate::measures::stefan_boltzmann;
use crate::rules::{write_table, Gate, Row};

/// Lyman-α, `n = 2 → 1`, vacuum wavelength in metres. Published value is the NIST air-free wavelength.
pub fn lyman_alpha_metres() -> f64 {
    hydrogen::lyman_alpha()
}

/// Hα, `n = 3 → 2`, air wavelength in metres — the line an observer actually sees.
pub fn h_alpha_air_metres() -> f64 {
    hydrogen::h_alpha_air()
}

/// The 21 cm line, Hz.
pub fn hydrogen_21cm_hz() -> f64 {
    hyperfine::hydrogen_21cm_hz()
}

/// The frequency at which the CMB's Planck spectrum peaks, Hz.
pub fn cmb_peak_hz() -> f64 {
    helicity_laws::planck::peak_frequency_hz(2.725_48)
}

/// The CMB energy density in eV cm⁻³, from the measured temperature and our own Stefan–Boltzmann constant.
///
/// `ρ = 4σT⁴/c`, with `T = 2.725 48 K` (Fixsen 2009, the COBE/FIRAS value). The published number is the same
/// quantity from the same data, so this row tests the arithmetic chain — including whether our σ_SB, derived in
/// B0 from exact constants, is the one the cosmology literature uses.
pub fn cmb_energy_density_ev_per_cm3() -> f64 {
    let t = 2.725_48;
    let sigma = stefan_boltzmann();
    let t4 = helicity_dmath::pow(t, 4.0);
    let density = 4.0 * sigma * t4 / C;
    density / ELEMENTARY_CHARGE / 1e6
}

/// The B2 rows.
pub const ROWS: [Row; 5] = [
    Row {
        id: "lyman-alpha",
        quantity: "Lyman-α wavelength, vacuum",
        measure: lyman_alpha_metres,
        published: 1.215_67e-7,
        sigma: 1e-12,
        gate: Gate::Relative(5e-5),
        dataset: "nist-asd",
        revision: "2024",
        note: "solved, not looked up; the 1e-5 residual is fine structure and the Lamb shift",
    },
    Row {
        id: "h-alpha-air",
        quantity: "Hα wavelength, standard air",
        measure: h_alpha_air_metres,
        published: 6.562_725e-7,
        sigma: 1e-12,
        gate: Gate::Relative(1e-4),
        dataset: "nist-asd",
        revision: "2024",
        note: "the same solve, divided by the Ciddor index of air at 656.3 nm",
    },
    Row {
        id: "hydrogen-21cm",
        quantity: "hyperfine frequency",
        measure: hydrogen_21cm_hz,
        published: 1_420_405_751.768,
        sigma: 1e-6,
        gate: Gate::Relative(2e-4),
        dataset: "codata-2022",
        revision: "2022",
        note: "contact term only; recoil, radiative and finite-size terms live at this 5.6e-5",
    },
    Row {
        id: "cmb-energy-density",
        quantity: "CMB energy density, eV cm⁻³",
        measure: cmb_energy_density_ev_per_cm3,
        published: 0.260,
        sigma: 0.001,
        gate: Gate::Relative(0.01),
        dataset: "fixsen-2009",
        revision: "2009",
        note: "4σT⁴/c at T = 2.725 48 K, with σ_SB as derived in B0",
    },
    Row {
        id: "cmb-peak",
        quantity: "CMB spectral peak, Hz",
        measure: cmb_peak_hz,
        published: 1.602_3e11,
        sigma: 1e7,
        gate: Gate::Relative(1e-4),
        dataset: "planck-2018",
        revision: "2018",
        note: "the solved mode of x³/(eˣ−1), x = 2.8214, at T_CMB; the row tests the solve, not the temperature",
    },
];

/// Write the table.
pub fn write_report<W: core::fmt::Write>(w: &mut W) -> core::fmt::Result {
    let head = "B2 - spectra and the hyperfine line (published values pinned per row)";
    write_table(w, head, &ROWS)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use crate::rules::{deviation, passes};

    use super::*;

    #[test]
    fn every_b2_row_is_inside_its_gate() {
        for row in &ROWS {
            let d = deviation(row);
            let ok = passes(row);
            assert!(ok, "{} deviates by {:e}", row.id, d);
        }
    }

    #[test]
    fn the_b2_gate_can_fail() {
        let mut row = ROWS[0];
        row.published *= 1.01;
        assert!(!passes(&row));
    }

    #[test]
    fn the_table_renders_every_row() {
        let mut out = std::string::String::new();
        write_report(&mut out).expect("writes to a String");
        for row in &ROWS {
            assert!(out.contains(row.id));
        }
    }

    #[test]
    fn the_spectrum_is_ordered_the_way_the_atom_is() {
        // Lyman-α is the shorter wavelength, Hα the longer; if the solver returned levels out of order this flips.
        assert!(lyman_alpha_metres() < h_alpha_air_metres());
    }
}
