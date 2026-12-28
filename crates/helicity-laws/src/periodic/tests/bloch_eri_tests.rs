use super::periodic_fock_tests::split;
use super::*;

/// Four primitives with angular momentum on the first pair and three distinct centres: enough that no symmetry
/// makes a phase or an axis factor trivially equal to its conjugate.
fn quadruple() -> [Primitive; 4] {
    [
        Primitive::p([0.3, 0.0, 0.0], 0.9, 0),
        Primitive::s([0.0, 0.0, 0.0], 1.4),
        Primitive::s([0.0, 0.0, 0.6], 1.1),
        Primitive::s([0.2, 0.4, 0.0], 0.8),
    ]
}

/// **`k = 0` is the degenerate case of the general one.** The three halves are real there — every phase is zero and
/// the imaginary parts cancel in `±G` pairs — and they are what [`ewald_eri`] returns, which is now this call. The
/// arithmetic itself is B3.16's business and stays frozen by its own tests, which run through this path; what this
/// gate adds is that the phases switch off exactly where they should.
#[test]
fn the_zero_wavevector_is_the_old_integral() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let [a, b, c, d] = quadruple();
    for alpha in [1.0, 1.4, 2.2] {
        let split = split(side, alpha, 4.0);
        let gated = ewald_eri(&a, &b, &c, &d, &lattice, split).expect("a positive side and split");
        let at = ewald_eri_at(&a, &b, &c, &d, &lattice, split, [0.0; 3])
            .expect("a positive side and split");
        for (general, old, label) in [
            (at.real.0, gated.real, "real"),
            (at.reciprocal.0, gated.reciprocal, "reciprocal"),
            (at.background, gated.background, "background"),
        ] {
            assert!(
                fabs(general - old) <= 1e-15 * (fabs(old) + 1.0),
                "at α = {} the {} half is {:+.15} against {:+.15}",
                alpha,
                label,
                general,
                old
            );
        }
        assert!(
            fabs(at.real.1) <= 1e-15 * (fabs(at.real.0) + 1.0)
                && fabs(at.reciprocal.1) <= 1e-15 * (fabs(at.reciprocal.0) + 1.0),
            "at α = {} the imaginary parts are {:.3e} and {:.3e}",
            alpha,
            at.real.1,
            at.reciprocal.1
        );
    }
}

/// **Time reversal: `I(−k) = conj I(k)`.** The real half's phases invert and the reciprocal half's index is
/// relabelled by the same shift, so both conjugate. This is what a basis of *real* functions buys, and it is the
/// gate that would fail first if a phase carried the wrong sign.
#[test]
fn time_reversal_conjugates_the_integral() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = split(side, 1.4, 4.0);
    let [a, b, c, d] = quadruple();
    for k in [[0.3, 0.2, 0.1], [1.1, -0.4, 0.7], [0.0, 0.9, 0.0]] {
        let forward = ewald_eri_at(&a, &b, &c, &d, &lattice, split, k)
            .expect("a positive side and split")
            .total();
        let backward = ewald_eri_at(&a, &b, &c, &d, &lattice, split, [-k[0], -k[1], -k[2]])
            .expect("a positive side and split")
            .total();
        let scale = fabs(forward.0) + fabs(forward.1) + 1.0;
        assert!(
            fabs(forward.0 - backward.0) <= 1e-13 * scale
                && fabs(forward.1 + backward.1) <= 1e-13 * scale,
            "I(k) = {:+.15}{:+.15}i against conj I(−k) = {:+.15}{:+.15}i",
            forward.0,
            forward.1,
            backward.0,
            backward.1
        );
    }
}

