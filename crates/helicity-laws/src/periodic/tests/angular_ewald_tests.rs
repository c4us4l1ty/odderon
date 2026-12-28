use super::*;

/// Four centres with nothing symmetric about them, `γ = 2.0` and `ρ = 1.3`, so neither sum is favoured.
const GEOMETRY: [([f64; 3], f64); 4] = [
    ([0.1, -0.2, 0.3], 0.9),
    ([0.8, 0.35, -0.15], 1.1),
    ([-0.3, 0.7, 0.5], 0.75),
    ([1.2, -0.4, 0.9], 0.55),
];
const SIDE: f64 = 3.0;

/// One angular component: `None` for `s`, `(angular, component)` otherwise, in [`Primitive::component`]'s order.
type Component = Option<(u8, usize)>;

/// The derived cutoff rule of B3.14 evaluated for *this* geometry's pair exponents: the harmonics from
/// `α_eff = (1/α² + 1/γ + 1/ρ)^{−1/2}`, the images from `√(ln 1/ε)/α` plus two pair widths. The quadrature order
/// follows the same idea —
/// `≈ 40` nodes per unit of `α` — because its rule is the fixed interval `[0, α]`.
const SPLITS: [(f64, i32, i32); 4] = [(0.7, 4, 4), (1.0, 3, 5), (1.5, 3, 5), (2.2, 2, 6)];

fn split(alpha: f64, images: i32, harmonics: i32) -> Split {
    let order = if alpha > 1.0 {
        (40.0 * alpha) as usize
    } else {
        QUADRATURE_ORDER
    };
    Split {
        alpha,
        images,
        harmonics,
        order,
    }
}

/// The four reference primitives, shifted together, with an optional component on the first and on the fourth.
fn row(offset: [f64; 3], first: Component, fourth: Component) -> [Primitive; 4] {
    let build = |index: usize, component: Component| {
        let (centre, alpha) = GEOMETRY[index];
        let moved = [
            centre[0] + offset[0],
            centre[1] + offset[1],
            centre[2] + offset[2],
        ];
        match component {
            None => Primitive::s(moved, alpha),
            Some((angular, which)) => Primitive::component(moved, alpha, angular, which),
        }
    };
    [
        build(0, first),
        build(1, None),
        build(2, None),
        build(3, fourth),
    ]
}

/// The same row with one centre moved along one axis: what the derivative routes differentiate.
fn displaced(which: usize, axis: usize, delta: f64) -> [Primitive; 4] {
    let (centre, alpha) = GEOMETRY[which];
    let mut shifted = centre;
    shifted[axis] += delta;
    let mut four = row([0.0; 3], None, None);
    four[which] = Primitive::s(shifted, alpha);
    four
}

fn evaluate(four: &[Primitive; 4], split: Split) -> f64 {
    ewald_eri(
        &four[0],
        &four[1],
        &four[2],
        &four[3],
        &Lattice::cubic(SIDE),
        split,
    )
    .expect("a positive side and split")
    .total()
}

