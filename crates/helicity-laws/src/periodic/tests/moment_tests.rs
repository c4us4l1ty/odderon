use super::*;

/// A primitive with its powers written out: a moment carries a shape, and `s`, `p` and `d` are three of them.
fn primitive(centre: [f64; 3], alpha: f64, powers: [u32; 3]) -> Primitive {
    Primitive {
        centre,
        alpha,
        i: powers[0],
        j: powers[1],
        k: powers[2],
    }
}

/// One row of the reference table: two primitives, the charge's centre, the screen, and the integral.
struct Case {
    label: &'static str,
    a: ([f64; 3], [u32; 3], f64),
    b: ([f64; 3], [u32; 3], f64),
    c: [f64; 3],
    alpha: f64,
    wanted: f64,
}

/// **The expansion of a pair is the pair.** `(x−A)^i (x−B)^j = Σ_s a_s (x−P)^s` is three lines of binomial, and
/// this is what holds those three lines to the polynomial they claim to be: both sides evaluated at points that
/// are not the centres, for eight shapes up to `f`, gate 1e−11 relative. The residue is **4.8e−13**, at `f`–`p`,
/// where the sum of terms cancels by two orders — not an error but the reason the gate is not 1e−14. A moment
/// with a wrong expansion would still be a smooth function of `α`, so nothing downstream necessarily notices.
#[test]
fn the_expansion_of_a_pair_is_the_pair() {
    let mut worst = 0.0f64;
    let mut worst_at = "";
    for (i, j, label) in [
        (0u32, 0u32, "s–s"),
        (1, 0, "p–s"),
        (0, 2, "s–d"),
        (1, 1, "p–p"),
        (2, 0, "d–s"),
        (2, 2, "d–d"),
        (3, 1, "f–p"),
        (1, 3, "p–f"),
    ] {
        let (pa, pb) = (0.37, -0.21);
        let mut coef = [0.0; MAX_MOMENT + 1];
        let count = pair_monomials(i, j, pa, pb, &mut coef);
        for u in [-1.3, -0.4, 0.0, 0.55, 2.1] {
            let mut sum = 0.0;
            for (s, coefficient) in coef.iter().enumerate().take(count) {
                sum += *coefficient * integer_power(u, s as u32);
            }
            let exact = integer_power(u + pa, i) * integer_power(u + pb, j);
            let scale = if exact == 0.0 { 1.0 } else { fabs(exact) };
            let residue = fabs(sum - exact) / scale;
            if residue > worst {
                worst = residue;
                worst_at = label;
            }
        }
    }
    assert!(
        worst < 1e-11,
        "the expansion of {} is off by {:.3e} relative",
        worst_at,
        worst
    );
}