/// **A reciprocal lattice vector changes nothing.** `I(k + G) = I(k)` is Bloch periodicity, and it is a statement
/// about both halves at once: the real sum's phases are `e^{i2πn}` and the reciprocal sum's window shifts by one
/// index. A sign or a half-shift anywhere in the phases breaks it.
#[test]
fn a_reciprocal_lattice_vector_changes_nothing() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = split(side, 1.4, 4.0);
    let [a, b, c, d] = quadruple();
    let origin = ewald_eri_at(&a, &b, &c, &d, &lattice, split, [0.0; 3])
        .expect("a positive side and split")
        .total();
    for k in [[2.0 * PI / side, 0.0, 0.0], [0.0, 0.0, -2.0 * PI / side]] {
        let shifted = ewald_eri_at(&a, &b, &c, &d, &lattice, split, k)
            .expect("a positive side and split")
            .total();
        let scale = fabs(origin.0) + fabs(origin.1) + 1.0;
        assert!(
            fabs(shifted.0 - origin.0) <= 1e-11 * scale
                && fabs(shifted.1 - origin.1) <= 1e-11 * scale,
            "the integral moved by {:+.3e}{:+.3e}i across a reciprocal lattice vector",
            shifted.0 - origin.0,
            shifted.1 - origin.1
        );
    }
}

/// **Periodicity survives the shift a caller builds, not only the shift this module builds.** The gate above
/// shifts by exactly one reciprocal spacing written with the same expression the reciprocal loop uses, so its
/// subtraction is exactly zero and the `|G + k| = 0` branch is always taken. A mesh writes `n·(2π/side)`, and at
/// `side = 3` with `n = 5` that differs from the internal `2πm/side` by 1.8e−15: before #340 that residual sent
/// the term through the `1/g²` it has no right to and the integral came back at 3e29 instead of its limit.
///
/// The indices are the ones a mesh or a zone-folding produces, `n = 1, 2, 3` were already exact by luck, and the
/// band that makes 5 behave like 1 is 1e−14 of a reciprocal spacing — a hundred times below any `k` a calculation
/// states and a hundred times above the arithmetic's own residual.
#[test]
fn a_reciprocal_lattice_vector_changes_nothing_at_any_index() {
    let side = 3.0;
    let lattice = Lattice::cubic(side);
    let split = split(side, 1.4, 5.0);
    let [a, b, c, d] = quadruple();
    let origin = ewald_eri_at(&a, &b, &c, &d, &lattice, split, [0.0; 3])
        .expect("a positive side and split")
        .total();
    for n in [1.0, 2.0, 3.0, 5.0, 7.0] {
        let k = [n * (2.0 * PI / side), 0.0, 0.0];
        let shifted = ewald_eri_at(&a, &b, &c, &d, &lattice, split, k)
            .expect("a positive side and split")
            .total();
        let scale = fabs(origin.0) + fabs(origin.1) + 1.0;
        assert!(
            fabs(shifted.0 - origin.0) <= 1e-10 * scale
                && fabs(shifted.1 - origin.1) <= 1e-10 * scale,
            "at n = {n} the integral moved by {:+.3e}{:+.3e}i across a reciprocal lattice vector",
            shifted.0 - origin.0,
            shifted.1 - origin.1
        );
    }
}

/// **A broken order is refused, not a panic.** `Split`'s fields are public, so a caller can build an order the
/// Legendre rule cannot be built for, and `gauss_legendre` panics on it. The refusal is here, before the sum.
#[test]
fn an_order_the_rule_cannot_build_is_refused() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let [a, b, c, d] = quadruple();
    let good = split(side, 1.4, 4.0);
    for order in [0usize, MAX_QUADRATURE + 1] {
        let broken = Split { order, ..good };
        assert!(
            matches!(
                ewald_eri_at(&a, &b, &c, &d, &lattice, broken, [0.0; 3]).err(),
                Some(EwaldError::Order { .. })
            ),
            "order {order} was not refused"
        );
    }
    assert!(
        ewald_eri_at(&a, &b, &c, &d, &lattice, good, [0.0; 3]).is_ok(),
        "a good split was refused"
    );
}

