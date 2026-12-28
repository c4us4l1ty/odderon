use super::ewald_tests::rock_salt;
use super::*;

/// `x^k` without `powf`, which the kernel does not have and a gate on a quadrature does not need.
fn power(x: f64, k: u32) -> f64 {
    let mut result = 1.0;
    for _ in 0..k {
        result *= x;
    }
    result
}

/// A one-primitive `s` function, so that the pair density's exponent is exactly twice its exponent.
fn shell(centre: [f64; 3], alpha: f64) -> Function {
    Function::new(&[Primitive::s(centre, alpha)], &[1.0])
}

/// **The rule is exact on every polynomial it is supposed to be exact on.** Gauss–Legendre with `n` nodes
/// integrates degree `2n − 1` exactly; at twenty-four nodes that is forty-seven degrees, and the residues are the
/// last bit of each rather than a fitted error. This is the gate that replaces a table of nodes: a transposed
/// weight or a node at the wrong end fails it, and no external data is involved.
#[test]
fn the_rule_is_exact_on_polynomials() {
    let order = 24;
    let mut nodes = [0.0; MAX_QUADRATURE];
    let mut weights = [0.0; MAX_QUADRATURE];
    gauss_legendre(order, &mut nodes, &mut weights);
    assert!(
        fabs(nodes[0] + nodes[order - 1]) < 1e-15,
        "the rule is not symmetric: {:.17} and {:.17}",
        nodes[0],
        nodes[order - 1]
    );
    let mut worst = 0.0;
    for degree in 0..(2 * order) {
        let mut total = 0.0;
        for (node, weight) in nodes.iter().zip(weights.iter()).take(order) {
            total += *weight * power(*node, degree as u32);
        }
        let wanted = if degree % 2 == 0 {
            2.0 / (degree + 1) as f64
        } else {
            0.0
        };
        if fabs(total - wanted) > worst {
            worst = fabs(total - wanted);
        }
    }
    assert!(worst < 1e-14, "worst residue {:.2e} over 47 degrees", worst);
}

/// **The screened kernel's quadrature, measured rather than asserted.** The residue against an order-120 rule at
/// the order this module uses, for five parameter sets — four of them inside the range the lattice tests use and
/// one (`α = 2.5`, `γ = 0.3`, `β = 3.0`, a diffuse cloud far from the charge) deliberately outside it, where the
/// integrand is hardest. Measured: 1e−15 or better on the first four, **5.4e−13** on the fifth, against a gate of
/// 1e−11. The assertions after the loop guard the pieces the integrand is now integrated in: at twelve points the
/// hard case is within 2.3e-12 of forty, and at `β = 30` — where the unsplit rule's error *grew* with separation
/// and reached 1.4e-4 of pure noise against a true value of zero — twelve points return noise under 1e-12. The
/// pieces, not the order, do the resolving.
#[test]
fn the_screened_kernel_converges() {
    let cases = [
        (0.9, 1.4, 0.6),
        (0.9, 120.0, 0.5),
        (0.6, 0.4, 1.2),
        (1.2, 20.0, 0.0),
        (2.5, 0.3, 3.0),
    ];
    for (alpha, gamma, beta) in cases {
        let reference = screened_pair(alpha, gamma, beta, 120);
        let chosen = screened_pair(alpha, gamma, beta, QUADRATURE_ORDER);
        assert!(
            fabs(chosen - reference) < 1e-11 * fabs(reference),
            "alpha {} gamma {} beta {}: {:.16} against {:.16}",
            alpha,
            gamma,
            beta,
            chosen,
            reference
        );
    }
    let coarse = screened_pair(2.5, 0.3, 3.0, 12);
    let fine = screened_pair(2.5, 0.3, 3.0, QUADRATURE_ORDER);
    assert!(
        fabs(coarse - fine) < 1e-11,
        "twelve points are {:.2e} from forty at the hard case — the pieces stopped resolving",
        fabs(coarse - fine)
    );
    let far = screened_pair(0.6, 1.0, 30.0, 12);
    assert!(
        fabs(far) < 1e-12,
        "at β = 30 the screened pair returned {far:.3e} where erfc(αβ)/β is zero to machine precision"
    );
}

