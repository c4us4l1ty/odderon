use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells_split;
use helicity_laws::periodic::{HomeCellMatrix, MonkhorstPack, Split};

fn assembly_element(side: f64, offsets_a: i32, offsets_d: i32, pair_sum: bool, gamma: bool) -> f64 {
    let basis = [
        Function::new(&[Primitive::s([0.0; 3], 0.8)], &[1.0]),
        Function::new(&[Primitive::s([0.35, 0.0, 0.0], 0.8)], &[1.0]),
    ];
    let split = Split {
        alpha: 1.0,
        images: 1,
        harmonics: 1,
        order: 8,
    };
    let mesh = MonkhorstPack::new(if gamma { 1 } else { 2 }, side).expect("mesh");
    let destination = mesh.point(0).expect("destination").0;
    let source_index = if gamma { 0 } else { 1 };
    let source = mesh.point(source_index).expect("source").0;
    let total = if pair_sum {
        [
            destination[0] + source[0],
            destination[1] + source[1],
            destination[2] + source[2],
        ]
    } else {
        [
            destination[0] - source[0],
            destination[1] - source[1],
            destination[2] - source[2],
        ]
    };
    let density: HomeCellMatrix = {
        let mut matrix = [[(0.0, 0.0); 16]; 16];
        matrix[0][0] = (1.0, 0.3);
        matrix
    };
    let value = lattice_four_shells_split(
        &basis[0], &basis[0], &basis[0], &basis[0], side, split, offsets_a, offsets_d, source,
        source, total,
    )
    .expect("split four-centre lattice sum");
    let product = (
        density[0][0].0 * (value.real.0 + value.reciprocal.0)
            - density[0][0].1 * (value.real.1 + value.reciprocal.1),
        density[0][0].0 * (value.real.1 + value.reciprocal.1)
            + density[0][0].1 * (value.real.0 + value.reciprocal.0),
    );
    let _ = &basis[1];
    -0.5 * product.0
}

#[test]
fn split_internal_sums_move_the_assembled_exchange_element() {
    let configurations = [(2, 0), (0, 2), (1, 1)];
    for side in [2.5, 6.0] {
        for pair_sum in [true, false] {
            let gamma = assembly_element(side, 0, 0, pair_sum, true);
            let values = configurations.map(|(a, d)| assembly_element(side, a, d, pair_sum, false));
            let moves = values.map(|value| fabs(value - gamma) / fabs(gamma));
            eprintln!(
                "side={side} convention={} gamma={gamma:.16e}",
                if pair_sum { "sum" } else { "difference" }
            );
            eprintln!(
                "relative moves (2,0)={:.16e} (0,2)={:.16e} (1,1)={:.16e}",
                moves[0], moves[1], moves[2]
            );
            eprintln!(
                "ratios (1,1)/(2,0)={:.16e} (1,1)/(0,2)={:.16e}",
                moves[2] / moves[0],
                moves[2] / moves[1]
            );
            assert!(gamma.is_finite() && gamma != 0.0);
            assert!(moves.iter().all(|movement| movement.is_finite()));
            assert!(
                moves
                    .iter()
                    .all(|movement| *movement > 0.2 && *movement < 1.5),
                "relative exchange moves are {moves:?} at side {side}"
            );
            let ratio_a = moves[2] / moves[0];
            let ratio_d = moves[2] / moves[1];
            assert!(
                (0.9..1.3).contains(&ratio_a) && (0.9..1.3).contains(&ratio_d),
                "two-shell/one-shell ratios are {ratio_a:.8e} and {ratio_d:.8e} at side {side}"
            );
        }
    }
}