/// **A primitive the tables cannot hold is refused.** Four `s` functions are the case every gate above uses, and
/// the failure mode this replaces is a slice panic (`i + j` past `MAX_MOMENT`) or a silent `NaN` (an exponent of
/// zero, which makes `γ` zero before any check could see it).
#[test]
fn a_primitive_the_tables_cannot_hold_is_refused() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = split(side, 1.4, 4.0);
    let good = Primitive::s([0.0; 3], 1.0);
    let zero_exponent = Primitive::s([0.0; 3], 0.0);
    let out_of_table = Primitive {
        centre: [0.0; 3],
        alpha: 1.0,
        i: 7,
        j: 0,
        k: 0,
    };
    for broken in [zero_exponent, out_of_table] {
        assert!(
            matches!(
                ewald_eri_at(&good, &good, &broken, &good, &lattice, split, [0.0; 3]).err(),
                Some(EwaldError::Primitive { .. })
            ),
            "a primitive with α = {} and powers {:?} was not refused",
            broken.alpha,
            [broken.i, broken.j, broken.k]
        );
    }
}

/// **The integral is `α`-free off the zone centre too.** B3.16 gated the split at `k = 0`; the phases are the new
/// arithmetic, and a phase that mixed `k` into one half and not the other would leave an `α`-dependence that has
/// nowhere to cancel.
#[test]
fn the_integral_is_alpha_free_at_nonzero_k() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let [a, b, c, d] = quadruple();
    let k = [0.3, 0.2, 0.1];
    let mut lowest = f64::INFINITY;
    let mut highest = f64::NEG_INFINITY;
    for alpha in [1.0, 2.0] {
        let total = ewald_eri_at(&a, &b, &c, &d, &lattice, split(side, alpha, 4.0), k)
            .expect("a positive side and split")
            .total();
        let magnitude = sqrt(total.0 * total.0 + total.1 * total.1);
        if magnitude < lowest {
            lowest = magnitude;
        }
        if magnitude > highest {
            highest = magnitude;
        }
    }
    assert!(
        highest - lowest <= 1e-9 * (highest + 1.0),
        "the magnitude moves by {:.3e} between splits",
        highest - lowest
    );
}

/// **The background belongs to the point where `|G + k|` vanishes.** Nonzero at the zone centre, the *same* number
/// at a reciprocal lattice vector — that is the point being in the window again — and **exactly zero** elsewhere,
/// including at `k = 10⁻⁶`, where the term is not small but absent.
#[test]
fn the_background_belongs_to_the_point_where_g_vanishes() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = split(side, 1.4, 4.0);
    let [a, b, c, d] = quadruple();
    let centre = ewald_eri_at(&a, &b, &c, &d, &lattice, split, [0.0; 3]);
    let centre = centre.expect("a positive side and split");
    assert!(
        fabs(centre.background) > 1e-6,
        "the background at the zone centre is {:.3e}, too small to gate",
        centre.background
    );
    let alias = ewald_eri_at(&a, &b, &c, &d, &lattice, split, [2.0 * PI / side, 0.0, 0.0]);
    let alias = alias.expect("a positive side and split");
    assert!(
        fabs(alias.background - centre.background) <= 1e-15 * fabs(centre.background),
        "the alias carried {:.3e} against the centre's {:.3e}",
        alias.background,
        centre.background
    );
    for k in [[0.3, 0.2, 0.1], [1e-6, 0.0, 0.0]] {
        let off = ewald_eri_at(&a, &b, &c, &d, &lattice, split, k);
        let off = off.expect("a positive side and split");
        assert_eq!(
            off.background, 0.0,
            "a wavevector of {:?} still carried a background of {:.3e}",
            k, off.background
        );
    }
}