/// **The per-axis transform is an integral.** [`pair_shape`] divides `Σ c_n ∫xⁿe^{−γx²}e^{igx}dx` by its own
/// `G = 0` value, so a Gauss–Legendre rule over the same sum holds it — the gate B3.15 used on the moment, one
/// dimension down, with the Hermite polynomial in the place of the recursion.
#[test]
fn the_per_axis_transform_is_a_quadrature() {
    let (centre_a, alpha_a) = GEOMETRY[0];
    let (centre_b, alpha_b) = GEOMETRY[1];
    let gamma = alpha_a + alpha_b;
    let merged = (alpha_a * centre_a[0] + alpha_b * centre_b[0]) / gamma;
    let mut coefficients = [0.0; MAX_MOMENT + 1];
    let count = pair_monomials(
        1,
        1,
        merged - centre_a[0],
        merged - centre_b[0],
        &mut coefficients,
    );
    let order = 240;
    let mut nodes = [0.0; MAX_QUADRATURE];
    let mut weights = [0.0; MAX_QUADRATURE];
    gauss_legendre(order, &mut nodes, &mut weights);
    let span = 9.0 / sqrt(gamma);
    let mut worst = 0.0f64;
    for g in [0.0, 0.7, -1.9, 2.6] {
        let mut re = 0.0;
        let mut im = 0.0;
        for (node, weight) in nodes.iter().zip(weights.iter()).take(order) {
            let x = span * *node;
            let mut series = 0.0;
            for (n, coefficient) in coefficients.iter().take(count).enumerate() {
                series += coefficient * integer_power(x, n as u32);
            }
            let weighted = exp(-gamma * x * x) * span * *weight * series;
            re += weighted * cos_of(g * x);
            im += weighted * sin_of(g * x);
        }
        let normalisation = sqrt(PI / gamma) * exp(-g * g / (4.0 * gamma));
        let (shape_re, shape_im) = pair_shape(count, &coefficients, gamma, g);
        let residue = fabs(shape_re - re / normalisation) + fabs(shape_im - im / normalisation);
        if residue > worst {
            worst = residue;
        }
    }
    assert!(
        worst < 1e-12,
        "the per-axis transform is {:.3e} from its own quadrature",
        worst
    );
}

/// **A `p` is a centre derivative of the `s` integral inside the cell, too.** The periodic integral is a function
/// of the centres like any other, so `(1/√α)∂/∂A` of the four-`s` Ewald value must be the `p` value — and both
/// sides see the *same* `G` vectors, so the reciprocal sum's discretisation error cancels instead of limiting the
/// gate. One centre at a time, Richardson to cancel the `h²` term.
#[test]
fn a_p_is_the_derivative_of_an_s_in_the_cell() {
    let split = split(1.0, 3, 5);
    let step = 1e-5;
    for (which, axis) in [
        (0usize, 0usize),
        (0, 1),
        (0, 2),
        (1, 0),
        (2, 2),
        (3, 0),
        (3, 2),
    ] {
        let coarse = (evaluate(&displaced(which, axis, step), split)
            - evaluate(&displaced(which, axis, -step), split))
            / (2.0 * step);
        let fine = (evaluate(&displaced(which, axis, 0.5 * step), split)
            - evaluate(&displaced(which, axis, -0.5 * step), split))
            / step;
        let exponent = GEOMETRY[which].1;
        let route = (4.0 * fine - coarse) / 3.0 / sqrt(exponent);
        let mut four = row([0.0; 3], None, None);
        let (centre, alpha) = GEOMETRY[which];
        four[which] = Primitive::component(centre, alpha, 1, axis);
        let got = evaluate(&four, split);
        let residue = fabs(got - route);
        // The floor is the difference itself, not the arithmetic: `h = 1e−5` against a cell total of order
        // `1e−2` carries `1e−16/h` through the subtraction and the sums' own rounding on top, which the
        // prototype measured at 3.3e−10 on this exact route. The value is ~0.015, so the gate is ~7e−8 of it.
        assert!(
            residue < 1e-9,
            "component {} on primitive {} is {:+.15} against the derivative route's {:+.15}",
            axis,
            which,
            got,
            route
        );
    }
}

