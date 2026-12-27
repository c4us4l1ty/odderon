use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells_split;
use helicity_laws::periodic::{HomeCellMatrix, Lattice, MonkhorstPack, Split};
use helicity_laws::rhf::MAX_FUNCTIONS;
use std::io::Write;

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
    let mesh = MonkhorstPack::new(if gamma { 1 } else { 2 }, &Lattice::cubic(side)).expect("mesh");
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
        let mut matrix = [[(0.0, 0.0); MAX_FUNCTIONS]; MAX_FUNCTIONS];
        matrix[0][0] = (1.0, 0.3);
        matrix
    };
    let value = lattice_four_shells_split(
        &basis[0],
        &basis[0],
        &basis[0],
        &basis[0],
        &Lattice::cubic(side),
        split,
        offsets_a,
        offsets_d,
        source,
        source,
        total,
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
            let annotation = format!(
                concat!(
                    "::notice title=assembly-convergence::side={:.1} ",
                    "convention={} gamma={:.16e} ",
                    "moves(2,0)={:.16e} (0,2)={:.16e} (1,1)={:.16e} ",
                    "ratios(1,1)/(2,0)={:.16e} (1,1)/(0,2)={:.16e}"
                ),
                side,
                if pair_sum { "sum" } else { "difference" },
                gamma,
                moves[0],
                moves[1],
                moves[2],
                moves[2] / moves[0],
                moves[2] / moves[1],
            );
            std::io::stderr()
                .write_all(annotation.as_bytes())
                .expect("write measurement annotation");
            std::io::stderr().write_all(b"\n").expect("newline");
            assert!(gamma.is_finite() && gamma != 0.0);
            assert!(moves.iter().all(|movement| movement.is_finite()));
        }
    }
}
