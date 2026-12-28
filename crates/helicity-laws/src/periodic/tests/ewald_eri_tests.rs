use super::ewald_tests::rock_salt;
use super::*;

/// The reference geometry of the split gate: four `s` primitives whose pair exponents are both `1.1`, so neither
/// sum is favoured and the split has real work to move.
fn reference() -> [Primitive; 4] {
    [
        Primitive::s([0.2, 0.0, 0.0], 0.6),
        Primitive::s([0.9, 0.3, 0.0], 0.5),
        Primitive::s([0.1, 1.1, 0.2], 0.7),
        Primitive::s([1.4, 1.2, 0.6], 0.4),
    ]
}

/// The derived cutoff rule, evaluated: `α_eff = (1/α² + 1/γ + 1/ρ)^{−1/2}`, `G` to `2α_eff√(ln 1/ε)` with
/// `ε = 1e−18`, and `r` to `√(ln 1/ε)/α` plus two pair widths. These six triples are that rule at six splits, not
/// a ladder tuned until the spread closed.
const SPLITS: [(f64, i32, i32); 6] = [
    (0.6, 6, 4),
    (0.9, 5, 5),
    (1.2, 4, 5),
    (1.6, 4, 6),
    (2.2, 3, 6),
    (3.0, 3, 6),
];

/// The `α → ∞` end written out from the definition: no screen, no quadrature, no image sum, no background. As `α`
/// grows the real half and the background both vanish, leaving the reciprocal sum with its damping switched off.
fn fourier_limit(a: &Primitive, b: &Primitive, c: &Primitive, d: &Primitive, side: f64) -> f64 {
    let gamma = a.alpha + b.alpha;
    let rho = c.alpha + d.alpha;
    let mut p = [0.0; 3];
    let mut q = [0.0; 3];
    let mut separation_ab = 0.0;
    let mut separation_cd = 0.0;
    for axis in 0..3 {
        p[axis] = (a.alpha * a.centre[axis] + b.alpha * b.centre[axis]) / gamma;
        q[axis] = (c.alpha * c.centre[axis] + d.alpha * d.centre[axis]) / rho;
        let left = a.centre[axis] - b.centre[axis];
        separation_ab += left * left;
        let right = c.centre[axis] - d.centre[axis];
        separation_cd += right * right;
    }
    let charge_ab = a.norm()
        * b.norm()
        * exp(-a.alpha * b.alpha / gamma * separation_ab)
        * pow_of(PI / gamma, 1.5);
    let charge_cd =
        c.norm() * d.norm() * exp(-c.alpha * d.alpha / rho * separation_cd) * pow_of(PI / rho, 1.5);
    let mut sum = 0.0;
    for mx in -12..=12 {
        for my in -12..=12 {
            for mz in -12..=12 {
                if mx == 0 && my == 0 && mz == 0 {
                    continue;
                }
                let mut g2 = 0.0;
                let mut phase = 0.0;
                for (axis, m) in [mx, my, mz].iter().enumerate() {
                    let g = 2.0 * PI * *m as f64 / side;
                    g2 += g * g;
                    phase += g * (p[axis] - q[axis]);
                }
                sum += exp(-g2 / (4.0 * gamma)) * exp(-g2 / (4.0 * rho)) * cos_of(phase) / g2;
            }
        }
    }
    4.0 * PI / (side * side * side) * charge_ab * charge_cd * sum
}