/// **A `d` is a second derivative in the cell**, with the `2α` that a second derivative of a Gaussian brings, and
/// `N_d/N_s = 4α/√(odd double factorials)`. Gate 1e−7: a second difference is worth six or seven digits, and the
/// `p` gate above is the sharp one on the same machinery.
#[test]
fn a_d_is_a_second_derivative_in_the_cell() {
    let split = split(1.0, 3, 5);
    let step = 3e-4;
    for (which, axis) in [(0usize, 0usize), (0, 1), (3, 2)] {
        let exponent = GEOMETRY[which].1;
        let centre_value = evaluate(&displaced(which, axis, 0.0), split);
        let second = (evaluate(&displaced(which, axis, step), split) - 2.0 * centre_value
            + evaluate(&displaced(which, axis, -step), split))
            / (step * step);
        let (centre, alpha) = GEOMETRY[which];
        let component = Primitive::component(centre, alpha, 2, axis);
        let ratio = component.norm() / Primitive::s(centre, alpha).norm();
        let route = ratio / (4.0 * exponent * exponent) * (second + 2.0 * exponent * centre_value);
        let mut four = row([0.0; 3], None, None);
        four[which] = component;
        let got = evaluate(&four, split);
        assert!(
            fabs(got - route) < 1e-7,
            "d_{} on primitive {} is {:+.15} against the second-derivative route's {:+.15}",
            ["xx", "yy", "zz"][axis],
            which,
            got,
            route
        );
    }
}

/// **The split does not matter with angular momentum either**, which is the statement that the three halves are
/// complements. The Hermite factor rides along inside the reciprocal sum and the `G = 0` term generalises with it,
/// so a `background` taken over from the `s` case unchanged — `A_ab A_cd` where `T(0)` belongs — shows up here and
/// nowhere else: the reciprocal and real halves are individually `α`-dependent.
#[test]
fn the_split_does_not_matter_for_an_angular_pair() {
    let four = row([0.0; 3], Some((1, 0)), Some((2, 3)));
    let mut lowest = f64::INFINITY;
    let mut highest = f64::NEG_INFINITY;
    for (alpha, images, harmonics) in SPLITS {
        let value = evaluate(&four, split(alpha, images, harmonics));
        if value < lowest {
            lowest = value;
        }
        if value > highest {
            highest = value;
        }
    }
    assert!(
        highest - lowest < 1e-11,
        "the split moves an angular pair by {:.3e}",
        highest - lowest
    );
}

/// **`(ab|cd) = (cd|ab)` in the cell**, with the angular momentum wherever it is: the two pairs enter the
/// reciprocal sum symmetrically, one transformed at `G` and the other at `−G`.
#[test]
fn the_two_pairs_may_be_swapped() {
    for (first, fourth, label) in [
        (Some((1, 0)), None, "p_x on the first"),
        (None, Some((2, 2)), "d_zz on the fourth"),
        (Some((1, 1)), Some((2, 0)), "a `d` on each"),
    ] {
        let four = row([0.0; 3], first, fourth);
        let split = split(1.0, 3, 5);
        let direct = evaluate(&four, split);
        let swapped = ewald_eri(
            &four[2],
            &four[3],
            &four[0],
            &four[1],
            &Lattice::cubic(SIDE),
            split,
        )
        .expect("a positive side and split")
        .total();
        assert!(
            fabs(direct - swapped) < 1e-12 * fabs(direct),
            "{} with the pairs exchanged: {:+.15} against {:+.15}",
            label,
            direct,
            swapped
        );
    }
}

/// **Moving every centre together changes nothing.** Every shape here is built from differences of centres, but
/// the real half sums images of the *second* electron while the reciprocal sum carries `e^{iG·(P−Q)}`: an absolute
/// origin has to cancel between them, and nothing in the code enforces that.
#[test]
fn translating_every_centre_changes_nothing() {
    let split = split(1.0, 3, 5);
    let offset = [0.37, -0.21, 0.14];
    for (first, fourth, label) in [
        (None, None, "four `s`"),
        (Some((1, 0)), None, "p_x on the first"),
        (None, Some((2, 2)), "d_zz on the fourth"),
    ] {
        let here = evaluate(&row([0.0; 3], first, fourth), split);
        let there = evaluate(&row(offset, first, fourth), split);
        assert!(
            fabs(here - there) < 1e-12 * fabs(here),
            "{} moved: {:+.15} against {:+.15}",
            label,
            here,
            there
        );
    }
}
