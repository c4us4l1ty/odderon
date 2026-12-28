use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells;
use helicity_laws::periodic::{Lattice, Split};

const CENTRES: [[f64; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [0.55, 0.0, 0.0],
    [0.0, 0.45, 0.0],
    [0.25, 0.25, 0.25],
];
const K2: [f64; 3] = [0.3, 0.0, 0.0];
const K4: [f64; 3] = [0.3, 0.0, 0.0];
const TOTAL: [f64; 3] = [0.3, 0.3, 0.0];
const CROSSING: f64 = 1e-2;
const LOWER_CELL: f64 = 4.5;
const UPPER_CELL: f64 = 6.5;

fn function(centre: [f64; 3], angular: u8, component: usize) -> Function {
    let primitive = match angular {
        0 => Primitive::s(centre, 0.8),
        1 => Primitive::p(centre, 0.8, component as u8),
        _ => Primitive::component(centre, 0.8, angular, component),
    };
    Function::new(&[primitive], &[1.0])
}

/// Relative change from adding the first internal-cell shell, using the real total of FourCentre.
fn relative_correction(angular: u8, component: usize, side: f64) -> f64 {
    let shells = CENTRES.map(|centre| function(centre, angular, component));
    let split = Split {
        alpha: 1.0,
        images: 1,
        harmonics: 1,
        order: 8,
    };
    let home = lattice_four_shells(
        &shells[0],
        &shells[1],
        &shells[2],
        &shells[3],
        &Lattice::cubic(side),
        split,
        0,
        K2,
        K4,
        TOTAL,
    )
    .expect("home-cell exchange integral");
    let cells = lattice_four_shells(
        &shells[0],
        &shells[1],
        &shells[2],
        &shells[3],
        &Lattice::cubic(side),
        split,
        1,
        K2,
        K4,
        TOTAL,
    )
    .expect("one-shell exchange integral");
    let home_total = home.real.0 + home.reciprocal.0 + home.background.0;
    let cells_total = cells.real.0 + cells.reciprocal.0 + cells.background.0;
    fabs(cells_total - home_total) / fabs(home_total)
}

fn assert_bracket(angular: u8, component: usize) {
    let below = relative_correction(angular, component, LOWER_CELL);
    let above = relative_correction(angular, component, UPPER_CELL);
    assert!(
        below > CROSSING,
        "angular {} component {}: side {} gives {:.12e}, must exceed {:.1e}",
        angular,
        component,
        LOWER_CELL,
        below,
        CROSSING
    );
    assert!(
        above < CROSSING,
        "angular {} component {}: side {} gives {:.12e}, must be below {:.1e}",
        angular,
        component,
        UPPER_CELL,
        above,
        CROSSING
    );
}

#[test]
fn p_primitives_on_each_axis_bracket_the_one_percent_crossing() {
    for axis in 0..3 {
        assert_bracket(1, axis);
    }
}

#[test]
fn diagonal_d_primitives_bracket_the_one_percent_crossing() {
    for component in 0..3 {
        assert_bracket(2, component);
    }
}

#[test]
fn mixed_d_primitives_bracket_the_one_percent_crossing() {
    for component in 3..6 {
        assert_bracket(2, component);
    }
}

#[test]
fn higher_angular_momentum_truncates_more_at_six_and_a_half_bohr() {
    let s = relative_correction(0, 0, UPPER_CELL);
    let p = relative_correction(1, 0, UPPER_CELL);
    let d = relative_correction(2, 0, UPPER_CELL);
    assert!(p > s, "p_x {p:.12e} must exceed s {s:.12e}");
    assert!(d > p, "d_xx {d:.12e} must exceed p_x {p:.12e}");
}