/// **The `s` case is [`screened_pair`]'s, and that function was gated against a different integral.** No new
/// reference is involved here: two `s` functions *are* the merged Gaussian, so the moment has to be the removed
/// term times `(π/γ)^{3/2}`. The three sets put the screen inside the cloud and outside it, and the third is
/// off-axis with different exponents on the two centres.
#[test]
fn the_moment_of_an_s_pair_is_the_pairs_screen() {
    let sets = [
        (
            1.0,
            [0.0, 0.0, 0.0],
            1.0,
            [0.30, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            0.9,
        ),
        (
            3.0,
            [0.0, 0.0, 0.0],
            0.5,
            [0.30, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            12.0,
        ),
        (
            1.4,
            [0.1, 0.2, 0.3],
            0.7,
            [0.9, 0.1, -0.2],
            [0.4, 0.0, 0.1],
            2.2,
        ),
    ];
    let mut worst = 0.0f64;
    for (aa, ca, ab, cb, cc, alpha) in sets {
        let a = Primitive::s(ca, aa);
        let b = Primitive::s(cb, ab);
        let gamma = aa + ab;
        let mut beta2 = 0.0;
        for (axis, left) in ca.iter().enumerate() {
            let p = (aa * *left + ab * cb[axis]) / gamma;
            let d = p - cc[axis];
            beta2 += d * d;
        }
        let beta = sqrt(beta2);
        let whole = if beta < 1e-12 {
            2.0 * sqrt(gamma / PI)
        } else {
            (1.0 - erfc(sqrt(gamma) * beta)) / beta
        };
        let expected =
            pow_of(PI / gamma, 1.5) * (whole - screened_pair(alpha, gamma, beta, QUADRATURE_ORDER));
        let moment = screened_moment(&a, &b, cc, alpha, QUADRATURE_ORDER);
        let residue = fabs(moment - expected) / fabs(expected);
        if residue > worst {
            worst = residue;
        }
    }
    assert!(
        worst < 1e-13,
        "the s case of the moment is off by {:.3e}",
        worst
    );
}

/// **A `p` or a `d` pair against a quadrature that shares no arithmetic with this one.** Three-dimensional
/// Gauss–Hermite in the cloud frame: nodes and weights for `e^{−u²}`, and `K` removed from the product so that
/// the object is the one this function returns.
///
/// **These numbers replaced a set of wrong ones, and the way they were wrong is worth keeping.** The first
/// version of this table was produced by combining the tree's `gaussian::hermite` coefficients with the moment
/// formula below, and an independent quadrature built the same way agreed with it to 1e−14 — a gate that shared
/// its only questionable step with the thing it graded. `hermite` returns coefficients of the Hermite Gaussians
/// `Λ_t`, which carry a `1/2γ` inside them; the moment below is of plain monomials. Both sides of that
/// agreement were integrating the same wrong object. Writing the expansion out as monomials moved the `s`–`p`
/// case from −0.2579 to −0.2760 and the `p_xy`–`d_yz` case from 0.0226 to 0.0143 — 7 and 37 per cent. The
/// lesson is the one this tree keeps relearning: two implementations of one formula are one implementation.
///
/// Taken at 24 and 30
/// nodes the two agree to between **3e−15** and **1.4e−13**, so these are the integral rather than the rule's
/// own error, and the tree's value is held to **1e−11** against them.
///
/// The five shapes are not decoration. `s`–`p` and `p`–`p` put the polynomial on one side of the product and on
/// both; `d`–`d` reaches `t = 4` where the `(j−1)!!` and the `(−D t²/q)^{t−j}` both have to be right; and the
/// last two are off-axis with different exponents on the two centres, which is where an expansion that quietly
/// assumed `P_x − A_x = 0` or `α_a = α_b` stops being the integral.
#[test]
fn the_moment_of_a_p_or_d_pair_is_the_moment() {
    let cases = [
        Case {
            label: "s–p_x",
            a: ([0.0, 0.0, 0.0], [0, 0, 0], 1.0),
            b: ([0.30, 0.0, 0.0], [1, 0, 0], 1.0),
            c: [0.0, 0.0, 0.0],
            alpha: 0.9,
            wanted: -0.276_037_924_455_356_46,
        },
        Case {
            label: "p_x–p_x",
            a: ([0.0, 0.0, 0.0], [1, 0, 0], 1.0),
            b: ([0.30, 0.0, 0.0], [1, 0, 0], 1.0),
            c: [0.0, 0.0, 0.0],
            alpha: 0.9,
            wanted: 0.342_494_541_384_366_9,
        },
        Case {
            label: "d_xx–d_xx",
            a: ([0.0, 0.0, 0.0], [2, 0, 0], 1.0),
            b: ([0.30, 0.0, 0.0], [2, 0, 0], 1.0),
            c: [0.15, 0.0, 0.0],
            alpha: 1.0,
            wanted: 0.254_850_146_920_926_4,
        },
        Case {
            label: "p_z–d_xz",
            a: ([0.1, 0.2, 0.0], [0, 0, 1], 7.0),
            b: ([0.55, 0.0, 0.3], [1, 0, 1], 0.6),
            c: [0.2, 0.1, 0.1],
            alpha: 1.1,
            wanted: -0.006_945_708_570_278_394,
        },
        Case {
            label: "p_xy–d_yz",
            a: ([0.0, 0.0, 0.0], [1, 1, 0], 1.2),
            b: ([0.40, 0.10, 0.0], [0, 1, 2], 0.8),
            c: [0.05, 0.05, 0.1],
            alpha: 1.3,
            wanted: 0.014_250_944_499_666,
        },
    ];
    let mut worst = 0.0f64;
    let mut worst_at = "";
    for case in cases {
        let a = primitive(case.a.0, case.a.2, case.a.1);
        let b = primitive(case.b.0, case.b.2, case.b.1);
        let moment = screened_moment(&a, &b, case.c, case.alpha, QUADRATURE_ORDER);
        let residue = fabs(moment - case.wanted) / fabs(case.wanted);
        if residue > worst {
            worst = residue;
            worst_at = case.label;
        }
    }
    assert!(
        worst < 1e-11,
        "{} is off by {:.3e} from the Gauss–Hermite reference",
        worst_at,
        worst
    );
}

/// **The screen vanishes with its parameter, and quadratically rather than slowly.** `erf(αr)/r → 2α/√π` as
/// `α → 0`, so the moment is linear in `α` with a coefficient that is the density's own integral — which means
/// `moment(α)/α` has to stop moving, and it is the one limit here that no table can be wrong about because it
/// is a property of the kernel rather than of a pair. At `α = 1e−4` and `1e−6` the quotients agree to **2.4e−9**
/// for the `s`–`p` pair above.
#[test]
fn the_moment_vanishes_with_the_screen() {
    let a = Primitive::s([0.0, 0.0, 0.0], 1.0);
    let b = Primitive::p([0.30, 0.0, 0.0], 1.0, 0);
    let c = [0.0, 0.0, 0.0];
    let coarse = screened_moment(&a, &b, c, 1e-4, QUADRATURE_ORDER) / 1e-4;
    let fine = screened_moment(&a, &b, c, 1e-6, QUADRATURE_ORDER) / 1e-6;
    assert!(
        fabs(coarse - fine) < 1e-8 * fabs(fine),
        "the quotient moved from {:.15} to {:.15}",
        coarse,
        fine
    );
    // And it is the screen that is small, not the pair: the same moment at α = 1 is of order 1e−1.
    let one = screened_moment(&a, &b, c, 1.0, QUADRATURE_ORDER);
    assert!(
        fabs(one) > 1e-2,
        "α = 1 gave {:.3e}, so the limit is empty",
        one
    );
}

/// **A shift of the cell moves nothing.** `A`, `B` and `C` all translated by the same vector leave the integral
/// where it was, because it depends on the pair only through `P − C` — and this is the gate for the `D = P − C`
/// arithmetic, which is the one line of the derivation that is easy to write with the wrong centre in it.
#[test]
fn a_shift_of_the_cell_moves_nothing() {
    let shift = [0.37, -0.22, 0.61];
    let cases = [
        (
            [0.0, 0.0, 0.0],
            [1, 0, 0],
            1.0,
            [0.30, 0.0, 0.0],
            [1, 0, 0],
            0.9,
        ),
        (
            [0.1, 0.2, 0.0],
            [0, 0, 1],
            7.0,
            [0.55, 0.0, 0.3],
            [1, 0, 1],
            1.1,
        ),
        (
            [0.0, 0.0, 0.0],
            [1, 1, 0],
            1.2,
            [0.40, 0.10, 0.0],
            [0, 1, 2],
            1.3,
        ),
    ];
    let mut worst = 0.0f64;
    for (ca, pa, aa, cb, pb, alpha) in cases {
        let c = [0.05, 0.05, 0.1];
        let mut moved = [[0.0; 3]; 3];
        for (slot, centre) in [ca, cb, c].iter().enumerate() {
            for (axis, value) in centre.iter().enumerate() {
                moved[slot][axis] = *value + shift[axis];
            }
        }
        let a = primitive(ca, aa, pa);
        let b = primitive(cb, aa, pb);
        let here = screened_moment(&a, &b, c, alpha, QUADRATURE_ORDER);
        let there = screened_moment(
            &primitive(moved[0], aa, pa),
            &primitive(moved[1], aa, pb),
            moved[2],
            alpha,
            QUADRATURE_ORDER,
        );
        if fabs(here - there) > worst {
            worst = fabs(here - there);
        }
    }
    assert!(worst < 1e-14, "a shift moved the moment by {:.3e}", worst);
}

/// **`screened_nuclear` is [`nuclear`] plus the moment, and for two `s` functions that is [`screened_pair`].**
/// This holds the composition — the sign, the `N_a N_b`, and the `K` that [`screened_moment`] deliberately does
/// not carry — against a function gated by a different derivation. Forget `K` and the residue is 4.4 per cent;
/// forget a norm and it is a factor of two; get the sign of the screen's subtraction backwards and it is the
/// whole thing.
#[test]
fn the_screened_attraction_is_the_nuclear_one_plus_the_moment() {
    let charge = 1.0;
    let sets = [
        (
            1.0,
            [0.0, 0.0, 0.0],
            1.2,
            [0.30, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            0.9,
        ),
        (
            3.0,
            [0.0, 0.0, 0.0],
            0.5,
            [0.30, 0.0, 0.0],
            [0.4, 0.0, 0.2],
            2.2,
        ),
    ];
    let mut worst = 0.0f64;
    for (aa, ca, ab, cb, cc, alpha) in sets {
        let a = Primitive::s(ca, aa);
        let b = Primitive::s(cb, ab);
        let gamma = aa + ab;
        let mut separation = 0.0;
        let mut beta2 = 0.0;
        for (axis, left) in ca.iter().enumerate() {
            let delta = *left - cb[axis];
            separation += delta * delta;
            let p = (aa * *left + ab * cb[axis]) / gamma;
            let d = p - cc[axis];
            beta2 += d * d;
        }
        let beta = sqrt(beta2);
        let k = exp(-aa * ab / gamma * separation);
        let screened = screened_nuclear(&a, &b, charge, cc, alpha, QUADRATURE_ORDER);
        let expected = -charge
            * a.norm()
            * b.norm()
            * k
            * pow_of(PI / gamma, 1.5)
            * screened_pair(alpha, gamma, beta, QUADRATURE_ORDER);
        let residue = fabs(screened - expected) / fabs(expected);
        if residue > worst {
            worst = residue;
        }
    }
    assert!(
        worst < 1e-11,
        "the composition is off by {:.3e} from screened_pair",
        worst
    );
    // The unscreened end is `nuclear` itself: at α = 0 there is no screen and no new arithmetic.
    let a = Primitive::s([0.0, 0.0, 0.0], 1.0);
    let b = Primitive::s([0.30, 0.0, 0.0], 1.0);
    let still = screened_nuclear(&a, &b, charge, [0.0; 3], 0.0, QUADRATURE_ORDER);
    let plain = nuclear(&a, &b, charge, [0.0; 3]);
    assert!(
        fabs(still - plain) < 1e-15 * fabs(plain),
        "the α = 0 end is {:.15} against nuclear's {:.15}",
        still,
        plain
    );
}
