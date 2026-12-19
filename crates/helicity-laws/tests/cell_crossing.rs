use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells;
use helicity_laws::periodic::Split;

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

fn emit_probe(components: core::ops::Range<usize>) {
    let lower = components
        .clone()
        .map(|component| relative_correction(2, component, 4.5))
        .collect::<std::vec::Vec<_>>();
    let upper = components
        .map(|component| relative_correction(2, component, 6.5))
        .collect::<std::vec::Vec<_>>();
    std::println!(
        "::notice title=d-shell cell-crossing::{lower:?} at side 4.5; {upper:?} at side 6.5"
    );
    panic!("temporary d-shell measurement probe");
}

#[test]
fn probe_d_diagonal_components() {
    emit_probe(0..3);
}

#[test]
fn probe_d_mixed_components() {
    emit_probe(3..6);
}
