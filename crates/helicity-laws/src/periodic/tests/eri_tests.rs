use super::*;

/// One row of the reference table: four `s` primitives as `(centre, exponent)`, the screen, and the integral.
struct Case {
    label: &'static str,
    a: ([f64; 3], f64),
    b: ([f64; 3], f64),
    c: ([f64; 3], f64),
    d: ([f64; 3], f64),
    alpha: f64,
    wanted: f64,
}

/// The three geometries the table and the reach test share, in the order they are used.
fn cases() -> [Case; 3] {
    [
        Case {
            label: "overlapped",
            a: ([0.0, 0.0, 0.0], 0.9),
            b: ([0.2, 0.0, 0.0], 1.1),
            c: ([0.1, 0.3, 0.0], 0.7),
            d: ([0.5, 0.0, 0.2], 0.8),
            alpha: 1.0,
            wanted: 0.230_925_058_468_783_58,
        },
        Case {
            label: "separated",
            a: ([0.0, 0.0, 0.0], 1.4),
            b: ([0.3, 0.0, 0.0], 1.4),
            c: ([2.0, 0.0, 0.0], 1.0),
            d: ([2.4, 0.2, 0.0], 1.0),
            alpha: 1.0,
            wanted: 0.013_023_028_856_664_8,
        },
        Case {
            label: "tight",
            a: ([0.0, 0.0, 0.0], 12.0),
            b: ([0.05, 0.0, 0.0], 12.0),
            c: ([0.9, 0.0, 0.0], 9.0),
            d: ([0.95, 0.0, 0.0], 9.0),
            alpha: 2.5,
            wanted: 0.013_033_775_090_089_128,
        },
    ]
}

/// Shorthand for the four-primitive call, which is otherwise eight arguments of punctuation.
fn screened(case: &Case, alpha: f64, order: usize) -> f64 {
    screened_eri(
        &Primitive::s(case.a.0, case.a.1),
        &Primitive::s(case.b.0, case.b.1),
        &Primitive::s(case.c.0, case.c.1),
        &Primitive::s(case.d.0, case.d.1),
        alpha,
        order,
    )
}

/// **The screened ERI against three routes that share nothing with it.**
///
/// The number in each row was produced by, and agreed across, three separate computations: the `t`-integral
/// above; a three-dimensional Gauss–Hermite over `r₁` of the density times [`screened_pair`], which eliminates
/// the second centre analytically (48 nodes per axis, stable from 16 to 24); and a one-dimensional bipolar
/// reduction that folds the six-dimensional integral to a radial quadrature with the inner integral closed —
/// no `screened_pair`, no `t`, no cubature. Those three agree to between **5.5e−15** and **3.0e−14**, and the
/// tree is held to 1e−11 against the second of them.
#[test]
fn the_screened_eri_is_three_routes_to_one_number() {
    let mut worst = 0.0f64;
    let mut worst_at = "";
    for case in cases() {
        let value = screened(&case, case.alpha, QUADRATURE_ORDER);
        let residue = fabs(value - case.wanted) / fabs(case.wanted);
        if residue > worst {
            worst = residue;
            worst_at = case.label;
        }
    }
    assert!(
        worst < 1e-11,
        "the {} case is off by {:.3e} from the Gauss–Hermite reference",
        worst_at,
        worst
    );
}

