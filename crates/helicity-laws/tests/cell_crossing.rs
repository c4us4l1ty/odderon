use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells;
use helicity_laws::periodic::Split;
use helicity_dmath::fabs;

const CENTRES: [[f64; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [0.55, 0.0, 0.0],
    [0.0, 0.45, 0.0],
    [0.25, 0.25, 0.25],
];
const K2: [f64; 3] = [0.3, 0.0, 0.0];
const K4: [f64; 3] = [0.3, 0.0, 0.0];
const TOTAL: [f64; 3] = [0.3, 0.3, 0.0];

fn function(centre: [f64; 3], angular: u8, component: usize) -> Function {
    let primitive = match angular {
        0 => Primitive::s(centre, 0.8),
        1 => Primitive::p(centre, 0.8, component as u8),
        _ => Primitive::component(centre, 0.8, angular, component),
    };
    Function::new(&[primitive], &[1.0])
}

fn relative_correction(angular: u8, component: usize, side: f64) -> f64 {
    let shells = CENTRES.map(|centre| function(centre, angular, component));
    let split = Split {
        alpha: 1.0,
        images: 1,
        harmonics: 1,
        order: 8,
    };
    let home = lattice_four_shells(
        &shells[0], &shells[1], &shells[2], &shells[3], side, split, 0, K2, K4, TOTAL,
    )
    .expect("home-cell exchange integral");
    let cells = lattice_four_shells(
        &shells[0], &shells[1], &shells[2], &shells[3], side, split, 1, K2, K4, TOTAL,
    )
    .expect("one-shell exchange integral");
    let home_total = home.real.0 + home.reciprocal.0 + home.background.0;
    let cells_total = cells.real.0 + cells.reciprocal.0 + cells.background.0;
    fabs(cells_total - home_total) / fabs(home_total)
}

#[test]
fn probe_cell_crossings() {
    let p_lower = [
        relative_correction(1, 0, 4.5),
        relative_correction(1, 1, 4.5),
        relative_correction(1, 2, 4.5),
    ];
    let p_upper = [
        relative_correction(1, 0, 6.5),
        relative_correction(1, 1, 6.5),
        relative_correction(1, 2, 6.5),
    ];
    let d_at_65 = relative_correction(2, 0, 6.5);
    let s_at_65 = relative_correction(0, 0, 6.5);
    let p_at_65 = relative_correction(1, 0, 6.5);
    let d_order_at_65 = relative_correction(2, 0, 6.5);
    panic!(
        concat!(
            "probe: p lower={p_lower:?}, p upper={p_upper:?}, d(6.5)={d_at_65:.9e}, ",
            "order at 6.5 s={s_at_65:.9e} p={p_at_65:.9e} d={d_order_at_65:.9e}"
        ),
        p_lower = p_lower,
        p_upper = p_upper,
        d_at_65 = d_at_65,
        s_at_65 = s_at_65,
        p_at_65 = p_at_65,
        d_order_at_65 = d_order_at_65,
    );
}