/// **The pairs transpose without conjugating.** `I_k(ab, cd) = I_{−k}(cd, ab)`: one integration by parts and one
/// relabelling of the image sum, and the two signs cancel exactly. The conjugation lives in time reversal,
/// `I_{−k}(ab, cd) = conj I_k(ab, cd)`, which is a different statement — asserting both at once is a contradiction,
/// and this gate caught that it had been.
#[test]
fn the_two_pairs_and_the_wavevector_transpose() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = split(side, 1.4, 4.0);
    let [a, b, c, d] = quadruple();
    let k = [0.4, -0.2, 0.3];
    let forward = ewald_eri_at(&a, &b, &c, &d, &lattice, split, k)
        .expect("a positive side and split")
        .total();
    let swapped = ewald_eri_at(&c, &d, &a, &b, &lattice, split, [-k[0], -k[1], -k[2]])
        .expect("a positive side and split")
        .total();
    let scale = fabs(forward.0) + fabs(forward.1) + 1.0;
    assert!(
        fabs(forward.0 - swapped.0) <= 1e-13 * scale,
        "(ab|cd)_k has a real part of {:+.15} against (cd|ab)_(−k)'s {:+.15}",
        forward.0,
        swapped.0
    );
    assert!(
        fabs(forward.1 - swapped.1) <= 1e-13 * scale,
        "(ab|cd)_k has an imaginary part of {:+.15} against (cd|ab)_(−k)'s {:+.15}",
        forward.1,
        swapped.1
    );
}

/// **A wavevector that is not finite is refused**, rather than turned into a phase of NaN and a matrix nobody can
/// read.
#[test]
fn a_wavevector_that_is_not_finite_is_refused() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let split = split(side, 1.4, 4.0);
    let [a, b, c, d] = quadruple();
    for k in [[f64::NAN, 0.0, 0.0], [0.0, f64::INFINITY, 0.0]] {
        let error = ewald_eri_at(&a, &b, &c, &d, &lattice, split, k);
        assert!(
            matches!(error, Err(EwaldError::Wavevector { .. })),
            "a wavevector of {:?} was accepted",
            k
        );
    }
}

/// **The reciprocal grid is cubically symmetric.** The half-grid is enumerated shell by shell over cube faces,
/// and the three `p` components' pair tensors in a cubic cell are one number apiece by cubic symmetry — a face
/// counted twice or never enumerated breaks them apart. That is not hypothetical: the x faces were pushed
/// twice and the y faces never, which left every `p` diagonal of diamond's Fock matrix wrong by tenths of a
/// hartree (and the `s` blocks by their share) while every self-consistency gate stayed green, because a wrong
/// grid is still a consistent one. This pins the symmetry the enumeration owes, on the assembly's own tensor.
#[test]
fn the_reciprocal_grid_is_cubically_symmetric() {
    let side = 5.0;
    let lattice = Lattice::cubic(side);
    let basis = [
        Function::new(&[Primitive::s([0.0; 3], 3.0)], &[1.0]),
        Function::new(&[Primitive::p([0.0; 3], 1.0, 0)], &[1.0]),
        Function::new(&[Primitive::p([0.0; 3], 1.0, 1)], &[1.0]),
        Function::new(&[Primitive::p([0.0; 3], 1.0, 2)], &[1.0]),
    ];
    let sites = [Site {
        at: [0.0; 3],
        charge: 6.0,
        ecp: None,
    }];
    let assembly =
        LatticeAssembly::build(&basis, &sites, &lattice, split(side, 0.9, 2.0)).expect("assembly");
    let eri = &assembly.eri;
    let tensor = |a: usize, b: usize, c: usize, d: usize| eri[pair_index(a, b)][pair_index(c, d)];
    // (axis, axis | axis, axis) for the three p components: one number by cubic symmetry.
    let reference = tensor(1, 1, 1, 1);
    assert!(reference > 0.0, "the px self-tensor is {reference}");
    for axis in [2usize, 3] {
        let value = tensor(axis, axis, axis, axis);
        assert!(
            fabs(value - reference) < 1e-11 * fabs(reference),
            "p axis {axis} self-tensor {value} against px {reference}"
        );
    }
    // The mixed s-p pairs and the p-p cross pairs owe the same symmetry.
    for (label, value) in [
        ("sy|sy", tensor(0, 2, 0, 2)),
        ("sz|sz", tensor(0, 3, 0, 3)),
        ("py,pz", tensor(2, 3, 2, 3)),
    ] {
        let reference = if label == "py,pz" {
            tensor(1, 2, 1, 2)
        } else {
            tensor(0, 1, 0, 1)
        };
        assert!(
            fabs(value - reference) < 1e-11 * (fabs(reference) + 1e-30),
            "{label} tensor {value} against its px counterpart {reference}"
        );
    }
}
