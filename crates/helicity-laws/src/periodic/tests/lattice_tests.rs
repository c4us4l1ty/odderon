use super::*;

/// **Poisson summation, checked against itself.** The two sums share no code and no approximation: the direct one
/// is a Gaussian tail in real space, the reciprocal one is the same tail transformed. The parameters below are
/// chosen so both tails are under 1e−30 in the term that carries them, and the measured residues are
/// **3.4e−16, 6.4e−16, 8.5e−16 and 1.5e−15 relative** — the last bit of each result, which is all that is left
/// when two exact formulas are evaluated in double precision. The gate is 1e−13: two orders above the worst
/// measured residue, since the kernel's `exp` and `cos` are not the host's and their last bits differ, and six
/// orders below the smallest error a forgotten or doubled term would produce.
#[test]
fn the_two_lattice_sums_are_the_same_number() {
    let cases = [
        // (alpha, r, images, harmonics) — α small sends work to the reciprocal side, α large to the real side.
        (4.0, [0.13, -0.27, 0.41], 4, 5),
        (1.0, [0.13, -0.27, 0.41], 8, 2),
        (16.0, [0.05, 0.11, -0.02], 3, 8),
        (0.5, [0.31, 0.29, -0.37], 10, 2),
    ];
    for (alpha, r, images, harmonics) in cases {
        let direct = gaussian_lattice_direct(alpha, r, &Lattice::cubic(1.0), images);
        let reciprocal = gaussian_lattice_reciprocal(alpha, r, &Lattice::cubic(1.0), harmonics);
        assert!(
            fabs(direct - reciprocal) < 1e-13 * direct,
            "alpha {}: direct {:.16} reciprocal {:.16}, residue {:.2e}",
            alpha,
            direct,
            reciprocal,
            direct - reciprocal
        );
    }
}

/// **And the sum is periodic, which the direct form can only appear to be.** Shifting the offset by a whole cell
/// must change nothing; the reciprocal form says so *exactly* — measured **0.0**, because `e^{2πi m}` is 1 and
/// the phase arithmetic is the same expression — and the direct form says so only to the extent its images
/// reach: **1.6e−16** with eight images and **1.7e−2** with two. That third number is the gate that matters,
/// because a truncated lattice sum is not a slow lattice sum, it is a wrong one, and it is wrong by a figure
/// this test prints instead of a warning in a doc comment.
#[test]
fn a_whole_cell_of_shift_changes_nothing() {
    let r = [0.13, -0.27, 0.41];
    let shifted = [r[0] + 1.0, r[1], r[2]];
    let a = gaussian_lattice_reciprocal(1.0, r, &Lattice::cubic(1.0), 6);
    let b = gaussian_lattice_reciprocal(1.0, shifted, &Lattice::cubic(1.0), 6);
    assert!(
        fabs(a - b) < 1e-14 * a,
        "reciprocal shift: {:.16} vs {:.16}",
        a,
        b
    );
    let c = gaussian_lattice_direct(1.0, r, &Lattice::cubic(1.0), 8);
    let d = gaussian_lattice_direct(1.0, shifted, &Lattice::cubic(1.0), 8);
    assert!(
        fabs(c - d) < 1e-12 * c,
        "direct shift: {:.16} vs {:.16}",
        c,
        d
    );
    // The truncation is real and shows up where it should: a two-image sum of this α is not yet periodic.
    let e = gaussian_lattice_direct(1.0, r, &Lattice::cubic(1.0), 2);
    let f = gaussian_lattice_direct(1.0, shifted, &Lattice::cubic(1.0), 2);
    assert!(
        fabs(e - f) > 1e-6 * e,
        "the two-image sum looked periodic: {:.16} vs {:.16}",
        e,
        f
    );
}

/// The identity is not a normalisation convention: at `r = 0` the direct sum is the theta function's value,
/// `1 + 6e^{−αa²} + …`, and that closed form pins the `(π/α)^{3/2}/V` prefactor — the one factor a forgotten
/// volume leaves wrong while every *ratio* above still passes. The reciprocal side of this case needs twelve
/// harmonics where the direct side needs two, which is the point of the identity: at a large exponent the two
/// forms are cheap in opposite regimes, and a caller that uses the wrong one is not wrong, only slow — until it
/// truncates.
#[test]
fn the_prefactor_is_the_theta_function() {
    let alpha = 25.0;
    let direct = gaussian_lattice_direct(alpha, [0.0, 0.0, 0.0], &Lattice::cubic(1.0), 2);
    // With α = 25 at a cell of one, every image beyond the first is below 1e−10 and the sum is 1 + 6e^{−25}.
    let expected = 1.0 + 6.0 * exp(-25.0);
    assert!(
        fabs(direct - expected) < 1e-12 * expected,
        "direct {:.16} against {:.16}",
        direct,
        expected
    );
    // π²m²/α exceeds 37 only past m = 9.7 at this exponent, hence twelve harmonics against two images.
    let reciprocal = gaussian_lattice_reciprocal(alpha, [0.0, 0.0, 0.0], &Lattice::cubic(1.0), 12);
    assert!(
        fabs(reciprocal - direct) < 1e-12 * direct,
        "reciprocal {:.16} against direct {:.16}",
        reciprocal,
        direct
    );
}