/// **The split does not matter, and the `G = 0` term is what makes that true.**
///
/// Six splits from `α = 0.6` to `3.0` move 0.17 of the integral from real space into reciprocal space, and the
/// totals agree to **4.5e−14** on 0.0175 — gate 1e−12. They also sit within **3.0e−14** of [`fourier_limit`],
/// which is the same number by an arithmetic that shares nothing with them: no `erfc`, no quadrature, no images,
/// no background. The last assertion is the one that stops this being a coincidence — with `background` dropped,
/// the same six runs spread by **1.4e−1**, so a function that lost the term could not pass the first assertion.
#[test]
fn the_split_does_not_matter() {
    let [a, b, c, d] = reference();
    let limit = fourier_limit(&a, &b, &c, &d, 3.0);
    let mut lowest = f64::INFINITY;
    let mut highest = f64::NEG_INFINITY;
    let mut bare_lowest = f64::INFINITY;
    let mut bare_highest = f64::NEG_INFINITY;
    let mut worst_from_limit = 0.0f64;
    for (alpha, images, harmonics) in SPLITS {
        let split = Split {
            alpha,
            images,
            harmonics,
            order: 160,
        };
        let piece = ewald_eri(&a, &b, &c, &d, &Lattice::cubic(3.0), split)
            .expect("a positive side and split");
        let total = piece.total();
        let bare = piece.real + piece.reciprocal;
        if total < lowest {
            lowest = total;
        }
        if total > highest {
            highest = total;
        }
        if bare < bare_lowest {
            bare_lowest = bare;
        }
        if bare > bare_highest {
            bare_highest = bare;
        }
        let from_limit = fabs(total - limit);
        if from_limit > worst_from_limit {
            worst_from_limit = from_limit;
        }
    }
    assert!(
        highest - lowest < 1e-12,
        "the six splits span {:.3e} on {:.15}",
        highest - lowest,
        highest
    );
    assert!(
        worst_from_limit < 1e-12,
        "the furthest split is {:.3e} from the Fourier limit {:.15}",
        worst_from_limit,
        limit
    );
    assert!(
        bare_highest - bare_lowest > 1e-3,
        "without the G = 0 term the splits span only {:.3e}",
        bare_highest - bare_lowest
    );
}

/// **The real half is [`screened_eri`] itself, summed over the images** — the split's short-ranged piece has no
/// arithmetic of its own, and that is a bit-for-bit claim rather than a tolerance: both loops add the same terms in
/// the same order, so `to_bits` has to agree. This is what keeps the only unproven arithmetic in [`ewald_eri`] the
/// reciprocal sum, which the test above anchors from outside.
#[test]
fn the_real_half_is_the_screened_integral_over_the_images() {
    let [a, b, c, d] = reference();
    let split = Split {
        alpha: 1.6,
        images: 4,
        harmonics: 6,
        order: 160,
    };
    let piece =
        ewald_eri(&a, &b, &c, &d, &Lattice::cubic(3.0), split).expect("a positive side and split");
    let real = piece.real;
    let mut sum = 0.0;
    for nx in -4..=4 {
        for ny in -4..=4 {
            for nz in -4..=4 {
                let image_c = translated(&c, [nx, ny, nz], &Lattice::cubic(3.0));
                let image_d = translated(&d, [nx, ny, nz], &Lattice::cubic(3.0));
                sum += screened_eri(&a, &b, &image_c, &image_d, 1.6, 160);
            }
        }
    }
    assert_eq!(
        real.to_bits(),
        sum.to_bits(),
        "the real half is {:.17} against screened_eri's {:.17}",
        real,
        sum
    );
}

/// **The lattice acceptance test: two routes to the Hartree potential of rock salt that share no arithmetic.**
///
/// A pair of exponent 3000 sits at `(0.15, 0.05, 0.05)` — 0.166 bohr from the nearest site and far enough from all
/// eight that a second pair of the same exponent is a delta function there to better than `e^{−27}`. Route A sums
/// [`ewald_eri`] over the sites, weighted by charge: four-centre Gaussian integrals, a `t` quadrature and a
/// background. Route B is [`ewald_pair_potential`], which never builds a four-centre integral and integrates the
/// point charge out analytically instead. They agree to **9.3e−15** on 2.5166 — gate 1e−13 — and the value is
/// stable to **2.7e−14** across `α = 1.6, 2.4, 3.0, 6.0`, so the agreement is not one split landing on another.
///
/// The plain unscreened sum over sixteen shells gives `2.516 625 444 710`, **1.7e−8** away: that is the width of
/// the probing pair and not a residue, the same order as the 6.8e−8 this module already records for sixteen shells
/// against a point lattice. The frozen value below is the two Ewald routes' number, not one route's: it was
/// produced independently by the `t`-quadrature and by the analytic point-charge reduction before either was
/// written here.
#[test]
fn the_lattice_sum_agrees_with_the_point_charge_route() {
    let side = 1.0;
    let lattice = Lattice::cubic(side);
    let centre = [0.15, 0.05, 0.05];
    let pair = Primitive::s(centre, 1500.0);
    let sites = rock_salt();
    let split = Split {
        alpha: 1.6,
        images: 6,
        harmonics: 5,
        order: 64,
    };
    let mut four_centre = 0.0;
    for site in &sites {
        let at = [site.at[0] * side, site.at[1] * side, site.at[2] * side];
        let probe = Primitive::s(at, 1500.0);
        let piece = ewald_eri(&pair, &pair, &probe, &probe, &lattice, split)
            .expect("a positive side and split")
            .total();
        four_centre += site.charge * piece;
    }
    let point_charge =
        -ewald_pair_potential(centre, 3000.0, &sites, &lattice, split).expect("neutral rock salt");
    assert!(
        fabs(four_centre - point_charge) < 1e-13,
        "the four-centre route gives {:.15} and the point-charge route {:.15}",
        four_centre,
        point_charge
    );
    assert!(
        fabs(four_centre - 2.516_625_427_633_998) < 1e-11,
        "the lattice potential is {:.15}, not 2.516 625 427 634",
        four_centre
    );
}

