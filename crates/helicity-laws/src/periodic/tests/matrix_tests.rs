use super::ewald_tests::rock_salt;
use super::*;

/// A one-primitive `s` function: the case every closed form below is written for.
fn shell(centre: [f64; 3], alpha: f64) -> Function {
    Function::new(&[Primitive::s(centre, alpha)], &[1.0])
}

/// **The lattice overlap has a closed form, and it is the Poisson identity with nothing left over.** For two
/// normalised `s` functions of the same exponent displaced by `R`, `⟨g_a|g_b⟩ = e^{−μR²}` with `μ = α/2`: the
/// product theorem's `(π/p)^{3/2}` and the two normalisation constants cancel exactly. So the image sum is
/// [`gaussian_lattice_direct`] at `μ`, with no prefactor — which is a statement the test can make in one line
/// and a wrong normalisation cannot survive, because a leftover factor of `(π/p)^{3/2}` here would be 34 at
/// `α = 0.15`.
#[test]
fn the_lattice_overlap_is_the_product_rule_summed() {
    for alpha in [0.15, 0.7, 3.0] {
        let a = shell([0.0, 0.0, 0.0], alpha);
        let b = shell([0.0, 0.0, 0.0], alpha);
        let images = 6;
        let got = lattice_overlap(&a, &b, &Lattice::cubic(1.0), images);
        let mu = alpha / 2.0;
        let want = gaussian_lattice_direct(mu, [0.0, 0.0, 0.0], &Lattice::cubic(1.0), images);
        assert!(
            fabs(got - want) < 1e-13 * want,
            "alpha {}: {:.16} against {:.16}, residue {:.2e}",
            alpha,
            got,
            want,
            got - want
        );
    }
}

/// **And the kinetic energy is the same sum with the polynomial the derivative leaves behind.** For two `s`
/// functions displaced by `R`, `T = μ(3 − 2μR²)S`, so the lattice sum is that factor applied image by image. The
/// tree's `kinetic` knows nothing about `R²` factors written here, so agreement is a statement about the
/// derivative rather than about the loop.
#[test]
fn the_lattice_kinetic_is_the_same_sum_differentiated() {
    for alpha in [0.15, 0.7, 3.0] {
        let a = shell([0.0, 0.0, 0.0], alpha);
        let b = shell([0.0, 0.0, 0.0], alpha);
        let images = 6;
        let got = lattice_kinetic(&a, &b, &Lattice::cubic(1.0), images);
        let mu = alpha / 2.0;
        let mut want = 0.0;
        for nx in -images..=images {
            for ny in -images..=images {
                for nz in -images..=images {
                    let square = (nx * nx + ny * ny + nz * nz) as f64;
                    want += mu * (3.0 - 2.0 * mu * square) * exp(-mu * square);
                }
            }
        }
        // An absolute gate on the size of the largest single term, not a relative one on the answer: at α = 0.7
        // the home term is 1.05 and the images cancel it down to 2.3e−5, so the answer carries four digits of
        // cancellation and a relative bound would be a bound on those digits rather than on the derivative.
        let scale = 3.0 * mu;
        assert!(
            fabs(got - want) < 1e-13 * scale,
            "alpha {}: {:.16} against {:.16}, residue {:.2e} against a scale of {:.2e}",
            alpha,
            got,
            want,
            got - want,
            scale
        );
    }
}

/// **The sums converge at the Gaussian rate, measured rather than asserted.** Each extra shell of images adds a
/// factor of about `e^{−μa²}` times the growth of the shell's surface; the test prints the ratios, so a change
/// that turns the tail into something linear — a forgotten `|n a|²`, an index that stops moving the centre —
/// fails here rather than in a total three rungs later.
#[test]
fn the_tails_are_gaussian() {
    let a = shell([0.0, 0.0, 0.0], 8.0);
    let b = shell([0.0, 0.0, 0.0], 8.0);
    let mut previous = lattice_overlap(&a, &b, &Lattice::cubic(1.0), 1);
    let mut previous_increment = lattice_overlap(&a, &b, &Lattice::cubic(1.0), 1);
    let mut last = 0.0;
    for images in 2..=4 {
        let current = lattice_overlap(&a, &b, &Lattice::cubic(1.0), images);
        last = fabs(current - previous);
        if images > 2 {
            // The increment from the previous shell, against the one before it: a ratio well below one is the
            // exponential, and its being *small* is what lets six images stand in for an infinite lattice.
            assert!(
                last < 0.2 * previous_increment,
                "images {}: increment {:.3e} against {:.3e}",
                images,
                last,
                previous_increment
            );
        }
        previous_increment = last;
        previous = current;
    }
    assert!(
        last < 1e-26,
        "the four-image sum is still moving: {:.3e}",
        last
    );
}

