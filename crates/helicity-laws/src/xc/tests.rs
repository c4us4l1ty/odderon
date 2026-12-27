use super::*;
use helicity_dmath::fabs;
use helicity_units::constants::ALPHA_INV;

const POINTS: [Point<f64>; 4] = [
    Point {
        up: 0.3,
        down: 0.2,
        uu: 0.05,
        ud: 0.01,
        dd: 0.02,
    },
    Point {
        up: 5.0,
        down: 5.0,
        uu: 40.0,
        ud: 40.0,
        dd: 40.0,
    },
    Point {
        up: 1e-3,
        down: 2e-4,
        uu: 1e-6,
        ud: 2e-7,
        dd: 3e-7,
    },
    Point {
        up: 40.0,
        down: 0.01,
        uu: 900.0,
        ud: 0.3,
        dd: 1e-3,
    },
];

fn shifted(p: Point<f64>, k: usize, h: f64) -> Point<f64> {
    let mut v = [p.up, p.down, p.uu, p.ud, p.dd];
    v[k] += h;
    Point {
        up: v[0],
        down: v[1],
        uu: v[2],
        ud: v[3],
        dd: v[4],
    }
}

#[test]
fn dual_derivatives_agree_with_central_differences() {
    for functional in [Functional::Lsda, Functional::Pbe] {
        for p in POINTS {
            let (_, gradient) = potential(functional, 1.0, ALPHA_INV.value(), p);
            let values = [p.up, p.down, p.uu, p.ud, p.dd];
            for k in 0..5 {
                if !functional.uses_gradient() && k > 1 {
                    assert_eq!(gradient[k], 0.0);
                    continue;
                }
                // Small enough for the truncation error, large enough for the round-off of a total near 10².
                let h = 1e-4 * values[k];
                let numeric = (energy(functional, 1.0, ALPHA_INV.value(), shifted(p, k, h))
                    - energy(functional, 1.0, ALPHA_INV.value(), shifted(p, k, -h)))
                    / (2.0 * h);
                assert!(
                    fabs(numeric - gradient[k]) <= 1e-6 * fabs(gradient[k]) + 1e-10,
                    "{functional:?} d{k} at {p:?}: {} against {numeric}",
                    gradient[k]
                );
            }
        }
    }
}

#[test]
fn a_uniform_gas_recovers_the_published_local_values() {
    // r_s = 1, unpolarised.
    let n = 3.0 / (4.0 * PI);
    let p = Point {
        up: n / 2.0,
        down: n / 2.0,
        uu: 0.0,
        ud: 0.0,
        dd: 0.0,
    };
    let exchange = -0.75 * cube_root(3.0 / PI) * exp(ln(n) * (4.0 / 3.0));
    for functional in [Functional::Lsda, Functional::Pbe] {
        let correlation = (energy(functional, 1.0, ALPHA_INV.value(), p) - exchange) / n;
        // Ceperley–Alder data as fitted by VWN and PW92: about −0.060 hartree per electron.
        assert!(
            fabs(correlation + 0.0598) < 5e-4,
            "{functional:?}: {correlation}"
        );
    }
    // The gradient-free limit of PBE exchange is Slater exchange exactly.
    assert!(
        fabs(
            energy(Functional::Pbe, 1.0, ALPHA_INV.value(), p)
                - energy(Functional::Pbe, 0.0, ALPHA_INV.value(), p)
                - exchange
        ) < 1e-14
    );
}

#[test]
fn the_relativistic_factor_is_continuous_across_its_series_switch() {
    let at = |beta: f64| {
        let c = ALPHA_INV.value();
        let n = (beta * c) * (beta * c) * (beta * c) / (3.0 * PI * PI);
        macdonald_vosko(n, c)
    };
    assert!(fabs(at(1e-6) - 1.0) < 1e-10);
    assert!(fabs(at(0.049_999) - at(0.050_001)) < 1e-6);
    // Against the closed form, well away from the cancellation.
    let beta = 1.5;
    let mu = sqrt(1.0 + beta * beta);
    let ratio = (beta * mu - ln(beta + mu)) / (beta * beta);
    assert!(fabs(at(beta) - (1.0 - 1.5 * ratio * ratio)) < 1e-12);
}

#[test]
fn nested_duals_give_second_derivatives() {
    let x: Dual<Dual<f64, 1>, 1> = Dual::variable(Dual::variable(0.7, 0), 0);
    let y = (x * x).exponential();
    // d/dx e^{x²} = 2x e^{x²}; d²/dx² = (2 + 4x²) e^{x²}.
    let e = exp(0.49);
    assert!(fabs(y.d[0].v - 1.4 * e) < 1e-12);
    assert!(fabs(y.d[0].d[0] - (2.0 + 4.0 * 0.49) * e) < 1e-12);
}

#[test]
fn lb94_correction_vanishes_without_gradient_or_density() {
    // No gradient, no correction (the 1/x term dominates); an empty channel with no gradient either —
    // continuing −1/r there would put a spurious well at the nucleus.
    assert_eq!(lb94_correction(0.5, 0.0, 1.0), 0.0);
    assert_eq!(lb94_correction(0.0, 0.0, 1.0), 0.0);
}

#[test]
fn lb94_correction_continues_as_minus_inverse_r_when_density_underflows() {
    assert_eq!(lb94_correction(0.0, 1e-300, 2.0), -0.5);
    assert_eq!(lb94_correction(-1.0, 1e-300, 4.0), -0.25);
}

#[test]
fn lb94_correction_is_attractive_at_valence_densities() {
    let got = lb94_correction(0.01, -0.05, 3.0);
    assert!(got < 0.0 && fabs(got) < 1.0, "valence correction {got}");
}

#[test]
fn lb94_correction_recovers_the_minus_inverse_r_tail() {
    // Exponential tail ρ ∝ e^{−2κr}: g = |∇ρ|/ρ = 2κ and x → ∞, so Δv → −1/r (the LB94 design
    // point). At κ = 0.5, r = 400 the exact ratio Δv/(−1/r) = 1/(1 + 3 ln(4κ)/(2κr)) ≈ 0.995.
    let kappa = 0.5;
    let r = 400.0;
    let rho = exp(-2.0 * kappa * r);
    let got = lb94_correction(rho, -2.0 * kappa * rho, r);
    let want = -1.0 / r;
    assert!(
        fabs(got - want) <= 0.01 * fabs(want),
        "tail correction {got} vs -1/r {want}"
    );
}