/// **The two ends of the screen, and what its reach is measured against.** At `α = 0` nothing is removed and the
/// answer is the unscreened Gaussian potential `erf(√γ β)/β`, exactly. Past that, how much the screen takes is a
/// comparison of two lengths rather than a property of `α`: at `α = 12` a core-tight cloud at `β = 0.5` keeps
/// **1.1e−8** of its unscreened potential, while a valence-shell cloud of the same nominal distance keeps
/// **3.4e−3**, because its own width (0.85 bohr) is larger than the screening length (0.083) and its tail reaches
/// in to where `erfc` has not yet bitten. Both numbers are measured here, and the second is the one worth
/// remembering: a screen does not screen a cloud that is fatter than it is.
#[test]
fn the_screen_returns_the_whole_and_prices_its_reach() {
    let whole = screened_pair(0.0, 1.4, 0.6, QUADRATURE_ORDER);
    let expected = (1.0 - erfc(sqrt(1.4) * 0.6)) / 0.6;
    assert!(
        fabs(whole - expected) < 1e-15 * expected,
        "{:.17} against {:.17}",
        whole,
        expected
    );
    let tight = screened_pair(12.0, 120.0, 0.5, QUADRATURE_ORDER);
    let tight_whole = screened_pair(0.0, 120.0, 0.5, QUADRATURE_ORDER);
    assert!(
        tight > 0.0 && tight < 1e-6 * tight_whole,
        "a tight cloud kept {:.3e} of {:.3e}",
        tight,
        tight_whole
    );
    let diffuse = screened_pair(12.0, 1.4, 0.6, QUADRATURE_ORDER);
    let diffuse_whole = screened_pair(0.0, 1.4, 0.6, QUADRATURE_ORDER);
    let kept = diffuse / diffuse_whole;
    assert!(
        kept > 1e-4 && kept < 1e-2,
        "a diffuse cloud kept {:.3e} of its potential at alpha 12",
        kept
    );
}

/// **The split does not matter, and this is the gate that says so at machine precision.** Four values of `α` from
/// 0.9 to 2.2, two densities (a valence-shell one at `γ = 20` and a core-tight one at `γ = 120`) — the *same*
/// lattice potential each time, to a spread of **4.8e−14** and **6.0e−14** on numbers of order 1.6 and 8.9. A
/// missing `(γ/π)^{3/2}`, a doubled structure factor or a wrong `2π/V` moves these numbers in the first four
/// places; only arithmetic that cancels exactly leaves them alone.
#[test]
fn the_split_does_not_matter() {
    let sites = rock_salt();
    for gamma in [20.0, 120.0] {
        let mut values = [0.0; 4];
        for (slot, alpha) in [0.9, 1.2, 1.6, 2.2].iter().enumerate() {
            let split = Split {
                alpha: *alpha,
                images: 4,
                harmonics: 8,
                order: QUADRATURE_ORDER,
            };
            values[slot] =
                ewald_pair_potential([0.0; 3], gamma, &sites, &Lattice::cubic(1.0), split)
                    .expect("a neutral cell");
        }
        let mut low = values[0];
        let mut high = values[0];
        for value in values.iter() {
            if *value < low {
                low = *value;
            }
            if *value > high {
                high = *value;
            }
        }
        assert!(
            high - low < 1e-12,
            "gamma {}: {:.15} to {:.15}, spread {:.2e}",
            gamma,
            low,
            high,
            high - low
        );
    }
}

/// **Three image shells are converged, which is the whole point of the screen.** At `α = 1.2` and a core-tight
/// density, three shells and six agree to **1.9e−13** — where the *unscreened* sum needed ten shells to be
/// 2.8e−6 from its limit and sixteen to be 6.8e−8 from it. What the screen buys is not a better number, it is the
/// same number at a cutoff that does not have to grow.
#[test]
fn the_cutoff_is_converged_at_three_shells() {
    let sites = rock_salt();
    let three = Split {
        alpha: 1.2,
        images: 3,
        harmonics: 8,
        order: QUADRATURE_ORDER,
    };
    let six = Split {
        alpha: 1.2,
        images: 6,
        harmonics: 10,
        order: QUADRATURE_ORDER,
    };
    let near = ewald_pair_potential([0.0; 3], 120.0, &sites, &Lattice::cubic(1.0), three)
        .expect("neutral");
    let far =
        ewald_pair_potential([0.0; 3], 120.0, &sites, &Lattice::cubic(1.0), six).expect("neutral");
    assert!(
        fabs(near - far) < 1e-11,
        "three shells {:.15} against six {:.15}",
        near,
        far
    );
}

/// **And the screened sum is the same number as the unscreened one**, which is the cross-gate between the two
/// halves of this file: `lattice_potential` sums the raw `1/r` tail over six image shells (17 000 integrals), the
/// Ewald value is converged at three, and they agree to the accuracy the *unscreened* one has — **2.8e−6**, its
/// own truncation, which `the_point_charge_limit_reaches_the_madelung_value` already measures against `M/d`.
#[test]
fn the_screened_sum_reproduces_the_unscreened_one() {
    let sites = rock_salt();
    let tight = shell([0.0; 3], 60.0);
    let unscreened = lattice_potential(&tight, &tight, &sites, &Lattice::cubic(1.0), 6);
    let split = Split {
        alpha: 1.2,
        images: 3,
        harmonics: 8,
        order: QUADRATURE_ORDER,
    };
    let screened = ewald_pair_potential([0.0; 3], 120.0, &sites, &Lattice::cubic(1.0), split)
        .expect("neutral");
    assert!(
        fabs(screened - unscreened) < 1e-5,
        "screened {:.12} against unscreened {:.12}, residue {:.2e}",
        screened,
        unscreened,
        screened - unscreened
    );
}