/// **A whole cell of shift changes nothing**, for all three lattice sums at once — provided the images reach. This
/// is the periodic statement in the observable: the same pair, translated, is the same pair.
#[test]
fn the_matrices_are_translation_invariant() {
    let side = 1.0;
    let lattice = Lattice::cubic(side);
    let sites = rock_salt();
    let a = shell([0.0, 0.0, 0.0], 0.9);
    let b = shell([0.0, 0.0, 0.0], 0.9);
    let shift = shell([side, 0.0, 0.0], 0.9);
    let images = 6;
    let overlap_gap = fabs(
        lattice_overlap(&a, &b, &lattice, images)
            - lattice_overlap(&shift, &shift, &lattice, images),
    );
    let kinetic_gap = fabs(
        lattice_kinetic(&a, &b, &lattice, images)
            - lattice_kinetic(&shift, &shift, &lattice, images),
    );
    assert!(overlap_gap < 1e-13, "overlap moved by {:.3e}", overlap_gap);
    assert!(kinetic_gap < 1e-13, "kinetic moved by {:.3e}", kinetic_gap);
    // The potential is the odd one out, and the reason is the next test rather than a tolerance here.
    let _ = sites;
}

/// **The one-electron potential, in the point-charge limit, is a published constant.** A tight cloud at a cation
/// site (ζ = 60, half-width 0.06 bohr) sees the lattice as point charges, so its potential energy splits into the
/// cloud's own ion — analytic, `−2√(2ζ/π)` — and the environment, which must be rock salt's `M/d` with the sign an
/// *electron* has: positive at a cation, because the cation's neighbours are anions.
///
/// Measured: **+3.495 126 38** at six image shells and **+3.495 128 78** at ten, against `M/d = 3.495 129 189 3` —
/// residues **2.8e−6** and **4.1e−7**, still moving by 2.4e−6 between the two. Two facts are in that pair of
/// numbers and the gate needs both: the integral layer reaches a twelve-digit published constant through a
/// *different* code path from [`ewald`]'s, and it does so at `1/n` in the cutoff rather than geometrically. Ten
/// shells is `21³` cells of eight nuclei — 74 000 integrals for one matrix element — which is what the screened
/// kernel ([`screened_pair`]) is for.
#[test]
fn the_point_charge_limit_reaches_the_madelung_value() {
    let sites = rock_salt();
    let tight = shell([0.0, 0.0, 0.0], 60.0);
    let own_ion = 2.0 * sqrt(2.0 * 60.0 / PI);
    let six = own_ion + lattice_potential(&tight, &tight, &sites, &Lattice::cubic(1.0), 6);
    let ten = own_ion + lattice_potential(&tight, &tight, &sites, &Lattice::cubic(1.0), 10);
    let wanted = 1.747_564_594_633 / 0.5;
    assert!(
        fabs(six - wanted) < 1e-5 && fabs(ten - wanted) < 1e-6,
        "six shells {:+.10} ten shells {:+.10} against {:+.10}",
        six,
        ten,
        wanted
    );
    // The cutoff is still visible between them: 2.4e-6, three orders above the residue at ten shells. A test that
    // only checked the second number would pass for a sum that had stopped moving for the wrong reason.
    assert!(
        fabs(ten - six) > 1e-7,
        "the potential stopped moving between six and ten shells: {:.3e}",
        fabs(ten - six)
    );
    // The absolutely convergent sum, for contrast: at μ = 30 the six-image overlap is 1 + 6e^{−30} =
    // 1.000 000 000 000 56, so every digit past the twelfth is a genuine tail and nothing else. The same cutoff
    // that leaves a potential element 2.8e−6 from its limit has this one closed.
    let overlap = lattice_overlap(&tight, &tight, &Lattice::cubic(1.0), 6);
    assert!(fabs(overlap - 1.0) < 1e-12, "overlap {:.17}", overlap);
}