/// **The four indices may be permuted the way the physics says.** `(ab|cd) = (cd|ab)` holds for the definition
/// and has to survive the split — the two pair exponents `γ` and `ρ` change roles across the `t` quadrature,
/// and `(ba|dc)` reverses both Hermite expansions. Residues **9.6e−16, 4.3e−15, 5.1e−14**, gate 1e−12.
#[test]
fn the_screened_eri_does_not_know_which_pair_is_first() {
    let mut worst = 0.0f64;
    for case in cases() {
        let value = screened(&case, case.alpha, QUADRATURE_ORDER);
        let swapped = screened_eri(
            &Primitive::s(case.c.0, case.c.1),
            &Primitive::s(case.d.0, case.d.1),
            &Primitive::s(case.a.0, case.a.1),
            &Primitive::s(case.b.0, case.b.1),
            case.alpha,
            QUADRATURE_ORDER,
        );
        let reversed = screened_eri(
            &Primitive::s(case.b.0, case.b.1),
            &Primitive::s(case.a.0, case.a.1),
            &Primitive::s(case.d.0, case.d.1),
            &Primitive::s(case.c.0, case.c.1),
            case.alpha,
            QUADRATURE_ORDER,
        );
        let residue = fabs(value - swapped) / fabs(value);
        if residue > worst {
            worst = residue;
        }
        let residue = fabs(value - reversed) / fabs(value);
        if residue > worst {
            worst = residue;
        }
    }
    assert!(
        worst < 1e-12,
        "a permutation moved the integral by {:.3e}",
        worst
    );
}

/// **The order is measured, not inherited.** The `s`-pair kernel was measured at order 40 and that carried this
/// far; here the same order against a twelve-times-finer rule (120) agrees to **9.6e−16, 3.0e−14, 5.1e−14**,
/// gate 1e−11. The `t` integrand of a four-centre integral is narrower than the three-dimensional one it
/// replaces, so this is the place a coarser order would have shown up first.
#[test]
fn the_t_quadrature_is_converged_at_the_module_order() {
    let mut worst = 0.0f64;
    for case in cases() {
        let coarse = screened(&case, case.alpha, QUADRATURE_ORDER);
        let fine = screened(&case, case.alpha, 120);
        let residue = fabs(coarse - fine) / fabs(coarse);
        if residue > worst {
            worst = residue;
        }
    }
    assert!(worst < 1e-11, "order 40 against 120 moved by {:.3e}", worst);
}

/// **What the screen swallows, and what it does not.** A tight pair at `α = 8` keeps **1.067e−4** of its
/// unscreened integral and a diffuse one keeps **6.363e−3** — the same comparison of lengths the `s`-pair gate
/// makes, one dimension up. Three things are asserted: every screened value is below the unscreened one (the
/// screen can only remove attraction), the kept fraction falls as `α` rises, and the diffuse pair keeps more
/// than the tight one at the same `α`.
#[test]
fn the_screen_swallows_a_tight_pair_and_not_a_diffuse_one() {
    let all = cases();
    let tight = &all[2];
    let diffuse = &all[0];
    let whole_tight = eri(
        &Primitive::s(tight.a.0, tight.a.1),
        &Primitive::s(tight.b.0, tight.b.1),
        &Primitive::s(tight.c.0, tight.c.1),
        &Primitive::s(tight.d.0, tight.d.1),
    );
    let whole_diffuse = eri(
        &Primitive::s(diffuse.a.0, diffuse.a.1),
        &Primitive::s(diffuse.b.0, diffuse.b.1),
        &Primitive::s(diffuse.c.0, diffuse.c.1),
        &Primitive::s(diffuse.d.0, diffuse.d.1),
    );
    let mut previous = fabs(whole_tight);
    for alpha in [1.0, 2.5, 8.0] {
        let kept = fabs(screened(tight, alpha, QUADRATURE_ORDER));
        assert!(
            kept < previous,
            "α = {} kept {:.3e}, above the previous",
            alpha,
            kept
        );
        previous = kept;
    }
    let tight_eight = fabs(screened(tight, 8.0, QUADRATURE_ORDER)) / fabs(whole_tight);
    let diffuse_eight = fabs(screened(diffuse, 8.0, QUADRATURE_ORDER)) / fabs(whole_diffuse);
    assert!(
        tight_eight < 3e-4,
        "a tight pair kept {:.3e} of its integral at α = 8",
        tight_eight
    );
    assert!(
        diffuse_eight > 3e-3,
        "a diffuse pair kept {:.3e} of its integral at α = 8",
        diffuse_eight
    );
}
