use super::*;

// Wide enough for the hydrogen n = 6 states.
fn grid() -> Grid {
    Grid::new(1e-7, 250.0, 0.008)
}

fn coulomb(grid: &Grid, z: f64) -> Vec<f64> {
    grid.r.iter().map(|r| -z / r).collect()
}

#[test]
fn hydrogenic_schrodinger_levels_are_exact() {
    let grid = grid();
    for z in [1.0, 26.0, 92.0] {
        let v = coulomb(&grid, z);
        for (n, l) in [(1, 0), (2, 0), (2, 1), (3, 2), (4, 3), (5, 0), (6, 1)] {
            let orbital = solve(
                &grid,
                &v,
                z,
                Equation::Schrodinger { l },
                (n - l - 1) as usize,
                None,
            )
            .unwrap();
            let want = -z * z / (2.0 * (n * n) as f64);
            assert!(
                fabs(orbital.energy - want) < 1e-9 * fabs(want),
                "Z={z} {n},{l}: {} against {want}",
                orbital.energy
            );
        }
    }
}

/// Sommerfeld's formula, rest energy removed.
fn sommerfeld(z: f64, n: i32, kappa: i32, c: f64) -> f64 {
    let za = z / c;
    let k = kappa.unsigned_abs() as f64;
    let gamma = sqrt(k * k - za * za);
    let d = za / (n as f64 - k + gamma);
    c * c * (1.0 / sqrt(1.0 + d * d) - 1.0)
}

#[test]
fn hydrogenic_dirac_levels_are_exact() {
    let grid = grid();
    let c = 137.035_999_084;
    for z in [1.0, 26.0, 92.0, 118.0] {
        let v = coulomb(&grid, z);
        for (n, kappa) in [(1, -1), (2, -1), (2, 1), (2, -2), (3, 2), (4, -4), (6, 1)] {
            let equation = Equation::Dirac { kappa, c };
            let nodes = (n - equation.l() as i32 - 1) as usize;
            let orbital = solve(&grid, &v, z, equation, nodes, None).unwrap();
            let want = sommerfeld(z, n, kappa, c);
            assert!(
                fabs(orbital.energy - want) < 2e-8 * fabs(want),
                "Z={z} {n},{kappa}: {} against {want}",
                orbital.energy
            );
            let density: Vec<f64> = (0..grid.len())
                .map(|i| orbital.p[i] * orbital.p[i] + orbital.q[i] * orbital.q[i])
                .collect();
            assert!(fabs(grid.integrate(&density) - 1.0) < 1e-8);
        }
    }
}

#[test]
fn a_potential_without_the_state_says_so() {
    let grid = grid();
    // A short-range well too shallow to bind anything.
    let v: Vec<f64> = grid.r.iter().map(|r| -0.01 * exp(-r)).collect();
    let found = solve(&grid, &v, 1.0, Equation::Schrodinger { l: 0 }, 0, None);
    assert_eq!(found.map(|o| o.energy), Err(RadialError::Unbound));
}
