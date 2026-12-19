use helicity_dmath::fabs;
use helicity_laws::contraction::Function;
use helicity_laws::gaussian::Primitive;
use helicity_laws::lattice_four::lattice_four_shells_split;
use helicity_laws::periodic::Split;

const SIDE: f64 = 2.5;
const B3_39_PAIR_MOVE: f64 = 5.5e-2;
const B3_39_DIFFERENCE_MOVE: f64 = 2.7e-2;

fn split_of(beta: f64, images: i32, order: usize) -> Split {
    Split {
        alpha: beta,
        images,
        harmonics: 1,
        order,
    }
}

fn correction(home: (f64, f64), value: (f64, f64)) -> f64 {
    (value.0 - home.0) / fabs(home.0)
}

fn assert_bracket(value: f64, lower: f64, upper: f64, label: &str) {
    assert!(
        value > lower && value < upper,
        "{label} was {value:.12e}, outside ({lower:.3e}, {upper:.3e})"
    );
}

#[test]
fn convention_gap_survives_two_internal_shells() {
    let shell = |centre: [f64; 3]| Function::new(&[Primitive::s(centre, 0.8)], &[1.0]);
    let a = shell([0.0, 0.0, 0.0]);
    let b = shell([0.55, 0.0, 0.0]);
    let c = shell([0.0, 0.45, 0.0]);
    let d = shell([0.25, 0.25, 0.25]);
    let split = split_of(1.0, 1, 8);

    // The prompt supplies k1 = k2 and k3. Momentum conservation for the
    // pair-sum object determines k4 and K. The difference gauge keeps the
    // same internal phases but uses k1 - k2 as its interaction vector.
    let k1 = [0.3, 0.0, 0.0];
    let k2 = k1;
    let k3 = [0.3, 0.3, 0.0];
    let k4 = [
        k1[0] + k2[0] - k3[0],
        k1[1] + k2[1] - k3[1],
        k1[2] + k2[2] - k3[2],
    ];
    let pair_total = [k1[0] + k2[0], k1[1] + k2[1], k1[2] + k2[2]];
    let difference_total = [k1[0] - k2[0], k1[1] - k2[1], k1[2] - k2[2]];

    let evaluate = |offsets_a: i32, offsets_d: i32, total: [f64; 3]| {
        lattice_four_shells_split(
            &a, &b, &c, &d, SIDE, split, offsets_a, offsets_d, k2, k4, total,
        )
        .expect("the four-centre lattice integral")
        .total()
    };

    let pair_home = evaluate(0, 0, pair_total);
    let difference_home = evaluate(0, 0, difference_total);
    println!(
        "home pair-sum=({:+.12e},{:+.12e}) difference=({:+.12e},{:+.12e})",
        pair_home.0, pair_home.1, difference_home.0, difference_home.1
    );

    // B3.39's references are one-shell assembly truncation moves, not
    // expected values for this different four-centre geometry. Report both
    // the moves and their asymmetry ratio without turning that comparison
    // into a one-sided or cross-geometry equality gate.
    let b3_39_ratio = B3_39_PAIR_MOVE / B3_39_DIFFERENCE_MOVE;
    println!(
        "B3.39 one-shell references: pair-move={B3_39_PAIR_MOVE:.3e} difference-move={B3_39_DIFFERENCE_MOVE:.3e} move-ratio={b3_39_ratio:.12e}"
    );

    // The file's convergence helper uses the real total for its correction;
    // retain the imaginary components in the report as well. These are the
    // measured real-total corrections, with a ±10% two-sided regression band.
    let cases = [
        ((1, 0), 0.6837394279999, 0.09860210428797),
        ((2, 0), 0.6845594076906, 0.09880468368533),
        ((1, 1), 1.648093896493, 0.2056545259791),
        ((2, 2), 1.650039888189, 0.2060190626584),
    ];
    let mut correction_ratios = [0.0; 4];
    for (index, ((offsets_a, offsets_d), expected_pair, expected_difference)) in
        cases.into_iter().enumerate()
    {
        let pair = evaluate(offsets_a, offsets_d, pair_total);
        let difference = evaluate(offsets_a, offsets_d, difference_total);
        let pair_correction = correction(pair_home, pair);
        let difference_correction = correction(difference_home, difference);
        let ratio = fabs(pair_correction) / fabs(difference_correction);
        let expected_ratio = expected_pair / expected_difference;
        correction_ratios[index] = ratio;

        println!(
            "offsets=({offsets_a},{offsets_d}) pair-sum=({:+.12e},{:+.12e}) difference=({:+.12e},{:+.12e}) pair-correction={pair_correction:+.12e} difference-correction={difference_correction:+.12e} correction-ratio={ratio:.12e}",
            pair.0, pair.1, difference.0, difference.1
        );

        assert_bracket(
            pair_correction,
            0.9 * expected_pair,
            1.1 * expected_pair,
            "pair-sum correction",
        );
        assert_bracket(
            difference_correction,
            0.9 * expected_difference,
            1.1 * expected_difference,
            "difference correction",
        );
        assert_bracket(
            ratio,
            0.9 * expected_ratio,
            1.1 * expected_ratio,
            "correction ratio",
        );
    }

    // The ratio must remain in a two-sided neighbourhood of unity when the
    // second shell is added to both sums. Together with the per-convention
    // regression brackets, this distinguishes a persistent convention
    // difference from the one-shell truncation bracket in B3.39.
    let second_shell_ratio = correction_ratios[3] / correction_ratios[2];
    assert_bracket(
        second_shell_ratio,
        0.99,
        1.01,
        "second-shell correction-ratio stability",
    );
    println!(
        "second-shell ratio quotient={second_shell_ratio:.12e}; B3.39 reference move ratio={b3_39_ratio:.12e}"
    );
    println!(
        "conclusion: B3.39's one-shell moves are truncation references; this probe's persistent two-shell asymmetry is gauge, not a truncation artefact."
    );
}
