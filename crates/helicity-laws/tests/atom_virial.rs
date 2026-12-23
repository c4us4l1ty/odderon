//! The virial identity on solved atoms: self-consistency makes `2T_s − ∫ n r·∇v_s` vanish, up to the
//! part of LDA correlation that is not homogeneous under coordinate scaling (exchange and the Hartree
//! term are degree-−1 and cancel exactly).

use helicity_laws::atom::kohn_sham::{self, Method, Relativity, Shell};
use helicity_laws::xc::Functional;

fn method() -> Method {
    Method {
        functional: Functional::Lsda,
        relativity: Relativity::None,
        spin_polarised: false,
    }
}

/// `|2T_s + ∫ n r·∇v_s| / 2T_s` for one self-consistent atom.
fn virial_defect(z: u32, shells: &[(u32, u32, f64)]) -> f64 {
    let shells: Vec<Shell> = shells
        .iter()
        .map(|&(n, l, electrons)| Shell { n, l, electrons })
        .collect();
    let grid = kohn_sham::mesh(z);
    let solution = kohn_sham::solve(z, &shells, method(), &grid, None)
        .unwrap_or_else(|e| panic!("Z={z}: {e:?}"));
    let band: f64 = solution
        .levels
        .iter()
        .map(|level| level.energy * level.electrons)
        .sum();
    let n = grid.len();
    // The one-electron potential; the unpolarised field carries no splitting.
    let v: Vec<f64> = (0..n)
        .map(|i| solution.field.screening[i] - z as f64 / grid.r[i])
        .collect();
    // `u = 4πr²n`, so `integrate(u · f)` is `∫ n f d³r` on the logarithmic mesh.
    let u: Vec<f64> = (0..n)
        .map(|i| {
            let r = grid.r[i];
            4.0 * std::f64::consts::PI * r * r * solution.density[i]
        })
        .collect();
    let potential = grid.integrate(&u.iter().zip(&v).map(|(u, v)| u * v).collect::<Vec<f64>>());
    let kinetic = band - potential;
    // `r d/dr` is a central difference in the index: the mesh is uniform in `ln r`.
    let h = (grid.r[n - 1].ln() - grid.r[0].ln()) / (n - 1) as f64;
    let radial: Vec<f64> = (0..n)
        .map(|i| {
            if i == 0 || i + 1 == n {
                0.0
            } else {
                (v[i + 1] - v[i - 1]) / (2.0 * h)
            }
        })
        .collect();
    let virial = grid.integrate(
        &u.iter()
            .zip(&radial)
            .map(|(u, g)| u * g)
            .collect::<Vec<f64>>(),
    );
    println!(
        "Z={z:3}: T_s = {kinetic:.9}  2T_s = {:.9}  ∫n r∇v = {virial:.9}",
        2.0 * kinetic
    );
    (2.0 * kinetic - virial).abs() / (2.0 * kinetic)
}

/// One case: a nuclear charge and the configuration to solve it in.
type Case = (u32, &'static [(u32, u32, f64)]);

#[test]
fn the_virial_identity_holds_on_the_closed_shells() {
    let cases: [Case; 7] = [
        (1, &[(1, 0, 1.0)]),
        (2, &[(1, 0, 2.0)]),
        (10, &[(1, 0, 2.0), (2, 0, 2.0), (2, 1, 6.0)]),
        (
            18,
            &[
                (1, 0, 2.0),
                (2, 0, 2.0),
                (2, 1, 6.0),
                (3, 0, 2.0),
                (3, 1, 6.0),
            ],
        ),
        (
            36,
            &[
                (1, 0, 2.0),
                (2, 0, 2.0),
                (2, 1, 6.0),
                (3, 0, 2.0),
                (3, 1, 6.0),
                (3, 2, 10.0),
                (4, 0, 2.0),
                (4, 1, 6.0),
            ],
        ),
        (
            54,
            &[
                (1, 0, 2.0),
                (2, 0, 2.0),
                (2, 1, 6.0),
                (3, 0, 2.0),
                (3, 1, 6.0),
                (3, 2, 10.0),
                (4, 0, 2.0),
                (4, 1, 6.0),
                (4, 2, 10.0),
                (5, 0, 2.0),
                (5, 1, 6.0),
            ],
        ),
        // An open d shell: the identity is a property of any self-consistent solution, not only of
        // closed ones. Iron's configuration is the spectroscopic 3d6 4s2.
        (
            26,
            &[
                (1, 0, 2.0),
                (2, 0, 2.0),
                (2, 1, 6.0),
                (3, 0, 2.0),
                (3, 1, 6.0),
                (3, 2, 6.0),
                (4, 0, 2.0),
            ],
        ),
    ];
    let mut worst: f64 = 0.0;
    for (z, shells) in cases {
        let defect = virial_defect(z, shells);
        println!("      defect = {defect:.3e}");
        worst = worst.max(defect);
    }
    println!("worst defect = {worst:.3e}");
    // Measured worst case is 1.5e-5 (hydrogen); the floor is the finite difference on `r∇v` and the
    // non-homogeneous correlation term. A self-consistency failure shows up an order of magnitude
    // larger, a broken identity much larger still.
    assert!(worst < 1e-4, "worst defect {worst:.3e}");
}
