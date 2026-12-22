use super::*;

/// The geometry every row shares: four centres, no symmetry, and pair exponents that favour neither sum.
const GEOMETRY: [([f64; 3], f64); 4] = [
    ([0.1, -0.2, 0.3], 0.9),
    ([0.8, 0.35, -0.15], 1.1),
    ([-0.3, 0.7, 0.5], 0.75),
    ([1.2, -0.4, 0.9], 0.55),
];
const ALPHA: f64 = 0.8;

/// A primitive on the geometry's `index`th centre, `s` unless a `(angular, component)` is given.
fn shell(index: usize, component: Component) -> Primitive {
    let (centre, alpha) = GEOMETRY[index];
    match component {
        None => Primitive::s(centre, alpha),
        Some((angular, which)) => Primitive::component(centre, alpha, angular, which),
    }
}

/// One angular component: `None` for `s`, `(angular, component)` otherwise, in [`Primitive::component`]'s order.
type Component = Option<(u8, usize)>;

/// One row of the table: the component on the first pair's `a` (index 0) and on the second pair's `d` (index 3),
/// and the screen's contribution `eri − screened_eri` as the independent route measured it.
///
/// **These numbers caught a bug, and it was not in this file.** The route they came from shares this file's
/// arithmetic with nothing — but it did share the normalisation of a `d` primitive with the second route used to
/// check it, and that transcription read `(2n−1)!!` as "the odd numbers up to `n`", which gives 1 where the answer
/// is 3. Both routes were wrong by the same `√3` on exactly the components with an exponent of 2 in one axis, and
/// agreed with each other to 1e−12 while disagreeing with the repo by 73 %. Every row whose exponents are all at
/// most 1 was untouched to the last digit, which is what made the pattern unmistakable; the six rows below that
/// carry `xx` or `yy` are the corrected ones. A gate is only as independent as the pieces it does not share.
type Row = (&'static str, Component, Component, f64);

const ROWS: [Row; 11] = [
    ("s / s", None, None, 0.120_649_819_623_442),
    ("p_x / s", Some((1, 0)), None, 0.086_185_905_224_733),
    ("d_xy / s", Some((2, 3)), None, 0.050_665_417_225_531),
    ("s / p_z", None, Some((1, 2)), -0.050_900_280_119_611),
    (
        "p_x / p_y",
        Some((1, 0)),
        Some((1, 1)),
        0.079_683_978_398_198,
    ),
    (
        "d_xx / p_z",
        Some((2, 0)),
        Some((1, 2)),
        -0.039_611_036_209_419,
    ),
    (
        "d_xy / d_xx",
        Some((2, 3)),
        Some((2, 0)),
        0.062_966_162_640_819,
    ),
    ("d_xx / s", Some((2, 0)), None, 0.094_706_452_251_712),
    ("s / d_xx", None, Some((2, 0)), 0.165_153_843_190_722),
    ("d_yy / s", Some((2, 1)), None, 0.083_251_749_717_654),
    ("s / d_yy", None, Some((2, 1)), 0.113_330_925_465_960),
];

/// The screen's contribution for one row, in the only way the API exposes it: the exact [`eri`] less the screened
/// value. Nothing cancels badly — the two halves are the same order here — and the subtraction is exact arithmetic
/// on values this module owns.
fn screen(component_a: Component, component_d: Component) -> f64 {
    let a = shell(0, component_a);
    let b = shell(1, None);
    let c = shell(2, None);
    let d = shell(3, component_d);
    eri(&a, &b, &c, &d) - screened_eri(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER)
}

/// **The components are what their names say.** [`Primitive::component`]'s order is `xx, yy, zz, xy, xz, yz`, and
/// every row below is indexed by it: a `d_xy` that was really a `d_yz` would agree with the derivative route
/// wherever it was checked in the same convention, so the order is worth pinning on its own.
#[test]
fn the_components_are_what_their_names_say() {
    let centre = [0.0; 3];
    let powers = |angular: u8, which: usize| {
        let primitive = Primitive::component(centre, 1.0, angular, which);
        [primitive.i, primitive.j, primitive.k]
    };
    assert_eq!(powers(1, 0), [1, 0, 0]);
    assert_eq!(powers(1, 1), [0, 1, 0]);
    assert_eq!(powers(1, 2), [0, 0, 1]);
    let expected = [
        [2, 0, 0],
        [0, 2, 0],
        [0, 0, 2],
        [1, 1, 0],
        [1, 0, 1],
        [0, 1, 1],
    ];
    for (which, want) in expected.iter().enumerate() {
        assert_eq!(powers(2, which), *want, "d component {}", which);
    }
}

/// **`J(t, u)` is a two-dimensional integral, and a two-dimensional rule says so.** Gauss–Legendre on a finite box
/// (the Gaussian is `e^{−81}` at the edge) for every `(t, u)` up to `(2, 2)` on three parameter sets. This is the
/// gate on the new arithmetic itself; the assembly around it is gated below and in `the_screen_carries_p_and_d`.
#[test]
fn the_pair_moment_is_two_quadratures() {
    let order = 200;
    let mut nodes = [0.0; MAX_QUADRATURE];
    let mut weights = [0.0; MAX_QUADRATURE];
    gauss_legendre(order, &mut nodes, &mut weights);
    let mut worst = 0.0f64;
    for (gamma, rho, c, delta) in [
        (1.1, 1.3, 0.37, 0.42),
        (2.0, 0.7, 1.9, -0.8),
        (0.6, 2.4, 0.05, 1.1),
    ] {
        let mut table = [[0.0; MAX_PAIR_MOMENT + 1]; MAX_PAIR_MOMENT + 1];
        let (det, form) = pair_moment_table(2, 2, gamma, rho, c, &mut table);
        for t in 0..=2 {
            for u in 0..=2 {
                let got = pair_axis_moment(t, u, c, delta, &table, form, det);
                let mut want = 0.0;
                for (first, weight_one) in nodes.iter().zip(weights.iter()).take(order) {
                    let x = 9.0 * *first;
                    let wx = 9.0 * *weight_one;
                    for (second, weight_two) in nodes.iter().zip(weights.iter()).take(order) {
                        let y = 9.0 * *second;
                        let wy = 9.0 * *weight_two;
                        let coupling = x - y + delta;
                        want += wx
                            * wy
                            * integer_power(x, t as u32)
                            * integer_power(y, u as u32)
                            * exp(-gamma * x * x - rho * y * y - c * coupling * coupling);
                    }
                }
                let residue = fabs(got - want) / fabs(want);
                if residue > worst {
                    worst = residue;
                }
            }
        }
    }
    assert!(
        worst < 1e-12,
        "the pair moment is {:.3e} from a two-dimensional rule",
        worst
    );
}

/// **The screen carries `p` and `d` on either pair, and every row is a number from somewhere else.**
///
/// Each row was produced independently by a three-dimensional Gauss–Legendre quadrature of the pair density
/// against [`screened_moment`] — the one-centre moment this file already gates, which eliminates the second centre
/// analytically and shares no arithmetic with [`pair_axis_moment`] (a two-centre moment in the separation) at all.
/// The two agree to between **1.1e−13 and 1.2e−12** across the rows, including both-angular `d`–`p`; the `s` row
/// has a third route in the closed form, and `a_p_is_a_derivative_of_an_s` and `a_d_is_a_second_derivative` close
/// the other two ends.
///
/// The last four rows put an exponent of 2 on one pair only — `xx` and `yy` on `ab`, then `cd` — because that is
/// where the two pairs' arithmetic differs from the `s` and `p` cases: a count of three is the first that reads
/// `M₂₀` or `M₀₂` at all, and the first that exercises the normalisation's `(2n−1)!!`. Nothing smaller can tell
/// the two apart.
fn check_row(row: Row) {
    let (label, component_a, component_d, frozen) = row;
    let got = screen(component_a, component_d);
    assert!(
        fabs(got - frozen) < 1e-11,
        "{} is {:+.15} against the frozen {:+.15}",
        label,
        got,
        frozen
    );
}

#[test]
fn the_s_row_matches_its_frozen_value() {
    check_row(ROWS[0]);
}

#[test]
fn the_p_x_row_matches_its_frozen_value() {
    check_row(ROWS[1]);
}

#[test]
fn the_d_xy_row_matches_its_frozen_value() {
    check_row(ROWS[2]);
}

#[test]
fn the_s_over_p_z_row_matches_its_frozen_value() {
    check_row(ROWS[3]);
}

#[test]
fn the_p_x_over_p_y_row_matches_its_frozen_value() {
    check_row(ROWS[4]);
}

#[test]
fn the_d_xx_over_p_z_row_matches_its_frozen_value() {
    check_row(ROWS[5]);
}

#[test]
fn the_d_xy_over_d_xx_row_matches_its_frozen_value() {
    check_row(ROWS[6]);
}

#[test]
fn the_d_xx_row_matches_its_frozen_value() {
    check_row(ROWS[7]);
}

#[test]
fn the_s_over_d_xx_row_matches_its_frozen_value() {
    check_row(ROWS[8]);
}

#[test]
fn the_d_yy_row_matches_its_frozen_value() {
    check_row(ROWS[9]);
}

#[test]
fn the_s_over_d_yy_row_matches_its_frozen_value() {
    check_row(ROWS[10]);
}

/// **Four `s` primitives take the closed form, and the general path agrees with it** — the two paths cannot drift
/// apart without this failing. The residue is the last bits of two different arrangements of the same algebra:
/// the closed form's `σ² = ρt²/(ρ+t²)` and the general path's `det A = γρ + c(γ+ρ)` are the same quantity.
#[test]
fn the_s_case_is_the_closed_form() {
    let a = shell(0, None);
    let b = shell(1, None);
    let c = shell(2, None);
    let d = shell(3, None);
    let closed = screened_eri(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER);
    let general = screened_eri_general(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER);
    assert!(
        fabs(general - closed) < 1e-15 * fabs(closed),
        "the general path gives {:.17} against the closed form's {:.17}",
        general,
        closed
    );
}

/// The four-`s` integral with the first centre moved along one axis — what the derivative route differentiates.
fn moved(axis: usize, delta: f64) -> f64 {
    let (centre, alpha) = GEOMETRY[0];
    let mut shifted = centre;
    shifted[axis] += delta;
    screened_eri(
        &Primitive::s(shifted, alpha),
        &shell(1, None),
        &shell(2, None),
        &shell(3, None),
        ALPHA,
        QUADRATURE_ORDER,
    )
}

/// **A `p` on the first centre is a derivative of the `s` integral**, `(a_p b|cd) = (1/√α) ∂/∂A (a b|cd)`, which
/// is arithmetic that shares nothing with the monomial expansion: it differentiates the closed form the row above
/// already holds to its own gate. Central differences at two step sizes, Richardson to cancel the `h²` term.
#[test]
fn a_p_is_a_derivative_of_an_s() {
    let alpha = GEOMETRY[0].1;
    for (axis, component) in [(0usize, 0usize), (1, 1), (2, 2)] {
        let step = 1e-4;
        let coarse = (moved(axis, step) - moved(axis, -step)) / (2.0 * step) / sqrt(alpha);
        let fine = (moved(axis, 0.5 * step) - moved(axis, -0.5 * step)) / step / sqrt(alpha);
        let route = (4.0 * fine - coarse) / 3.0;
        let value = screened_eri(
            &shell(0, Some((1, component))),
            &shell(1, None),
            &shell(2, None),
            &shell(3, None),
            ALPHA,
            QUADRATURE_ORDER,
        );
        assert!(
            fabs(value - route) < 1e-10,
            "p_{} is {:.15} against the derivative route's {:.15}",
            ["x", "y", "z"][component],
            value,
            route
        );
    }
}

/// **A `d` is a second derivative**, with the `(2α)` term the second derivative of a Gaussian brings: with
/// `N_d/N_s = 4α/√(odd double factorials)`, `(a_dxx b|cd) = N_d/(4α²N_s)[∂²/∂A_x² + 2α](a b|cd)`, and the mixed
/// component is one corner difference divided by `α`. Gate 1e−6: a second difference of a closed form is worth
/// about six digits, and the row above is the sharp gate on the same machinery.
#[test]
fn a_d_is_a_second_derivative() {
    let alpha = GEOMETRY[0].1;
    let step = 3e-4;
    let second = (moved(0, step) - 2.0 * moved(0, 0.0) + moved(0, -step)) / (step * step);
    let ratio = shell(0, Some((2, 0))).norm() / shell(0, None).norm();
    let route = ratio / (4.0 * alpha * alpha) * (second + 2.0 * alpha * moved(0, 0.0));
    let value = screened_eri(
        &shell(0, Some((2, 0))),
        &shell(1, None),
        &shell(2, None),
        &shell(3, None),
        ALPHA,
        QUADRATURE_ORDER,
    );
    assert!(
        fabs(value - route) < 1e-6,
        "d_xx is {:.15} against the second-derivative route's {:.15}",
        value,
        route
    );
    let mixed = moved_pair(step) / (4.0 * step * step) / alpha;
    let mixed_value = screened_eri(
        &shell(0, Some((2, 3))),
        &shell(1, None),
        &shell(2, None),
        &shell(3, None),
        ALPHA,
        QUADRATURE_ORDER,
    );
    assert!(
        fabs(mixed_value - mixed) < 1e-6,
        "d_xy is {:.15} against the corner route's {:.15}",
        mixed_value,
        mixed
    );
}

/// The `x`-then-`y` corner combination for the mixed derivative, with the first centre moved in both.
fn moved_pair(delta: f64) -> f64 {
    let (centre, alpha) = GEOMETRY[0];
    let corner = |dx: f64, dy: f64| {
        let mut shifted = centre;
        shifted[0] += dx;
        shifted[1] += dy;
        screened_eri(
            &Primitive::s(shifted, alpha),
            &shell(1, None),
            &shell(2, None),
            &shell(3, None),
            ALPHA,
            QUADRATURE_ORDER,
        )
    };
    corner(delta, delta) - corner(delta, -delta) - corner(-delta, delta) + corner(-delta, -delta)
}

/// **`(ab|cd) = (cd|ab)`, with the angular momentum wherever it is.** The monomial expansion runs over both pairs
/// and the per-axis moment is symmetric under exchanging them with `Δ → −Δ`, so the two orderings must agree;
/// nothing in the code enforces it, which is what makes the check worth taking.
#[test]
fn the_two_pairs_may_be_swapped() {
    for (label, component_a, _, _) in ROWS {
        if component_a.is_none() {
            continue;
        }
        let a = shell(0, component_a);
        let b = shell(1, None);
        let c = shell(2, None);
        let d = shell(3, None);
        let first = screened_eri(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER);
        let second = screened_eri(&c, &d, &a, &b, ALPHA, QUADRATURE_ORDER);
        assert!(
            fabs(first - second) < 1e-12 * fabs(first),
            "{} with the pairs exchanged: {:.17} against {:.17}",
            label,
            first,
            second
        );
    }
}

/// **Moving all four centres together changes nothing**, which is the invariance a monomial expansion about a
/// merged centre is easiest to get wrong: the expansion coefficients move, the merged centre moves, and only the
/// differences may survive.
#[test]
fn translating_every_centre_changes_nothing() {
    let shift = [0.37, -0.21, 0.14];
    let move_centre = |index: usize, component: Component| {
        let (centre, alpha) = GEOMETRY[index];
        let shifted = [
            centre[0] + shift[0],
            centre[1] + shift[1],
            centre[2] + shift[2],
        ];
        match component {
            None => Primitive::s(shifted, alpha),
            Some((angular, which)) => Primitive::component(shifted, alpha, angular, which),
        }
    };
    for (label, component_a, component_d, _) in ROWS {
        let here = screen(component_a, component_d);
        let there = screen_moved(&move_centre, component_a, component_d);
        assert!(
            fabs(here - there) < 1e-12 * fabs(here),
            "{} moved: {:.17} against {:.17}",
            label,
            here,
            there
        );
    }
}

/// The screen's contribution with every centre translated, for [`translating_every_centre_changes_nothing`].
fn screen_moved(
    move_centre: &dyn Fn(usize, Component) -> Primitive,
    component_a: Component,
    component_d: Component,
) -> f64 {
    let a = move_centre(0, component_a);
    let b = move_centre(1, None);
    let c = move_centre(2, None);
    let d = move_centre(3, component_d);
    eri(&a, &b, &c, &d) - screened_eri(&a, &b, &c, &d, ALPHA, QUADRATURE_ORDER)
}

/// **`α = 0` is [`eri`] exactly**, for angular momentum as for `s`: the screen removes nothing and the general
/// path returns the unscreened half untouched.
#[test]
fn alpha_zero_is_eri() {
    for (label, component_a, component_d, _) in ROWS {
        let a = shell(0, component_a);
        let b = shell(1, None);
        let c = shell(2, None);
        let d = shell(3, component_d);
        let whole = eri(&a, &b, &c, &d);
        for alpha in [0.0, -1.0] {
            let got = screened_eri(&a, &b, &c, &d, alpha, QUADRATURE_ORDER);
            assert_eq!(
                got.to_bits(),
                whole.to_bits(),
                "{} at α = {} gives {:.17} against eri's {:.17}",
                label,
                alpha,
                got,
                whole
            );
        }
    }
}
