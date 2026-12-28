//! The tests of [`super`], one module per rung of the periodic ladder.
//!
//! They used to sit between the functions they test, which made `periodic.rs` mostly tests. Each module keeps
//! the name it had there, so a rung can still be found by name (the first, plain `tests`, is `ewald_tests`).

use super::*;

mod angular_attraction_tests;
mod angular_eri_tests;
mod angular_ewald_tests;
mod au_h_scf_tests;
mod bloch_eri_tests;
mod dielectric_tests;
mod ecp_tests;
mod eri_tests;
mod ewald_eri_tests;
mod ewald_tests;
mod lattice_general_tests;
mod lattice_tests;
mod matrix_tests;
mod mesh_band_tests;
mod mesh_geometry_tests;
mod mesh_ladder_tests;
mod mesh_refinement_tests;
mod mesh_scf_tests;
mod moment_tests;
mod periodic_fock_tests;
mod periodic_scf_tests;
mod screen_tests;
mod smearing_tests;

/// Helium in a box: one `s` shell, so the cell is the smallest that has a charge and an energy at all.
fn cell() -> ([Function; 1], [Site; 1]) {
    (
        [Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0])],
        sites(),
    )
}

/// The nucleus of [`cell`], for the rungs that bring their own basis.
fn sites() -> [Site; 1] {
    [Site {
        at: [0.0; 3],
        charge: 2.0,
        ecp: None,
    }]
}