/// **A split the sums cannot be taken with is refused**, the same three ways [`ewald`] refuses them — a side or an
/// `α` that is not positive, and a cutoff below one image.
#[test]
fn a_broken_split_is_refused() {
    let [a, b, c, d] = reference();
    let good = Split {
        alpha: 1.6,
        images: 4,
        harmonics: 6,
        order: 160,
    };
    assert_eq!(
        ewald_eri(&a, &b, &c, &d, &Lattice::cubic(0.0), good).err(),
        Some(EwaldError::Lattice { determinant: 0.0 })
    );
    let no_alpha = Split { alpha: 0.0, ..good };
    assert_eq!(
        ewald_eri(&a, &b, &c, &d, &Lattice::cubic(3.0), no_alpha).err(),
        Some(EwaldError::Split { alpha: 0.0 })
    );
    let no_images = Split { images: 0, ..good };
    assert_eq!(
        ewald_eri(&a, &b, &c, &d, &Lattice::cubic(3.0), no_images).err(),
        Some(EwaldError::NoImages)
    );
}

/// **A `p` pair is carried, and it is the derivative of the `s` value it replaces.** This test used to be the
/// refusal: a `p` on either side was rejected in [`screened_eri`]'s words, because the reciprocal sum was written
/// with the `s` pair's transform. B3.16 carries it, so the same `p` is gated here against the route it has to
/// match — the centre derivative of the four-`s` value in the same cell, so the reciprocal discretisation cancels
/// between the two sides instead of limiting the gate.
#[test]
fn a_p_pair_is_carried() {
    let [a, b, c, d] = reference();
    let split = Split {
        alpha: 1.6,
        images: 4,
        harmonics: 6,
        order: 160,
    };
    let step = 1e-5;
    let moved = |delta: f64| {
        let mut centre = d.centre;
        centre[0] += delta;
        let mut four = [a, b, c, d];
        four[3] = Primitive::s(centre, d.alpha);
        ewald_eri(
            &four[0],
            &four[1],
            &four[2],
            &four[3],
            &Lattice::cubic(3.0),
            split,
        )
        .expect("a positive side and split")
        .total()
    };
    let coarse = (moved(step) - moved(-step)) / (2.0 * step);
    let fine = (moved(0.5 * step) - moved(-0.5 * step)) / step;
    let route = (4.0 * fine - coarse) / 3.0 / sqrt(d.alpha);
    let p = Primitive::p(d.centre, d.alpha, 0);
    let got = ewald_eri(&a, &b, &c, &p, &Lattice::cubic(3.0), split)
        .expect("a positive side and split")
        .total();
    let residue = fabs(got - route);
    // Same floor as in `angular_ewald_tests`: a `1e−5` difference of a cell total.
    assert!(
        residue < 1e-9,
        "p_x on the fourth is {:+.15} against the derivative route's {:+.15}",
        got,
        route
    );
}
